# Noa dance (rhythm) minigame

The dance minigame is a rhythm game. A beat counter advances with the music, a step chart says which button to press on each beat, and a press counts only inside a timing window that opens on the beat. A completed chain of correct presses gives points and fills a "groove" gauge. The gauge moves the dancer to a denser, higher-scoring chart row.

Three dancers share the floor in the competitive modes: the player and two rivals. The rivals use the same chart and the same judge with generated button presses, so their scores are calculated and not scripted. The **Triangle** button matches no chart note. It is a wildcard (the "groovy move") that can be used three times per song. It gives its multiplier only on a 4-beat combo slot. The run ends when the song timer elapses, and the qualifier / finals modes grade the player against a rival's score.

The minigame lives in its own code overlay (a code image loaded into RAM at `0x801CE818` for the duration of the mode), one of the minigame-hub family that shares that load slot with fishing, the slot machine and Baka Fighter. This page covers the dance-specific logic only; the shared move VM, window-widget VM and SDK helpers are in [`move-vm.md`](move-vm.md) and [`actor-vm.md`](actor-vm.md).

Provenance is `ghidra/scripts/funcs/overlay_dance_<addr>.txt` unless a section says otherwise. Statements are read from the disassembly; the few that are consistent readings without a separate observation are marked **Inferred**.

Sections of this page:
[At a glance](#at-a-glance),
[Entry from the field](#entry-from-the-field),
[Beat-clock state machine](#beat-clock-state-machine),
[Step chart and scoring tables](#step-chart-and-scoring-tables),
[Input judging + timing windows](#input-judging--timing-windows),
[The triangle wildcard (the "groovy move")](#the-triangle-wildcard-the-groovy-move),
[Scoring](#scoring),
[The setumei (how-to) tutorial script (`FUN_801d0750`)](#the-setumei-how-to-tutorial-script-fun_801d0750),
[Dancers](#dancers),
[Dance-floor rendering](#dance-floor-rendering),
[Camera and scene staging](#camera-and-scene-staging),
[Assets](#assets),
[Ambient tree](#ambient-tree),
[HUD](#hud),
[Sound](#sound),
[RAM state](#ram-state),
[Key functions](#key-functions),
[Engine port](#engine-port),
[Negative findings](#negative-findings),
[Open questions](#open-questions).

## At a glance

| Item | Value |
|---|---|
| Overlay | extraction PROT 0980, base `0x801CE818`, `0x8000` bytes (ends `0x801D6818`) |
| Entry | field-VM op `0x3E` with `op0 = 106` (`sub_id 6`) → game mode `0x18`; init `FUN_801CEF54` |
| Per-frame tick | `FUN_801cf470` - state machine on `DAT_801d5334`, beat clock, song end, grading |
| Per-dancer handler | `FUN_801d1358` - calls the award routine `FUN_801d1af4` once per dancer per frame |
| Judge | `FUN_801d1960` - timing window `0xD2` of a `0x119`-unit beat, accuracy weight `0..0x1000` |
| CPU input | `FUN_801d1820` (chart lookup) → `FUN_801d4040` (symbol → pad bit) |
| Step chart | `0x801D509C`, 3 rows x `0x20` beats, one byte per beat (PROT 0980 file `0x6884`) |
| Scoring tables | bonus points `0x801D41A4`, CPU triangle schedule `0x801D41E4` |
| Key RAM | score `DAT_801d53cc[]`, groove gauge `DAT_801d544c[]`, triangle stock `DAT_801d534c[]`, beat phase `DAT_801d581c` |
| Scene block | `other7` (CDNAME raw `0x4CC`, extraction 1226..1232): hall geometry, art pack 1230, SFX 1228 / 1231 |
| Win flag | story flag `0x50a` - set on entry, cleared on a loss |
| Parsers | `legaia_minigame_formats::dance_chart`, `dance_cast`, `dance_art` |
| Rules port | `legaia_engine_minigames::dance` |
| Hosts | native `play-window`, browser play page, browser minigames page - see [Engine port](#engine-port) |

## Entry from the field

The contest is reached by the **mode-24 minigame door-warp**: field-VM op `0x3E` with `op0 = 106` (`sub_id 6`), which sets game mode `0x18` and loads PROT 0980. The mechanism, its `sub_id` → overlay table and the return warp are in [`script-vm.md` § 0x3E WARP](script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp). The port's id decoder is `legaia_engine_mode::minigame_entry::MinigameSubId` (`crates/engine-mode`).

The loader's `sub_id` → PROT arithmetic adds two from `sub_id 6` on: `prot_index = sub_id + (2 if sub_id >= 6) + 0x4D + 0x37F`, so `sub_id 6` resolves to 0980 rather than 0978.

A disc-wide walk of every scene MAN puts every dance door in `koin3`: P1[16] plus the partition-2 contest records P2[6] and P2[9]. A fourth site is in P2[5]. The walk of that record loses its alignment earlier, in dialogue, so only the raw bytes at the site can be read. The hall's own scene module `other7` contains no warp; the `0x3E` bytes found in it are text. Census test: `crates/engine-scene/tests/minigame_entry_census_disc.rs`.

`FUN_801cf470` has no `jal` caller. It is the `+0x08` tick word of the static 24-byte actor template at `0x801D42E4`. The sub-id-6 init `FUN_801CEF54` spawns an actor from that template (`jal FUN_80020DE0` at `0x801CF210`), and the per-frame pool walk reaches it through `jalr actor[+0x0C]` in `FUN_8002519C`.

## Beat-clock state machine

The per-frame controller `FUN_801cf470` is a `switch` on the game-state global `DAT_801d5334`, through a 21-word jump table at `0x801CEE68` (PROT 0980 file `0x650`).

```mermaid
stateDiagram-v2
    direction LR
    S0: 0 mode menu
    S1: 1 setup
    S2: 2 load wait
    S3: 3 run reset + READY
    S4: 4 GO in
    S5: 5 GO out
    S6: 6 start song
    S7: 7 lead-in
    S10: 10 play
    S11: 11 finish countdown
    S12: 12 result wipe
    S20: 20 results
    [*] --> S0: entry word zero
    [*] --> S1: field entry
    S0 --> S1: pad 0x20
    S1 --> S2: mode 2
    S1 --> S3: other modes
    S2 --> S3: load flag clear
    S3 --> S4: counter at 0x6F
    S4 --> S5: ramp at 0x3C
    S5 --> S6: ramp below 0
    S6 --> S7
    S7 --> S10: countdown 0
    S10 --> S11: song timer at limit
    S11 --> S12
    S12 --> S20: wipe done
    S20 --> [*]: fade at 0x100
```

| State | Role |
|---|---|
| `0` | Debug mode menu. Prints the four mode labels, moves the cursor on pad `0x4000` (mode `+1`, wrapped mod 4), advances on pad `0x20`. Reached only when the field-entry word `_DAT_8007B8B8` is zero. |
| `1` | Setup. Picks the mode from story flags, sets the win flag, spawns the cast (`FUN_801d0190`), registers the effect bundles, arms the load flag `DAT_801d5830`. Next state is `2` in mode 2, `3` otherwise. |
| `2` | Waits for `DAT_801d5830` to clear, then zeroes the run counters (gauge `DAT_801d544c`, etc.) and advances. |
| `3` | Resets per-dancer run state: triangle stock `DAT_801d534c`/`+4`/`+8` = `3`, triangle-schedule cursors `DAT_801d574c` cleared. Draws the `READY...` banner and streams the song. See [the count-in](#the-count-in-state-by-state). |
| `4` | `GO!` in: ramps the accumulator `DAT_801d515c` up to `0x3c`, queues the run-start cue. |
| `5` | `GO!` out: ramps `DAT_801d515c` back to 0; the run that takes it below zero tests the stream load `func_0x8003DE7C(1)` and, once that is complete, opens the song state 3 loaded (`func_0x8001E54C(5, buf, 0)`, `0x801CFC68..0x801CFCA0`) and advances. |
| `6` | Zeroes the beat counters `DAT_801d581c` / `DAT_801d5820` / `DAT_801d5824`, sets the lead-in countdown `DAT_801d513c = 4`, goes to `7`. Its `func_0x80026478` call (`FUN_80026478`) is the actor sound-source attach / re-pan primitive ([`functions.md`](../reference/functions.md)), not the BGM start. |
| `7` | Decrements `DAT_801d513c`. The run that leaves it below one stores `10` (`0x801CFD10..0x801CFD34`), and the tail already advances the clock on that run. |
| `10` (`0xa`) | **Main play loop.** The beat clock advances, the song-end test runs. |
| `11` (`0xb`) | Finish countdown: spawns `3`, `2`, `1` and `FINISH!` as four sprite parts at once and advances. |
| `12` (`0xc`) | Result wipe: ramps `DAT_801d515c` by three frame steps a frame, raises the pause flag `DAT_801d5130` at `0x349` (from then on the award routine judges nothing, for the rivals either), then jumps to `0x14` at `0x489`. |
| `0x14` (20) | Results: copies the scores to display RAM, grades the run, clears the win flag on a loss, adds `dt * 4` to the fade accumulator `DAT_801d515c` (zeroed by `0xC`'s hand-over) and draws the fade to black `FUN_80024EE4(0, 2, acc * 0x010101)`; the frame it reaches `0x100` parks it at `0xFF` and tears down through `FUN_801D414C` (`0x801CFE58..0x801CFF64`). |

There is a developer shortcut before the switch: with `_DAT_8007b9b0` non-zero, pad `0x100` forces state `0x14` with the human score at `999`.

**Beat clock.** In states 10 / 11 / 12 (`DAT_801d5334 - 10 < 3`) the tail of `FUN_801cf470` adds `DAT_1f800393 * 10` to the beat phase `DAT_801d581c` and to the song accumulators `DAT_801d5820` / `DAT_801d5824`. `DAT_1f800393` is the engine's frame-delta scalar, so the clock is framerate-compensated; the hall runs at a delta of `3` (20 fps).

| Quantity | Value |
|---|---|
| Beat period | `0x119` (281) phase units |
| Acceptance window | phase `0..=0xD2` (210); the remaining ~71 units are a dead zone |
| Chart cycle | `DAT_801d581c` wraps at `0x2320` = 32 beats |
| Secondary bar counter | `DAT_801d5824` wraps at `0x464` = 4 beats |
| Song length | `DAT_801d5820` reaching `0x64fc` (92 beats), or `0x41dc` (60 beats) in mode 2 |

**Song end** is tested in state 10 only, and only while the dev counter `_DAT_8007B6D0` is zero: at the limit the state advances to `0xb`.

### Mode global `DAT_801d514c`

Four modes, `0..3`. The state-0 menu prints the labels `s_yosenn` / `s_hosenn` / `s_setumei` / `s_asobi` at y `0x50` / `0x58` / `0x60` / `0x68` with the cursor at y `= value*8 + 0x54`. The English glosses are **Inferred**.

In normal play the field script picks the mode by setting a story flag before the warp. State 1 tests `0x133 → 2`, `0x134 → 0`, `0x135 → 1`, `0x428 → 3` in that order (`0x801CF8F4..0x801CF94C`). Each set flag overwrites the global, so the last one decides; with no flag the entry's `0` stays. It then clears `0x135` / `0x134` / `0x133`, leaves the free-play flag `0x428` set, and sets the win flag `0x50a`.

| Value | Name | Behaviour |
|---|---|---|
| `0` | yosenn (予選, qualifier) | Versus. Grading compares the human score `DAT_801d53cc` against score slot 2 `DAT_801d53d4`; a lower score clears the win flag. |
| `1` | hosenn (本選, finals) | Versus. Grading compares `DAT_801d53cc` against score slot 1 `DAT_801d53d0`; a lower score clears the win flag. |
| `2` | setumei (説明, how-to) | Short song (`0x41dc`), no [camera track](#the-camera-keyframe-track) (the camera holds the entry pose), state 1 routes through state 2. Grading clears the win flag when the score exceeds `300`. |
| `3` | asobi (遊び, free play) | Draws the personal-best panel (`FUN_801d2f38` + `FUN_801d32f8` over `_DAT_80084464`, [the saved best](#the-saved-best)) and rotates its BGM through `_DAT_80084468` (see [the BGM pick](#the-bgm-pick)). The grading switch has no branch for it, so free play sets no win / lose flag. |

### Win / lose flag

The outcome is story flag `0x50a`, a bit in the `DAT_80085758` flag bank. `func_0x8003ce08` sets, `func_0x8003ce34` clears and `func_0x8003ce64` tests a flag (`8003ce08.txt` / `8003ce34.txt` / `8003ce64.txt`).

- **Set** in state 1 (`func_0x8003ce08(0x50a)`).
- **Cleared on a loss** in state `0x14` (`func_0x8003ce34(0x50a)`): modes 0 / 1 when the human loses the score comparison, mode 2 against the fixed threshold `300` (`0x12d`). Mode 3 leaves it untouched.
- The downstream field script tests it: set = passed, clear = failed.

State `0x14` also copies the three scores into the field VM's script-counter slots `0x801C6460[0..3]` (`lhu` of `0x801D53CC + slot * 4`, `sh` to `0x801C6460 + slot * 2`, `0x801CFE58..0x801CFE7C`). Those are the slots a dialog number escape prints: back in `koin3`, the Disco King's score announcement contains the escape `0xCE 0x0B`, which reads slot 0, the human's score. The port's `DanceGame::results_counter_slots` makes that copy, and `World::tick_dance` writes it into `FieldVmState::slot_table` on the frame the song finishes (`dance_minigame_real::a_finished_song_hands_its_scores_to_the_script_counters`).

### Saved best score

<a id="the-saved-best"></a>

While any state past 0 runs outside the how-to, the tick's head raises the saved best `_DAT_80084464` (save-block `0x324`) to the human's score when it is higher: `lw` of `0x80084140 + 0x324`, `sltu` against `DAT_801D53CC`, `sw` of the score over it (`0x801CF584..0x801CF5A4`). The head returns before the raise in the how-to (`mode == 2`, `0x801CF514`) and while the dev counter `_DAT_8007B6D0` runs (`0x801CF4F8`), so a how-to score is never saved. The update runs before the state switch, so it reads the score of the previous frame.

Free play then draws the personal-best panel from the updated word (`0x801CF5A8..0x801CF5EC`): widget `0x20` at `(0x28, 0x10)` through `FUN_801d2f38`, and the best as a style-B number run (widget `0x21`) from `(0x2C, 0x10)` through `FUN_801d32f8`, both at brightness `0x80`, scale `0x1000`. Both emits precede the HUD driver, which runs from the tick's tail.

The word is in the live-state window that the save block copies, so it is stored on the memory card. The playthrough ladder's saves have `0` up to `kor5` and `568` from `korb2` on.

The port copies the best score into `DanceGame` from `MinigameState::dance_best` at entry, updates it at the head of `DanceGame::advance_pressing` and once more on the finishing frame (`DanceGame::raise_best_score`), and draws the panel at the front of `DanceGame::hud_draw_quads` (`DanceGame::best_panel_quads`; a `BEST` row in the text fallback), so all three hosts show it. Saves store it as the tenth word of the `LGX7` minigame block and at `0x324` of a retail block (`legaia_save::minigame_save::RETAIL_DANCE_BEST_OFFSET`).

## Step chart and scoring tables

All three tables are part of the overlay's static image, and nothing is loaded per song. Parser: [`legaia_minigame_formats::dance_chart`](../../crates/minigame-formats/src/dance_chart.rs) (`parse` for the chart, `parse_tables` for the two scoring tables).

| Table | VA | File offset | Shape | Index |
|---|---|---|---|---|
| Step chart | `0x801D509C` (`DAT_801d509c`) | `0x6884` | 3 rows x `0x20` bytes | `row * 0x20 + beat` |
| Sequence-bonus points | `0x801D41A4` (`DAT_801d41a4`) | `0x598C` | 4 kinds x 4 lanes, `i32` | `kind * 0x10 + lane * 4` |
| CPU triangle schedule | `0x801D41E4` (`DAT_801d41e4`) | `0x59CC` | 4 kinds x 16 slots, `i32` | `kind * 0x40 + n * 4` |

### Chart record

One chart row is 32 bytes, one byte per beat of the 32-beat cycle:

| Offset | Size | Field |
|---|---|---|
| `+0x00` | 1 | symbol for beat 0 |
| `+0x01` | 1 | symbol for beat 1 |
| ... | | |
| `+0x1F` | 1 | symbol for beat 31 |

| Symbol | Meaning | Pad bit (`FUN_801d4040`) |
|---|---|---|
| `0` | rest | none |
| `1` | Square | `0x80` |
| `2` | Circle | `0x20` |
| `3` | Triangle - the [wildcard](#the-triangle-wildcard-the-groovy-move), produced only by the CPU feed | `0x10` |

The row is the dancer's **difficulty lane**, `gauge / 1000`, so the three rows are three difficulty levels, and every dancer, human or CPU, reads the row selected by its own gauge. The lane-0 row places every one of its steps on a 4-beat boundary (`0,0,0,1, 0,0,0,2, ...`), so lane 0's notes all fall on the combo slots (`beat & 3 == 3`).

### Scoring tables

Both are indexed by the dancer's **kind** (`DAT_801d540c[slot]`, stamped from the spawn table by `FUN_801d0190`, so it is also the mesh / face-rig id).

- **Bonus points** (`DAT_801d41a4`). Each retail row is `k, 2k, 3k`: the `(lane + 1)` scaling is baked into the data. Kind 0 (Noa) has the highest values, and the competitor kinds have lower ones.
- **Triangle schedule** (`DAT_801d41e4`). Entry `n` is the number of combo slots that the dancer must collect (`DAT_801d578c`, incremented once per `beat & 3 == 3` by `FUN_801d1358`) before it uses its `n`-th groovy move. A huge value means never. Kind 0's row is all zeros: the human's triangles are pressed, not scheduled.

The shapes follow from the index arithmetic in `FUN_801d1960` / `FUN_801d1820`.

## Input judging + timing windows

Two routines read the chart. They share the window arithmetic and differ on the combo slots.

```
phase     = DAT_801d581c % 0x119            // 0..280 inside the beat
beat      = DAT_801d581c / 0x119            // 0..31
in_window = phase <= 0xD2
lane      = DAT_801d544c[player] / 1000
cell      = chart[lane * 0x20 + beat]
w         = 0x1000 - (phase * 0x1000) / 0xD2    // accuracy weight, stored in DAT_801d6090
base      = DAT_801d41a4[kind * 0x10 + lane * 4]
points    = base / 2 + ((base * w) >> 13)       // player 0
points    = base                                // CPU dancers
```

### The judge `FUN_801d1960`

`FUN_801d1960(player, lane, pressed)` is called from the `0x80` / `0x20` branches of the award routine. The pressed direction is `(pressed & 0xf) + 1`, compared against the chart cell.

| Condition | Return | Score | Gauge | Chain cursor `DAT_801d550c` |
|---|---|---|---|---|
| `phase > 0xD2` (dead zone) | `0` miss | - | - | unchanged |
| in window, cell ≠ pressed direction | `0` miss | - | - | unchanged |
| in window, match, chain still open | `1` hit | **nothing** | - | `+1` |
| in window, match, `cursor + 1 == lane + 1` | `2` chain closed | `+ points` (`DAT_801d608c`) | `+250` (`DAT_801d6088 = 0xfa`) | reset |

- A chain is `lane + 1` matched notes in a row. The cursor is cleared every 8 beats (`FUN_801d1358`: `beat & 7 == 0`), so a chain must close inside one 8-beat bar.
- The accuracy weight `w` is highest exactly on the beat and falls to 0 at the window edge. It weights the **human's** bonus only: half the table value at the edge, the full value on the beat. A CPU dancer takes the flat table value.
- There is no Perfect / Good text tier in the judge; `w` is the only measure of how well a press was timed.

### The CPU auto-feed `FUN_801d1820`

`FUN_801d1820(player)` returns what a dancer presses on the current frame. Its only caller is `FUN_801d4040`, whose only caller passes a non-zero player index, so it never runs for the human.

1. Outside the window (`phase > 0xd2`) it returns 0.
2. On a combo slot (`beat & 3 == 3`) it checks the dancer's triangle schedule: `DAT_801d41e4` indexed by the cursor `DAT_801d574c[player]`, against the collected count `DAT_801d578c[player]`. When the schedule is due it advances the cursor, clears the counter and returns symbol `3`.
3. Otherwise it returns the chart cell for the dancer's own lane.

`FUN_801d4040(player)` maps the symbol to the pad bit in the [chart record](#chart-record) table. The button identities are confirmed by the how-to script, whose lines name the Triangle as the three-times-only groovy move.

### Judged cell versus fed symbol

The feed can substitute the triangle on a combo slot; the judge always reads the raw cell. Because lane 0's notes are all on combo slots, the two can differ on every note of that lane.

A host that draws the chart has to show the judged cell, because that is the note the player must press. `FUN_801d1820` can return a different one. The port exposes both: `DanceGame::judged_symbol` (the judge's source) and `DanceGame::required_symbol` (the CPU-feed source). The site's playable dance draws its note track from the former.

## The triangle wildcard (the "groovy move")

The Triangle button (`0x10`) has its own branch in the award routine and matches no chart cell. The how-to script teaches it as a wildcard: press it with the last command of a combo, three uses a song. `FUN_801d1af4`'s `0x10` branch, in order:

1. Gate on the hit-tier latch `DAT_801d548c[player]` being clear **and** on the stock `DAT_801d534c[player]` being non-zero. The stock is set to **3** per dancer in state 3 and is never replenished mid-song.
2. Decrement the stock.
3. On a **combo slot** (`beat & 3 == 3`) inside the window (`phase < 0xd2`): set the landed flag `DAT_801d570c[player] = 1`, add `(lane + 1) * 0x19` (25) to the score, and step the gauge a full **`+1000`** - one whole lane. Otherwise clear the flag and add only `(lane + 1) * 3`.
4. Return the move-clip index `lane*2 + 0x10` (the on-beat step clip, move pair `8 + lane`), set the spin counter `DAT_801d564c[player] = lane + 1`, latch `DAT_801d548c = 3` / `DAT_801d54cc = 0xf`, and arm the feedback window `DAT_801d5144 = 0x3c` (60).

**Input lockout.** After step 4 the dancer spins `lane + 1` full turns: `FUN_801d1358` advances its yaw by `(lane * 0x20 + 0x80) * frame_delta` per frame and decrements the spin counter every `0x1000`. The award routine is only called while the dancer's bound clip is its idle or dance loop, so nothing that dancer presses is judged until the move's clip ends.
The spin itself lasts 32 / 51 / 64 frame-delta units by lane, but input is locked for the length of the clip. Noa's groovy-move clips (ids 15 / 16 / 17; 18 / 34 / 48 frames at step 4) lock it for 72 / 138 / 192 units (24 / 46 / 64 game frames at the hall's frame delta of 3), which is 2.56 / 4.91 / 6.83 beats. The cursor moves `4 * 3 = 12` per game frame, so a clip whose end value `frames * 16 - 1` is not a multiple of 12 rounds up to the next frame.

On the combo slot the move is worth about `8.3x` as much as elsewhere and also raises the lane by one, but the dancer's input is blocked for the length of the move clip. At lanes 1 and 2 this covers the whole of the next combo slot, and at lane 2 also the first note of the next three-note combo, 6 beats later, so that combo cannot close. A press made during the clip is not judged and a Triangle is not spent; a held button does not carry over, because the judge reads the new-press pad word `0x8007B874`. The move is best used on the last note of a combo in the highest lane.

**Finale tier.** The `× 0x22` (34) multiplier in the same branch is selected by `DAT_801d5334 - 0xb < 2`, i.e. the game state being 11 or 12 - the finish countdown and result wipe, where the pad is still read. It is not a "perfect" tier. The arm at `0x801D1CE0..0x801D1D30` adds `(lane + 1) * 17 << 1` points and raises `DAT_801d538c[player]`, which nothing reads: the store at `0x801D1D30` is the only access to `0x801D538C..0x801D5397` that the overlay forms (no other `lui 0x801D` base or offset reaches it, and no pointer word to it sits in PROT 0980 or `SCUS_942.54`). The port adds these points while `DanceGame::in_finale` and keeps the flag as `finale_landed`.

## Scoring

`FUN_801d1af4(player)` is the award routine for all dancers: `FUN_801d1358` calls it once per frame for every spawned dancer. It first picks the pad word - the live pad `_DAT_8007b874` for player 0, `FUN_801d4040(player)` for every other dancer. It runs only in the play states (`DAT_801d5334 - 10U < 3`) with the pause flag `DAT_801d5130` clear.

**Score** `DAT_801d53cc[player]` is clamped to `999` (`0x3e7`). Points come from the triangle and from a closed chain:

| Press | Score | Gauge |
|---|---|---|
| Triangle (`pad & 0x10`) on a combo slot, in window | `(lane + 1) * 0x19` (25) | `+1000` |
| Triangle anywhere else | `(lane + 1) * 3` | - |
| Direction (`pad & 0x80` / `& 0x20`) closing the lane's chain | `+ DAT_801d608c` (the kind's bonus, accuracy-weighted for the human) | `+250` |
| Direction that matches but does not close the chain | nothing (the cursor advances) | - |
| Direction that misses | nothing (the miss counter `DAT_801d568c` rises, by `1` on Square and `2` on Circle) | - |

**Groove gauge** `DAT_801d544c[player]` is clamped to `[0, 2999]`. The chart row is `gauge / 1000`, so crossing 1000 / 2000 promotes the dancer. No code in the overlay lowers it. Every writer in the image is an award, a clamp, or a run / tutorial reset. The how-to script also states that "the level rises automatically".

**Latch.** Every judged press sets the hit-tier latch `DAT_801d548c[player]` (0/1/2/3) and its timer `DAT_801d54cc[player]` (`0xf`, decayed `2 * frame_delta`), so a held button is not re-judged every frame. It runs out in three game frames at the hall's delta. A dancer in its idle or dance loop is not blocked by anything else, so a second press inside one beat's window counts toward the chain. The chain cursor is `0` on every frame of a bar's first beat (`0x801D164C..0x801D1688`).

**Feedback** is player 0's only: a sound cue (`_DAT_8007b6de` / `_DAT_8007b6d8`) and a banner through the sprite spawner `FUN_801d3fd0`, both behind `bne s3,zero` at `0x801D20F0`. The miss's face stamp `FUN_801d03c4(dancer, 2)` comes before that test (`0x801D20E8`), so a rival's miss stamps its own face too ([face stamp](#the-dancer-face-stamp-fun_801d03c4)). See [rating banners](#rating-banners-per-tier-fun_801d1af4-body) and [Sound](#sound).

### Rival dancers

<a id="the-rival-dancers"></a>

The competitors run the same award routine with a pad word generated from the same chart. They differ from the human only by **kind**, which selects their row of the two [scoring tables](#scoring-tables). A CPU dancer therefore hits every note of its own lane, so its gauge rises and moves it to a higher lane. It receives the unweighted table bonus for each closed chain and uses its groovy moves on the disc's schedule. How often it presses is limited only by the latch, as for the human, and by the move clip it is playing. It presses again as soon as both allow, several times a beat.

A rival that repeats its press while the window is open closes more chains than a player who presses once per note. On the retail qualifier chart, with no missed notes, the port ends at 960 and 864 for the rivals. The human ends at 448 with one press per note, 628 with three on-slot Triangles in lane 2 added, 796 with two presses per note four game frames apart, and 990 with both (`DanceGame::from_overlay`, stepped at the hall's frame delta of 3).

The feed is called from inside the award routine, so its schedule pauses while a move plays. The latch and the stock do not pause it. A triangle that is due while the latch is set is lost. The read is unbounded (`0x801D18DC..0x801D18F8`), so a free-play Disco King (kind `4`, past the table) reads into the actor templates that follow the table and uses a groovy move at every combo slot. Free play's rivals copy the lead's gauge each frame and collect nothing (`0x801D1394..0x801D13BC`). A rival's groovy move arms the feedback window `DAT_801d5144` as the human's does.

All of the Disco King's move clips are his own loop, so a judged press does not block him at all.

`crates/retail-exec/tests/dance_floor.rs` holds `DanceGame` to the bytes through whole songs, every dancer, frame by frame, at frame deltas `1` and `3`. A second test runs the state machine `FUN_801cf470` itself from state `6` to the results, including the beat clock, the song-end test, the finale and the wipe, at the hall's delta of `3`. Its qualifier run without input reaches the same scores as the retail capture (`295` / `280` for the rivals at song timer `19800`).

**Order within a frame.** The state's arm runs before the tail's clock, and the song-end test is in the tail (`0x801D00B0..0x801D010C`). The frame that reaches the limit only stores state `0xB`; that state's arm spawns the countdown on the next frame, and state `0xC` first adds to the wipe on the one after. On the frame where state `0xC` changes to `0x14` the tail no longer advances the clock, so the beat phase stays the same while the dancers tick once more.

## The setumei (how-to) tutorial script (`FUN_801d0750`)

Mode 2 is driven by a dedicated actor script: the Disco King's per-frame state machine, a `switch` on the actor's own step counter (`+0x9c`). It prints dialogue lines (`func_0x80036888`, fixed y `0x78` / `0x88` / `0x98`) and advances on any face button (`_DAT_8007b874 & 0xf0`, keying the confirm cue `0x20`). Between segments it resets the shared run state, so it controls the mode as well as printing captions. Provenance `overlay_dance_801d0750.txt`.

**Dispatch.** A **19**-slot jump table at `0x801ceee8`, guarded by an unsigned `state < 0x13`; slot `0x12` has no body, so 18 states are used. Three tails share the store at the bottom of the function: the common one stores `state + 1`, one stores a literal, one stores `state + 2`.

**Steps, in order:**

| Step | What it does |
|---|---|
| opening prompt | Yes / no cursor `DAT_801d607c`, moved by **Left / Right** (`0x1000` / `0x4000`) although the options are stacked at y `0x98` / `0xa8`. The cursor row is masked to one bit and confirms to state `1` (yes) or state `5` (no thanks) - the literal-store tail. |
| pages 1..4 | Text pages explaining the buttons. State `5`'s `+2` hops the acknowledgement at `6`, which only the "no thanks" path reaches. |
| case `7` | "Try Square / Circle now": clears the score and the gauge every frame, and checks the chart with two probe calls `FUN_801d1960(0, gauge/1000, 0x100)` / `0x101` whether this beat's cell is a Square or a Circle, printing that button's call when it is. After a missed press (`DAT_801d5140`, armed by the award routine) a two-line reprimand is shown instead. Ends when the frames danced `DAT_801d5150` reach `900`. |
| level page | "The level rises automatically": arms the load gate (`DAT_801d5830 = 1`, `DAT_801d5334 = 2`). |
| groovy-move lesson | Text. |
| case `0xd` | Groovy-move practice: clears the score every frame, reads the triangle-landed flag `DAT_801d570c` to print praise or a timing scold for the duration of the feedback window `DAT_801d5144`, and prints the combo call while the beat track's flash `DAT_801d512c` runs. Shares the `900` gate, and raises the load gate when it passes. |
| cases `0xc` / `0x11` | These wait on the timer `DAT_801d6080`, which the preceding page sets. When it runs out they clear the beat clock (`DAT_801d581c` / `DAT_801d5820` / `DAT_801d5824`) and put the hall in state `2`; `0xc` also restocks three triangles, `0x11` drops the song hold and the load gate and releases the song. |

**Timers.** Case `7`'s scold window `DAT_801d5140` counts **up** and returns to zero past `0x20` (a blink). Case `0xd`'s feedback window `DAT_801d5144` counts **down** to a floor of zero (a decay), and only that case reduces it. Outside the lesson the word stays at `0x3c` after a triangle has been used. Both countdown waits start at `DAT_801d6080 = 0x3c` and advance only once it goes **negative**, so they run one frame longer than the start value suggests.

The gate measures time. `DAT_801d5150` is raised only by the frame step in the hall's state `10`, and both free-dance cases clear the score on every frame they run. A lesson step therefore ends after `900` units of dancing, regardless of what the player presses.

The opening prompt raises the song hold `DAT_801d5138`, which keeps the song timer `DAT_801d5820` still for the whole lesson. The pages at states `8`, `9` and `0xe` raise the load gate `DAT_801d5830`; with it up the award routine takes no press and the hall waits on state `2`. Four advances fade the song through `FUN_80062004` (to a half of the BGM volume from state `0xb`, a quarter from `7`, `0xe` and `0x10`).

**Port.** `legaia_engine_minigames::dance_tutorial` (`crates/engine-minigames/src/dance_tutorial.rs`). `DanceTutorial::step` is the routine, working on the hall's words (`TutorialHall`). The differential `dance_tutorial` compares it with the whole of `FUN_801d0750`: the state, every stored word, the printed lines by table address, the cursor, the cue, the probes and the music calls. `step_game` runs it over a live `DanceGame`, which holds the song hold, the load gate, the frames danced and both windows. A frame names each line by the address of its pointer word; `TutorialText::from_overlay` reads the strings out of the user's overlay and the hosts print them at the retail positions (`engine-screens::minigame_hud::dance_lesson_screen`), with the pointing hand beside the prompt's row.

## Dancers

### Dancer bodies: the retail cast + choreography tables

The overlay does not load any mesh itself, but its tables define every dancer. The spawner `FUN_801d0190` reads a per-mode **spawn table** of `0x10`-byte records `[u32 kind, x, y, z]` and a **kind descriptor table** of 5 records x `0x80` bytes at `0x801D4E1C`. Parser: `legaia_minigame_formats::dance_cast`.

| Mode | Spawn table | Count (`$s3`) | Cast |
|---|---|---|---|
| `0` yosenn | `0x801D4D5C` | 3 | Noa centre (`x 0x1800`) + kinds 2 / 3 flanking (`0x1740` / `0x18C0`), all `z 0x3480` |
| `1` hosenn | `0x801D4D8C` | 3 | Mary centre + Noa right + kind 2 left |
| `2` setumei | `0x801D4D5C` | 1 | Noa alone (first qualifier record), plus the Disco King from a second template |
| `3` asobi | `0x801D4DBC` | 6 | six dancers (kind 3 twice + the Disco King) |

Kind descriptor fields:

| Offset | Field |
|---|---|
| `+0x0C` | mesh id |
| `+0x10` / `+0x14` | pre-game idle anim id + rate |
| `+0x18` / `+0x1C` | in-play dance-groove loop anim id + rate |
| `+0x20` | no reader - see [closed negatives](#two-descriptor--atlas-questions-that-are-closed-as-negatives) |
| `+0x28..+0x80` | eleven `[anim \| flags, rate]` **move pairs** the judge triggers; anim bit `0x200` = [party clip bank](#the-party-bank-bit) |

Kind 0's mesh id is written *without* the scene TMD base `hw(0x8007B6F8)`, so it indexes the resident global pool. The others get the base added, so they are scene-pool indices in the MAN model-byte space.

The clips resolve against the **dance-hall scene module**, CDNAME block `other7`. Its first MOVE section is a **60-record ANM bundle (PROT 1229)**, and the descriptor anim ids are placement-space ids into it (`record = id - 1`). The bone counts of all records confirm this:

| Kind | Mesh | Rig bones | Anim ids | Identity |
|---|---|---|---|---|
| 0 | global pool slot 1 | 10 | idle 6, dance 18, moves 7..17 (recs 5..17) | **Noa** - her field-view model (PROT 0874 §0 slot 1); the rig-0 face stamp reads her field atlas |
| 1 | scene TMD 58 | 11 | idle 47, dance 51, moves 48..58 | **Mary** - face-strip rig 1 (`(400,0)`); koin3's Mary (its model 63) shares her CLUTs `(192/208, 480)` |
| 2 | scene TMD 62 | 12 | idle 33, dance 36, moves 37..46 | dancer NPC - rig 2 (strip `(416,0)`, CLUT `(224,480)`); koin3 twin model 67 |
| 3 | scene TMD 61 | 12 | idle 19, dance 31, moves 20..30 | dancer recolor - rig 3 (strip `(432,0)`, CLUT `(224,481)`); koin3 twin model 66 |
| 4 | scene TMD 63 | 10 | idle 59, dance 60 (moves all 60) | **Disco King** (koin3 twin model 71) - the how-to demo dancer |

The AI dancers are dedicated dancer NPCs, not party members. The host town scene **koin3** places the same NPCs on its own dance floor at the matching coordinates, with sibling clips in its own 95-record bundle.

**Move-pair index.** On a judged event `FUN_801d1af4` returns a u32-word index into the descriptor's move array. In pair units: pair `0` / `1` = miss reaction (Square / Circle), pair `lane*2 + 2` / `+ 3` = the sequence-complete move per lane, pair `8 + lane` = the groovy-move step.

Several choreography records carry frame data past the header's frame count. The retail cursor clamps at `frame_count*16 - 1`, so the tail never plays; `PlayerAnmBundle::record_lenient` accepts them.

### Spawned actor kinds

<a id="the-spawners-two-actor-kinds"></a>

`FUN_801d0190` spawns two kinds of actor (`overlay_dance_801d0190.txt`):

- **Dancers**, one per spawn-table record. Kind 0 (Noa) is the one record whose model id skips the scene TMD base (`0x801D0280`) and the only one given the actor render scale `+0x72 = 0x1400` (`0x801D02B8`): her field mesh draws at `1.25x` beside the hall's NPCs.
- **The Disco King**, in mode 2 only (`0x801D0338..0x801D0390`), from a second template at `0x801D4344` whose tick word is the tutorial script `FUN_801d0750`: scene model `base + 0x3F` (kind 4's mesh), clip `0x3B` at rate `8`, at `(0x1800, 0, 0x3200)`. He has no slot in the per-dancer arrays, so nothing judges or scores him, and the only field of the actor that his script writes is its step counter `+0x9C`, so the one clip loops for the whole lesson.

A dancer's first idle clip takes its first step one hall frame after the count-in's first. In `minigame_dance_retail_ready` the counter is `72`, the 24th hall frame, and the three cursors have made 23 steps. In `minigame_dance_retail_go_out` the numbers are 53 and 52. A clip bound later steps on the frame that binds it. Port: `DanceBodyFrame::spawned`.

Under the entry camera the Disco King projects **below** the frame. He stands on the lower floor (`y = 0` against the dancers' `-0x80`) only `0x190` in front of the eye, and his vertices are at NDC `y` between `-1.4` and `-2.5`. Nothing moves the how-to camera (the keyframe block is gated off for mode `2`, and neither the lesson script nor the entry writes the camera globals again), so a retail lesson shows only Noa, at the centre of the stage, and the Disco King is not visible. A live how-to run confirms the entry pose every vsync - pitch `0x3C`, eye `(0, 0x62C, 0xFF0)`. The port frames the lesson the same way.

### Dancer actor record

<a id="the-dancer-actor-record"></a>

Per floor slot, `FUN_801d0190` writes:

| Offset | Value |
|---|---|
| `+0x10` | flag word; kind 0 gets `\|= 0x1000000` (`0x801D02C4`) |
| `+0x14` / `+0x16` / `+0x18` | the spawn record's world position |
| `+0x48` | kind descriptor address (`sll a0, s0, 7` at `0x801D02D0`, `sw a0, 0x48(a1)` at `0x801D02F8`) |
| `+0x56` | `1` |
| `+0x5A` | slot index |
| `+0x5C` | **bound clip id**: the kind's idle anim id masked to `0x1FF` |
| `+0x6A` | the clip's rate word |
| `+0x72` | render scale (`0x1400` for kind 0) |

`+0x5C` is the bound clip id, not a spin counter. `FUN_801d1358` rewrites it with each judge-returned move pair (`andi ...,0x1ff` then `sh ...,0x5c(s0)`) and compares it against the descriptor's idle / dance-loop ids to decide whether the award routine may run. The groovy-move turn counter is the overlay global `DAT_801d564c[i]`, not an actor field.

**Clip driver gate.** `FUN_801d4098` runs the shared clip driver `FUN_800204f8` only when `+0x5c > 0` (a clip is bound) or `+0x10` carries bit `0x1000` (the force-drive flag the field motion driver also uses).

**Clip end and judging.** A dancer's clip returns to its loop when the clip driver raises its end flag (`+0x62 & 0x100`, tested at `0x801D14C8`). `FUN_801d1af4` is called only while the bound clip is the idle or the dance loop (`0x801D168C..0x801D16B4`), so the same end flag allows judging again: a move, including the miss reaction, blocks its dancer's presses until it ends, which is much longer than the note latch (`DAT_801d54cc`, seeded `0xF` and reduced by twice the frame step: three game frames at the hall's step of `3`).
The same block sets the clip driver's hold bit (`+0x62 & 8`) on the clip it binds unless that clip is the kind's idle or dance loop (`0x801D16D0..0x801D1718`), so a move stays on its last frame until the end flag, and a loop wraps. In the port this is `Dancer::clamp` and the display track's `move_clip`.

**Which loop.** The loop a clip end binds follows the hall's state `DAT_801D5334`, not the song's timer (`0x801D149C..0x801D14C4`): the idle (`+0x10`) below state `10`, the dance loop (`+0x18`) from there on. In the how-to the song's timer stays at `0` for the whole lesson, and Noa still dances (`DanceGame::hall_dances`).

The handler binds the loop again on every frame while a dancer is in one, not only at a clip's end (`0x801D16B4..0x801D16D4`). When a lesson goes back to its count-in, a dancing Noa therefore changes to her idle at once. Below state `10` the rest of the handler runs as in the song, and only the award does nothing (`0x801D1B28..0x801D1B30`): `DanceGame::dancer_pass` serves both.

**Chain close.** The judge closes a chain when the cursor's count equals the lane's (`bne` at `0x801D1A3C`), so if the lane has dropped and the cursor is already past it, the cursor keeps counting until the bar's first beat clears it.

Port: `minigame_actor::MinigameActor` is the record, `DanceGame::dancer_actors` the per-slot pool, `DanceGame::dancer_clip_frames` the gate's per-frame output (`dance_clip_driver_gate`). `DanceGame::attach_clip_bank` reads every descriptor clip's length from the hall's MOVE bundle (`actor_tick::clip_end_ticks` over the record's frame count and the rate's per-record step), and a bound move holds `+0x5C` and the lock until it runs out. A chart-only run has no clip lengths and falls back to the note latch.

<a id="the-party-bank-bit-not-a-draw-mode"></a>
### Party-bank bit

<a id="the-party-bank-bit"></a>

A descriptor anim word's bit `0x200` is not a translucent draw. `FUN_801d1358` folds it into actor flag `0x01000000` (`0x801D155C..0x801D1574` for a queued move, `0x801D171C..0x801D1748` for the award path, which also clears it when the bit is absent). That flag has one reader on the clip path: the clip selector `FUN_800204F8` tests it first and, when set, resolves the clip id against `_DAT_8007B75C` - the resident party clip bank, PROT 0874 section 1 - instead of the scene's own bank (`0x80020530..0x80020560`). It is the same flag that the field's placement spawner raises on a party-bank actor and the ambient move-VM's op `0x0E` raises when it switches an actor to the second model bank.

No clip in the five descriptors on the disc carries the bit, so every dancer clip resolves against the hall's bank. Kind 0's spawn raises the flag, but its handler re-derives it from the bound loop's word on its first tick, so Noa's clips resolve against the hall's bank too. Port names: `DanceClip::party_bank`, `minigame_actor::FLAG_PARTY_CLIP_BANK`. No clip on the disc uses the bit, so the cast surface has no second bank.

### Dancer face stamp (`FUN_801d03c4`)

<a id="the-dancer-face-stamp-fun_801d03c4"></a>

The dancers are field-scene actors; the overlay animates their **faces**. `FUN_801d03c4(dancer, pose)` does two `MoveImage` (`FUN_80058490`) blits inside a per-dancer VRAM strip, copying an **eye cell** and a **mouth cell** from the strip's pose bank into its live window (the rows the head samples). The rig is picked through a jump table at `PTR_LAB_801ceec8`; frame tables are 4-byte `[eye_u, eye_v, mouth_u, mouth_v]` records, `u` in pixels `>> 2` to halfwords.

| Case | Strip | Frame table | Eyes (w_hw x h → dst) | Mouth |
|---|---|---|---|---|
| 0 | `(0x354, 0x100)` = **Noa's field atlas** (PROT 0874 §2 entry 2 at `(852, 256)`) | `0x801D435C` (5 poses) | 6x16 → `(0x354, 0x10C)` | 4x8 → `(0x355, 0x11C)` |
| 1 | `(0x190, 0)` = pack strip `(400, 0)` | `0x801D4370` (4) | 13x16 → `(0x190, 8)` | 3x8 → `(0x192, 0x20)` |
| 2 | `(0x1A0, 0)` = pack strip `(416, 0)` | `0x801D4380` (4) | 13x16 → `(0x1A0, 8)` | 3x8 → `(0x1A2, 0x2F)` |
| 3 | `(0x1B0, 0)` = pack strip `(432, 0)` | `0x801D4390` (4) | 12x16 → `(0x1B2, 0xA)` | 3x8 → `(0x1B2, 0x29)` |

In mode 0 the overlay remaps dancer `2 → 3` and `1 → 2` - the qualifier cast's kinds (slots hold kinds 0 / 2 / 3) - so **rig id = dancer kind**. The four poses are expression variants (open / blink / intense / wink). The per-dancer pose latch is `DAT_801d56cc[]` (four words): a pose equal to the latched one is not stamped again, and a dancer slot past `3` is ignored. Rigs 1..3 are sampled by the heads of the `other7` dancer meshes (Mary and the two competitors). A live VRAM capture differs from the strips exactly on the blit destination rows.

Past the entry, three sites stamp while the dance runs:

- The dancer tick `FUN_801d1358`, on the frame a groovy spin's last turn ends: the spinning dancer's pose `3` (`0x801D1474`).
- The same tick, when a clip end (`+0x62 & 0x100`, raised by the clip driver the tick ends in) rebinds the kind's dance loop (descriptor `+0x18`): the dancer's pose - `1` in free play, `0` otherwise - then Noa's: pose `4` once her miss counter `DAT_801D568C` reaches `4`, else `1` (`0x801D158C..0x801D15F0`). Every dancer's loop end stamps Noa again. On her own slot the pair alternates `0` / `1`, so her face is copied at each of her loop ends.
- The award `FUN_801d1af4`, on a judged miss: the pressing dancer's pose `2` (`0x801D20E0..0x801D20EC`), which stays until that dancer's next loop end.

Port: `DanceGame::face_stamp` keeps the latch and the current pose of each rig's window, and the clip driver's cursor and end latch are modelled per dancer (`step_clip_driver`, also through the count-in's states, `advance_idle_clips`). A host replays the rigs that changed into its VRAM with `dance_venue::apply_face_restamps`: both play hosts through `World::step_dance_ambient`, the minigames page through `dance_face_vram_step`. The differential `dance_floor::every_dancer_on_the_floor_dances_as_retail_dances` compares each frame's `MoveImage` list and the latch.

## Dance-floor rendering

The floor is drawn by a few routines that reuse the field engine's scene data: the scene-data base `_DAT_1f8003ec` (the per-scene pointer whose `+0x4000` slice is the field walkability grid - see [`field-locomotion.md`](field-locomotion.md)) and the actor-list head `_DAT_8007c36c`.

| Function | Role |
|---|---|
| `FUN_801d3a2c` | **Floor pass**, called once from the init (`jal` at `0x801CF1CC`). Clears `DAT_801d6084`; unless gated off ([below](#which-placed-records-stand)), frees the floor-actor list and spawns one tile actor per drawn cell of the latched region box. |
| `FUN_801d2a10` | **Height-ramp install + step-marker floor pass** over a `(x0, y0, width, height)` rect. |
| `FUN_801d3ec0` | **Two-layer lookup.** Calls `FUN_801d3f54` against scene-data layer `+0x10000`; on a miss, retries against `+0x12000`. |
| `FUN_801d3f54` | **Sub-table record lookup by cell.** First argument is the **kind** index: header offset `s16` at `base + kind*4 + 2`, count `s16` at `+4`, record stride the byte at `_DAT_8007B318 + kind`. Returns the first record whose two leading bytes match `(x, y)`, else NULL. |

Several interior addresses of `FUN_801d2a10` (`0x801d2b44`, `0x801d2c98`, `0x801d2cfc`, `0x801d2d1c`, `0x801d2d2c`) are real function entries in sibling overlays that load at the same base (menu / field). In the resident dance overlay they are loop-body PCs of the one function.

### Floor pass

<a id="the-floor-pass"></a>

`FUN_801d3a2c` and `FUN_801d2a10` are the same walk over the scene floor buffer, and the byte-identical `FUN_801d6bbc` in the shared overlay band is a third copy (see [`minigame-fishing.md`](minigame-fishing.md#fishing-actors-and-scene-render)). Port: `legaia_engine_field::minigame_floor` (`crates/engine-field/src/minigame_floor.rs`).

Three regions of the scene buffer are involved:

| Region | Layout |
|---|---|
| buffer base | tile **records**, `0x20` bytes each, indexed by tile id |
| `+0x4000` | **terrain byte** grid, row pitch `0x80`. Low nibble = height-ramp index; high nibble = the four sub-cell wall bits the field collision probe `FUN_801cfe4c` reads (`>> 4 & quadrant`) |
| `+0x8000` | `u16` **cell grid**, row pitch `0x100` (the `y << 8` in the cell address). Bits `0..8` = tile id, flag bits above |
| `+0x10000` / `+0x12000` | the two overlaid `.MAP` region blocks the marker lookup scans |

Per cell, both passes:

1. Read the cell word and its tile record; require the record's `+0x12` bit `0x4`.
2. Probe the neighbour cell `(x + rec[6], y + rec[7])` and require it inside `0 ..= 0x7f`. `FUN_801d3a2c` additionally rejects a neighbour whose cell word carries bit `0x400`; `FUN_801d2a10` does not.
3. Spawn at `(x * 0x80 + rec[0] + 0x40, ramp[height nibble] + rec[2], y * 0x80 - (rec[4] - 0x40))` - the **z** term subtracts.
4. Fold the record's `+0x1e` / `+0x12` bits into the spawned actor's `+0x74` and `+0x10`.

`FUN_801d2a10` adds two things. Before the walk it writes the 16-entry terrain height ladder `ramp[i] = i * 0x20` into scratchpad at `0x1f80035c` - the same table `FUN_801d6028` and both floor passes index by the terrain nibble. Its loop bounds are `x1 = a2 + a0` and `y1 = a3 + a1`, so the third and fourth arguments are extents, not end coordinates. And per cell it asks for a step marker.

### Spawned records

<a id="which-placed-records-stand"></a>

The init runs both walks back to back, and only the first one spawns anything on the retail path:

1. `FUN_801d2a10(0x28, 0x50, 0x14, 0x1e)` (`0x801CF1AC..0x801CF1BC`) walks the rect `x 40..60`, `z 80..110` and spawns a cell only when its anchor tile resolves a kind-1 record (`beq s2,zero` at `0x801D2BFC`), into `_DAT_8007C354`.
2. The region box is latched at tile `(0x30, 0x66)` (`jal 0x800180EC` at `0x801CF1C4`) and `FUN_801d3a2c` runs. Its first two tests skip the whole pass when the dev word `_DAT_8007B868` has bit `2` or the field-entry word `_DAT_8007B8B8` is non-zero (`0x801D3A64..0x801D3A7C`). Leaving the field for mode `0x18` (the [door warp](script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp)) runs the mode-change field snapshot in `FUN_80016230`, which sets that word to `1` (`ghidra/scripts/funcs/80016230.txt`, the `0x18` compare at `0x800163D4`), so the pass spawns nothing.

The retail dance states (`minigame_dance_retail_ready`, `_dancing`, `_judged`) have `_DAT_8007B8B8 = 1`, an empty `_DAT_8007C36C` list and 35 nodes on `_DAT_8007C354`, which are the 35 triggered cells of the rectangle. The other 28 placed records of `other7` - the five whose anchor lacks `0x400`, and the bound ones north of the hall (rows `30..40`) and east of it (columns `85..93`) - are not spawned in the dance. Port: `legaia_engine_minigame_scenes::venue_floor` (`marker_walk_cells`, `dance_floor_pass_runs`), and the venue's draw list follows them. The marker pool walks the same rect.

### Step-marker tiles

The marker lookup is `FUN_801d3ec0(1, x + rec[6], z + rec[7])` - the neighbour cell step 2 probed, not the spawn cell (`0x801d2ba0..0x801d2be0`): kind **1** of the `.MAP` region block. That is the same 4-byte `[tile_x, tile_z, record, gate]` tile-trigger record the field's own per-tile lookup (`FUN_801D5630` / `FUN_801D5AE0`) resolves, scanned primary-then-fallback the same way. See [`field-map.md`](../formats/field-map.md) and [`encounter.md`](../formats/encounter.md); the engine decodes it as `field_regions::TileTrigger`.

The clip index is the record's `record` byte plus one:

| Clip | Template |
|---|---|
| `0` | cell skipped |
| `6 ..= 9` | marker template, with `clip - 6` (the class) stamped into the actor's `+0x50` |
| any other | plain floor template: static hall geometry, or an [animated prop](#the-halls-animated-props) when the record names a clip |

**Pool.** `FUN_80024C88(&pos, template, list)` is called with `list` read from `0x8007C348 + 0xC` (`lw a2,0xc(t0)` at `0x801D2C1C` / `0x801D2C3C`), i.e. `_DAT_8007C354` - the field-actor list whose per-node tick is `FUN_8003BC08`. A marker tile is an ordinary field actor.

**Tick.** Each marker runs `FUN_801d0640`, a mesh flipbook. It counts `+0x54` down by the frame delta and, when it runs out, sets the next `[mesh, duration]` pair from `0x801D44CC + class * 0x80` through the set-model primitive `FUN_80024E08`, biased by the field actor pack base `_DAT_8007B6F8`. There are four `0x80`-byte rows of 25 pairs each, `[-1, -1]`-terminated, and the four rows are the same loop at four phase offsets, so the four marker classes change at different times. Full read: [`minigames-debug.md`](../reference/functions/minigames-debug.md#801d0640-marker-tile-mesh-animation).

`other7`'s `.MAP` carries sixty kind-1 trigger records, ten of which land on drawn floor cells with a clip in `6..=9`, spread over the classes as `[2, 2, 2, 4]`; all ten swap mesh inside 240 frames (`crates/engine-scene/tests/dance_marker_floor_disc.rs`).

**Port.**

- Kernel: `legaia_engine_field::dance_marker::step_marker`, with `MarkerActor` having the same three fields as the retail actor (`+0x50` class, `+0x9C` script cursor, `+0x54` countdown). `DanceGame::advance` steps one cursor per class.
- Pool: `minigame_floor::MarkerFloor` runs the `floor_tile_spawns` sweep over a venue's floor rect, keeps the cells `marker_template` classes as markers, advances every tile in `MarkerFloor::step`, and reports the staged meshes through `draws`.
- `DanceVenue::markers` removes the cells that hold a tile from the hall's static draws. The tile is drawn for that cell instead, with the mesh its flipbook selects. The hall's wall panels and stage screens are these tiles, so their moving art is this flipbook: at `(6144, 256, 13712)`, `(5760, 192, 13808)` and `(6496, 192, 13808)` in `minigame_dance_retail_go_out`, the actor's `+0x64` names the sheet of Noa or the emblem on screen.
- The native play window bakes each tile's row at its place and uploads the mesh `DanceGame::step_marker_mesh` names (`bake_venue_markers`, `refresh_dance_venue_view`). The browser pages bake every candidate mesh into the page's static-topology buffer (`bake_dance_markers` in `web-minigames::dance_presentation`); each frame `dance_marker_step` (`play_mg_dance_marker_step` on the play page) returns positions in which all meshes except the current one are collapsed to a point, so the index buffer does not change.
- The flipbook runs on the hall's game frames, count-in included: a step of `12` lasts five frames of step `3` (`12, 9, 6, 3, 0`, staged on `-3`). A game frame's length varies with what it draws, so a tile's phase cannot be derived from the count-in's counter: between `minigame_dance_retail_go_in` and `_go_out` the `GO!` accumulator makes `11` steps while the ambient leader takes `8` rows of one frame each. The retail comparison copies the tiles' steps from the state (`LEGAIA_SEAT_DANCE_MARKERS`, taken back the display lag).

### Animated props

<a id="the-halls-animated-props"></a>

A cell whose clip is not a marker's spawns from the plain template `0x801D42FC`. Some of these cells are animated. The pass stamps the object record's class byte into the actor's clip `+0x5C` (`FUN_8003C8F0(record, 0)` then `FUN_8003D0BC` past the record's name, `0x801D2D14..0x801D2D40`) and halves the template rate into `+0x6A` (`0x801D2D0C`). The template's tick `FUN_801D4098` passes an actor whose `+0x5C` is above zero to the clip driver `FUN_800204F8` every pass, under the template's looping word `0x15`.

`other7` binds clips `1`, `2` and `4` that way, thirty frames each: the spotlight beams that sweep above the stage, their fixtures and the stage curtain (clip `4` at `(0x1800, 0, 0x2F60)`). The floor pass runs once, from the init (`jal` at `0x801CF1B8`), so every such actor spawns on the same pass at rate `8`, and all actors of a clip have the same cursor: in `minigame_dance_retail_go_out` all fourteen are at `312`, the thirteenth pass at step `3` (a frame and a half a pass, wrapping to `0` past `479` with the overshoot dropped).

Port: `DanceVenue::props` takes these draws out of the hall's static list; `legaia_engine_minigames::dance::HallProps` is the clock, one cursor per clip of the hall's ANM bank, built by `DanceGame::attach_clip_bank` and ticked on the markers' pass. `DanceVenue::prop_offsets` poses a prop through the field prop pose key and sampler. The native window re-poses each prop when its key changes; the browser pages keep the props in the marker block, where each prop is a span with the positions of its clip frame (`DanceMarkers` in `web-minigames`). The play page uses the running dance's clock and the minigames page the block's own. The retail comparison copies each clip's cursor from the state, taken back by the display lag (`LEGAIA_SEAT_DANCE_PROPS`), as it does with the tiles' steps.

During the count-in the props and the marker tiles also advance once per hall frame. A separate vsync count would leave them one pass behind retail's cursor on every frame of a [film](../tooling/minigame-film.md#what-the-dance-film-pins).

The marker lookup is the read side of the step data in *floor space* ("is there a marker at cell (x, z)"); the chart read in [Input judging](#input-judging--timing-windows) is the *beat-space* side.

### The sprite-part emit dispatch

`FUN_801d387c(part, mode, arg)` is the sprite / shadow draw for the **effect parts** - the banners, stars and countdown digits the spawner `FUN_801d3fd0` creates - not for the dancer bodies. The spawner stamps `+0x50 = sprite_id` and stores `x << 3` / `y << 3` into `+0x14` / `+0x16`; this dispatch reads those three slots and shifts the pair back down by three. (A dancer body carries a *world* triple in `+0x14..+0x18` and no `+0x50`.)

**Fade.** The prologue derives a fade weight from the part's `+0x78` halfword: a value **above** `0x4000` collapses to zero outright, anything else is `>> 4` and clamped to `0xff`. A part above that value becomes invisible in one step instead of fading. Port: `dance::sprite_part_fade_weight`.

**Mode** selects one of five jump-table arms (`0x801ceef4`), ported as `dance::sprite_part_emit`:

| Mode | Emit |
|---|---|
| `0` | No draw: copy the transform template `DAT_801d51a0`'s `+0x90` / `+0x92` / `+0x94` into the part and zero its `+0x96` / `+0x98` / `+0x9a` |
| `1` | No draw: store the caller's third argument into the part's `+0x94` |
| `2` | **Two** emits at the part's `+0x14` / `+0x16` rounded toward zero then `>> 3`, with semi-transparency flags `0x400` then `0x800` |
| `3` | One emit at the **unshifted** `+0x14` / `+0x16` pair |
| `4` | One emit with the flag word forced to `1` and the scale word to `0x1000`, after stamping `(+0x50) << 4` into the overlay byte `DAT_801d46e8` |

Modes past `4` draw nothing. The two shifting arms round with retail's `bgez / addiu 7 / sra 3`, so a part at `-1` is drawn at screen `0`, not `-1`.

**Caller.** The routine has no `jal` caller. The hall init installs it at `gp+0x714` (`0x801CF07C`) as the move VM's sprite hook, and a part's move program reaches it through op `0x20 2`, i.e. mode `2` - see [the finish countdown](#the-count-in-state-by-state). Every dance program passes mode `2`.

**Programs.** `FUN_801d3fd0`'s fourth argument is the part's move program, run by the shared part tick `FUN_80021DF4`. The program loads the rates of the brightness `+0x78` (op `0x0D`), the scale `+0x72` and the velocity, and the tick steps the three every frame and clamps the brightness to `0x1000`. The banners use four:

| Program | Part | Motion |
|---|---|---|
| `0x801D4A30` | `Miss!` | sinks and shrinks |
| `0x801D4A90` | every other banner | rises and grows |
| `0x801D4AF4` / `0x801D4B58` | the left / right star | moves outward |

Each fades in over two hall frames, holds, and fades out over fifteen. Port: `dance::MovePart` runs them on the port's move VM; the differential `dance_parts` steps all eight dance programs beside retail's tick and compares every emit.

### Hall geometry

<a id="the-dance-hall-itself"></a>

The hall (the raised stage, the yellow / black checkered floor, the portrait banners, the spotlight cones, the smoke columns, the speaker and lamp fixtures) is the field geometry of the `other7` scene module. The block is a full scene (65-mesh environment pack, `.MAP` placed-object and terrain-tile layers, walk-ground heightfield), and the qualifier spawn coordinates land mid-stage in its placement frame. Its texture pages are the `(512..832, 0/256)` rects of [PROT 1230](#the-art-pack-prot-1230).

### Hall corners in PSX mode

In PSX mode the hall takes three rules of retail's draw walks, on the native window and on the browser page:

- each object of a posed prop transforms its corners through its own `RT` and `TR`, as a posed field prop does;
- a double-sided pair whose two halves face opposite ways is drawn twice, because retail's quad leaves [link a quad when either half faces the eye](renderer/dispatch.md#winding-test). The additive spotlight beams have such quads and are too dark without the second copy. A battle backdrop's reversed copies are the port's own, one packet in retail, and stay drawn once;
- the walk ground's cells use their emitter's registers. The clean frame draws them `0.4` units lower to avoid z-fighting; PSX mode does not.

### Hall shading

<a id="how-the-hall-is-shaded"></a>

The hall draws its baked TMD colour words, with two retail steps on top:

- **The light.** The light-source rows (group flags `0x10..=0x17`, [`shading.md`](shading.md)) shade through `NCCS` under the field light at `_DAT_8007B780..88`. The hall does not inherit the host scene's `4C 8A` light: the mode initialiser `FUN_8001DCF8` runs on the switch into the dance and stores the angle trio `(0x994, 0x8B4, -0x62C)` (`0x8001E0A4..0x8001E0C4`) and the back colour `0x202020` (`0x8001DE60`), and the `minigame_dance_retail_go_out` capture has exactly those words *(disassembly + capture)*. The spotlight fixtures (clip `1`) are such rows: retail's packets have per-corner colours from `0x1E` up, while an unlit bake gives `0x80`.
- **The raised cue.** A record with a cull radius or the farthest-corner flag draws with a bit in its colour word's top byte (the decoration sweep's `0x801F7898..0x801F78C8`), so the dispatcher `FUN_80043390` raises the low bit of the cue weight (`ori a2,a2,0x1` at `0x800433CC`). The far colour is the word's `0x808080` (`0x8007BB48` reads `0x808080` in the capture), so at weight `1` every channel above `0x80` draws one unit lower and the rest stay: retail's stage panel has `0x8F` where the TMD has `0x90`, and `0xA0` / `0xF8` corners are drawn as `0x9F` / `0xF7` *(capture: the go-out state's ordering table)*.

**Port.** `dance_venue::venue_draw_colours` (and `venue_draw_flat_rgba` for a page's stream) applies both per draw, folding the light as a placed object's or a cell's (`VenueDraw::placed`) under `FieldLight::MODE_INIT`. The raised cue is a PSX-mode step, as in the field pass: the native window includes it in the hall that it builds for PSX mode, and the play page applies it to its clean bake (`dance_env_flat_rgba_cued`).

## Camera and scene staging

### Entering and leaving the hall

Entry and exit are two different routines forming a save / restore pair. The entry is the overlay's init `FUN_801CEF54`. The exit is `FUN_801D414C`, whose one call on the disc is `0x801CFF44` in the results-state fade tail, gated on the fade accumulator `DAT_801D515C` reaching `0x100` (`0x801CFF34`).

| Cell | `FUN_801CEF54` (entry) | `FUN_801D414C` (exit) |
|---|---|---|
| scene-name buffer `0x80084548` | copied **out** to `0x801D518C` (`0x801CF0B0`) | copied **back in** (`0x801D416C`) |
| scene PROT-block base `0x80084540` | saved to `0x801D5180` (`0x801CF0D8`), then set to `0x4CC` (`0x801CF100`) | restored from `0x801D5180` (`0x801D4184`) |
| `_DAT_8007BA9C` | - | set to `-1` (`0x801D4198`) |
| `_DAT_8007B880` | - | zeroed (`0x801D417C`) |
| game mode | - | the minigame return warp `FUN_80026018` (`jal` at `0x801D4180`), between the two restores |

- **`0x801D518C`** is BSS in the static image (zeros at file `0x6974`). It holds the name of the field scene that the player came from; the literal `other1` belongs to `overlay_fishing_0972.bin`, not to this overlay.
- **`0x80084540`** is the scene's PROT block base index. The SCUS BGM resolver reads `*(0x80084540) + 6 + bgm_id` at `0x8002443C` as its change-test index only; the index it loads for a scene-local id is `*(0x8007BC64) + 2` ([`audio/bgm-dispatch.md`](audio/bgm-dispatch.md#a-scene-local-id-loads-a-fallback-track-not-a-scene-bank)).
- **`_DAT_8007BA9C`** is the force-reload arm of the BGM swap. `FUN_800243F0` loads it at `0x8002457C`, XORs it against `_DAT_8007BAB8`, and skips its seven-stage swap machine when the two are equal (`0x80024588..0x8002458C`); stage 6 latches them together at `0x800247C4`. Writing an impossible value forces a reload of the track; the field overlay does the same (`-0x64` at `0x801D70DC`, reader at `0x801D70AC`, blocking wait loop at `0x801D7314`). The value is read by the next image in the slot, the field overlay, where `FUN_800243F0`'s two callers live (`0x801D72E4`, `0x801DA548`).
- **`_DAT_8007B880`** is the script-set sound-set id with `-1` = none, not a pad latch. Field-VM op `0x35` sub-op 7 stores `-1` when the operand's high byte is `0xFF` (`0x801E01F4`) and the operand as a signed halfword otherwise (`0x801E0208`); every reader tests it for negative (`0x8002453C`, `0x801D6B48`) or `== -1` (overlay 0979, `0x801CF618`). See [`script-vm.md`](script-vm.md) and [`battle.md`](battle.md). The dance writes `0`, as `baka_fighter` and `arena_init` do. The dance's pad word is `_DAT_8007B874`; no input or judging code reads `0x8007B880`.

**Entry camera.** The init stores angles `(0x3C, 0, 0)` at `0x8007B790` (`0x801CF29C..0x801CF2AC`), projection distance `H = 0x200` at `0x8007B6F4` (`0x801CF294`), and the eye-space trio `(0, 0x62C, 0xFF0)` at `0x800840B8`. The mode initialiser `FUN_8001DCF8` loads the 6x world scale for game mode `0x18` as for mode `2` (`0x8001DF4C..0x8001DF70`). The focus is the spawned beat-clock actor: its tick writes `-(+0x14)` / `-(+0x18)` into the focus trio every frame (`0x801CFF84..0x801CFFA4`), and focus Y keeps the `0` the mode initialiser cleared (`0x8001E154`). The entry record's `(0x1800, -0x64, 0x3300)` is therefore the point that the camera follows and not a drawn dancer.

**Entry face stamps.** The init makes five `(dancer, pose)` face-stamp calls. It raises the mode global `DAT_801D514C` to `1` for the first three (no slot remap) and drops it to `0` for the last two (qualifier remap), setting the first three of the four pose-latch words at `0x801D56CC` to `-1` before each batch. The calls therefore stamp rigs `0`, `1`, `2`, `2`, `3`, which are all the faces that the floor can show, before the first frame.

**Port.** `dance::dance_scene_entry` contains every store and fixed-argument call of the init; `dance::dance_scene_stage` is the exit. `engine-minigame-scenes::dance_venue` uses them. The step that sets and restores the world globals is `dance_venue::sync_dance_venue`:

- `sync_dance_venue` runs once a host frame on the native play window and the browser play page. On the first dance frame it saves and replaces the `_DAT_80084540` mirror (`World::battle.map_id`) with the record's block base and the camera's visible-tile window with the record's symmetric `(-8, -10, 8, 10)`, and publishes the venue camera. On the first frame after the run it restores both. While staged, `camera_view::resolve_field_camera` returns `FieldCameraFrame::Venue`.
- The port keeps the walked-in scene loaded and suspended under the dance, so the scene-name save / restore has nothing to copy. `InputState::clear_edges` on the dance edges is specific to the port and does not correspond to the `_DAT_8007B880` store.
- `dance_venue::entry_face_stamps` replays the five calls through `dance_face_rig` and the latch; `stamp_face` is the two `MoveImage` blits.
- `DanceVenue::build` loads the block the record's stream id names (`other7`), with Noa's field atlas, the HUD page and the face stamps in its VRAM, and resolves its terrain and placement draw list with coplanar lifts. The native window draws it under the venue camera in place of the walked-in scene for exactly the staged frames, with its own VRAM upload; the field VRAM is never touched.
- Both browser pages build their hall through the same call, framed by a two-define CDNAME map (`venue_cdname_stub`), read the dance SFX VAB off the record's second stream id, and frame the hall through the same camera (`dance_venue_vp`) until the visitor drags the view.

### Camera keyframe track

<a id="the-camera-keyframe-track"></a>

The entry pose is only the camera's first key. `FUN_801cf470` moves the camera along a keyframe track every frame, in a block before its state switch (`0x801CF51C..0x801CF7D8`). `0x801CF704` is an instruction inside that block (the `mult` of the eye's `z` lerp), not a table.

**Gate.** The block runs while the state `DAT_801D5334` is non-zero, the dev counter `_DAT_8007B6D0` is zero and the mode is not `2` (`0x801CF4E4..0x801CF514`). The entry sets the state to `1`. If the field-entry word `_DAT_8007B8B8` is zero it sets state `0` instead, the four-row mode picker (`0x801CF810`), and the camera does not move (`0x801CF19C..0x801CF1A8`). From state `1` on the camera moves during the count-in, the song and the results.

**Timing.** Two counters seeded by the entry (`0x801CF348..0x801CF350`): the segment timer `DAT_801D533C` (`0`) and the key `DAT_801D5338` (`-1`). Each frame the timer drops by the frame delta `0x1F800393`; when it goes negative it reloads `0x151` and the key steps, wrapping from `13` back to **`1`** (`0x801CF52C..0x801CF560`).
The block runs once a game frame, which in the hall is once every three vsyncs on a delta of three: the pose stays for three vsyncs and then steps, and a segment lasts `113` game frames (`339` vsyncs). It is not locked to the `0x119` beat, and key 0 plays only on the first pass. In a retail film of the qualifier the timer is `265` on the frame where the READY counter is `75`, `24` frames past the entry frame's `0x151`, and the key steps every `113` frames from there.

**Data.**

| Table | VA | Content |
|---|---|---|
| pose-index track, mode `0` | `0x801D4440` | `u32` pose indices, read at `key` and `key + 1` (the latter also wrapping to `1`) |
| pose-index track, other modes | `0x801D4488` | same shape |
| pose records | `0x801D43A0` | 8-byte `[i16 x, i16 y, i16 z, i16 pad]`; pose `k` = record `2k` (angle trio) + record `2k + 1` (eye-space trio) |

Both tracks start with pose 0, whose records equal the values that the entry stores, so
the first frame has exactly the entry pose.

**Ease.** The weight is `ease[((0x151 - timer) << 10) / 0x151]` (the division is the `0x309E0185` multiply at `0x801CF638..0x801CF664`). The entry builds the table into BSS at `DAT_801D583C` from the SCUS sine table (`0x801CEF98..0x801CF054`): `(sin[0xC00 + 2i] + 0x1000) / 2` for the first 512 entries, `sin[2i] / 2 + 0x800` for the next 512, then 32 entries of `0x1000` - a half-cosine rise from `0` to `0x1000`. The table is byte-identical in the `minigame_dance_noa` save state. Each component is `a + (b - a) * w / 0x1000`, the product truncated toward zero; the eye trio is stored as words into `0x800840B8`, the angles as halfwords into `_DAT_8007B790`.

Poses 1 and 3 ease the eye back to `z = 0x1810`, which puts it on the audience side of the stage-entrance curtain (the two-panel placed prop at `(0x1800, 0, 0x2F60)`, bound to clip 4). A live qualifier run has the same track values, and the curtain is never visible while the camera moves back. Two retail rules prevent it from being drawn, and the port applies both:

- **NCLIP (back-face rejection).** The hall is drawn by the field render path (the decoration pass under game mode `0x19`, the placed actors through the prim dispatcher `FUN_80043390`). The placed actors' colour words read `0x40808080` in a live capture - no double-sided bit - so their back faces are rejected. Port: `camera_frame::nclip_cull_mode` arms for `SceneMode::Dance`.
- **The GPU's polygon-size limit.** The GPU skips any polygon whose corners lie more than `1023` pixels apart horizontally or `511` vertically, and the prim leaves do no clipping of their own. Seen from just behind the curtain, each of its quads is that wide. Port: `dance_venue::psx_gpu_visible_indices` (the GTE projection with its divide saturation and screen-XY clamp, then the span test). A frame scored against a PCSX-Redux capture uses that emulator's own limit, which rejects a whole quad ([the polygon-size limit](renderer/limits.md#the-gpu-polygon-size-limit)): `pcsx_gpu_visible_indices`.

**Port.** `DanceCameraTrack` (`from_overlay` for the tables, `dance_camera_ease_table` for the ease, `tick` for the block), held by the run (`DanceGame::advance_camera` / `camera_pose`), plus `dance_venue::venue_camera_at` for the field-frame pose. `sync_dance_venue` advances it by the hall's delta on each staged frame the world's dance tick ran a game frame on (`MinigameState::dance_hall_frame`), on the native window and the browser play page; the minigames page steps it on the same cadence (`DanceGame::ran_game_frame`).

Two more rules of the actor draw walk `FUN_8001ADA4` affect what is visible while the camera moves:

- **The near reject.** The walk skips an object whose origin is nearer the eye than a fixed view depth, or behind it: `0xA0` on the static arm (draw kind `5`, `0x8001B1A8..0x8001B1DC`), `0xA1` on the posed one (kind `1`, `0x8001AE94..0x8001AEB8`). The props are kind `1`; the marker tiles, the smoke columns and the other floor actors are kind `5`. In `minigame_dance_retail_go_out` none of them carries the exempting `+0x52 & 0x20`. The camera flies past the beams and the smoke columns, and without the reject their quads cover the frame as they pass. Port: `VenuePlacement::near_culled`.
- **The smoke columns face the camera.** The four at `(5952 / 6400, 128, 12544 / 13056)` carry `+0x52 = 0x100`, so the walk builds their matrix through `FUN_8001CF50` with the camera's yaw left out (`0x8001B36C..0x8001B3A4`), as it does for the field's camera-facing objects. Port: `VenueDraw::placement_from`.

The native window re-uploads its hall bake, each marker tile and each prop through the visibility rule whenever the kept set changes (`refresh_dance_venue_view`); the browser pages swap the hall's index span for `play_mg_dance_env_visible_indices` / `dance_env_visible_indices` and the marker block's for `play_mg_dance_marker_visible_indices` / `dance_marker_visible_indices`. The curtain is a prop and is stored in the marker block, so the rules have to be applied there too. Otherwise the pages draw it across the whole frame at the far poses. A disc-gated test pins the curtain out of the key-1 frame and the rest of the hall in it. The minigames page advances its track in `dance_tick`, which it does not call during its count-in, so there the camera starts moving with the song.

## Assets

The overlay loads no textures or meshes directly. A sweep of the 32 KB image finds no `jal 0x8003eb98` (PROT entry load), no `jal 0x8001f05c` (asset dispatcher) and no `jal 0x800198e0` (TIM → VRAM), and it does not access the global TMD pool `DAT_8007C018`. Its art is loaded by the SCUS scene loaders that its init calls, as for any field scene. Its own PROT loads are all sound:

| Raw | Extraction | Role |
|---|---|---|
| `0x4D1` | **1231** | the dance's SFX sample bank (`VABp`) |
| `0x41A` | **1048** | BGM (`music_01` #60 `M116` "Sol disco final 1") |
| `0x420` | **1054** | alternate BGM (`music_01` #66 `M120` "Sol disco final 2") |
| `0x42B` | **1065** | third song, free play only |

The `music_01` bank map is piecewise (extraction = `988 + index` for sound-test index `<= 67`), which places the first two at #60 / #66; see [`music-tracks.md`](../reference/music-tracks.md). Both are short ~33-beat loops sized to the chart: extraction 1048 is 291 notes over 15 840 ticks, 1054 is 266 over 15 860, both at 480 ppqn - about one 32-beat chart cycle. The full Sol-disco floor set (`M112` / `M115` / `M116` / `M120`) is also the host casino scene's op-`0x35` BGM; the site's dance page offers it as a jukebox.

PROT 1230 / 1231 are next to the PROT TOC's zeroed tail, where the indexed size formula `toc[p+5] - toc[p+3] + 4` underflows. The TOC readers use the LBA footprint for them instead (`legaia_prot::archive`).

### BGM selection

<a id="the-bgm-pick"></a>

`FUN_801CF470` state 3 streams the song once the intro counter reaches `0x6F` (`slti v0,v0,0x6f` at `0x801CFAB4`), through `FUN_8001FC00(raw, 5, buf, 0)` with a `0x32000` size word. The mode picks the entry (`0x801CFAC0..0x801CFB80`):

| Mode | Raw | Extraction |
|---|---|---|
| `0` yosenn, `2` setumei | `0x41A` (`0x801CFB24`) | 1048 |
| `1` hosenn | `0x420` (`0x801CFB14`) | 1054 |
| `3` asobi | rotation over `_DAT_80084468` | 1065 / 1048 / 1054 |

Free play reads the counter at `0x80084140 + 0x328`: `0x81D`, `0x80C` or `0x812` for counter `0`, `1`, `2`, less `0x3F2` (`addiu a0,a0,-0x3f2` at `0x801CFB6C`), giving `0x42B`, `0x41A`, `0x420`. It then bumps the counter and wraps it to `0` at `3` (`0x801CFB84..0x801CFBA0`). The counter is in the game-state window from which the save block is built, so the rotation continues across visits and saves. The port keeps it as `MinigameState::dance_free_play_song`; saves store it as the eleventh word of the `LGX7` block and at `0x328` of a retail block (`legaia_save::minigame_save::RETAIL_DANCE_FREE_PLAY_SONG_OFFSET`).

Extraction 1065 is chart-sized like the other two: its SEQ (at `+0x1828`) runs 15 840 ticks. The piecewise map labels it sound-test #75, `M47B`; the bytes measured here do not test that label.

### Staging calls in the init

<a id="the-staging-chain-in-the-init"></a>

`FUN_801CEF54` (arm 6 of `FUN_80025980`'s switch, `jal` at SCUS `0x80025AE0`) makes the dance an ordinary scene load over the `other7` block (CDNAME raw `0x4CC`, extraction 1226..1232). It stores the block base into `0x80084540` (`sw v0,0x400(s0)` at `0x801CF100`, `s0 = 0x80084140`) and calls two SCUS loaders that key on it:

```mermaid
sequenceDiagram
    participant I as FUN_801CEF54 (init)
    participant F as FUN_8001F7C0 (field files)
    participant P as FUN_8002541C (scene pack)
    I->>I: block base 0x4CC into 0x80084540
    I->>F: a2 = 0x4CC
    F-->>I: .MAP 1226, .PCH 1227, efect.dat 1228
    I->>P: a0 = 0x14, unless entry word set
    P-->>I: art pack 1230 into VRAM
```

- **`efect.dat` (1228)** - `jal 0x8001F7C0` at `0x801CF0FC` with `a2 = 0x4CC`. On the retail by-index arm (`0x8001F9A4..0x8001F9B4`) the field-file loader reads `0x28` sectors from the block base in one call: `.MAP` (1226, `0x12000`), `.PCH` (1227, `0x800`) and the `+2` slot (1228) at scratch `+0x12800`, the `efect.dat` base [`field-pack.md`](../formats/field-pack.md#per-scene-runtime-ram-base) names.
- **the art pack (1230)** - `jal 0x8002541C` at `0x801CF1A0` with `a0 = 0x14`, skipped when `_DAT_8007B8B8` is non-zero (`lw` at `0x801CF190`). Mode `0x14` is the scene-pack route: `FUN_800255B8` loads `*(0x80084540) + 4` = raw `0x4D0` = extraction 1230 by index, and `FUN_8002541C` walks its DATA_FIELD chunks into VRAM ([`field-pack.md`](../formats/field-pack.md#runtime-consumers)).

### Art pack (PROT 1230)

<a id="the-art-pack-prot-1230"></a>

Extraction PROT 1230 is a `prot::timpack` of **31 TIMs** - parser [`legaia_minigame_formats::dance_art`](../../crates/minigame-formats/src/dance_art.rs):

| VRAM rect | Content |
|---|---|
| `(512, 0)` 4bpp, CLUT strip `(0, 500)` 256x1 | the **HUD page**: blue digit font, `Lv.` cells, score box, beat-track parts, note dots, `1 2 3 READY... GO! FINISH!`, and the `Miss! / Good! / Cool! / Great!! / Fever!!! / Chicken!!` banners. The strip's 16 palettes are CLUT ids `0x7D00..0x7D0F` |
| `(400, 0)` / `(416, 0)` / `(432, 0)` 16hw x 128 | the three **dancer face strips** (live window on top, 4-pose eye / mouth bank in rows 64..128) |
| `(320..384, 0..192)` 16hw x 64 cells | face-part cells (alternate expressions) |
| `(512..832, 0/256)` 64hw x 256 pages | the hall's **venue textures**: floor tiles, brick / speaker / crate walls, the disco ball, spotlight beam cones, the crowd, dancer body art |

27 of the 31 image blocks and the HUD CLUT row are byte-identical to a live retail VRAM capture parked in the minigame. The four that differ are the face strips whose live window the [pose blit](#the-dancer-face-stamp-fun_801d03c4) rewrites.

The HUD member at `(512, 0)` matches live VRAM exactly: 16384 of 16384 halfwords, plus 256 of 256 CLUT entries at `(0, 500)`. The widget table's `tpage` / `clut` pair therefore resolves to disc data with no runtime edit in between.

## Ambient tree

<a id="the-halls-ambient-tree"></a>

The hall's light show is made with palette changes and not with geometry. State `1` of `FUN_801cf470` spawns records `2` and `1` of the `other7` stager bundle at the origin (`FUN_800252EC` at `0x801CF9A8` and `0x801CF9C0`) and keeps record `2`'s part in `DAT_801D51A0`. The two records spawn the mode-3 [CLUT-cell cyclers](field-ambient-fx.md#mechanism-2---the-ambient-move-vm-effect-tree) over rows `504..=508` (the floor, the walls and the stage lamps) and the scrollers and `MoveImage` strips of the wall panels.

The cyclers follow one leader through op `0x20`. The overlay installs `FUN_801D387C` for that op (`sw v0,-0x45d4(v1)` at `0x801CF07C`), and the tree uses two of its arms:

| Arm | Writes |
|---|---|
| `0` | Copies `DAT_801D51A0`'s `+0x90/+0x92/+0x94` (the HSV adds) into the caller and zeroes the caller's rates `+0x96/+0x98/+0x9A` |
| `1` | Caller's V add `+0x94 = arg` |

Arm `1` with `-200` on record `2`'s first frames makes the hall dark at the start. In `minigame_dance_retail_ready` that leader is at `H 96, V -200` on gate `25` at banner counter `72`, and every follower has the same values.

The tree runs at the hall's frame step, `DAT_1F800393 = 3` in every parked dance state. State `1` runs one game tick before the first READY run, so a part's gate is one higher than the banner's run count. If the port builds the hall while a count-in is already running, it applies one tick for each run that the banner has made.

Port: `World::stage_dance_ambient` sets the walked-in scene’s ambient effects aside and installs the hall’s, `World::step_dance_ambient` repaints the hall's own VRAM (the native window's venue copy, the page's `play_mg_dance_ambient_step`), and `MoveVmHostImpl::ext_20` runs arms `0` and `1` while the hall's effects are installed. The walked-in scene's VRAM effects stop for the length of the dance, as they do in retail, where that overlay is not loaded.

A follower's loop sets how far it can be behind the leader. Most run `20 0 _, 09 0`, a copy every pass. The floor's two cells `(0, 506)` and `(16, 506)` run `20 0 _, 2D 0x80 0 0, 09 0, 09 0`: they copy every other pass and sit half a turn of hue off, so on a strobe frame the floor can show a different `V` from the walls.

### Starting palettes

<a id="the-halls-palettes-are-the-fields-last-paint"></a>

The init loads the art pack only with the field-entry word `_DAT_8007B8B8` clear (`lw` at `0x801CF190`, `bne` at `0x801CF198`, `jal 0x8002541C` at `0x801CF1A0`). On a door entry the word is set, so the hall uses the VRAM contents that `koin3` left, and the tree's op `0x2C`s capture their cells from there. `koin3` runs cyclers on the same cells, so they capture the colours that the field's cyclers wrote last and not the disc's palette. In the three retail count-in states the floor's captured entries are `0xB484, 0xB4A3, 0xB483`, and the disc's palette has `0x99F4, 0x95B4, 0x95D4`: the orange floor has become blue and darker. All later hues in the hall are rotations of these colours, so the hall's colours depend on the frame on which the player left the field.

The same applies to the orange sign over the back wall. Its texels are the strip `(0x280, 0, 8, 0x100)`, which both `koin3` and the hall turn in place, so its phase in the hall also depends on the time spent on the casino floor. The hall's record scrolls it `2` rows a vsync on two game ticks out of every four.

Port: `World::carry_walked_in_cells`, called by both hosts just before `stage_dance_ambient`, copies into the hall's VRAM each cell that the walked-in scene's cyclers write and each strip that its mode-4 [scrollers](field-ambient-fx.md#the-vram-rect-scroller-render-mode-4) move. The rest of the hall's VRAM comes from the venue build. The same call copies the drop shadow's boot-resident blob and palette, which the venue build does not hold. Retail's VRAM also has a white-keyed `64 x 128` block at `(384, 128)` that is missing in the port.

### Stage lamps

<a id="the-stage-lamps"></a>

The stage's front riser is two coplanar layers of one mesh: an opaque base (`0x7EC0`) and an additive lamp sheet (`0x7E84`, ABR `1`, a `(64, 506)` cycler cell). The sheet comes first in the mesh, and a later prim links ahead of an earlier one in its ordering-table bucket, so the base is drawn first and the sheet over it. `legaia_tmd::mesh::separate_coplanar_prims` follows that order between equal areas.

The three dancers have the placement class bit (flags `0x8020880`), so retail draws their drop shadows too; `World::field_drop_shadows` builds them on retail's corners. Retail links each blob into the same ordering-table slot as the stage-floor quad under it and draws the floor first; the port takes the blob's depth six units nearer the eye, so that it is drawn over the floor under the hall's level camera. The blob is blended with the GPU's 5-bit average, which changes the hall's dark floor very little, in retail and in PSX mode ([renderer](renderer.md#the-field-drop-shadow-fun_8001c394)).

## HUD

### HUD widget table (`DAT_801d46cc`) + emitter geometry

Every HUD element goes through the textured-quad emitter `FUN_801d2f38`, which indexes a **34-record x 20-byte widget table** at `0x801D46CC`. Record 33 at `0x801D4960` is the last; the next slot is the head of a pointer table.

| Field | Content |
|---|---|
| `i32 scale` | 12.12 fixed point; `0x1000` in every row |
| `u16 texpage` | `0x0008` in 31 rows, `0x001F` in three - see [the two pages](#the-widget-tables-two-pages) |
| `u16 CLUT id` | |
| `u8 u0, v0, w, h` | cell rect in texels |
| top / bottom RGB tints | |
| `+0x0F` | semi-transparency bit |
| `+0x13` | ABR (blend) rate; `1` in all 34 rows |

**Geometry.** Quads draw **centred** on the emitter's `(x, y)`. The `w` / `h` bytes are texel extents that become half-extents: `(extent * record_scale) >> 13` (`sra ...,0xd` at `0x801D319C` / `0x801D31D0`), then `(that * caller_scale) >> 12`. With both scales `0x1000` a cell draws 1:1 - widget 0's `0xA0 x 0x20` covers 160x32 stage pixels. Cell rects are **half-open**: the emitter writes `u + w` and `x + hw` straight out, where the Baka Fighter emitter's are inclusive (`u + w - 1`).

The `id` argument has two fields. `id & 0x3FF` is the widget index; `id >> 10` (rounded toward zero) is a per-draw **blend mode** (`0x801D2F5C`):

| Mode | Effect |
|---|---|
| `0` | the record's own semi-transparency bit (`+0x0F`) and ABR rate (`+0x13`) |
| non-zero | semi-transparency forced on, the mode value itself used as the ABR rate |
| `2` | additionally replaces the record's CLUT with the fixed `0x7D0F` (palette 15 of the row-500 strip) |

The ABR rate folds into the texpage attribute as `tpage + abr * 0x20`, so `abr = 1` is the additive `B + F` blend, and all 34 rows have rate `1`. The rate applies only where the primitive is semi-transparent, which the record's byte `+0x0F` decides unless the emitter's mode forces it. The byte is set in `13` rows (`0`, `2`, `3`, `9`, `12` and `22..29`), so those draw additively and the rest (the digits, the gauge, the score boxes, the notes and most of the rating words) draw opaque. `legaia_minigame_formats::dance_art::parse_widgets` does not decode `+0x13`; the port lifts it separately (`dance_widgets_with_abr`) and passes it to `dance::dance_hud_widget_quad`.

**In-place patches.** Callers rewrite records before emitting:

| Caller | Patch |
|---|---|
| score digits `FUN_801d32f8` | widget 1's `u0 = digit * 0x10` |
| gauge `FUN_801d3e28` | widget 7's `u0 = 0xD0 + level * 8` |
| beat track `FUN_801d2524` | CLUT `0x7D08` idle / `0x7D0D` on the flash beat for caps + body (widgets 16 / 17 / 30); `0x7D0E` for the scrolling notes |

**Layout** (retail 320x240):

| Element | Position |
|---|---|
| score boxes (widget 8) | centred at `(64, 20)` / `(160, 20)` / `(256, 20)`; digit bases `-0x20` / `0x40` / `0xA0`, 8 slots stepping 16 |
| gauge | `Lv.` at `(88, 192)`, level digit at `(96, 192)` |
| beat track | anchored at `(120, 192)`; arrow at `(128, 184)`; caps at `x-4` / `x+84`; 12 body tiles stepping 8; stock markers at `y+16` |
| scrolling notes | `x = 120 + i*16 - (phase*16/0x119 + 5) - 4`, under a draw area of `x ..= x+0x50` |
| banner spawns (`FUN_801d3fd0`) | `(160, 120)` for `READY...` / `GO!` / the finish countdown; `(160, 128)` for `Miss!`; `(160, 144)` for the rating banners, star sparkles at `±0x38` / `±0x50` |

### Widget texture pages

<a id="the-widget-tables-two-pages"></a>

- **`tpage = 0x0008`** (31 rows): the 4bpp page at `(512, 0)` under the 256-entry CLUT strip at `(0, 500)`. Each widget CLUT id `0x7D00 + n` indexes a 16-colour column of it. Supplier: PROT 1230, of which exactly one member targets that origin and carries the strip as its CLUT block.
- **`tpage = 0x001F`** (records `27` / `28` / `29`): the 4bpp page at `(960, 256)`, CLUT ids `0x443D` / `0x447D` / `0x44BD`, `0x10 x 0x10` cells at `u = 0x40` / `0x50` / `0x60`. These rows are drawn: the GPU control-register snapshot of a parked dance state reads `tex_page = (960, 256)`.

The `(960, 256)` page is not in any extraction entry. It is system UI that is loaded at boot and stays resident, uploaded from raw TOC entry 0 (`init_data`, the head region the extraction index skips) that [`boot.md`](boot.md#raw-toc-entries-0-and-1-init_data-gameover_data) catalogues:

- `PROT.DAT[0x11218]` - the **menu-glyph atlas**, image origin `(960, 256)`, `64 x 256` halfwords. That rect is texpage `0x001F`.
- `PROT.DAT[0x1AED0]` - image origin `(976, 272)`, `8 x 32` halfwords, one of the four cursor-part TIMs that patch sub-rects of the atlas page. The three CLUT ids decode to `(976, 272)` / `(976, 273)` / `(976, 274)` (column `61 * 16 = 976`, rows `272..274`): the first three rows of that patch, read as palettes.

So no second loading step is needed: the page is already in VRAM before the hall loads. Parser + uploader for the atlas half: `legaia_ui_formats::interior_page` (see [`formats/tim.md`](../formats/tim.md#flat-strip-clut-uploads)).

### HUD texture source

<a id="where-the-huds-texels-come-from"></a>

In retail the dance runs in the `other7` scene, so the whole art pack is resident before the minigame starts. The port hosts the session over whichever scene the player walked in from and keeps that scene's VRAM, so it uploads only the parts of the HUD art that the run's widget table uses. The pack's eleven other 256x256 members target `(576, 0)` through `(768, 256)`, the columns a field scene's texture pack occupies.

Port: `engine-minigame-scenes::dance_hud_art::stage_dance_hud_vram`, driven from `DanceGame::hud_vram_rects`. The residency flag is `World::minigames.dance_hud_art_staged`; both play hosts read it to choose between the retail sprites and placeholder font text.

### HUD render driver (`FUN_801d231c`)

`FUN_801d231c` is the per-frame driver, called from the tail of `FUN_801cf470` past the state switch (`jal` at `0x801CFFA0`), so it draws through the count-in as well as the play state: `minigame_dance_retail_ready` shows the score boxes, the gauge and the beat track under READY. In order it draws:

1. the three score readouts (`FUN_801d32f8`), then their box frames;
2. the human's groove gauge (`FUN_801d3e28`) and beat track (`FUN_801d2524`);
3. **only while `_DAT_8007B6D0` is set**, the two rivals' gauges and tracks at `(0xDC, 0x40)` / `(0xDC, 0xD4)` and `(0x50, 0x40)` / `(0x18, 0xD4)`.

The rival rows are not drawn in retail. `_DAT_8007B6D0` is the dev counter. Its only writers disc-wide are the boot clear (`sw zero,0x3b8(gp)` at `0x80015F64`), the world-map dev menu's pad ring (`0x801EA00C` / `0x801EA030`, cleared at `0x801EABF8`) and the debug menu (`0x801CED54`, PROT 0971) - enumerated over SCUS, every based overlay and every PROT entry in all reference forms (`find-address-word-refs.py`, `find-gp-relative-refs.py`). The dance tick reads it twice more as a dev switch: raised, it freezes the [camera track](#the-camera-keyframe-track) (`0x801CF4F8`) and skips the song-end test (`0x801D00B0`). Retail's versus HUD is therefore three score boxes plus the human's own gauge and track; `DanceGame::rival_hud_visible` returns that.

**Score-box permutation.** The mode decides which score slot each box shows, so that
in the two contest modes each box is on the same side as its dancer on the floor. The human (slot `0`) has the
centre box in every mode except the finals, where it is on the right and Mary is in the centre:

| Mode | centre `(0x40)` | left `(-0x20)` | right `(0xA0)` |
|---|---|---|---|
| `0` yosenn | `0` | `1` | `2` |
| `1` hosenn | `1` | `2` | `0` |
| `2` setumei / `3` asobi | `0` | `2` | `1` |

Mode `3` skips both side boxes and both side digit runs. The default arm (a mode outside `0..=3`) reads its third slot index out of a register it never writes; the mode is always `0..=3`, so the arm is unreachable, and the port returns `None` for it.

**Digits.** `FUN_801d32f8(style, x, y, value, brightness, size)` is an 8-place decimal split with leading zeros suppressed. Style `0` uses widget `1` at a 16-px step, any other style widget `0x21` at 8 px. It seeds its units slot with `0` before the fill (`sw zero,0x34(sp)` at `0x801D3358`), so a zero score draws one `0`.

The gauge shows only a level digit. `FUN_801d3e28(gauge, x, y)` is two `FUN_801d2f38` emits: widget `6` (`Lv.`) at `(x, y)` and widget `7` at `(x + 8, y)` with its `u` patched to `(gauge / 1000) * 8 - 0x30` (`0x801D3E88` / `0x801D3EA0`). The narrow style-B digits have one caller, the free-play (mode `3`) counter in `FUN_801cf470` (`a0 = 1` at `(0x2C, 0x10)`, `jal` at `0x801CF5E8`, after widget `0x20` at `(0x28, 0x10)`). A gauge counter beside the `Lv.` pair puts its units digit at `x + 0x50`, in the middle of the human's beat track, where retail draws nothing.

**Draw order.** Every widget quad links into one ordering-table bucket through `AddPrim` (`jal 0x8003d2c4` at `0x801D32D8` in `FUN_801d2f38`), which prepends. The digit runs are emitted first (`0x801D23D0..0x801D2428`) and so draw last, over the box frames' opaque interiors (emitted at `0x801D2440..0x801D247C`).

**Beat track** (`FUN_801d2524`). The body and notes draw under a draw area of columns `x` through `x + 0x50` inclusive (the `E3` / `E4` pair at `0x801D28E8..0x801D2974`; the `E4` corner is the last column drawn); the caps, arrow and stock markers draw unclipped. The body is twelve tiles of widget `0x1E`; the eight notes are widget `sym + 0xD` (`addiu a2, a2, 0xd` at `0x801D289C`) for the chart cell of beat `(beat + i - 1) & 31`. Body and caps flash to CLUT `0x7D0D` on `beat & 7 == 3` (`beat & 3` at level `0`) inside the first `0x46` phase units (`0x801D2620..0x801D266C`). The stock markers read the triangle stock `DAT_801d534c` directly.

The track shows the phase from before the frame's clock step: the HUD driver runs at `0x801CFFA0` and the tail stores the stepped phase at `0x801D0034..0x801D0094`, after it. The port steps its clock first, so it draws from the phase less the frame's step (`DanceGame::beat_track_emits`).

The second note draws at brightness `0xFF` while the chain flash `DAT_801d558c` runs: the award routine arms it at `0x10` on a closed chain, each track draw steps it down by twice the frame step, and every track reads the human's word. A flash beat also sets `DAT_801d512c = 0x10`, which the lesson reads.

Port: `dance::{dance_hud_draws, dance_score_box_slots}` behind `DanceGame::hud_draws`; `DanceGame::hud_draw_quads` keeps the retail emission order for the port's LIFO screen-primitive pass, and `DanceGame::beat_track_quads` applies the draw area by cropping. The `0xFF` hit flash (`DAT_801D558C`) is `DanceGame::chain_flash`, stepped by `chain_flash_step`.

### Count-in banner

<a id="the-count-in-banner"></a>

`FUN_801d2d98` is the pre-song banner's animator (slide-in / hold / fade envelope plus the intro cue `0x200`). Its emit half is three `FUN_801d2f38` calls on **widget 0** (`clear a2` at every call), each storing `0x1000` at `sp + 0x10` as the caller scale:

- **Sliding arm** (`a0 == 0`): two whole copies of the cell at `(0xa0 + s2, 0x77)` and `(0xa0 - s2, 0x77)`, with the record's `+0x0F` translucency byte poked to `1` (`sb $v0, 0xf($t0)` at `0x801D2ED8`, `$t0 = 0x801D46CC`) and the brightness halved with a `bgez`-biased shift.
- **Hold arm**: one copy at `(0xa0 - s2, 0x78)` with `+0x0F` cleared (`sb $zero, 0xf($t0)` at `0x801D2F0C`) and the brightness unhalved. `s2` is zero throughout the hold.

Widget 0's cell is the word **`READY...`** alone: `u = 0x48`, `v = 0x90`, `0xA0 x 0x20` on the `(512, 0)` page, palette column `0x0A` of the row-500 strip. The `1 2 3`, `GO!` and `FINISH!` beside it on the sheet belong to other draws.

Port: `dance_countin_banner_envelope` + `engine-ui::dance::dance_countin_prims`.

### Count-in states

<a id="the-count-in-state-by-state"></a>

The pre-song states sit at `0x801CFA60` (3), `0x801CFBBC` (4) and `0x801CFC4C` (5). With the frame delta at `3`, every state body runs once per three vsyncs.

| State | What it draws and decides |
|---|---|
| 3 | `FUN_801d2d98(counter)` - the READY banner - then leaves once the counter it drew is at least `0x6F` (`slti v0,v0,0x6f` at `0x801CFAB4`). The counter grows by the delta at the tail of every run (`0x801D015C..0x801D0184`), so the last READY frame is counter `111` and the slide-out is cut before its `0x78` end. |
| 4 | `GO!` - widget `0x0C`, `FUN_801D2F38(0xA0, 0x78, 0xC, acc * 2)` - while the accumulator `DAT_801D515C` grows by `dt * 2`; the run that reaches `0x3D` parks it at `0x3C` and advances. Once the READY hold's latch `DAT_801D5134` is `1` and the accumulator has reached `0x1F`, it queues the run-start cue `0x201` and sets the latch to `2` (`0x801CFBBC..0x801CFBF4`). |
| 5 | The same `GO!` while the accumulator falls by `dt * 2`; the run that takes it below zero clears it, opens the song once the stream load reads clear, and hands over to state 6 (`0x801CFC4C..0x801CFCA0`). |
| 6 | One run: zeroes the beat clocks and arms the lead-in `DAT_801D513C = 4` (`0x801CFCD0..0x801CFD0C`). |
| 7 | The lead-in: four runs take the count to `3`, `2`, `1` and `0`; the fourth stores state `10` and is the song's first clocked frame (phase `30`). |

The whole count-in is 38 READY runs, 11 `GO!`-in runs and 11 `GO!`-out runs, then state 6's run and four lead-in runs, the last of which is the beat clock's first step. There is **no** `1 2 3` before the song. A retail film reads the sequencer slot opening on the frame state 5 hands over (the slot bitmap `_DAT_801CD2B8` gains its fourth bit) and the slot playing from state 6's run, so the beat clock starts four game frames after the music.

**The finish countdown** (state `0xB`) is where the digits are used. Four `FUN_801d3fd0` spawns at `(0xA0, 0x78)` (`0x801CFD5C..0x801CFDB8`) seat sprite ids `0x17..0x1A` - widgets `FINISH!`, `1`, `2`, `3` - each on its own move program in the overlay's data. The programs differ only in one `WAIT` operand and one cue:

| Part | Program | Wait (ticks) | Cue |
|---|---|---|---|
| `3` | `0x801D4C8C` | 0 | `0x209` |
| `2` | `0x801D4C24` | 50 | `0x208` |
| `1` | `0x801D4BBC` | 100 | `0x207` |
| `FINISH!` | `0x801D4CF4` | 150 | `0x206` |

The pad is still read through the countdown, at the [finale tier](#the-triangle-wildcard-the-groovy-move).

The spawner runs each new part's program once itself (`jal 0x80023070` at `0x80021DC0`, `FUN_80021B04`), before the frame's part tick. The setup ops and the delay's `WAIT` therefore run at the spawn, and the delay counts from the spawn frame's own tick. The `3` therefore stores its cue four game frames after the frame that spawned it; a [film](../tooling/minigame-film.md#what-the-dance-film-pins) reads `0x209` on the frame the wipe accumulator `DAT_801D515C` holds `36` *(capture)*, and the other three `16`, `17` and `17` frames apart. `FinishCountdown::new` performs that first run.

**Port.**

- `DanceGame::advance_vsync` is the hosts' tick: one game frame every third vsync on a delta of three (`HALL_FRAME_STEP`), as the hall runs.
- The pad pump builds the new-press word `_DAT_8007B874` once, at the start of a game frame: a retail film reads the word change on the first vsync of the frame that judges it, so a press made while one frame runs is judged by the next. The kernel delays the edges by a frame (`polled_edges`). Without this, every press of a film's schedule is judged one frame, thirty phase units, too early. The judge therefore reads the beat phase in steps of thirty and a rival's feed takes one turn a game frame. `World::enter_dance` starts the song the mode names through `dance::song_loader_index` ([the BGM pick](#the-bgm-pick)), free play's counter kept in `MinigameState::dance_free_play_song`.
- `dance::CountIn::parked` starts the how-to run's count-in in state 2. State 1 raises the load gate for every mode (`0x801CF984..0x801CF98C`) and only READY's state 3 clears it, so the how-to hall waits during the lesson's opening prompt and talk until a lesson page clears the gate. The pass that finds it clear zeroes the cue latch, the clock, the beat track's flash and the gauge and draws nothing. READY's first run is the next pass, with the clock at `3` from the tail's add. `World::enter_dance` raises the gate for the how-to run, and the lesson's restarts make the hall wait in the same way. The differential `the_how_to_hall_waits_on_the_load_gate_as_retail_does` holds both against `FUN_801cf470`.
- The lesson and this wait run on the hall's game frames. `World::step_dance_tutorial` steps `DanceTutorial` once a hall frame on its step (`HALL_FRAME_STEP`), reading the edges pressed since the frame before. While the lesson makes the hall wait, the end of the wait also happens on a hall frame (`MinigameState::dance_park_phase`). A PCSX-Redux film of the lesson from `koin3_disco_king_talk_open` ([`autorun_dance_howto_film.lua`](../../scripts/pcsx-redux/autorun_dance_howto_film.lua), Cross every twenty vsyncs) advances the Disco King's pages three vsyncs after each press,
  holds each countdown `63` vsyncs, clears the gate a frame after the first hold ends and runs READY a frame after that: `69` vsyncs from the hold's seed to READY. If the port is stepped every vsync with a delta of `1`, this takes `63`. `the_how_to_count_in_releases_on_retail_frames` (`engine-scene-host`) checks the film's figures.
- The Disco King's talk `P1[13]` spawns the lesson record `P2[5]` (`44 53`) while flags `0x428` and `0x430` are clear; its walk-on rows at `(47, 103)` / `(90, 105)` are gate-`0` object binds and spawn nothing.
- `dance::CountIn` runs states 3 to 7 (`COUNTIN_READY_EXIT`, `COUNTIN_GO_STEP`, `COUNTIN_START_CUE`, `COUNTIN_LEAD_IN`): its step reports `song_start` on state 6's run, when the world swaps to the hall's song, and `done` on the lead-in's last held run, so the rules kernel's first game frame is the run that takes the lead-in to zero. `World::enter_dance` arms it and the world's dance tick plays it out, holding `DanceGame::advance` off until the `GO!` fade ends. All three surfaces - the native window, the play page and the minigames page (`dance_countin_step`) - draw READY then `GO!` (`dance_countin_prims`, `dance_go_prims`) and fire `0x200` then `0x201` off that one kernel.
- `dance::FinishCountdown` runs states `0xB` / `0xC` from `DanceGame::advance` once the song is over. The four programs are read out of the overlay and stepped by the port's move VM under `FUN_80021DF4`'s own tick: the `+0x78` rate step before the VM (`0x80022B4C..0x80022B7C`), the wait-timer decrement, and the clamp after it (`0x80022BC0..0x80022BEC`). Op `0x20 2` is the [sprite hook](#the-sprite-part-emit-dispatch) and op `0x1D` the cue, so a part draws exactly on the ticks its program calls the hook. The parts join `DanceGame::sprite_part_emits`.
- `DanceGame::finished` - the song over and the state `0xC` wipe past `0x489` - is when the world enters the results state: `World::step_dance_results` steps the fade accumulator (`MinigameState::dance_results_fade`, which both play hosts draw as the bucket-`0` fade in `engine-screens::screen_layers`) and, at `0x100`, leaves through `World::close_minigame_round_trip`, the same return warp as when leaving a cabinet that was entered through a door. The results last 22 of the hall's game frames, 66 vsyncs. Pinned by `a_door_entered_dance_fades_out_and_takes_the_return_warp`. The disc-gated `dance_minigame_real` test pins `3, 2, 1, FINISH!` with cues `0x209, 0x208, 0x207, 0x206` and the wipe at 384 vsyncs.

### Rating banners per tier (`FUN_801d1af4` body)

The award routine's tier value selects the banner. Tiers 3..5 are the groovy move's, one per lane (`tier = lane + 3`, with the lane read off the gauge before the move's `+1000` step), and fire only when `DAT_801d570c` says the triangle landed on the combo slot.

| Tier | When | Banner (widget) | Sound |
|---|---|---|---|
| 1 | a missed direction | `Miss!` (10) at `(160, 128)` | cue `0x210` |
| 2 | a closed direction chain | `Good!` (11) + 2 stars (`FUN_801d40dc`; the star actors carry the accuracy weight at `+0x72`) | direct-keyed sting `FUN_801d3d78(rand() % 3)` |
| 3 | a landed triangle on lane 0 | `Cool!` (19) at `(160, 144)` + stars `±0x38` | cue `0x202` and the sting at `r = 5` |
| 4 | a landed triangle on lane 1 | `Great!!` (20) + stars `±0x50` | cue `0x203` and the sting at `r = 5` |
| 5 | a landed triangle on lane 2 | `Fever!!!` (21) | cue `0x205` and the sting at `r = 5` |

The `Chicken!!` cell on the HUD page has no widget record and no spawner - see [closed negatives](#two-descriptor--atlas-questions-that-are-closed-as-negatives).

The HUD is drawn before the dancers' ticks, so a score moves one hall frame after its banner appears.

Port: `dance::award_banner_parts` spawns the parts for the human's award and `DanceGame::frame_quads` adds their widgets to the HUD's quads, which every host draws.

## Sound

Cues go to the runtime SFX bank (ids `>= 0x200`; see [`sfx-table.md`](../formats/sfx-table.md)). The descriptor block is the scene module's `efect.dat` at **extraction PROT 1228**; the samples are the class-2 VAB at **extraction PROT 1231**.

| Event | Cue | Site | Ring slot |
|---|---|---|---|
| intro flourish | `0x200` | `FUN_801D2D98` | 0 (`0x8007B6D8`) |
| run start | `0x201` | `FUN_801CF470` | 0 |
| confirm / cursor | `0x20` / `0x21` | `FUN_801D0750` (static table) | 0 |
| **miss** | `0x210` | `FUN_801D1AF4` | 3 (`0x8007B6DE`) |
| combo tier 3 / 4 / 5 | `0x202` / `0x203` / `0x205` | `FUN_801D1AF4` | 3 |
| finish countdown `3` / `2` / `1` / `FINISH!` | `0x209` / `0x208` / `0x207` / `0x206` | move-VM op `0x1D` | 3 |

Every cue is a **direct store** into the SFX ring (`sh id, 0x8007B6D8` and so on), not a call to the cue dispatcher `FUN_8004FCC8` - through the dispatcher the `>= 0x200` ids would classify as CD-XA voices. The award's sounds are the human's only: the block sits behind `bne s3,zero` at `0x801D20F0`, and its tier cues behind the triangle-landed flag `DAT_801d570c`.

A closed chain uses no ring cue. `FUN_801D3D78(r)` keys two SPU voices (`0x12` / `0x13`) directly: VAB **program 1, tones `2r` and `2r + 1` together**, at note `0x3C + r`, via `func_0x80065034`. Both calls fill the primitive's eight-argument shape `(voice, vab_id, program, tone, note, 0x40, vol_l, vol_r)` - the order the SCUS cue drainer `FUN_80016B6C` pins - with **`a1 = 2`** (`li a1,0x2`), a VAB id (the program-attr lookup at `0x80065034..`), so the stings sound out of the dance's own slot-2 bank. Both volume slots are the `(_DAT_80084580 << 0xf) >> 0x10` halving every ordinary cue uses.

The award routine reaches the sting from **four** sites: the chain-closed tier passes `rand() % 3` (the `0x55555556` magic-multiply divide), and each of the three groovy-move tiers passes the literal `5` - two as `li a0,0x5`, the third as a `move a0,v0` off the `li v0,0x5` its own tier compare just loaded. A groovy move therefore plays its cue *and* a sting at tones `0xA` / `0xB`, note `0x41`, which the random choice never uses. Exported as `dance::STING_RANDOM_VARIANTS` / `STING_TIER_VARIANT`.

Port: `World::tick_dance` stores each cue as a ring `WriteSlot` (`dance::award_sounds` is the award's arm) and queues the stings on the direct voice-key queue (`dance_hit_sting_cues`), both drained by the session's `route_world_sfx` on both play hosts. The minigames page keys the same ids and the same two voices on its own director (`minigame_sfx_cue`, `dance_sting_key`). The scene host stages PROT 1228 as the current bundle on every dance entry (`SceneHost::stage_dance_sfx_bundle`), and PROT 1231 spills into the BGM tail ([`sfx-table.md`](../formats/sfx-table.md#spu-budget---both-banks-in-one-region)). The count-in and tutorial cues leave through `World::drain_minigame_sfx_cues`.

## RAM state

Globals live in the overlay's data region around `0x801d5xxx` / `0x801d6xxx`. Per-dancer arrays use a `player * 4` stride from the listed base. Rows marked *(I)* are **Inferred**.

| Global | Width | Role |
|---|---|---|
| `DAT_801d5334` | u32 | Game-state selector for `FUN_801cf470` (states 0..0x14) |
| `DAT_801d514c` | u32 | Mode `0..3`, set from a story flag in state 1 |
| `DAT_801d5130` | u32 | Pause / suppress-input flag (judging skipped when set) |
| `DAT_801d5830` | u32 | Load / pre-roll gate (state 2 waits on it clearing) |
| `DAT_801d513c` | u32 | Lead-in countdown (state 7) |
| `DAT_801d515c` | u32 | `GO!` / result-wipe ramp accumulator |
| `DAT_801d5134` | u32 | READY-hold latch (`1` → run-start cue → `2`) |
| `DAT_801d581c` | u32 | **Beat phase counter**; `% 0x119` = intra-beat phase, `/ 0x119` = beat index; wraps at `0x2320` |
| `DAT_801d5820` | u32 | **Total-song timer**; song ends at `0x41dc` / `0x64fc` |
| `DAT_801d5824` | u32 | Secondary bar counter (wraps `0x464`) |
| `DAT_801d5138` | u32 | Song hold: freezes the `DAT_801d5820` advance when set; raised by the lesson's prompt, dropped by its last countdown |
| `DAT_801d5338` / `DAT_801d533c` | u32 | Camera key / segment timer |
| `DAT_801d53cc[]` | u32×3 | **Per-dancer score**, clamped to `999`. `[0]` is the human, and the "dance points" cheat anchor `0x801d53cc` ([`cheats.md`](../reference/cheats.md)) |
| `DAT_801d544c[]` | u32×3 | **Groove gauge**, clamped `[0,2999]`; `/1000` selects the chart row. Never lowered |
| `DAT_801d534c[]` | u32×3 | **Triangle stock** (3 per song, no refill) |
| `DAT_801d538c[]` | u32×3 | Finale-tier landed flag; written at `0x801D1D30`, never read |
| `DAT_801d540c[]` | u32×3 | Dancer **kind** (spawn-table id); row index of both scoring tables |
| `DAT_801d548c[]` | u32×3 | Hit-tier latch (0/1/2/3); non-zero = not judged |
| `DAT_801d54cc[]` | u32×3 | Hit-tier latch timer (`0xf`, `-2 * frame_delta`) |
| `DAT_801d550c[]` | u32×3 | Direction-chain cursor (advanced per matched note; cleared every 8 beats) |
| `DAT_801d564c[]` | u32×3 | Groovy-move spin turns left (`lane + 1`) |
| `DAT_801d568c[]` | u32×3 | Miss counter: `+1` for a missed Square, `+2` for a missed Circle, `-1` for a closed chain, never below `0` |
| `DAT_801d56cc[]` | u32×4 | Face-pose latch (`FUN_801d03c4`); the init resets the first three |
| `DAT_801d570c[]` | u32×3 | Last triangle landed on a combo slot (drives the banner and tutorial caption) |
| `DAT_801d574c[]` | u32×3 | CPU triangle-schedule cursor (index into `DAT_801d41e4`'s kind row) |
| `DAT_801d578c[]` | u32×3 | CPU combo slots banked since its last triangle |
| `DAT_801d5144` | u32 | Triangle feedback window (`0x3c`; stepped down only by the lesson's case `0xd`) |
| `DAT_801d5140` / `DAT_801d5150` / `DAT_801d6080` / `DAT_801d607c` | u32 | Tutorial scold blink, progress accumulator, hold timer, prompt cursor |
| `DAT_801d6088` | u32 | Gauge award staged by the judge on a closed chain (`0xfa`) |
| `DAT_801d608c` | u32 | Bonus points staged by the judge (accuracy-weighted for the human) |
| `DAT_801d6090` | u32 | **Accuracy weight** `0..0x1000` (peaks on the beat) |
| `DAT_801d509c` | bytes | **Step chart** - see [Step chart and scoring tables](#step-chart-and-scoring-tables) |
| `DAT_801d41a4` / `DAT_801d41e4` | i32 tables | Bonus points `[kind][lane]` / CPU triangle schedule `[kind][n]` |
| `DAT_801d43a0` | i16 table | Camera pose records ([camera track](#the-camera-keyframe-track)) |
| `DAT_801d583c` | i16 table | Camera ease table, built by the init |
| `DAT_801d46cc` | records | HUD widget table |
| `DAT_801d518c` / `DAT_801d5180` | bytes / u32 | Saved caller scene name / PROT block base |

## Key functions

Each row's dump is `overlay_dance_<addr>.txt`.

| Function | Role |
|---|---|
| `FUN_801CEF54` | Overlay init: scene staging, entry camera, ease table, five face stamps, tick-actor spawn. |
| `FUN_801cf470` | Per-frame controller: state machine, camera track, beat clock, song end, grading. |
| `FUN_801d0190` | Dancer spawner: per-mode spawn table + kind descriptor table → actor list. |
| `FUN_801d03c4` | Dancer face-pose stamp (two `MoveImage` blits). |
| `FUN_801d0640` | Step-marker tile tick (mesh flipbook). |
| `FUN_801d0750` | The how-to tutorial script - the Disco King actor's state machine. |
| `FUN_801d1358` | Per-dancer actor handler: binds idle / the dance loop, applies the judge-returned move clip and its party-bank bit, banks combo slots, then hands to the shared clip driver `FUN_800204F8`. |
| `FUN_801d1820` | CPU auto-feed: the symbol a competitor presses this beat. |
| `FUN_801d1960` | Hit judge: dead zone + accuracy weight + chart match → 0 miss / 1 matched / 2 chain closed. |
| `FUN_801d1af4` | Per-dancer award routine: reads input, judges directions, spends triangles, drives gauge, score, banners and pose. |
| `FUN_801d231c` | HUD render driver. |
| `FUN_801d2524` | Beat-track HUD. |
| `FUN_801d2a10` | Height-ramp install + step-marker floor pass. |
| `FUN_801d2d98` | Pre-song banner animator + intro cue `0x200`. |
| `FUN_801d2f38` | Textured-quad sprite emitter; the id's upper bits carry a per-draw blend mode. |
| `FUN_801d32f8` | Multi-digit number renderer. |
| `FUN_801d387c` | Sprite-part / shadow emit dispatch. |
| `FUN_801d3a2c` | Dance-floor floor pass (init only; gated off on the retail entry). |
| `FUN_801d3d78` | Good-step sting: keys two SPU voices directly. |
| `FUN_801d3e28` | Groove-gauge level draw. |
| `FUN_801d3ec0` / `FUN_801d3f54` | Two-layer / per-cell `.MAP` record lookup. |
| `FUN_801d3fd0` | Sprite-part spawner (banners, stars, countdown digits). |
| `FUN_801d4040` | Chart symbol → pad-mask bit. |
| `FUN_801d4098` | Actor clip-driver gate. |
| `FUN_801d40dc` | Sequence-clear (`Good!`) banner + two flanking stars. |
| `FUN_801d414c` | Teardown: restores the caller's scene name and PROT block base, arms the BGM reload. |

Three dumps named `overlay_dance_*` do not contain dance code. The image ends at `0x801D6818`, so `FUN_801D73B8`, `FUN_801D7D44`, `FUN_801D7DD8` and the globals `DAT_801D8610` / `DAT_801D8778` are past it. Their bytes belong to `overlay_fishing_0972.bin`, which loads at the same base and so is never co-resident (`0x801D73B8` = file `0x8BA0`). The descriptions are accurate reads of the fishing routines:

| Function | Role (fishing overlay) |
|---|---|
| `FUN_801d73b8` | Centred text / number draw: measures the string (`func_0x80056768`), shifts x left by half its pixel width (13-unit glyph pitch), draws via `func_0x80036888` at `(x, y + 7)`; skipped when `y >= 0xf1`. |
| `FUN_801d7dd8` | Small-digit glyph emit: sets the source column `DAT_801d8610 = digit*8 + 0x28`, draws one sprite (tile id `6`) via the quad emitter `FUN_801d63b0`. Called per digit by `FUN_801d76e0` when its style arg is 0. |
| `FUN_801d7d44` | Large-digit glyph emit: sets `DAT_801d8778 = (digit & 0x3ff) << 4`, draws two overlaid layers (tile ids `0x418` + `0x818`) via `FUN_801d63b0`. Called by `FUN_801d76e0` for a non-zero style. |

## Engine port

The dance is fully playable in the port on all three surfaces. The rules, the cast, the HUD, the camera and the sound all use disc data.

| Layer | Where | What it carries |
|---|---|---|
| Parsers | `legaia_minigame_formats::dance_chart`, `dance_cast`, `dance_art` | chart + scoring tables, spawn + descriptor tables, art pack + widget table |
| Rules engine | [`legaia_engine_minigames::dance`](../../crates/engine-minigames/src/dance.rs) | beat clock, per-dancer handler, judge, CPU feed, award, count-in, finish countdown, camera track, HUD layout |
| Tutorial | `legaia_engine_minigames::dance_tutorial` | the Disco King script and its lines |
| Marker kernel | `legaia_engine_field::dance_marker`, `minigame_floor::MarkerFloor` | marker flipbook + floor sweep |
| World wiring | `engine-core`: `World::enter_dance` / `tick_dance` / `exit_dance`, `SceneMode::Dance` | suspending scene mode, flag writes, count-in, SFX |
| Venue | `engine-minigame-scenes::dance_venue`, `dance_cast_scene`; `engine-minigame-scenes::dance_venue::sync_dance_venue` | hall build, staging, camera, face stamps, posed cast surface |
| Draw builders | `engine-ui::dance` | HUD / count-in / tutorial screen primitives |
| Hosts | `engine-shell` (`window/minigames.rs`, `window/hud.rs`), `web-play` (`play_dance_art.rs`, `play_minigame_arena.rs`), `web-minigames` (`dance_presentation.rs`) | upload and input |

**Rules.** `DanceGame::press` returns the full event (Miss / Hit / Sequence with its points / Groovy with its landed flag, lock frames and remaining stock / NoCharge / Ignored-while-spinning) and applies the score, gauge and latch side effects. `judge_press` folds it to a three-way Miss / Hit / Sequence result. `advance` steps the clock and runs the competitors' auto-fed presses through the same award path; `dancer_score(i)` / `dancer_triangles(i)` expose their runs.

**Floor size.** The mode sets the number of dancers. `DanceGame::from_overlay_for_mode` ports `FUN_801d0190`'s selection (three dancers in the competitive modes, one in the how-to, six in free play) and `DanceMode` carries the mapping; the mode picks the song's length as well, the short song for the how-to and the long one for the other three, since the song-end test reads the mode word alone (`0x801D00D4..0x801D00FC`). `DanceGame::from_overlay` is the qualifier entry point. The disc-gated `dance_minigame_real` test auto-plays the real chart end to end and drives a hands-off run to watch the rivals score.

**Entry and exit.** The door warp picks the mode through `dance::dance_mode_from_flags`, `World::enter_dance` runs state 1's flag writes, and the song's end applies `DanceGame::results_clear_win_flag`. These live in `engine-core`, so every host that drains the warp gets them. A `DanceMode::HowTo` run installs `minigames.dance_tutorial` in the same call; the dance tick steps it beside the session and publishes `dance_tutorial_frame` for `engine-ui::dance::dance_lesson_draws_for`.

**HUD.** Each frame the host lays the HUD out from `DanceGame::hud_draws` at its 320x240 stage positions and builds the textured-quad frame (`hud_draw_quads`, `beat_track_quads`) with the glyph-U patches applied. With the HUD page staged, both play hosts emit the quads as `POLY_GT4` screen primitives through `engine-ui::dance::dance_hud_prims` off `MinigameState::dance_hud_quads`; without it they fall back to `DanceGame::hud_frame_rows` as font text. The count-in banner makes the same either / or off the same flag, with `dance_countin_draws_for` as its placeholder. A disc-gated oracle pins the layout and quads against the real widget table.

The HUD kernels kept in the rules crate: `dance_number_digits` / `dance_score_digit_u` / `dance_level_digit_u` (`FUN_801d32f8`), `dance_combo_window_bright` / `dance_beat_track_note_x` (`FUN_801d2524`), `dance_hit_sting_voices` (`FUN_801d3d78`), `dance::award_banner_parts` (`FUN_801d40dc`), `dance_face_rig` (`FUN_801d03c4`), `dance_countin_banner_envelope` (`FUN_801d2d98`), `dance_clip_driver_gate` (`FUN_801d4098`), `dance_hud_widget_quad` (`FUN_801d2f38`) and `dance_hud_draws` / `dance_score_box_slots` (`FUN_801d231c`).

<a id="drawing-the-floor-one-cast-surface"></a>
**Cast surface.** `DanceGame::body_frames` lists every body that the spawner creates for the run's mode, each with a display track (the standing loop, the last judge move, the ticks since the track restarted), advanced every dance frame including the count-in. `legaia_engine_minigame_scenes::dance_cast_scene::DanceCastSurface` turns that into one posed vertex buffer in raw world coordinates: the meshes off the venue's scene TMD pool plus Noa's resident mesh (PROT 0874, capped to the ten live groups), the cursor through `actor_tick::clip_step` (`dance_cast_scene::resolve_clip`), the record's sub-frame blend, `Rz.Ry.Rx . v + T` per object, then the render scale, the spin yaw and the position. The buffers rebuild when the run's model list changes.

**Display cursor.** The cursor advances on game frames. The clip driver `FUN_800204F8` runs once a hall game frame and moves `+0x68` by the clip's step times the frame step `3`, and the frame that binds a clip steps it too. A loop wraps to `0` on the step that reaches `frames * 16 - 1` and discards the overshoot (`0x800205F0..0x8002072C`),
so it repeats every `ceil(end / (step * 3))` game frames; a move stays on its last frame. On the next frame `FUN_801d1358` sees the end flag and binds the loop, which starts at frame `0` and steps on that frame. A body therefore changes pose every third vsync, as in retail.
The RAM of two qualifier states without input shows this: Noa's 60-frame groove loop (step `8`, `24` a frame, period `40` frames) sits at cursor `0` on one and `480` on the other, `500` game frames apart, and a rival's 30-frame move (step `4`) followed by its loop reads `72`, six steps into the loop, `46` frames after the bind. Pinned by `dance_cast_scene_disc::the_clip_cursor_steps_on_game_frames_as_the_retail_ram_reads`.

**Hosts.**

- **Native `play-window`.** Reached by the door warp, or from the debug keys: `K` starts a qualifier (and aborts a running one), `U` starts the how-to floor with the tutorial runner. It judges the three retail pad bits, draws the hall and the cast surface under the venue camera, and draws the HUD.
- **Browser play page.** The same world session; it poses the run through the same cast surface (`play_mg_dance_scene_*`) in raw world space, and draws the hall, the marker tiles and the props record by record under each record's placement (`play_mg_dance_env_records` / `play_mg_dance_marker_records`, the native window's `VenueDraw::placement`), so PSX mode takes each record's own GTE registers ([divergence](../tooling/retail-compare/divergence.md#the-dance-halls-record-registers)).
- **Browser minigames page.** Runs its own session in any of the four modes (`crates/web-minigames/src/dance_session.rs`). It poses the same cast surface (`dance_scene_*`) in a hall baked once at disc load (`dance_env_*`), and draws the play hosts' screen layer over it: `dance_prims_stage` stages the HUD, the banners and the count-in, and `site/js/minigame-prims.js` draws the stream with the play page's pass.

## Negative findings

<a id="two-descriptor--atlas-questions-that-are-closed-as-negatives"></a>

`desc+0x20` has no reader. The spawner writes a kind-descriptor record's address into the dancer actor's `+0x48` and nowhere else. Two byte scans confirm this. A materialised-base + runtime-index taint scan of the table over `SCUS_942.54` and 83 mapped overlays touches only `+0x0C`, `+0x10` and `+0x14`, all inside `FUN_801D0190`. A pointer scan - taint every `lw rX, 0x48(rY)` and record each displacement subsequently loaded off `rX` - sees `0x00 / 0x04 / 0x10 / 0x14 / 0x18 / 0x1C` in this overlay and nothing at `0x20`.

The sole consumer `FUN_801D1358` derives `s5 = desc + 0x28` (`0x801D140C`), and both of its indexed reads are floored at or above that (`bltz` guard at `0x801D16BC`; the other path's minimum is `s5 + 0x10`). Four of the five records repeat a neighbouring clip id at `+0x20`, and only kind 2's value names a record no other slot does. Consumer absence is graded `disassembly`; "dead data" is `inference`.

The `Chicken!!` cell has no spawner. The cell exists in the art: PROT 1230 entry 6 at file `0x30D44` is the 4bpp HUD page, image rect `(512, 0, 64, 256)` / CLUT `(0, 500, 256, 1)`. In its decoded pixels `Chicken!!` is on the same row and has the same height as `Good!` and `Cool!`, at `u = 0x74..0xF6`. No widget record has a `u0` in that range on that row. A constant-propagating census of every `jal` into the two emitters - `FUN_801D2F38` and `FUN_801D3FD0` - shows that the highest possible id is `0x21`; the only two non-constant sites are the beat-track note cells (`0x801D289C`) and a re-emit of a part's own id (`0x801D3980`). This overlay never draws the banner. It could be drawn by a results screen elsewhere, but there is no evidence for that.

## Open questions

<a id="open"></a>

- The dancers' **yaw** on the retail floor: the spawn tables give kind and world position but not the facing, and the live actor records have not been read from RAM.

## See also

[Cheats](../reference/cheats.md) · [Move-table VM](move-vm.md) · [Window-widget VM](actor-vm.md) · [Tile-board grid](tile-board.md) · [Host drift](../tooling/host-drift.md)

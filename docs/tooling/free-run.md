# Free-running comparison

The free-running comparison plays one pad stream on the original game and on the port for
several minutes from a cold start, with no save state restored and no resynchronisation after a
single alignment at the start, and reports where the two runs first differ and how far their
clocks drift apart afterwards. It answers a narrower question than the [gate replay](gate-replay.md),
which lines the two sides up again at every change of state: here nothing is lined up, so the
first difference in timing carries into everything after it.

```bash
cargo test -p legaia-engine-shell --profile release-test --test integration --no-run
scripts/ci/free-run.py rim_elm_spar --run-engine --run-retail --json /path/summary.json
scripts/ci/free-run.py rikuroa --run-engine --run-retail
scripts/ci/free-run.py rim_elm_spar                 # score the sides already under captures/
```

| Side | Piece | Reads or writes |
|---|---|---|
| Engine | the ladder's [continuous run](full-game-ladder/continuous-run.md) (part C) under `LEGAIA_DIAG_TICK_DIGEST` ([`host_trace.rs`](../../crates/engine-session/src/host_trace.rs)) | One digest line a session tick: pad word, mode, scene, player, camera globals, `rand()` word, set-flag count, game-frame marker |
| Retail | [`autorun_free_run.lua`](../../scripts/pcsx-redux/autorun_free_run.lua) under PCSX-Redux (`--fast --headless`, `-fastboot`) | Cold boot, the start, then the pad stream; `free_run.csv` (one row a vsync), `free_run_flags.csv` (each flag flip), `boot.log` |
| Report | [`free-run.py`](../../scripts/ci/free-run.py) | Runs both sides, pairs them, prints the report and an optional JSON summary |

Output goes under `captures/free-run/<stretch>/`: it holds retail RAM and stays out of the
repository. The committed [`free-run-baseline.json`](../../scripts/ci/free-run-baseline.json)
holds numbers only.

## What a run does

1. The engine plays the ladder's continuous run in the retail-faithful configuration
   (`LEGAIA_FGL_PIN_RETAIL`, `LEGAIA_FGL_RETAIL_DECODE`, no shortcut placements) on
   PCSX-Redux's CD timing (`LEGAIA_FIELD_CD_TIMING` / `LEGAIA_BATTLE_CD_TIMING`), seeded with
   retail's `rand()` word at the start. Its pad hand decides every press from the engine's own
   state; the digest records the word it pressed on each tick.
2. The script cuts the digest at the anchor and writes the pad word as anchor-relative vsync
   rows, one vsync ahead of the engine tick (`--lead`). Two rules change what retail gets, and
   nothing else does:
   - A press shorter than two vsyncs is held for two (`--min-press`), since retail samples the
     pad once a game frame and a one-vsync press can fall between two samples; a pulse that
     lands inside a widened press is absorbed, as in the gate replay.
   - A Start pressed in the field goes to retail as Triangle. Start is the port's own pause-menu
     key (`MENU_BUTTONS`); retail's accept tests the menu mask `_DAT_800846D8`, which holds
     Triangle (`FUN_801D01B0`), and ignores Start.
3. PCSX-Redux boots the disc cold, presses through the title to the start, and from the anchor
   holds the pad word of each row until the next. It presses nothing else.
4. The script pairs engine tick `k` after the anchor with retail vsync `k` after the anchor and
   compares them.

A tick is one digest line, not the session's frame counter: the name entry ticks the session
without advancing its frame number.

## Starts and the one alignment

| Start | Retail | Engine | Anchor on both sides |
|---|---|---|---|
| New Game | cold boot, START+CROSS through the title until the mode leaves the title's `0x16` / `0x17` for the field's `0x02` | `start_new_game` | the first vsync on which the opening's entry script places the player |
| Continue | cold boot, the title's Continue and the card's first save, pressed as [`autorun_boot_continue.lua`](../../scripts/pcsx-redux/autorun_boot_continue.lua) calibrates it, with the card copied into the run's directory | the ladder seeds the session from the same card save (`LEGAIA_FGL_CONTINUOUS_FROM`) | retail's first field-run vsync in the save's scene; the engine's first tick |

The `rand()` word at the anchor comes from retail and is the engine's seed. A cold boot under
`-fastboot` reaches each anchor on the same vsync with the same word on every run, so the stretch
table carries it. The engine's first digest line after a card load is sampled ahead of the
session's first draw, so its camera words read empty; its `rand()` word and the first frame's
draws pair with retail's first two field-run vsyncs.

## The stretches

| Stretch | Start | What it covers | Compared |
|---|---|---|---|
| `rim_elm_spar` | New Game | the prologue's three scenes, the world-map fly-in, Rim Elm's arrival and name entry, walking, talks, the Tetsu spar | 24000 ticks |
| `opening` | New Game | the same start, to Rim Elm's free roam | 11800 ticks |
| `rikuroa` | Continue from `playthrough-ladder-pro00-14.mcr` `PRO-00` | Mt. Rikuroa's climb with its random fights, to the Caruban fight | 17000 ticks |

A retail run takes about the stretch's length in real time plus the boot (two minutes to a New
Game anchor, about two minutes to a card load). The engine side takes seconds.

## Reading the report

The report has four parts.

- **First divergence**, per channel: the first anchor-relative tick on which the two sides
  differ, with both values. The channels are the game mode, the scene name, the set-flag count,
  the engaged bit, a page waiting for a press (`0x801F2734 == 0x19`), the battle's command flow
  and action state, the player's `x, z`, the field camera's five words (pitch `0x8007B790`, yaw
  `0x8007B792`, `H` `0x8007B6F4`, focus `0x80089118` / `0x80089120`), the `rand()` word and its
  draw count from the anchor.
- **Lockstep**: the first tick on which mode, scene, position or `rand()` differs. It is
  normally a handful of ticks, because a pass placed a vsync or two apart already moves the
  position.
- **Camera lag**: each retail camera change paired with the nearest engine tick holding the same
  five words, printed where the lag moves. A flat lag means the two runs play the same frames
  shifted in time; a step marks the beat that cost it. `camera within N` is the first vsync from
  which the lag stays past `--slack` (8 vsyncs by default).
- **Events**: each change of scene, mode, flag count, engaged bit, page and battle flow, paired
  by value and ordinal. Its lag reads like the camera's but on coarser events. A value changed on
  one side only pairs with a later change of the other's and reads as a large lag.

The scene name is not a timing channel. Retail writes it when a scene change is requested and
fades out under it; the engine writes it when the change commits.

## What it proves and what it does not

A run shows, for the stretch played:

- that the two sides make the same states in the same order on the same pad stream, up to the
  first divergence, with no help from a save state;
- where, measured in vsyncs, the two clocks part, and by how much each beat adds;
- with the `rand()` column, whether the two draw the same values in the same frames.

It does not show:

- **Pictures.** The engine side is the headless ladder session, which draws nothing. Retail
  screenshots can be kept (`--shots`), but no engine frame is scored against them; the
  [retail comparison](retail-compare.md) and the films carry the image channel.
- **Anything after the first long drift.** The pad is open-loop. Once retail runs a beat a few
  vsyncs off the engine, a press meant for a page or a menu lands before or after it, and the
  two runs no longer play the same game. Later rows say nothing about the engine.
- **Console timing.** Retail is PCSX-Redux on its recompiler; the engine runs on that
  emulator's CD timing. A console or Mednafen drive seeks and would give other load lengths.
- **Input the engine's hand did not make.** The stretch is what the ladder's pad hand plays. A
  player's route through the same scenes may meet code the hand avoids.
- **The boot itself.** Both starts align once after the boot: the title, the logos and a card
  load's own vsyncs before the anchor are not compared.

## The New Game run

The prologue plays with no input, so it is the clearest test of the engine's script and load
timing. Three sources of drift are measured on it; the port carries the fix for the second, and
the first and third are open.

- **The first placement.** The entry script of `opdeene` moves the player twice on its first
  frames; retail makes the second move six vsyncs after the first, the engine three. The camera
  then runs in step, a vsync or two apart, for the rest of the scene (1313 game frames on both
  sides).
- **The field init's side-band read.** `opdeene` -> `opstati` and `opstati` -> `opurud` hold
  game mode `2` for `131` and `130` vsyncs on PCSX-Redux. Each entry slice parks both sound slots
  (`35 00 10 01`, `36 01 80 00 10`), so the init's poll (`0x801D72D4..0x801D7320`) finds both
  pairs level after one pass (`0x800244C0..0x800244F0` levels a parked side-band request) and
  reads nothing. The port charged the side-band read on every door. It now drops it when the
  entry slice parked the slot.
- **The crawl under a changing frame step.** The narration roller `FUN_80037174` is an actor:
  it runs once a game frame and adds the frame step `DAT_1F800393` it finds. `opstati`'s second
  block opens at step `3` and scrolls under step `2`; the port's roller keeps its opening step and
  climbs a pixel every six vsyncs where retail climbs every four, and `opstati` runs 950 game frames
  against retail's 732: the run leaves `opstati` 339 vsyncs late. A roller that takes the world's
  step at each pass gives retail's 732, but it moves every later beat of the ladder's continuous
  run, whose default stream then stalls at `uru` -> `urudre1`, so it is not in the port yet.

The camera stays within 8 vsyncs of retail through `opdeene` and `opstati` (vsync 6203, about
103 seconds) and reaches Rim Elm 263 vsyncs late. With the crawl's step taken per pass it stays
within to `opurud`'s narration (vsync 6643) and reaches Rim Elm 77 vsyncs early; the two beats
behind that are open too:

| Beat | Retail | Engine | Grounding |
|---|---|---|---|
| `opurud`'s narration, before the fly-in | | 26 vsyncs shorter | capture (camera lag) |
| `opurud` -> `map01`, mode `2` | 229 vsyncs: the track word `2064 -> 2000` read (85 vsyncs) and the side-band bank `2035` (54) | 184: priced as a door that keeps its music, with no track read | capture (`0x8007BAC8`, `0x8007BAB8` / `0x8007BA9C`, `0x8007BABC` / `0x8007BAA0`); the poller latches the track without a read only while sound-flag bit 2 is up (`0x80024518`) |

Either way the offset carries into Rim Elm, where the hand's presses for the name entry reach
retail before or after its prompt, and the two runs part there.

## The card-load run

The `rikuroa` run loads the card's first save, in Mt. Rikuroa, and the hand opens the pause menu
almost at once to dress the party, then climbs. Mode, position and `rand()` agree for the first
87 ticks: the first frame's 79 draws and the field's draws after them (3524 by tick 87) land on
the same vsyncs on both sides, and both open the menu on the same Triangle.

| Tick | What parts | Grounding |
|---|---|---|
| 88 | Retail makes 79 more draws than the engine on the frame the menu opens: it runs one more field frame (the first frame's 79) before the menu takes over, where the engine's field stops on the press | capture (draw counts from the anchor) |
| 99 | Retail publishes the menu's `CARD INIT` (`0x16`) for 11 vsyncs before `0x17`; the engine's mode seat goes straight to `0x17` | capture (`0x8007B83C`) |
| 274 | Both close the menu within a vsync of each other. The hand's next Start, on the engine's first field tick after the close, opens the menu again on the engine; retail, a vsync into its own return, ignores it | capture; the hold that blocks it on retail is not traced |
| 568 | From here the camera lags 10 to 30 vsyncs, then the runs part for good at the first fight one side rolls and the other does not | capture (camera lag) |

The set-flag count differs by one from the first tick in both starts (122 against 123 here, 3
against 4 at New Game): one flag that retail holds and the engine's start does not, not yet
named.

## Becoming a gate

`--check` compares the summary with the committed baseline and fails when `lockstep` or
`camera_within` falls below its row. The baseline holds anchor-relative vsync counts only.
A run needs the disc, the save library and about eight minutes of emulator time a stretch, so it
is a report-only instrument for now, like the [walk film](walk-film.md).

See also [`gate-replay.md`](gate-replay.md), [`full-game-ladder.md`](full-game-ladder.md),
[`pcsx-redux-automation.md`](pcsx-redux-automation.md).

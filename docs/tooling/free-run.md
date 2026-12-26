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
   retail's `rand()` word at the start. Its automated player (the *hand*) decides every press
   from the engine's state; the digest records the word it pressed on each tick.
2. The script starts the digest at the anchor, the moment where the two sides are aligned, and
   writes the pad word as rows of vsyncs counted from there, one vsync ahead of the engine tick
   (`--lead`). Two rules change what retail gets, and
   nothing else does:
   - A press shorter than two vsyncs is held for two (`--min-press`), since retail samples the
     pad once a game frame and a one-vsync press can fall between two samples; a pulse that
     lands inside a widened press is absorbed, as in the gate replay.
   - A Start pressed in the field goes to retail as Triangle. Start is the port's own pause-menu
     key (`MENU_BUTTONS`); retail's accept tests the menu mask `_DAT_800846D8`, which holds
     Triangle (`FUN_801D01B0`), and ignores Start.
3. PCSX-Redux boots the disc cold, presses through the title to the start, and from the anchor
   on keeps each row's pad word until the next. It presses nothing else.
4. The script pairs engine tick `k` after the anchor with retail vsync `k` after the anchor and
   compares them.

A tick is one digest line, not the session's frame counter: the name entry ticks the session
without advancing its frame number.

## Starting points and alignment

| Start | Retail | Engine | Anchor on both sides |
|---|---|---|---|
| New Game | cold boot, START+CROSS through the title until the mode leaves the title's `0x16` / `0x17` for the field's `0x02` | `start_new_game` | the first vsync on which the opening's entry script places the player |
| Continue | cold boot, the title's Continue and the card's first save, pressed as [`autorun_boot_continue.lua`](../../scripts/pcsx-redux/autorun_boot_continue.lua) calibrates it, with the card copied into the run's directory | the ladder seeds the session from the same card save (`LEGAIA_FGL_CONTINUOUS_FROM`) | retail's first field-run vsync in the save's scene; the engine's first tick |

The `rand()` word at the anchor comes from retail and is the engine's seed, so the stretch table
carries it. A New Game has only one:

- Nothing on the disc seeds the generator, and neither does the BIOS. The word `0x80009010` holds
  kernel code from power-on, `0x24040001`
  (`legaia_engine_system::rand::BIOS_RAND_POWER_ON`).
- The title, its attract movie and the menu draw nothing. Cold boots that press Start at once, after
  2000 vsyncs, and after the attract movie all leave the title on that word.
- The opening's scene load makes twelve draws, which is the table's `0xD6A3F4F5`.

The engine's New Game starts from the same word and makes the same twelve draws
(`World::leave_title_for_new_game`), so a New Game stretch no longer needs the seed. A New Game after a party
wipe goes on from where the last game left the word, since the original never resets it. A
Continue's word depends on the card screen's pacing, so the `-fastboot` run's own word is used. The engine's first digest line after a card load is sampled ahead of the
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

The scene name is not a timing channel. Retail writes it when a scene change is requested,
before the fade-out; the engine writes it when the change commits.

## What a run shows

A run shows, for the stretch played:

- that the two sides make the same states in the same order on the same pad stream, up to the
  first divergence, with no help from a save state;
- where, measured in vsyncs, the two clocks part, and by how much each beat adds;
- with the `rand()` column, whether the two draw the same values in the same frames.

It does not show:

- **Pictures.** The engine side is the headless ladder session, which draws nothing. Retail
  screenshots can be kept (`--shots`), but no engine frame is scored against them; the
  [retail comparison](retail-compare.md) and the films compare pictures.
- **Anything after the first long drift.** The pad is open-loop. Once retail is a few vsyncs
  earlier or later than the engine, a press meant for a page or a menu comes before or after it,
  and the two runs no longer play the same game. Later rows say nothing about the engine.
- **Console timing.** Retail is PCSX-Redux on its recompiler; the engine runs on that
  emulator's CD timing. A console or Mednafen drive seeks and would give other load lengths.
- **Input the engine's hand did not make.** The stretch is what the ladder's pad hand plays. A
  player's route through the same scenes may meet code the hand avoids.
- **The boot itself.** Both starts align once after the boot: the title, the logos and a card
  load's own vsyncs before the anchor are not compared.

## The New Game run

The prologue plays with no input, so it is the clearest test of the engine's script and load
timing. Mode, position and `rand()` agree through the whole of `opdeene` (3954 ticks, to the
scene name `opstati`'s request, which retail writes ahead of its load). Four sources of drift are
measured on it, and the port carries the fixes for all four.

- **The first field frames.** `opdeene`'s first mode-`3` frame runs the entry script's second
  pass (a lone `0x21`) and ticks the scene's parts, on the title's step of `1`; the timeline
  record is spawned on the third pass, on the next frame, and places the player there while both
  grey cyclers upload. The port ran the passes in the load and the record on its first tick, so
  it placed the player a frame early and its grey parts uploaded once where retail's upload
  twice: the second placement came `3` vsyncs early. It now runs that frame without the record
  ([field frame cost](../subsystems/engine/field-frame-cost.md)). The tint parts' uploads price
  their achromatic captures short of the hue division, as retail's run `4` vsyncs where the
  port's ran `5`. The camera then runs in step, a vsync or two apart, for the rest of the scene.
- **The field init's side-band read.** `opdeene` -> `opstati` and `opstati` -> `opurud` hold
  game mode `2` for `131` and `130` vsyncs on PCSX-Redux. Each entry slice parks both sound slots
  (`35 00 10 01`, `36 01 80 00 10`), so the init's poll (`0x801D72D4..0x801D7320`) finds both
  pairs level after one pass (`0x800244C0..0x800244F0` levels a parked side-band request) and
  reads nothing. The port drops the side-band read when the entry slice parked the slot.
- **The crawl under a changing frame step.** The narration roller `FUN_80037174` is an actor:
  it runs once a game frame and adds the frame step `DAT_1F800393` it finds. `opstati`'s second
  block opens at step `3` and scrolls under step `2`; the port's roller keeps its opening step and
  climbed a pixel every six vsyncs where retail climbs every four, and the run left `opstati` 339
  vsyncs late. The roller now takes the world's step at each pass, which gives retail's 732 game
  frames.
- **The player pack before `map01`.** `opurud`'s record issues `4C E9` ahead of its change to
  `map01`, which clears the player pack's residency word `_DAT_8007B9C4` (`0x801E34C0`), so
  `map01`'s init reads PROT 0874 before its counter zero: mode `2` for `229` vsyncs, the read
  entered `2` vsyncs in and the zero (`0x801D6A64`) at `47`. Its poll then finds sound-flag bit
  `2` up and latches the track with no read (`0x80024560`, `_DAT_8007BA9C` from `-100` to the
  request), and reads only the side-band bank. The port priced `184`, a kept-music door with no
  pack read; the op now drops the residency and the door prices `229`.

The camera stays within 8 vsyncs of retail through `opdeene`, `opstati` and `opurud`'s opening
(vsync 6643, about 111 seconds) and reaches Rim Elm 31 vsyncs early, nearly all of them
`opurud`'s. That beat is open:

| Beat | Retail | Engine | Grounding |
|---|---|---|---|
| `opurud`'s card and narration, before the fly-in | the fly-in's step-`4` frames from vsync `442` | from `414` | capture (frame pacer ring, camera lag) |

`opurud`'s uploading frames run `9, 7, 9, 7` vsyncs on retail and `6, 7, 7, 7` in the port, and
the frames between run `2` where the port's run `4`; the six frames together take `36` vsyncs
on retail and `35` in the port. Their captures read the rows `opdeene` and `opstati` left in
VRAM, which the port's field build keeps
([field frame cost](../subsystems/engine/field-frame-cost.md)). The rest lies in the card's
typing: retail's card frames drop to step `2` for seven frames in its middle and the port's stay
at `3`.

Either way the offset carries into Rim Elm, where the hand's presses for the name entry reach
retail before or after its prompt, and the two runs part there.

## The card-load run

The `rikuroa` run loads the card's first save, in Mt. Rikuroa, and the hand opens the pause menu
almost at once to dress the party, then climbs. The `rand()` draws agree for the first 1237
ticks: the first frame's 79, the field's frames, the frame after the menu's spawn, and the climb
after the menu closes, on the same vsyncs on both sides.

| Tick | What parts | Grounding |
|---|---|---|
| 88 | Both run one more field frame after the pass that spawns the menu (its 79 draws) and leave the field on the same vsync; retail's mode word reads `CARD INIT` (`0x16`) for 11 vsyncs before `0x17`, where the engine's mode seat goes straight to `0x17` | capture (`0x8007B83C`, draw counts) |
| 274 | Both close the menu; retail's field returns a vsync ahead of the engine's. The closed menu's session holds the player's engaged bit through its lifting ramp and a teardown frame (`30` vsyncs on retail), so the hand's next press opens nothing on either side | capture (the engaged bit), disassembly (`FUN_801ED308` phase 4) |
| 1237 | The draws part by 27 on the climb, and the runs part for good at the first fight, which starts 139 vsyncs apart | capture (draw counts, mode) |

Both sides' field frames up to and around the menu are described in
[the pause menu's frame after the spawn and hold after the close](../subsystems/field-menu/pause-and-status.md#the-frame-after-the-spawn-and-the-hold-after-the-close).
The camera never lags more than 8 vsyncs on the changes the two sides share; after the fights
part there are none to pair.

The set-flag count agrees from the first tick in both starts. The flag the engine's start lacked
was `0x16`, the MAN installer's "first scene since boot" mark, which a cold-booted New Game holds
in `opdeene` and a card load in the save's scene. The card load's first tick still reads one flag
more on the engine (124 against 123): its digest line is sampled before the entry script's install
pass, which retail runs in game mode `2` and which clears `rikuroa`'s region selector bit `0x1A4`
that the save carries. From the next tick the counts agree; the bit comes back on vsync `4` on
retail and tick `6` on the engine.

## Becoming a gate

`--check` compares the summary with the committed baseline and fails when `lockstep` or
`camera_within` falls below its row. The baseline holds anchor-relative vsync counts only.
A run needs the disc, the save library and about eight minutes of emulator time a stretch, so it
is a report-only instrument for now, like the [walk film](walk-film.md).

See also [`gate-replay.md`](gate-replay.md), [`full-game-ladder.md`](full-game-ladder.md),
[`pcsx-redux-automation.md`](pcsx-redux-automation.md).

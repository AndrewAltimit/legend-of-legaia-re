# Retail comparison corpus

This check compares the engine with a library of save states from the original game
(*retail*). For each state, the engine is put in the same situation and left to
settle. Then its frame and its values are scored against retail's, per
state and per *channel* (one compared aspect, such as the camera or the music). The
scores are compared with a baseline, and none of them may fall.

Other checks test one mechanism exactly (`field_camera_zone_oracle`,
`retail_frame_oracles`, `vram-oracle`, `audio-trace`). This one covers the whole port
at every captured moment, and lists the states with the lowest scores first.

No emulator runs during the comparison. A save state's RAM holds every value that is
compared, and its VRAM holds the displayed frame, so retail's side is read offline, the
way `mednafen-state vram-dump --display-crop` reads it. The engine's side is a real
session, loaded through the port's own memory-card path and run forward.

## How it works

```mermaid
flowchart LR
    state["library save state"] --> ram["retail RAM: observables"]
    state --> vram["retail VRAM: displayed frame"]
    ram --> seed["seed the engine into the same situation"]
    seed --> settle["tick until settled"]
    settle --> chan["score each channel in 0..1"]
    vram --> chan
    chan --> report["report.md / report.json, worst state first"]
    chan --> ratchet["ratchet against the baseline JSON"]
```

To *seed* a state is to put the engine into the captured situation. A state that
cannot be seeded stays in the report with the reason.

**Limits.** A save state is one frame. A cast (a spell, a summon or a monster's
special) runs for hundreds of vsyncs, so a high image score on a `*_mid_cast` state
says nothing about the order, timing or length of the rest of the cast. On most
summons the captured frame is the white flash, which hides everything under it.
Before treating a cast as matched, record it with the [cast-sequence
oracle](cast-sequence-oracle.md).

## Contents

This page explains what the check measures and how, for a reader new to it.
The detail is on three kinds of page:

- **Reference** for running or changing the check: [running, reading and the
  ratchet](retail-compare/reference.md), [running the corpus in
  parallel](retail-compare/running.md), and the topic pages linked from each
  section below.
- **Topic pages** for each kind of state, the channels and the image channel,
  linked from the sections below.
- **Case notes** for what one state or capture showed: [case
  notes](retail-compare/case-notes.md), and the case-notes section at the end
  of each topic page.

Sections on this page:

- [What a score means](#what-a-score-means)
- [Running it](#running-it), [reading the report](#reading-the-report) and
  [the ratchet](#the-ratchet)
- [The corpus](#the-corpus) and the [values read from retail](#retail-observables)
- [The seeding model](#the-seeding-model), [mid-script states](#mid-script-states),
  [battle states](#battle-states), [menu](#menu-states), [movie](#movie-states)
  and [minigame](#minigame-states) states
- [Channels](#channels), [the image channel](#the-image-channel) and
  [divergence shapes](#divergence-shapes)
- [Case notes](#case-notes)

## What a score means

A state's score is the mean of its channels, each between 0 and 1. A channel at
1 means the engine's value equals retail's within that channel's tolerance at
the captured instant. For the picture, only a frame whose pixels are all
identical to retail's counts as a match.

A state is not free play. A save does not hold everything that happened before
the capture, so the seed copies some of that history from the capture (a
*harness seat*): the phase of an animation, an effect or a palette cycle, the
camera's place in a glide, the random-number seed. Each copied value is listed
with its reason ([list of seats](retail-compare/seeding-timing.md#list-of-seats)).
A high score therefore means that the engine draws the same picture and has the
same values from the same starting point. It does not mean that the engine would
have reached that point on its own. [Films](cast-sequence-oracle.md) cover stretches of
time, and the [full-game ladder](full-game-ladder.md) covers play from New Game.
The spread of the picture scores, worst states first, is described on [score
distribution](score-distribution.md).

## Running it

One driver runs the corpus, writes a report under `captures/retail-compare/`, and
checks or updates the baseline:

```bash
scripts/ci/retail-compare.py --images --filter town01   # one scene, with the picture
scripts/ci/retail-compare.py --all --images --check      # every state, against the baseline
```

A run needs `--filter` or `--all`. The full gate (`full-gate.py`) runs the whole corpus. A filtered run leaves out the states saved on a patched disc unless `--allow-patched` is given ([run guards](lane-guards.md)).

It needs the disc, the extracted tree and the save library, and skips without
them. Every option, the subcommand, the code map and the test that runs the
check are in [running, reading and the
ratchet](retail-compare/reference.md#running-it).

## Reading the report

The report lists every seeded state, lowest score first, with both sides'
values for each channel and the side-by-side frames. The first question for a
low score is whether it comes from the comparison (a seeding gap) or from the
engine. [Reading the report](retail-compare/reference.md#reading-the-report)
gives the order of checks and the trace switches for battle states.

## The ratchet

`scripts/ci/retail-compare-baseline.json` holds every state's channel scores
and frame score, and a disc-gated test fails when any of them falls. States
made on a patched disc are kept in a separate list and do not count as retail
scores. The failure rules, how new scores are accepted and how patched-disc
states are handled are in [the
ratchet](retail-compare/reference.md#the-ratchet).

## The corpus

Every `[[scenarios]]` block in [`scripts/scenarios.toml`](../../scripts/scenarios.toml)
whose `backup_fingerprint` resolves to a file under `saves/library/mednafen/`
or `saves/library/pcsx-redux/` is one corpus state; a backup that several
scenarios name is used once, under the first label. The scenarios with a
`resident_patch` are corpus states too, scored and filed under
`patched_states` ([above](#the-ratchet) for how they are kept apart). Each
state is classed by the game-mode word and the scene label:

| Class | Retail condition | Seeded |
|---|---|---|
| `field` | mode `0x03`, a non-overworld scene, a plausible player pointer | yes |
| `world_map` | mode `0x03` on a kingdom overworld (`mapNN`) | yes |
| `field_init` | mode `0x02`, the scene mid-load | no |
| `battle` | mode `0x14` / `0x15` | yes ([below](#battle-states)) |
| `menu` | mode `0x17` (title, save screens, the pause menu) | the pause-menu screens and the title front end ([below](#menu-states)) |
| `minigame` | mode `0x19` | the slot machine at rest on a door entry ([below](#minigame-states)) |
| `cutscene` | mode `0x1A` / `0x1B` (STR playback) | the movie frame, image only ([below](#movie-states)) |
| `other` | anything else | no |

Unseeded states stay in the report with their reason, so its summary also shows what
the check does not reach. A minigame that retail shows inside a field-run frame (the
casino floor, the dance hall before the song) is a `field` state and is scored as one.

A field state captured between a door's scene change and the destination's
field init is scored as the scene that is running ([names of field
states](retail-compare/reference.md#names-of-field-states)).

## Retail observables

Retail's side is read straight from the state: the scene label and loaded
scene, the game mode, the player's position, the camera, headings, the music
track word, the fog and visible-tile gates, and the `0x1A18`-byte game-state
window that a save copies (party, flags, bag, gold). The frame comes from VRAM
and the display registers. The addresses are in [retail
observables](retail-compare/reference.md#retail-observables).

## The seeding model

A state is seeded in these steps:

1. The save is loaded through the engine's card-load path: story flags, then the
   scene entry, then party, flags, bag and gold.
2. The player is placed on retail's `(X, Z)`.
3. The camera's arrival snap is re-armed from the state's own camera block.
4. The engine is given the frame step that retail was running at.
5. The session runs until it settles.

The *image child*, the `play-window --resume-save` process that renders the engine's
frame, is seeded the same way. A save does not hold everything that happened before the
capture. Some of that history is copied from the capture, and each copied value is
listed with its reason. The rest is a limit of the check.

- [The seeding model](retail-compare/seeding.md) - how a field, overworld or menu state is put back into the engine before anything is scored.
- [Seeding: timing and phase alignment](retail-compare/seeding-timing.md) - the clocks and phases copied from a state's RAM, with the display lag taken off, so that the headless session and the image child score the same moment.

## Mid-script states

A field capture taken while a spawned script record runs is not sampled a
fixed time after the scene entry. The seed reads the record's position from the
actor lists and runs the engine until its own copy is at the same position.

- [Mid-script states](retail-compare/mid-script.md) - field captures taken while a script record runs, and the gate that brings the engine to the same point.

## Battle states

A battle capture has the whole encounter in RAM. The seed starts the same fight
from a running field with the same random stream, places the combatants and the
HUD where the capture has them, and presses buttons until the engine reaches the
capture's action state. Without any one of these steps, a channel would score low
for a reason that is not a port defect.

- [Battle states: entering the fight](retail-compare/battle-seeding.md) - what a battle capture holds, and how the engine enters the same fight on a fixed random stream.
- [Battle states: where the combatants stand](retail-compare/battle-standing.md) - positions, headings, colours and HUD glides copied from the capture.
- [Battle states: pushes, recentres and walks](retail-compare/battle-walks.md) - pushes, recentring, the attacker's walk, turn order, the open arts list and the Mystic Shield.
- [Battle states: effect parts and billboards](retail-compare/battle-effects.md) - effect parts, billboards and fades that depend on earlier passes or random draws.
- [Battle states: clips, hits, shots and rewards](retail-compare/battle-history.md) - clips, landed hits, the previous actor's shot, granted rewards and field script state.
- [Battle states: placing the phase](retail-compare/battle-phase.md) - how the seed decides where in the fight the capture was saved, and the battle-only channels.
- [Battle states: driving to the phase](retail-compare/battle-drive.md) - the presses that play the engine to the moment of the save.
- [Battle states: placing a capture inside a state](retail-compare/battle-drive-capture.md) - the clocks that place a capture inside one action state, captures that need special handling, and the open cases.
- [Battle states: replayed casts and the track word](retail-compare/battle-casts.md) - captures inside a summon, reached by replaying the cast, and the BGM track word in battle.
- [Battle states: aligning an ease-out camera](retail-compare/battle-camera-ease.md) - how the corpus places the battle camera of a capture taken while the camera was still easing.
- [Battle states: ease-out camera cases](retail-compare/battle-camera-ease-cases.md) - the captures behind the ease-out camera rules, by the clock or value that places each one.

## Menu states

A menu capture (mode `0x17`) stores its screen in the menu overlay's sub-screen
word `DAT_801E46A4`. A pause-menu screen is reached with pad input, and a screen
that a script opens is opened the way the script does it. If the word is clear,
the capture is of the title screen.

- [Menu, movie and minigame states](retail-compare/other-states.md) - how menu, movie and minigame captures are seeded and scored.

## Movie states

An STR movie (modes `0x1A` / `0x1B`) has nothing to seed. Only the image channel
is scored, against the movie frame that the stream word names.

- [Menu, movie and minigame states](retail-compare/other-states.md) - how menu, movie and minigame captures are seeded and scored.

## Minigame states

A minigame capture (mode `0x19`) identifies its minigame by the door warp's
sub-id. The seed loads the scene that the player left and takes the same warp.
Only a phase that the warp or a fixed pad sequence reaches can be seeded.

- [Menu, movie and minigame states](retail-compare/other-states.md) - how menu, movie and minigame captures are seeded and scored.

## Channels

Each channel scores in `[0, 1]` and a state's score is the mean of its measured
channels; a distance scores `1` inside a tolerance and falls linearly to `0` at
a cut-off.

- [Channels](retail-compare/channels.md) - every scored channel's rule, including the facing and npcs channels.

## The image channel

The image channel compares the frame retail had on screen with the frame the
engine draws for the same state. For the score to measure accuracy, the two frames
must cover the same rows, follow the same rasteriser rules and show the same
instant. The pages below describe how each of these is arranged.

- [The image channel](retail-compare/image.md) - how retail's displayed frame and the engine's frame are made comparable, and the pixel scores.
- [The displayed frame of a battle drive](retail-compare/displayed-frame.md) - the display-lag retake of a battle drive: which pose, camera and step the image child draws.
- [The displayed frame: evidence in the RAM](retail-compare/displayed-frame-floor.md) - the older table's floor, once-built tables, the striker's heading and stale rings.
- [The displayed frame: casters, strikes and shots](retail-compare/displayed-frame-shots.md) - per-case rules for casters, strikes and camera shots on the displayed frame.

## Divergence shapes

Low scores fall into a small number of kinds, and each kind has a usual cause.
Examples are a frame that matches retail's other framebuffer, an emulator's dither, a
mesh that retail does not draw, script history that a card load undoes, and a
clock that the seed does not replay.

- [Divergence shapes](retail-compare/divergence.md) - the shapes a low score takes and what each indicates, with the framebuffer and ghost cases.
- [Divergence shapes: field scripts, flags and geometry](retail-compare/divergence-field.md) - field divergences from script history, entry flags and wall / floor geometry.
- [Divergence shapes: arrivals, tracks and cutscene captures](retail-compare/divergence-arrival.md) - field divergences from glide timing, arrival focus, held tracks and mid-cutscene captures.

## Case notes

Findings about one state or one capture, such as a field state captured across
a door or a patched-disc capture that records a mod's defect, are on [case
notes](retail-compare/case-notes.md), beside the case notes of each topic page.

## See also

- [capture-coverage](capture-coverage.md) - how much of the disc's content the
  corpus covers: which scenes, monsters, enemy attacks, casts and screens a
  retail state shows, and the ranked worklist of the rest.
- [cast-sequence-oracle](cast-sequence-oracle.md) - one cast recorded on both
  sides and scored frame by frame, paired on the action state machine's
  clock.
- [recomp-differential](recomp-differential.md) - the frame-tagged
  differential against the static recomp.
- [host-drift](host-drift.md) - the three-host parity gates.
- [mednafen-automation](mednafen-automation.md) and
  [pcsx-redux-automation](pcsx-redux-automation.md) - how the library states
  are captured and catalogued.

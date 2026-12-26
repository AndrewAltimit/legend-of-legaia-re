# Full-game ladder

The full-game ladder is a test that measures how far the port gets through the story, from New Game to the credits, and where it stops. It cuts the story into segments between milestones, starts each segment from a retail save taken at that point, and scores how far the engine gets toward the next milestone: does the save load, does the scene's entry script finish, can the story be advanced with the player placed on each door, and can it be advanced with pad input alone.

When a segment stops early, the report names the script instruction that is waiting, the door that refused, the story flag that was never set, and the disc records that set it.

- Test: [`crates/engine-shell/tests/full_game_ladder.rs`](../../crates/engine-shell/tests/full_game_ladder.rs)
- Spine: [`scripts/replays/full_game_spine.toml`](../../scripts/replays/full_game_spine.toml)
- Baseline: [`scripts/replays/full_game_baseline.toml`](../../scripts/replays/full_game_baseline.toml)

```mermaid
flowchart LR
    seed["seed segment i from milestone i's retail save"] --> t1{"lands in the milestone scene?"}
    t1 -->|no| none["tier 0: none"]
    t1 -->|yes| t2{"entry script settles?"}
    t2 -->|no| loads["tier 1: loads"]
    t2 -->|yes| t3{"milestone i+1 reached, player seated on doors?"}
    t3 -->|no| enters["tier 2: enters"]
    t3 -->|yes| t4{"reached again with pad input only?"}
    t4 -->|no| prog["tier 3: progresses"]
    t4 -->|yes| pad["tier 4: pad"]
```

<a id="the-spine"></a>
<a id="the-continuous-run"></a>
<a id="how-to-run"></a>
<a id="how-to-read-a-stall"></a>
<a id="how-the-seated-tier-plays-a-segment"></a>
<a id="how-the-pad-tier-walks"></a>
<a id="how-fights-are-played"></a>
<a id="input-conventions-in-both-passes"></a>
<a id="shortcuts"></a>
<a id="diagnostics"></a>
<a id="solid-npcs"></a>
<a id="what-it-cannot-measure"></a>
<a id="limits"></a>
<a id="route-notes"></a>

## Running it

The test needs the user's disc, the extracted tree and the save library. Without
them it prints `[skip]` and passes.

```bash
LEGAIA_EXTRACTED_DIR=/path/to/extracted \
LEGAIA_SAVES_LIBRARY=/path/to/saves/library \
cargo test -p legaia-engine-shell --profile release-test \
  --test integration full_game_ladder:: -- --nocapture --test-threads 1
```

[How to run](full-game-ladder/running.md) lists the environment variables, and
[how to read a stall](full-game-ladder/stalls.md) explains the output.

## Contents

The topic pages under `docs/tooling/full-game-ladder/`:

| Page | Covers |
|---|---|
| [The spine](full-game-ladder/spine.md) | The main-story milestone sequence and how each milestone is anchored. |
| [The continuous run](full-game-ladder/continuous-run.md) | What a cold New Game run exercises, its budget, the carried-state diff and later starts. |
| [How the continuous hand plays](full-game-ladder/continuous-hand.md) | The continuous hand's choices: chests, MP, aim, bag, running, options and clocks. |
| [Talks and mazes](full-game-ladder/story-gates.md) | Talks that depend on other scenes or on where the player stands, switches and doors, and the `korb3` maze. |
| [Errands, bosses and rests](full-game-ladder/story-waits.md) | Required errands, arriving at a boss, inns and beds that stop working, closed shops. |
| [How to run](full-game-ladder/running.md) | The commands and switches, the seed set, what changes a seed's run and where the time goes. |
| [How to read a stall](full-game-ladder/stalls.md) | Stall lines, unresolved battles, wipes that depend on luck, bosses that the anchor's party cannot beat, lifts. |
| [The seated tier](full-game-ladder/seated-tier.md) | Seated traversal, the beats pass, latches and talk-carried hops. |
| [How the pad tier walks](full-game-ladder/pad-tier.md) | The pad tier's walk planner. |
| [The pad follower and its beats](full-game-ladder/pad-follower.md) | The follower, pad beats, budget and plan memory, overworld diagonals and scene crossings. |
| [How fights are played](full-game-ladder/fights.md) | The fighter's turn, random encounters and tick caps. |
| [Guards and boss reads](full-game-ladder/boss-reads.md) | Guards, boss cadence reads, the races and shield tells. |
| [Duels and heals](full-game-ladder/duels-and-heals.md) | The Delilas duels and how the fighter sizes and spends heals. |
| [Input conventions](full-game-ladder/input.md) | When the hand presses a button and how it answers pickers. |
| [Shortcuts](full-game-ladder/shortcuts.md) | What the hand does without the pad, how it is counted, and when a placement is refused. |
| [Diagnostics and solid NPCs](full-game-ladder/diagnostics.md) | The trace switches and the pad tier's solid NPCs. |
| [What it cannot measure](full-game-ladder/limits.md) | What the ladder's tiers do not prove. |
| [Route notes](full-game-ladder/route-notes.md) | Split parties, pickers and staged fights, Sol Tower and Nivora. |
| [Overworld and dungeon joins](full-game-ladder/route-joins.md) | The overworld and dungeon joins. |

The pages call the test code that decides which buttons to press *the hand*. A scene's script
records are in partitions: `P0[n]` has placed props and doors, `P1[n]` NPC and entry records,
`P2[n]` walk-on and spawned records. A **walk-on band** is a run of tiles that starts a `P2` record when
stepped on. A **story flag** is one bit of the system-flag bank, written
`0x227`. Op `0x3F` is the field VM's scene change.

<a id="how-it-relates-to-the-other-ladders"></a>

## Other ladders

| Instrument | Question |
|---|---|
| [`critical_path_replay`](../../crates/engine-shell/tests/critical_path_replay.rs) | How far a pad run gets along the chapter-1 route, with no seating. |
| `chapter1_frontier_ladder` (parity) | Which chapter-1 scenes load, run their scripts, can be walked and can be left. |
| chapter-2 / chapter-3 / boss spine oracles | Whether the engine goes through the known gates of one story arc in the right order. |
| This ladder | How far each segment of the *whole* story gets from a real save, and how far a New Game gets without help. |

The chapter ladders check their part of the story in more detail. This one covers
the whole story, and a stall here shows where to use the detailed ones.

## Segments and tiers

A single run with the pad cannot cover the whole game, so the ladder is **segmented**: segment
`i` seeds the engine at milestone `i` and measures how far it gets toward
milestone `i + 1`. Segment 0 starts with `BootSession::start_new_game`, a New Game, and not
with a save. Tiers are cumulative:

| # | Tier | Cleared when |
|---|---|---|
| 1 | `loads` | The seeded save lands in its milestone's scene, Field or WorldMap. |
| 2 | `enters` | The entry script finishes: the player gets control, or the script leaves the scene. |
| 3 | `progresses` | The next milestone is reached by **seated** traversal plus the beats pass. |
| 4 | `pad` | The next milestone is reached with pad input only. |

A segment whose seed fails or lands outside its milestone scene, or whose
seated pass panics, scores tier 0, `none`.

Tier 3 and tier 4 are two separate passes over the same route. The seated pass
([below](full-game-ladder/seated-tier.md)) tests doors, scripts, gates and the
scene graph; the pad pass ([below](full-game-ladder/pad-tier.md)) repeats it
from a fresh seed as a player would, which also tests movement.

The **headline** is how many milestones in a row from New Game are reached at `progresses` and
at `pad` - the count of leading segments that each cleared the tier - plus the tier sum over all segments.

## Seeding

The seed goes through the host's own resume path,
`BootSession::resume_save`, so a segment is a load of a real save. The save
import carries everything the SC block holds that a segment depends on: the
whole system-flag bank up to the item array at `0x80085958`, the party count
at `0x80084594` and the roster at `0x80084598`, and the field position
snapshot at `0x80084568` / `0x8008456C`, where the resume seats the party.

The anchor's **Field Move** word (`0x800846CC`, SC `+0x58C`) comes in with
the block's other options words, as retail's card load restores it, so the
ladder's player runs or walks as the anchor's player did. Timed scripts are paced for it:
`jouind`'s switch pair resets unless the second switch is reached within 50
vsyncs of free walk (system script slot `0`, `4C CB 00 FF FF` against
`4E 00 50 32`), which a walking pad hand misses by a few frames.

A **state** anchor taken mid-field has a live position that differs from its
snapshot, so the ladder arms
`SceneHost::set_entry_seat` with the live one. A card save seats from its own
snapshot, as a card load does.

`BootSession::tick` routes the naming prompt's pad edges to
`World::step_name_entry_frame` and drains the per-tick queues, as both play hosts
do, so a headless test that only calls it gets through the opening's op `0x49`.


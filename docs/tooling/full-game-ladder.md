# Full-game ladder

The full-game ladder is a test that asks one question of the port: **from a cold New Game, how far through the whole story - to the ending credits - does the engine get, and where does it stop.** It cuts the story into segments between milestones, starts each segment from a real retail save taken at that point, and scores how far the engine gets toward the next milestone: does the save load, does the scene's entry script finish, can the story be advanced with the player placed on each door, and can it be advanced with pad input alone.

When a segment falls short, the report names the reason one level down - the script instruction that parked, the door gate that refused, the story flag that was never set and the disc records that set it - so a stall points at the next thing to fix.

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

## Contents

The topic pages under `docs/tooling/full-game-ladder/`:

| Page | Covers |
|---|---|
| [The spine](full-game-ladder/spine.md) | The main-story milestone sequence and how each milestone is anchored. |
| [The continuous run](full-game-ladder/continuous-run.md) | What a cold New Game run exercises, its budget, the carried-state diff and later starts. |
| [How the continuous hand plays](full-game-ladder/continuous-hand.md) | The continuous hand's choices: chests, MP, aim, bag, running, options and clocks. |
| [Talks and mazes](full-game-ladder/story-gates.md) | Talks the story reaches from elsewhere and a maze of stones and closers. |
| [Errands, bosses and rests](full-game-ladder/story-waits.md) | An errand the story waits on, arriving at a boss, a rest that stops resting, a closed counter. |
| [How to run](full-game-ladder/running.md) | The commands, the seed set, what re-deals a seed and where the time goes. |
| [How to read a stall](full-game-ladder/stalls.md) | Reading a stall: unresolved battles, pad wipes, bosses the anchor cannot outlast, lifts. |
| [The seated tier](full-game-ladder/seated-tier.md) | Seated traversal, the beats pass, latches and talk-carried hops. |
| [How the pad tier walks](full-game-ladder/pad-tier.md) | The pad tier's walk planner. |
| [The pad follower and its beats](full-game-ladder/pad-follower.md) | The follower, pad beats, budget and plan memory, overworld diagonals and scene crossings. |
| [How fights are played](full-game-ladder/fights.md) | The fighter's turn, random encounters and tick caps. |
| [Guards and boss reads](full-game-ladder/boss-reads.md) | Guards, boss cadence reads, the races and shield tells. |
| [Duels and heals](full-game-ladder/duels-and-heals.md) | The Delilas duels and how the fighter sizes and spends heals. |
| [Input conventions](full-game-ladder/input.md) | The input conventions both passes keep. |
| [Shortcuts](full-game-ladder/shortcuts.md) | The shortcuts the ladder takes and why each is safe. |
| [Diagnostics and solid NPCs](full-game-ladder/diagnostics.md) | The trace switches and the pad tier's solid NPCs. |
| [What it cannot measure](full-game-ladder/limits.md) | What the ladder's tiers do not prove. |
| [Route notes](full-game-ladder/route-notes.md) | Split parties, pickers and staged fights, Sol Tower and Nivora. |
| [Overworld and dungeon joins](full-game-ladder/route-joins.md) | The overworld and dungeon joins. |

Terms used throughout: a scene's script records live in **partitions**, written `P0[n]` (placed props and doors), `P1[n]` (NPC and entry records) and `P2[n]` (walk-on and spawned records). A **walk-on band** is a run of tiles that starts a `P2` record when stepped on. A **story flag** is one bit of the system-flag bank, written `0x227`. Op `0x3F` is the field VM's scene change.

## How it relates to the other ladders

| Instrument | Question |
|---|---|
| [`critical_path_replay`](../../crates/engine-shell/tests/critical_path_replay.rs) | How far a pad run gets along the chapter-1 route, with no seating. |
| `chapter1_frontier_ladder` (parity) | Which chapter-1 scenes load, script, walk and leave - breadth. |
| chapter-2 / chapter-3 / boss spine oracles | Whether the pinned gates of one arc sequence through the engine. |
| **this ladder** | How far each stretch of the **whole** story gets from a real save there, and how far a cold New Game gets without help. |

The chapter ladders are deeper where they reach; this one is shallow and
wide. A stall here names where to point the deep instruments.

## The spine

- [Full-game ladder: the spine](full-game-ladder/spine.md) - the main-story milestone sequence and how each milestone is anchored.

## Segments and tiers

One pad run cannot cross the game, so the ladder is **segmented**: segment `i`
seeds the engine at milestone `i` and asks how far it gets toward milestone
`i + 1`. Segment 0 is seeded by `BootSession::start_new_game` - the cold
opening, not a save. Tiers are cumulative:

| # | Tier | Cleared when |
|---|---|---|
| 1 | `loads` | The seeded save lands in its milestone's scene, Field or WorldMap. |
| 2 | `enters` | The entry script settles: the pad comes back, or the script leaves the scene itself. |
| 3 | `progresses` | The next milestone is reached by **seated** traversal plus the beats pass. |
| 4 | `pad` | The next milestone is reached with pad input only. |

A segment whose seed fails or lands outside its milestone scene, or whose
seated pass panics, scores tier 0, `none`.

Tier 3 and tier 4 are two separate passes over the same route. The seated pass ([below](#how-the-seated-tier-plays-a-segment)) proves doors, scripts, gates and the scene graph; the pad pass ([below](#how-the-pad-tier-walks)) repeats it from a fresh seed as a player would, and is the locomotion claim.

The **headline** is how many milestones a cold New Game reaches contiguously
at `progresses` and at `pad` - the count of leading segments that each cleared
the tier - plus the tier sum over all segments.

## The continuous run

- [Full-game ladder: the continuous run](full-game-ladder/continuous-run.md) - what a cold New Game run exercises, its budget, the carried-state diff and later starts.
- [Full-game ladder: how the continuous hand plays](full-game-ladder/continuous-hand.md) - the continuous hand's choices: chests, MP, aim, bag, running, options and clocks.
- [Full-game ladder: talks and mazes](full-game-ladder/story-gates.md) - talks the story reaches from elsewhere and a maze of stones and closers.
- [Full-game ladder: errands, bosses and rests](full-game-ladder/story-waits.md) - an errand the story waits on, arriving at a boss, a rest that stops resting, a closed counter.

## How to run

- [Full-game ladder: how to run](full-game-ladder/running.md) - the commands, the seed set, what re-deals a seed and where the time goes.

## How to read a stall

- [Full-game ladder: how to read a stall](full-game-ladder/stalls.md) - reading a stall: unresolved battles, pad wipes, bosses the anchor cannot outlast, lifts.

## Seeding

The seed goes through the host's own resume path,
`BootSession::resume_save`, so a segment is a load of a real save. The save
import carries everything the SC block holds that a segment depends on: the
whole system-flag bank up to the item array at `0x80085958`, the party count
at `0x80084594` and the roster at `0x80084598`, and the field position
snapshot at `0x80084568` / `0x8008456C`, where the resume seats the party.

The anchor's **Field Move** word (`0x800846CC`, SC `+0x58C`) comes in with
the block's other options words, as retail's card load restores it, so the
ladder's player runs or walks as the anchor's player did. Timed scripts are paced for it -
`jouind`'s switch pair resets unless the second switch is reached within 50
vsyncs of free walk (system script slot `0`, `4C CB 00 FF FF` against
`4E 00 50 32`), which a walking pad hand misses by a few frames.

The other thing the ladder adds is for a **state** anchor taken mid-field: its
live position is not the snapshot, so the ladder arms
`SceneHost::set_entry_seat` with the live one. A card save seats from its own
snapshot, as a card load does.

`BootSession::tick` routes the naming prompt's pad edges to
`World::step_name_entry_frame` and drains the per-tick queues, as both play hosts
do, so a headless driver that only ticks crosses the opening's op `0x49`.

## How the seated tier plays a segment

- [Full-game ladder: the seated tier](full-game-ladder/seated-tier.md) - seated traversal, the beats pass, latches and talk-carried hops.

## How the pad tier walks

- [Full-game ladder: how the pad tier walks](full-game-ladder/pad-tier.md) - the pad tier's walk planner.
- [Full-game ladder: the pad follower and its beats](full-game-ladder/pad-follower.md) - the follower, pad beats, budget and plan memory, overworld diagonals and scene crossings.

## How fights are played

- [Full-game ladder: how fights are played](full-game-ladder/fights.md) - the fighter's turn, random encounters and tick caps.
- [Full-game ladder: guards and boss reads](full-game-ladder/boss-reads.md) - guards, boss cadence reads, the races and shield tells.
- [Full-game ladder: duels and heals](full-game-ladder/duels-and-heals.md) - the Delilas duels and how the fighter sizes and spends heals.

## Input conventions in both passes

- [Full-game ladder: input conventions](full-game-ladder/input.md) - the input conventions both passes keep.

## Shortcuts

- [Full-game ladder: shortcuts](full-game-ladder/shortcuts.md) - the shortcuts the ladder takes and why each is safe.

## Diagnostics

- [Full-game ladder: diagnostics and solid NPCs](full-game-ladder/diagnostics.md) - the trace switches and the pad tier's solid NPCs.

## Solid NPCs

- [Full-game ladder: diagnostics and solid NPCs](full-game-ladder/diagnostics.md) - the trace switches and the pad tier's solid NPCs.

## What it cannot measure

- [Full-game ladder: what it cannot measure](full-game-ladder/limits.md) - what the ladder's tiers do not prove.

## Route notes

- [Full-game ladder: route notes](full-game-ladder/route-notes.md) - split parties, pickers and staged fights, Sol Tower and Nivora.
- [Full-game ladder: overworld and dungeon joins](full-game-ladder/route-joins.md) - the overworld and dungeon joins.


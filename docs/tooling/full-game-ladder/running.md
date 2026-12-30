# Full-game ladder: how to run

Part of [the full-game ladder](../full-game-ladder.md): the commands and switches, how repeat runs
differ, and where the time goes.

The test has three parts. Part A prints story data from the disc, part B plays each segment from
its retail save, and part C is the [continuous run](continuous-run.md) from New Game.

## Commands

The extracted tree and the save library default to `extracted/` and `saves/library/` under the
repo root. They are only in the main checkout, so in a worktree name their paths:

```bash
LEGAIA_EXTRACTED_DIR=/path/to/extracted \
LEGAIA_SAVES_LIBRARY=/path/to/saves/library \
cargo test -p legaia-engine-shell --profile release-test \
  --test integration full_game_ladder:: -- --nocapture --test-threads 1
```

`LEGAIA_DISC_BIN` must be set; without it, or without either tree, both parts print `[skip]` and pass. `LEGAIA_SCUS` defaults to the extracted tree's `SCUS_942.54`.

### Selecting what runs

These variables change what is measured. A run with any of those marked "probe" is not the
measured configuration, and one marked "no baseline" does not assert the baseline.

| Variable | Effect |
|---|---|
| `LEGAIA_FGL_ONLY=<id>,...` | Runs only the segments ending at those milestones. No baseline |
| `LEGAIA_FGL_NO_PAD=1` | Skips the pad tier |
| `LEGAIA_FGL_RNG_SEED=<u32>` | Re-seeds the world rand stream once a pad segment is seeded. Part C takes it at its New Game (or the checkpoint that it resumes), mixes it into each wipe reload, and asserts the baseline's `[continuous_seeds]` row `seed_<n>` when it has one ([the seed set](#the-seed-set)) |
| `LEGAIA_FGL_SEATED_RNG_SEED=<u32>` | The same for the seated pass, to check a seated boss fight across streams |
| `LEGAIA_FGL_PIN_RETAIL=1` | Pins every fidelity toggle to retail's value (`WorldToggles::pin_retail`) in each session, so that both parts measure the retail-faithful mode. The only gameplay difference from the defaults is the ledge-hop landing guard, off; the rest is presentation |
| `LEGAIA_FGL_EDGE_PROBES=0` | Probe. Tests the hand's step at the player's centre alone and not with the three-probe wall footprint that both play hosts walk with ([the hand's wall test](limits.md#the-hands-wall-test)). The centre test can walk a line that no player can |
| `LEGAIA_FGL_SOLID_NPCS=0` | Probe. Disarms `npcs.solid`, so the pad tier walks through NPC bodies ([solid NPCs](diagnostics.md#solid-npcs)) |
| `LEGAIA_FGL_EXTRACTED_DIR=<dir>` | Probe. Plays another disc's `legaia-extract` tree, such as a [PAL disc's](../../reference/pal-builds.md#supported-features). The anchors and the tables that the test itself reads stay the USA disc's |
| `LEGAIA_FGL_SKIP_OPENING=1` | Presses through the opening; the gate takes the intro hand-off on the first Cross, in place of the hosts' held Select ([input conventions](input.md)) |
| `LEGAIA_FGL_RETAIL_DECODE=1` | Walks retail's quantised direction decode and not the hosts' default precise movement ([shortcuts](shortcuts.md)) |
| `LEGAIA_FGL_LEAD_IN_HEAL=0` | Leaves out the heal before the walk to a boss door ([arriving at a boss](continuous-run.md#a-milestone-reached-with-a-fight-committed)) |
| `LEGAIA_FGL_PAD_PROPS=0` | Probe. Places the player beside each examined and touched prop and on each box talk's tile, as the seated tier does ([shortcuts](shortcuts.md)) |
| `LEGAIA_FGL_PLACE_UNWALKABLE=1` | Probe, with no ratchet. Places the props whose seat walks a script carried off, instead of refusing them ([shortcuts](shortcuts.md)) |
| `LEGAIA_FGL_NO_SHORTCUTS=1` | Refuses every fallback placement that the pad hand would make, so the run is played on the pad alone ([shortcuts](shortcuts.md)) |

### Part of the continuous run

| Variable | Effect |
|---|---|
| `LEGAIA_FGL_CONTINUOUS_FROM=<id>` | Starts part C at that milestone, seeded once from its retail anchor and never again. No baseline. It tests a later stretch's carried state; the party at the start is retail's, so it is not the continuous score |
| `LEGAIA_FGL_CHECKPOINT_DIR=<dir>` | Part C keeps the engine's own save at each milestone in that directory (`<id>.lgsf`, naming its scene in the resume trailer, so `legaia-engine`'s `--resume-save` lands there without `--scene`; the rand stream and learned exchange rate beside it). The saves hold disc-derived state: keep the directory under `target/` |
| `LEGAIA_FGL_CONTINUOUS_RESUME=<id>` | Starts part C at that milestone from the save that an earlier run kept there. No baseline. The party is the run's own; the picker rotation and the shopping memory start fresh, so confirm a stall on the full run |
| `LEGAIA_FGL_CONTINUOUS_UNTIL=<id>` | Ends part C once it reaches that milestone. No baseline. With `LEGAIA_FGL_CONTINUOUS_RESUME` and a spread of `LEGAIA_FGL_RNG_SEED` values it shows how often one stretch clears |
| `LEGAIA_FGL_SHORTCUT_SITES=1` | Prints each shortcut's tally by the line of the hand that took it (`[shortcut-site]`), and each placement, refused placement and teleport back with its scene, its seats and why the walk to each fell short (`[placed]`, `[refused]`, `[restore]`) |
| `LEGAIA_FGL_WATCH_FLAGS=0x403,...` | Prints each flip of those system flags, with scene, frame and the pad holder's park site |

The trace and debug switches are under [Diagnostics](diagnostics.md#diagnostics).

### Baseline

The ratchet asserts that every per-segment tier, both headline counts and the tier sum are `>=`
the baseline. Raise the baseline in a reviewed edit from the block that the run prints. Never
lower it to make a failing run pass.

## The seed set

The random stream decides every encounter and boss turn, so a change that shifts one draw changes
all later fights, and one stream's part C score can depend on a fight that the hand won by luck.
`[continuous_seeds]` in the baseline records the score on other streams, one row per
`LEGAIA_FGL_RNG_SEED` value. A run on such a seed asserts its own row `>=` (a seed with no row
falls back to `[continuous] reached`). Each run is a full New Game, so the set is run one seed at
a time:

```bash
for s in $(seq 3 16); do
  LEGAIA_FGL_RNG_SEED=$s cargo test -p legaia-engine-shell --profile release-test \
    --test integration full_game_ladder::continuous:: -- --nocapture --test-threads 1
done
```

The set depends most on Zora (`taiku`), where the fighter has to guard against Stone ([the boss
section](stalls.md#a-boss-the-anchors-party-cannot-outlast)). Cort takes another attempt only when
Cort wipes the party.

<a id="what-re-deals-a-seed"></a>

## What changes a seed's run

For one binary, the run depends only on the random seed and the pad. Each
`[run N]` line ends on the session's frame and the world rand state on arrival
(`frame 14337 rng 798B2BDE`). Two runs that print the same pair at a milestone played identically
up to it. To find where two runs part, compare their `[run N]` lines: the first milestone whose
pair differs bounds the stretch, and `LEGAIA_FGL_TRACE=1` on that stretch finds the frame.

| Change | Effect on the run |
|---|---|
| Code that only moves: a dead function, a codegen change inside `World::next_rand`, an unrelated crate's new call, the hand's line numbers | none. Such builds play seeds 5 and 16 to the credits with every line of the stripped trace identical |
| The trace switches, or part C sharing the process with part B on other test threads | none |
| An effect's draws, or the length of a battle frame | every later encounter changes. Retail has one `rand()` stream for every caller, the battle presentation and the camera among them, and the engine keeps it one stream, so the same happens on the console |
| One press of the hand, moved by one frame | the same |
| A timing model. The default toggles play PCSX-Redux's CD timing in field and battle | pricing a voiced field frame under the clip's CD stop watch (`WorldToggles::field_frame_span_law`) changes every stream from its first voiced field beat (`mist_rim_elm` to `hunters_spring`); a console's battle CD timing changes it from the first voiced art of the Tetsu spar |

### Determinism test

`full_game_ladder::continuous::the_opening_deals_alike_in_two_processes` plays the opening
stretches (New Game to Drake Castle) in two processes of one binary side by side and asserts the
same pair at every milestone. Each process draws its own `HashMap` keys and addresses and the two
contend for the cores, so a path that followed hash order, an address, the clock or a thread's
timing fails it. It needs the disc, like the rest of the ladder.

The hand must not depend on the iteration order of a std `HashMap` or `HashSet`, which
`RandomState` makes random in each process. `World::npcs.positions` is such a map, so the hand sorts every
slot list that it takes from it. `town0d`, for example, has three talks that lead to `jou`
(P1[1..=3]), and the order in which `talk_hop` walks them moves every frame number after them, in
a run that still reaches every milestone.

If a trace differs between runs of one binary, pin the keys first: preload a `getrandom` that
returns a fixed stream. If two pinned runs match and runs under two pins differ, the keys are the
cause. Time, threads and heap addresses stay live under a pin.

<a id="what-the-time-goes-to"></a>

## Where the time goes

In part C most of the time is the engine's tick. Its two largest parts are the count of what a
battle frame links, which prices the battle's frames, and the price of a field frame. Both keep
their results while the inputs are unchanged: an object's count is reused while its pose and the
camera are the same, a model's price likewise, and the ground's totals while the camera and the
floor heights are the same. The pad tier's path search is about a tenth. Five measures keep it
cheap, and none of them can change a route:

- A search whose inputs have all been seen is answered from a memo: the walls, the blockers, the
  doors, the pads and their clock phases, the avoid set, the start and the goal hash to a key, and
  the route comes back with the press waypoints that it recorded. Most calls are a walk asking
  again from where it stands.
- The walls of the last four grids are kept, with the number of steps to rest from each cell. A door
  or a flag that switches a wall back and forth does not build the table again.
- The frontier is one small heap per `f` value, popping in exactly `(f, g, x, z)` order.
- The per-cell table keeps a cell's stamp, parent and cost together, so a probe touches one cache line.
- A coarse grid answers the actor-box and door probes for a cell with nothing near it, which is almost every cell.

[`build-and-test-speed.md`](../build-and-test-speed.md) has the profiles and explains how a
speed-up is proved: with the wall-clock fields stripped, the trace of part C, and of part B, must
be byte-identical across runs of one binary on one stream.

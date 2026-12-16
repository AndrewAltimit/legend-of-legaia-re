# Full-game ladder: how to run

Part of [the full-game ladder](../full-game-ladder.md): the commands, the seed set, what re-deals a seed and where the time goes.

The extracted tree and the save library default to `extracted/` and `saves/library/` under the repo root. They live only in the main checkout, so a worktree points at them:

```bash
LEGAIA_EXTRACTED_DIR=/path/to/extracted \
LEGAIA_SAVES_LIBRARY=/path/to/saves/library \
cargo test -p legaia-engine-shell --profile release-test \
  --test integration full_game_ladder:: -- --nocapture --test-threads 1
```

`LEGAIA_DISC_BIN` must be set; without it, or without either tree, both parts print `[skip]` and pass. `LEGAIA_SCUS` defaults to the extracted tree's `SCUS_942.54`.

| Variable | Effect |
|---|---|
| `LEGAIA_FGL_ONLY=<id>,...` | Runs only the segments ending at those milestones, and does not assert the baseline. |
| `LEGAIA_FGL_NO_PAD=1` | Skips the pad tier. |
| `LEGAIA_FGL_RNG_SEED=<u32>` | Re-seeds the world rand stream once a pad segment is seeded, dealing it another hand. Part C takes it at its New Game (or the checkpoint it resumes) and mixes it into each wipe reload, and asserts the baseline's `[continuous_seeds]` row `seed_<n>` when it has one (see [the seed set](#the-seed-set)). |
| `LEGAIA_FGL_SEATED_RNG_SEED=<u32>` | The same for the seated pass - how a seated boss fight is checked across streams. |
| `LEGAIA_FGL_PIN_RETAIL=1` | Pins every fidelity toggle to retail's value (`WorldToggles::pin_retail`) in each session the ladder opens, so both parts measure the retail-faithful mode. The gameplay difference from the defaults is the ledge-hop landing guard, off; the rest is presentation. |
| `LEGAIA_FGL_EDGE_PROBES=0` | Tests the hand's step at the player's centre alone instead of the three-probe wall footprint both play hosts walk with, which is the default ([the hand's wall test](limits.md#the-hands-wall-test)). The centre test can walk a line no player can, so a run with it is a probe and not the measured configuration. |
| `LEGAIA_FGL_SOLID_NPCS=0` | Disarms `npcs.solid` in each session the ladder opens, so the pad tier walks through NPC bodies. The default arms it, as both play hosts do ([solid NPCs](diagnostics.md#solid-npcs)); a run with it off is a probe and no longer the measured configuration. |
| `LEGAIA_FGL_CONTINUOUS_FROM=<id>` | Starts part C at that milestone, seeded once from its retail anchor and never again, and does not assert the baseline. A probe for a later stretch's carried state; the party it sets out with is retail's, so it is not the continuous score. |
| `LEGAIA_FGL_CHECKPOINT_DIR=<dir>` | Part C keeps the engine's own save at each milestone it reaches in that directory (`<id>.lgsf`, naming its scene in the resume trailer, so `legaia-engine`'s `--resume-save` lands there without `--scene`; the rand stream and learned exchange rate beside it). The saves hold disc-derived state: keep the directory under `target/`. |
| `LEGAIA_FGL_CONTINUOUS_RESUME=<id>` | Starts part C at that milestone from the save an earlier run kept there, and does not assert the baseline. The party is the run's own; the picker rotation and the shopping memory start fresh, so a stall it shows is confirmed on the full run. |
| `LEGAIA_FGL_PAD_PROPS=0` | Places the player beside each examined and touched prop and on each box talk's tile, as the seated tier does, instead of walking there: the placed mode, a probe ([shortcuts](shortcuts.md)). |
| `LEGAIA_FGL_SHORTCUT_SITES=1` | Part C prints each shortcut's tally by the line of the hand that took it (`[shortcut-site]`), and each placement, refused placement and teleport back with its scene, its seats and why the walk to each fell short (`[placed]`, `[refused]`, `[restore]`). |
| `LEGAIA_FGL_PLACE_UNWALKABLE=1` | Places the props whose seat walks a script carried off, instead of refusing them ([shortcuts](shortcuts.md)): a probe, which keeps no ratchet. |
| `LEGAIA_FGL_NO_SHORTCUTS=1` | Refuses every fallback placement the pad hand would make ([shortcuts](shortcuts.md)): the run is played on the pad alone. |
| `LEGAIA_FGL_SKIP_OPENING=1` | Presses through the opening; the gate takes the intro hand-off on the first Cross, standing in for the hosts' held Select ([input conventions](input.md)). |
| `LEGAIA_FGL_RETAIL_DECODE=1` | Walks retail's quantised direction decode rather than the hosts' default precise movement ([shortcuts](shortcuts.md)). |
| `LEGAIA_FGL_WATCH_FLAGS=0x403,...` | Prints each flip of those system flags, with scene, frame and the pad holder's park site. |
| `LEGAIA_FGL_LEAD_IN_HEAL=0` | Leaves out the heal before the walk to a boss door ([arriving at a boss](continuous-run.md#a-milestone-reached-with-a-fight-committed)). |
| `LEGAIA_FGL_CONTINUOUS_UNTIL=<id>` | Ends part C once it reaches that milestone, and does not assert the baseline: with `LEGAIA_FGL_CONTINUOUS_RESUME` and a spread of `LEGAIA_FGL_RNG_SEED` values, how often one stretch clears. |

## The seed set

One stream's part C score can rest on a fight the hand only won by the
deal: a change that shifts one draw re-deals every later encounter and boss
turn. `[continuous_seeds]` in the baseline records the score on other
streams, one row per `LEGAIA_FGL_RNG_SEED` value, and a dealt run asserts
its own row `>=` (a seed with no row falls back to `[continuous] reached`).
Each run is a full New Game, so the set is run one
seed at a time:

```bash
for s in $(seq 3 16); do
  LEGAIA_FGL_RNG_SEED=$s cargo test -p legaia-engine-shell --profile release-test \
    --test integration full_game_ladder::continuous:: -- --nocapture --test-threads 1
done
```

Zora (`taiku`) is where the set was fragile: seed 5 stopped there at 26
before the fighter learned to guard against Stone
([the boss section](stalls.md#a-boss-the-anchors-party-cannot-outlast)). Cort takes a
attempt of its own only when Cort wipes the party, as the Cort notes above
describe; the switch to Run at `jouind`'s switch pair is not one.

## What re-deals a seed

The deal is a function of the stream's seed, the pad and what the code means, and of nothing else. Each `[run N]` line ends on the deal so far, the session's frame and the world rand state on arrival (`frame 14337 rng 798B2BDE`): two runs that print the same pair at a milestone played the same hand to it.

- Code that only moves does not re-deal. Builds that differ by a dead function,
  a codegen change inside `World::next_rand`, an unrelated crate's new call, or
  the hand's line numbers play seeds 5 and 16 to the credits with every line of
  the stripped trace identical. So do runs of one binary under the trace
  switches, with no trace at all, and with part C sharing the process with part
  B on other test threads.
- A change that re-deals moved a frame or a draw. Retail has one `rand()` stream
  for every caller, the battle presentation's and the camera's among them, and
  the engine keeps it one stream, so a retail-faithful change to an effect's
  draws or a battle frame's length re-deals every encounter after it, as it
  would on the console. A hand change that moves one press by one frame does the
  same. Diff the two runs' `[run N]` lines: the first milestone whose pair
  differs bounds the stretch, and `LEGAIA_FGL_TRACE=1` on that stretch finds the
  frame.
- A timing model re-deals too. A run on the engine's default toggles plays
  PCSX-Redux's CD timing in field and battle alike, so pricing a voiced field
  frame under the clip's CD stop watch (`WorldToggles::field_frame_span_law`)
  re-deals every stream from its first voiced field beat (`mist_rim_elm` to
  `hunters_spring`), and a console's battle CD timing re-deals it from the Tetsu
  spar's first voiced art.
- **The guard.** `full_game_ladder::continuous::the_opening_deals_alike_in_two_processes` plays the opening stretches (New Game to Drake Castle) in two processes of one binary side by side and asserts the same pair at every milestone. Each process draws its own `HashMap` keys and addresses and the two contend for the cores, so a path that followed hash order, an address, the clock or a thread's timing fails it. It needs the disc, like the rest of the ladder.

The ratchet asserts every per-segment tier, both headline counts and the tier sum `>=` the baseline. Raise the baseline in a reviewed edit from the block the run prints; never lower it to make a red run green. The trace and debug switches are under [Diagnostics](diagnostics.md#diagnostics).

## What the time goes to

Over part C the largest share is the pad tier's path search; the engine's tick comes second, most of that in battles, and LZS decoding of the party's and monsters' battle files third. The search is kept cheap in four ways, none of which can change a route:

- A search whose inputs have all been seen is answered from a memo: the walls, the blockers, the doors, the pads and their clock phases, the avoid set, the start and the goal hash to a key, and the route comes back with the press waypoints it recorded. A walk re-asking from where it stands is most of the calls.
- The frontier is one small heap per `f` value, popping in exactly `(f, g, x, z)` order.
- The per-cell table keeps a cell's stamp, parent and cost together, so a probe touches one cache line.
- A coarse grid answers the actor-box and door probes for a cell with nothing near it, which is almost every cell.

Profiles and how a speedup is proved: [`build-and-test-speed.md`](../build-and-test-speed.md). The route is what stays fixed: with the wall-clock fields stripped, the trace of part C, and of part B, is byte-identical across runs of one binary on one stream.

That holds because nothing the hand does may follow a std `HashMap` or `HashSet`'s iteration order, which `RandomState` draws per process. `World::npcs.positions` is such a map, so the hand sorts every slot list it takes from it. The trap is real: `town0d` has three talks that lead to `jou` (P1[1..=3]), and the order `talk_hop` walks them moves every frame number after them, in a run that still reaches every milestone. A trace that moves between runs of one binary is checked first by pinning the keys: preload a `getrandom` that returns a fixed stream. If two pinned runs match and two pins differ, the keys are the cause; the time, threads and heap addresses that stay live under a pin are not.

# Running the corpus

Part of the [retail comparison corpus](../retail-compare.md): running states in parallel, reusing cached results, and finding which seeded value moves a frame.

## Parallel states and the result cache

### Parallel runs

Each state has its own engine session and its own image child process, so states run
in parallel on worker threads. `--jobs` sets the number. The default is half the cores,
up to 8, from the driver, and 1 from the subcommand. Most of a child's wall clock is
the start of the Vulkan driver and the scene load, so the run scales to about a dozen
children. The disc-gated ratchet test reads `LEGAIA_RC_JOBS`.

`report.json` is the same at any count:

- reports come back in corpus order
- the files a state writes are named for its label
- states that share a label run one after the other
- the resident-disc extraction takes a lock

`timings.json` beside the report has the time each state took, and `--progress`
prints it as states finish.

The child windows overlap on the display. This has no effect on the result, because
the capture is an offscreen draw and the tick lock sets the pace. A child runs with
`LEGAIA_CAPTURE_NO_PRESENT=1`, so its window stays blank: the frames before the
capture build the same scene description but skip the window draw, since the capture
and the recorder each draw their own frame from that description and no later
frame samples what `Renderer::render` drew. Those frames still draw
for a cast module on the battle band, because its wash frames build on the frames
before them. To watch a kept child by hand, drop the variable from its `.cmd.sh`.

### The result cache

The cache holds one state's report and side-by-side PNG. Its key is a hash of
everything the result depends on
([`retail_compare_cache.rs`](../../../crates/parity/src/retail_compare_cache.rs)):
the binary's bytes, the disc, the state file and the displayed-frame sidecar beside
it, its memory card, its manifest row, the frame mode, the graphics driver's and the
kernel's version, and every `LEGAIA_*` / `WGPU_*` variable.

- A rebuild after an engine change produces a different binary, so no old entry matches. A
  rebuild after a change to tests, scripts or documents produces the same bytes, and every
  entry still matches.
- The cache also helps when re-running a wider `--filter`, resuming an interrupted run, or
  looking at a report again.
- A state whose image child or seed failed is not stored.
- The newest three generations are kept.

`--bless` and a `--smoke` run's own frames always measure, and so does `--check` unless
`--reuse` is given with it:

```bash
scripts/ci/retail-compare.py --all --images --check --reuse   # a check between two merges
```

The run prints how many states it reused. The full gate never passes `--reuse`.
`--reuse` does not go with `--looks`, because the cache holds no smoke-tier pictures.
The accuracy run that a smoke run compares against may reuse the cache. Use `--fresh`
to measure again, for instance to see whether a score is repeatable.

## Probing the image child's seat

Three variables show what a battle state passes to its `play-window` child:

| Variable | Effect |
|---|---|
| `LEGAIA_RC_CHILD_ENV=1` | Prints the seat variables (a field or overworld state's child prints its own) |
| `LEGAIA_RC_CHILD_CMD=1` | Prints the whole command line, enough to run the child by hand from its work directory |
| `LEGAIA_RC_ENV_OVERRIDE="K=V;K=V"` | Replaces seat variables after the seat is computed. An empty value removes one |

Override entries are split on newlines, and on a `;` only where an assignment
(`NAME=`) follows it, so a value that contains a `;`-joined list
(`LEGAIA_SEAT_DANCE_PROPS`) is not split. The override does not affect normal
runs, because the cache keys on every
`LEGAIA_*` variable.

Run one value at several settings under `--fresh --filter =<label>` to see which seat
changes the frame, before changing any code. The rule that walks the camera back in the
Done state ([ease-out cameras](battle-camera-ease.md)) was found by sweeping the displayed
yaw this way.

### Frame timing and missing draws

`LEGAIA_CAPTURE_GATE_LATE=<ticks>`, set through the override, captures a gated
frame that many world ticks after its gate first opens. Every seed and drive
keeps running. A display-lag retake counts back from the later tick. If the
score rises at a
later tick, the remaining difference is the frame's timing. If it does not, the engine
may lack a draw. The Flying Knee stills show both:

| State | On its gate | Later |
|---|---|---|
| `battle_garmel_party_gala_flying_knee_mid` | `.969` | `.976` two ticks (one pass) later, the body's pose closer to retail's |
| `battle_ropeway_party_gala_flying_knee_mid` | `.990` | falls to `.942` from three ticks |
| `_late` | `.874` | falls to `.818` from two |

The frames contain no weapon-trail band, move-FX streak, ribbon or near-camera ghost.
Leaving out each of those draws changes none of the three scores. The remaining difference
on the
garmel still was its hit-spark rays. The melee ray burst was drawn on the replay's
strike point, three pixels right of retail's, until the image child took the burst's
position from RAM ([battle states](../retail-compare.md#battle-states)). The burst is
record `0x801F5484`; its `+0x52` is clear, so the dispatcher transforms it by the full
camera and applies no camera-relative prefix.

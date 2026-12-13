# Running the corpus: parallel states, the cache and seat probes

Part of the [retail comparison corpus](../retail-compare.md): how states run side by side, when a cached result is reused, and how to probe the image child's seat.

## Parallel states and the result cache

**`--jobs`.** A state's seed is its own engine session and its image child its
own process, so states run side by side on worker threads, default half the
cores up to 8 from the driver and 1 from the subcommand. Most of a child's wall
clock is the Vulkan driver coming up and scene load, which is why this scales
to about a dozen children. `report.json` is the same at any count: reports come
back in corpus order, the files a state writes are named for its label, states
sharing a label run in turn, and the resident-disc extraction takes a lock.
`timings.json` beside the report holds each state's wall clock, and `--progress`
prints it as states finish. The disc-gated ratchet test reads `LEGAIA_RC_JOBS`.

The window children overlap on the display, which does not matter: the capture
is an offscreen draw and the tick lock paces them. A child runs with
`LEGAIA_CAPTURE_NO_PRESENT=1`, so its window stays blank: the frames before the
capture build the same scene description but skip the window draw, since the
capture and the recorder each draw their own frame from that description and
`Renderer::render` leaves nothing a later frame samples. A cast module on the
battle band is the exception: its wash frames build on the frames before them, so
those frames still draw. To watch a kept child by hand, drop that variable from
its `.cmd.sh`.

**The result cache.** One state's report and side-by-side PNG, under a key
hashing everything the result is a function of
([`retail_compare_cache.rs`](../../../crates/parity/src/retail_compare_cache.rs)):
the binary's bytes, the disc, the state file, its memory card, its manifest row,
the frame mode and every `LEGAIA_*` / `WGPU_*` variable. A rebuild is a new
binary and so misses everything; the cache pays for re-running a wider
`--filter`, resuming an interrupted run, and looking at a report again. What the
key leaves out is the GPU driver. A state whose image child failed or whose seed
failed is not stored. The newest three generations are kept.

`--bless`, `--check` and a `--smoke` run's own frames always measure (the accuracy run a smoke run compares against may reuse the cache): the driver never hands them
the cache, and the subcommand refuses `--cache` beside a baseline flag. Use
`--fresh` for a re-measure, for instance to see whether a score is a flake.

## Probing the image child's seat

Three variables expose what a battle state hands its `play-window` child.
`LEGAIA_RC_CHILD_ENV=1` prints the seat variables (a field or overworld state's
child prints its own), `LEGAIA_RC_CHILD_CMD=1` the
whole command line (enough to re-run the child by hand from its work
directory), and `LEGAIA_RC_ENV_OVERRIDE="K=V;K=V"` replaces seat variables after
the seat is computed, an empty value removing one. Entries split on newlines,
and on a `;` only where an assignment (`NAME=`) follows it, so a seat value that
is itself a `;`-joined list (`LEGAIA_SEAT_DANCE_PROPS`) passes whole. A sweep of one value under
`--fresh --filter =<label>` says which seat moves a frame before any seat code
changes; the Done-arm camera walk back
([an ease-out camera carries its history](battle-camera-ease.md)) was found by sweeping the
displayed yaw this way. The override is a probe only: the cache keys on every
`LEGAIA_*` variable, so an override run never feeds a normal one.

`LEGAIA_CAPTURE_GATE_LATE=<ticks>` through the override takes a gated frame
that many world ticks after its gate first opens, every seed and drive still
running (a display-lag retake counts back from the later tick). It asks
whether a residual is the frame's phase or a draw the engine lacks. The Flying
Knee stills answer it both ways: `battle_garmel_party_gala_flying_knee_mid`
reads `.969` on its gate and `.976` two ticks (one pass) later, the body's pose
closer to retail's, while `battle_ropeway_party_gala_flying_knee_mid` holds
`.990` and falls to `.942` from three ticks, and `_late` falls from `.874` to
`.818` from two. The frames hold no weapon-trail band, move-FX streak, ribbon
or near-camera ghost: dropping each pass leaves all three scores unchanged. What remained on the garmel still was its hit-spark rays: the melee ray burst (record `0x801F5484`, `+0x52` clear, so the dispatcher folds it into the full camera and no camera-relative prefix applies), drawn on the replay's strike point three pixels right of retail's until the image child seated the burst's RAM position ([a ray burst a pass short](../retail-compare.md#battle-states)).

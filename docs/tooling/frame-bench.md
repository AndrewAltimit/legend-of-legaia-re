# Frame benchmark

Two drivers measure what the engine costs a player, on a fixed set of scenes and
on the way into them:
[`scripts/ci/frame-bench.py`](../../scripts/ci/frame-bench.py) on the native
window and [`scripts/ci/frame-bench-web.mjs`](../../scripts/ci/frame-bench-web.mjs)
on the browser play page. They print tables and fail nothing. A frame-time gate on a shared machine would fail
at random, so timings are only compared before and after a change on one machine,
and are not kept in the repo. [The cost ratchet](#cost-ratchet) does fail a change,
and it uses counts instead of times. The [frame hash](frame-hash.md) checks that a
browser change drew the same picture.

## Native

```bash
scripts/ci/frame-bench.py                                     # every scene, both fidelities
scripts/ci/frame-bench.py --scene town01 --mode enhanced --repeat 5
scripts/ci/frame-bench.py --json before.json                  # raw rows for a diff
scripts/ci/frame-bench.py --exe new --base-exe old --repeat 5 # the two builds alternating, run by run
```

The driver builds `legaia-engine` with `engine-shell`'s `bench-alloc` feature and
runs `play-window` tick-locked: one sim tick per drawn frame. The audio director runs without
an output device. The script prints the fastest of `--repeat` runs and the spread between them.
A large spread on a busy machine means that the row is not reliable.
Paired with `--base-exe`, the two builds alternate run by run so a busy box hits both
alike, and the table sets them side by side; both have to carry `bench-alloc`, or
allocations read zero.

| Table | Reads |
|---|---|
| Frame time | average, p99, worst, allocations and bytes per frame, draw counts, the process's peak RSS, then time per stage |
| Allocations by stage | which stage the allocations happen in |
| Startup by step | process up to first frame: renderer and pipelines, VRAM, each mesh family, actors |

A run on a cold driver shader cache times its frames while the pipeline warm-up threads
are still compiling (`renderer::pipes`, up to four), and the main thread's stages read
about half as slow again for those seconds; a run on a warm cache does not. A new binary
can start cold, so compare two builds only after each has run once, or both under
`__GL_SHADER_DISK_CACHE=0` (NVIDIA), which keeps both cold.

`LEGAIA_DIAG_GPU_TIME=1` on a `play-window` run by hand adds the GPU's side: the mean time
of each render pass ([frame profiler](../subsystems/renderer-port.md#frame-profiler)). At
1920x1080 ambient occlusion (its pre-pass, its three passes and the blend inside the frame
pass) is the largest single cost of a field frame in the default picture, from a third to two
thirds of it by card and scene; the lamp shadows are a few percent. In Rim Elm under the Mist
the frame pass itself costs from one and a half times to twice what it does by day. Drawing
720 lines instead of 1080 takes the whole frame to about a third.
`LEGAIA_DIAG_FRAME_SIZE=3840x2160` draws the frame at that size in a window of any size, so a
4K frame can be timed on a smaller display.

The stages are the [frame profiler's](../subsystems/renderer-port.md#frame-profiler).
The worst frame's own stage breakdown goes to stderr beside each row, which shows the cause of
a slow frame.

A single long frame can come from outside the engine. Three causes give frames of 40 to 300 ms on a busy machine, and each is seen in what the window's thread waits for (`/proc/<pid>/task/<pid>/wchan` and `schedstat`, sampled beside a `LEGAIA_DIAG_STALL_TRACE` run):

| The thread waits in | Cause |
|---|---|
| `os_acquire_rwlock_*` | The NVIDIA kernel module's lock, taken by every program that opens or closes the graphics card. The time is in the `present` stage. |
| a poll, with little CPU time | The card is drawing for another program. The time is in `present` as well. |
| a runnable thread with a large run delay | No free CPU core. |

Compare two builds with other GPU programs stopped, or read the median and not the worst frame.

`LEGAIA_PROFILE_ALLOC_SITES=1` on a `bench-alloc` binary samples allocation call
stacks past the skip and prints the heaviest at the end, as `[alloc-site]` lines.
`LEGAIA_DIAG_ALLOC_SITE_EVERY=1` keeps every stack (needed to compare two builds that
differ by a few allocations a frame), and `LEGAIA_DIAG_ALLOC_SITE_MIN_BYTES=N` keeps
only
allocations of `N` bytes or more, for a rise in bytes rather than in count.

### Entry

```bash
scripts/ci/frame-bench.py --entry --base-exe old --repeat 7   # paired against another build
scripts/ci/frame-bench.py --entry --entry-scenes town01,koin1
```

`legaia-engine entry-bench` enters each scene and forces a fight from it with no
window and no GPU, one `[entry] <scene> <step> <ms>` line per step. The first round
enters through the scene picker and carries the once-per-process caches; the
second, labelled `scene+`, is what a door back into the scene costs. With a base
build the two binaries alternate run by run, so a busy box hits both alike. The further steps
that a window needs (surface, pipelines, mesh upload, draw lists) are in the frame table's
startup row.

<a id="input-delay"></a>

### Input delay

```bash
cargo build --release -p legaia-engine-shell
scripts/profile/input-delay/measure.py target/release/legaia-engine --out /tmp/delay --hz 60
scripts/profile/input-delay/measure.py target/release/legaia-engine --out /tmp/delay --hz 144 --gpu-ms 4
```

The script presses a button on an imitated controller and reports the time until the frame that
answers the press is on the display. It needs write access to `/dev/uinput`, `gcc` with the Vulkan headers, `xvfb-run` and `LEGAIA_DISC_BIN`.

- `pad.py` makes the controller through `/dev/uinput`. The game reads it as it reads any Linux
  controller. The script also counts what the game writes to its motors.
- `display_layer.c` is a Vulkan layer that takes the display's place, because Xvfb has no refresh.
  It shows one finished picture per refresh, in the order they were presented. `--images` sets
  how many pictures it gives out at least: drivers under Wayland often give out more than are asked for.
  `--gpu-ms` adds work to the graphics card with every frame.
- `LEGAIA_DIAG_INPUT_TIMES=1` makes the window print when it read a button and when a tick had it.

The figures leave out the controller's radio link and its driver, the desktop's compositor and the
screen's own delay. They compare two builds; they are not the delay a player sees.

A frame takes these steps in this order:

1. wait for the display's next picture (`Renderer::begin_frame`);
2. handle the window's events, the keys among them;
3. read the controllers;
4. run the ticks that are due;
5. draw and present.

The wait is most of a frame under vertical sync, so a press made during it is still in time for
the frame that follows. When the wait comes after the ticks, every press takes one refresh longer.

One or two finished frames wait for the display, by the
[*Low latency*](../subsystems/engine/knobs-picture.md#low-latency) setting. `--play '--low-latency on'`
gives the window that option; `LEGAIA_DIAG_FRAME_LATENCY=<n>` holds the number for a whole run
whatever the setting says. The script lists every change of the swapchain with the time the
display went without a new picture around it. The window cannot know the imitated display's
rate, so the script tells it in `LEGAIA_DIAG_DISPLAY_HZ`.

## Browser

```bash
scripts/ci/build-wasm.sh                                      # or point --site at a scratch copy
scripts/ci/frame-bench-web.mjs --scene town01,battle --profile
scripts/ci/frame-bench-web.mjs --site /path/to/other/site --json out.json
scripts/ci/frame-bench-web.mjs --paths --vsync                # the player's ways in; at the display's rate
scripts/ci/frame-bench-web.mjs --cpu-throttle 6               # a proxy, labelled one
```

It serves a `site/` directory itself, loads the disc named by `LEGAIA_DISC_BIN`
through the page's own file input, and enters each scene through the page's own
scene list. Each row reports the page's frame function as a main-thread cost,
every wasm export's time, calls and returned bytes per frame, GL calls per frame,
long tasks, and the scene-entry time. `--profile` adds a CPU profile: self time by
function, garbage collector included, and the call chains of the heaviest.

The frame function is main-thread time only. The default `--gl egl` asks for a real
GPU, and the output names the renderer it got; `--gl swiftshader` measures a software
rasteriser, where the page's cost is swamped by the fragment work.

<a id="what-the-frame-function-leaves-out"></a>

### Cost outside the frame function

Each scene row also has these values, which show where a weak device spends its time:

| Row | Reads | Meaning |
|---|---|---|
| `gpu span` | `EXT_disjoint_timer_query_webgl2` around the frame function | An upper bound on GPU work (below) |
| `cadence` | gaps between frame-function starts, and how many ran over 33 ms | What the display got; see `--vsync` |
| `main thread per frame` | the renderer's own `TaskDuration` over the window, less the frame function | What runs outside it, the audio pump named |
| `audio across the battle edge` | `audio_stats_json` before the force and after the hand-over | Dry frames a stall cost; the queue target's move |
| `audio over the timed frames` | `audio_stats_json` around the timed window | Whether the output stays fed at this frame rate, with no edge in it |
| `memory MB` | process RSS off `/proc`, wasm, resident disc bytes, JS heap, a GL tally | Who holds what |

**The GPU span is not GPU time.** The query runs from its begin to its end on the GPU's
clock, so where a flush falls between them it includes the wait for the main thread's
next commands: a begin, a flush, a 10 ms busy wait on the main thread and an end read
10 ms with the GPU idle. So its lower edge is the frame function. A span near the frame
function says the main thread is what limits it; one well above says the GPU is behind.
Where the driver has no timer query the output says so, and cadence is the only reading.

**Cadence needs `--vsync` to mean a display.** By default the driver runs with the
browser's frame limit off, as the frame table needs: requestAnimationFrame
then runs as fast as the page gets through it, so the cadence row reads throughput.
`--vsync` leaves the limit on, and the row reads whether the page holds the rate. The limit
moves the frame function too: uncapped, the main thread outruns the GPU and blocks on it inside
its GL calls, so that figure carries GPU backpressure, where at the display's rate it is much
closer to the main thread's own cost and the GPU span to the GPU's. Compare like with like.

**The audio pump is on the main thread.** The worklet only plays blocks. The mix runs in
the handler for its reports on the page's main thread
([`engine-audio/src/webaudio.rs`](../../crates/engine-audio/src/webaudio.rs), `pump`),
and the script-processor fallback mixes on the main thread too. The driver times that
handler directly, with no profiler. `--profile` adds what else is outside the frame
function, by function.

**A dry-frame row can read something here, and the run checks that.** The headless page's
`AudioContext` runs and plays at the device rate. A context that did not run would read
zero dry frames whatever the page did, so each row names the context's state, and the
run ends with a self-check: a 1000 ms stall on the main thread must cause missed audio frames.
If it does not, the output says that the row is not valid. The output counts dry frames only once its first
block has played, and its reports stack up behind a stall, so the row reads them after a
short wait. A real battle edge goes dry under `--cpu-throttle` and under SwiftShader.

**The GL tally is what the page asked for.** It adds up `bufferData`, `texImage*`,
`texStorage*` and `renderbufferStorage*` by object and subtracts deletes; a run checks it
on objects of known size. It is not the driver's account, and the canvas's own buffers are
not in it, so the row gives the canvas's size and whether it has MSAA. Renderer RSS holds
the wasm memory, the disc bytes and the JS heap; GL memory shows in the GPU process's.

<a id="the-players-ways-in"></a>

### Scene entry as a player

`--paths` adds a New Game and a card load, each on a fresh page, beside the scene list's
entry. A New Game runs the title, its New Game row and the rules screen by the keyboard.
A card load goes through the saves bar's file input and picks a block; the default card is
`saves/library/cards/playthrough-ladder-pro00-14.mcr` and the first save on it (`--card`,
`--card-block`). Each row's `entry` is the synchronous stretch a player sits through, as a
picker row's is, then the first frame and the worst of the next `--skip` frames. Neither
path builds `ArrivalCatalog`, so a first picker row is not what either pays.

`--title-wait ms` holds the New Game path on the title that long before its first press
and prints the title's frame gaps over the wait: the median, the 99th percentile, the
longest and how many ran past twice the median. `--title-prewarm` ticks the page's
*Prepare graphics before the title* box, which an automated browser leaves off, so a run
with and a run without it price the box: the wait before the logos against the New Game
(and card load) entry it saves.

The `second_fight` scene plays a first fight to its end, results included (party at level
99, the confirm button held to a rhythm), then forces the fight the row times: the path
where a memo would show. It says so if the first did not end and the scene list took it
back to the field instead.

A battle row waits for the page's battle scene (`view._battle`), not a frame count. The
intro runs on sim ticks, so on a page drawing faster than the sim ticks a frame count ends
inside it, and the battle edge would land in the timed window or nowhere.

**`(program)`.** A CPU profile's largest line outside the frame function is
`(program)`, native code it cannot see into. `--trace` names it: a browser trace over six
seconds, read as self time per trace event on the page's main thread, split by whether a
requestAnimationFrame callback holds the event, in milliseconds per frame. Style, layout, paint
and layerize show there by name, and a run that needs to know who dirtied them adds
`--trace-out file`, which writes the events, invalidation tracking and stacks included. The
page's own DOM writes are the usual cause: `play.html`'s HUD once replaced six text nodes per
frame with the same strings. `--profile` also prints self time by kind (`js`, `wasm`, `program`,
`gl call`, `canvas2d call`, `gc`, `bench wrapper`) and an inclusive table.

`--screens [scene]` walks the long tasks a player hits outside scene and battle entry on one
page, through the page's own keys: the pause menu's rows, a talk and a first shop, or with `map01`
a whole fight to its results. Each step reports its worst frame, then the profile's longest frames
print as call trees (`--trees n`). Read it with `--vsync`.

`--cpu-throttle n` slows the renderer's main thread through
`Emulation.setCPUThrottlingRate`, and the output calls it a proxy. It shows which costs
scale with the CPU. It does not show what a device does: it leaves the GPU process, the
compositor and the worklet as they were. With `--gl swiftshader` it is the pessimistic end
of what a desktop can stand in for. Read it with `--vsync`: uncapped, the page queues GPU
work until it blocks for over a second, and that raises the frame-function p99 and the missed
audio frames. This does not happen in normal use.

`--uncheck id,id` clears those option boxes once the disc is up (`--check id,id` sets them:
`--check play-retail-mode,play-psx-render` times the PlayStation look), `--no-msaa` asks for a
context without MSAA, and `--canvas-scale s` draws the GL canvas at `s` of its size. With
`--gl swiftshader --vsync` they show what one quality level costs on a GPU that is too slow
for it; the shape holds for a software rasteriser, and a tiler may rank them differently.
`--auto-quality` leaves the page's [quality step-down](../subsystems/browser-host.md#the-quality-step-down-play-quality-ladderjs)
armed; otherwise a slow run would read whatever rung the page had stepped to by then, so it is
off by default. A row says when the page stepped during it.

`--size 3840x2160` opens a browser of that size and draws the picture at it, in the window's
shape with the default UI layout; without it an automated browser draws 960x720. The
`pause` row is the pause menu over Rim Elm, and `village` the sample expansion pack's
village. Each row ends with the machine's load average, because the
processor times rise with it.

`--entry-profile` samples the disc load, each scene entry and each battle's first
frames and prints time by function, self and inclusive of callees. A battle row adds its
three longest frames, each as a call tree, since the table over the window lets many
ordinary frames outweigh the one a player feels; a `second_fight` row prints the same for
the fight before it. Read those with `--vsync`, where frames do not run together.
Function names need a bundle with a name section (below). `--reenter`
enters each scene twice in a row, and `--reload` reloads the page once the disc is
up and times a returning visitor's load from the page's own disc cache. `--idle ms`
waits at the boot-mode prompt before the first pick, which is when the page prewarms
the first entry; without it the bench's pick beats the prewarm. The summary
line reports the head of the disc's read, the disc-load export (`load_disc_spans`) and
the module's memory size.

The driver reads the play bundle, the one the page loads, or a site's single module
if it predates the split, so a paired run can have one as its base. A play bundle
built with `web-play-bundle`'s `bench-alloc` feature adds wasm allocations per frame
(`wasm-pack build crates/web-play-bundle --target web --release -- --features bench-alloc`). A wasm
profile names its functions by index; `wasm-bindgen --keep-debug` over the cargo
artifact gives a file whose name section resolves them.

## Expansion packs

```bash
scripts/ci/pack-bench-web.mjs --maps genesis_1f,isles_beach        # the workbench's painter
scripts/ci/pack-bench-web.mjs --entry --map isles_beach             # the play page's first map
scripts/ci/pack-bench-web.mjs --cpu-throttle 4 --profile            # a proxy, labelled one
```

Native startup on a pack map is `frame-bench.py`'s `pack_map` row. The browser driver
reads what that row cannot: the painter's edit, and a first pack-map entry by wasm export.

The painter's rows run from a single painted tile: `down_ms` and `up_ms` are what the press
and its release hold the page (a stroke's end re-renders the tab), `tile_on_frame_ms` the
frame that shows the tile, `asked_ms` when the `map_preview` left, `preview_drawn_ms` when its
answer was on the canvas, `worker_ms` the worker's share and `page_ms` the same call on the
page's thread over an unchanged map. An edit costs more than an unchanged map when the
terrain must build its heights again. A CPU throttle reaches the page's thread and not the
worker, so `worker_ms` does not scale with it.

`--entry` reports the library row's Enable up to the scene list, then the click on a map
up to its second frame, with the top wasm exports of each.

## Another machine

```bash
python scripts/ci/machine-bench.py --disc game.bin --extracted extracted \
    --exe new/legaia-engine.exe --base-exe old/legaia-engine.exe --site new-site --base-site old-site
```

[`scripts/ci/machine-bench.py`](../../scripts/ci/machine-bench.py) compares two versions on
one machine without a Rust or wasm toolchain. Its inputs are two release binaries and two built
sites. It runs the native frame and entry tables, then the page's rows at the display's rate,
without a frame limit and under CPU throttle, the two sides alternating. It puts the logs, JSON
and a description of the machine in a zip file that can be sent back. The archive holds times and counts, with no
screenshots and no disc bytes. A step that fails is recorded, and the rest still run.

It runs on Linux and Windows. On Windows the page's `--gl egl` means ANGLE's Direct3D
backend, as Chrome uses, and the process memory rows read empty, since they come off
`/proc`. A native row's peak RSS reads 0 there for the same reason, and a release binary has
no `bench-alloc`, so its allocations read 0 too. `PLAYWRIGHT_CORE` names playwright-core, and
playwright finds the Chromium it installed.

## Movie start

[`scripts/ci/movie-timeline-web.mjs`](../../scripts/ci/movie-timeline-web.mjs) times a
movie's start on the play page, hooked from outside so a player's page carries none of it.
Each run prints a JSON line, from the request: span resident, install, first decode, first
picture, first sound (the mixer's cursor passing zero, which is ahead of the device by its
queue), first motion, the worst display-frame gap, long tasks, wasm memory and the box's
busy share over the window.

```bash
scripts/ci/movie-timeline-web.mjs --again --append out.jsonl                 # a read, then a second play
scripts/ci/movie-timeline-web.mjs --evict --again --append out.jsonl         # the read reaches storage
scripts/ci/movie-timeline-web.mjs --route attract --append out.jsonl         # the title's countdown arms MV1
scripts/ci/movie-timeline-web.mjs --read-delay 9000 --watch 13000            # walk the install timeout
```

Each run measures one start, because slow starts happen only sometimes. Run it many times to
see the distribution. Each run takes the display lock. `--evict` drops the
disc from the OS page cache (`posix_fadvise`, no privilege). `--ctx-suspend` stands in for
an output slow to start, since the driver's browser has no autoplay gate. `--read-delay`
holds only the movie's own read, in flight, `--no-fill` and `--no-fill-wait` matter only to
an older bundle's fill (`--site`), and `--settle` lands the request among the voice banks'
staging after the disc load. `--cpu-throttle` and `--gl swiftshader` are proxies.

## Cost ratchet

```bash
scripts/ci/cost-ratchet.py --check                # the gate, against scripts/ci/cost-baseline.json
scripts/ci/cost-ratchet.py --measure --runs 10    # the spread between runs, nothing compared
scripts/ci/cost-ratchet.py --write-baseline       # after a real change, with its ledger entry
scripts/ci/cost-ratchet.py --check --lane         # a worktree with no site/wasm: native counts only
```

Times vary from run to run and counts should not, so this ratchet uses counts. Each comes from
a tick-locked run that draws the same frames every time. It is the `cost-ratchet` gate in
[`full-gate.py`](build-and-test-speed.md#the-full-gate). It fails when a count rises by more
than its allowance;
raising the baseline needs an entry with a reason in the ledger, which
[`check-baseline-loosening.py`](ratchet-integrity.md) checks.

| Count | Read from | Spread over ten runs of one tree | Allowance |
|---|---|---|---|
| Bundle gzip bytes | The shipped wasm, tool and play bundles | None | 0.5% |
| Browser GL draws per frame | [`frame-hash-web.mjs --counts`](frame-hash.md) | None | None |
| Browser wasm bytes returned per frame | The same | None | 0.5% |
| Native draws per frame | `play-window`'s `[bench]` line | None | None |
| Native allocations per frame | The same, on a `bench-alloc` binary | Under 0.05% | 0.5% |
| Native KB allocated per frame | The same | Under 0.05% | 0.5% |

The allowance depends on the kind of count. It is the `tolerance` row with the name of the
key's last part, or the longest row name that this part ends with after a `_`, so
`bundle/play_gzip_bytes` is a `gzip_bytes`. A count without a matching row fails the gate.

The allowance is not for random variation. It is the size of rise that does not need a ledger
entry: every
feature moves the bundle, and a field added to a per-frame JSON answer moves its bytes. A draw
always gets an entry. The browser counts cover the frame alone, because the page's own timers
(the memory card's write-back, the XA banks landing) run between frames at varying times, and
when they were counted the bytes varied by a few dozen per run.

The native counts leave out pipeline and shader-module builds (`profile::uncounted`). The
pipeline warm-up threads compile every pipeline over a run's first seconds, and how many of
those compiles fall past the skip depends on how fast those threads and the frames run: when
they were counted, one binary's allocations per frame on a scene varied by more than half
between runs on a busy machine, and the gate reported a regression. A build is a one-time cost, which the
frame times still carry.

`--lane` is for a worktree that has no `site/wasm`, where a branch is worked before the
bundle is built. It leaves the bundle and browser parts out and checks the native counts
alone: the `bench-alloc` binary it builds and the play-window runs it drives need only the
extracted disc and a display. It ends on `OK (lane, native only)` with the number of counts it
did not measure, never on a bare `OK`, and it refuses `--write-baseline`, since a baseline
written from part of the counts would drop the rest. A per-frame host change measured this way
still owes the full gate its bundle and browser rows. Run it under the same memory cap as any
play-window run (`systemd-run --user --scope -p MemoryMax=24G`, `XMODIFIERS=@im=none`).

Without `--lane`, a tree with no built bundle reads as a `[skip]` for both the bundle and the
browser parts.

`native/town01/retail` has two values, 438.6 and 446.5 allocations a frame, and a launch gives
one or the other. wgpu's buffer tracker grows its lists past a size step, and how many buffers
are alive by the first frame depends on the warm-up threads. The baseline holds the higher.

Native counts can be compared only between binaries with the same file name. The same binary
under another name makes a hundred or more extra allocations per frame on the overworld, well
over the allowance, and the number varies: the program's name reaches something outside the engine's code that
allocates through the same counter. The gate always runs a private copy named `legaia-engine`; a hand comparison of
two builds puts each in its own directory under that name.

The bundle is read only off the shipped build: a `--fast` bundle is a `[skip]`, and a skip
is not a pass. Browser allocations are not ratcheted, since they would need a second
`bench-alloc` bundle built per gate, and native allocations cover the same kernels.

## Findings about cost

These patterns have appeared more than once:

- **Posed bodies.** A posed body re-parses its TMD every frame. The code that builds posed
  bodies on both hosts reads every primitive. A primitive's corner streams are therefore stored
  inline (`legaia_prims::Corners`) and not as four heap lists.
- **A per-tick copy can be in one host only.** If a browser export copies a whole PROT entry
  (`entry_bytes_extended`) on every tick, the native window does not show it, because it has its
  own copy. `entry_bytes` hands out the
  index's shared one. The per-export table is what shows the difference.
- **A list per primitive is the usual churn.** The heaviest counts were small
  collections built in an inner loop: a group's primitives collected only to be
  walked (`legaia_prims::groups_lenient_iter` streams them), a packet's words
  collected to be indexed, a polygon's ring, a masked copy of a body's TMD. A
  body rebuilt every frame builds into last frame's mesh
  (`tmd_to_vram_mesh_posed_placed_into`), and a small rebuilt mesh takes back
  the pooled buffer that already holds its bytes, since every queue write is a
  staging allocation in the driver.
- **A whole-scene stream re-sent for a few moving vertices.** The dance hall hands the
  single-mesh renderer all of its corners every frame while only the bodies move, and its
  ambient tree repaints a few VRAM rows. The renderer keeps the last upload and sends only
  the span that moved (and the corner records that read it); the ambient image crosses as
  the rows it wrote (`play_mg_dance_ambient_step_rows`), and the hall's drawable subsets only
  when they change (`play_mg_dance_visible_serial`).
- **A buffer re-specified each frame is not free on the page.** Replacing a re-posed body's
  `bufferSubData` with `bufferData` (so the GPU need not finish last frame's store first)
  cost a third of the uncapped battle rate on ANGLE's GL backend; the in-place write stays.
- **Shadow layers multiply the draw count.** A draw wholly outside a lamp's
  frustum writes no depth to that layer, so both hosts test each mesh's box per
  light. See [`renderer-port.md`](../subsystems/renderer-port.md#frame-profiler).

- **A first entry should not load what the scene does not use.** The 64 cast modules parse on
  a module's first read (`CastEffectPool`), the fog ground on the first tick with
  the toggle up (`FogVolume::set_ground_source`), and a scene load asks for an
  entry's class without the byte statistics a report carries
  (`categorize::classify_class`). Each deferred value is a pure function of what the
  load captured, so its reader gets what it would have had.
- **Whole-disc copies cost at the wasm boundary.** A wasm memory never shrinks. The disc image
  therefore stays in the page, and `load_disc_spans` copies only the files that the runtime
  keeps.
- **Movies and XA audio can load later.** The disc image is the largest read at the start, and
  two thirds of it is movies and XA. The page loads these after the engine has started
  ([the disc image](../subsystems/browser-host.md#the-disc-image)).
- **The scene picker's first pick reads every scene.** `ArrivalCatalog::build` reads
  each scene's MAN and `.MAP` to find its doors, once per process. It skips blocks with
  no `.MAP` and stops at a block's bundle (`Scene::load_through_bundle`), since
  classifying the rest was most of the walk and held those bytes in the index cache. A
  door, a New Game and a card load do not build it.
- **The capture frame waits for the GPU.** `readPixels` on the battle
  transition's arming frame waits for that frame to finish, and a smaller read does not
  shorten the wait. An asynchronous read would deliver the capture some frames later, which would
  change the timing of the transition. The landing reads only the pixels the rects sample
  (`blit_bottom_up_rgba_into_vram`).
- **The slowest frame at the start of a battle is the end of the transition.** In that frame
  the engine runs the fight's first tick and builds and uploads everything it draws.
  What it read off the disc is gone from it: decoding the party's battle files and building
  the stage were the two largest items, a pure function of a small key each, so a memo holds
  them across fights and the transition's frames fill it ahead of a first fight
  ([the prewarm](../subsystems/browser-host.md#battle-edge-prewarm)). The prewarm's stage step
  is then the transition's longest frame.
- **The first fight also runs code for the first time.** The same frame in a second fight,
  doing the same work, takes a fraction of the time: the code it runs has not run before, in wasm or
  JS, and no memo reaches that.
- **Without a frame limit, scene entry can include waiting for the GPU.** With the limit off,
  the main thread gets ahead of the GPU, so the first `bufferData` after a heavy row blocks until
  the GPU's queue is empty.
  A `second_fight` entry after `summon_cast` shows it: `bufferData` holds the time, the wasm
  export `enter_field` does not move, and with `--vsync` it is gone. Read an entry with the
  limit on before calling it a cost.

## See also

- [`frame-hash.md`](frame-hash.md) - proving a browser change drew the same picture.
- [`expansion-workbench.md`](expansion-workbench.md) - the painter's preview path the driver above reads.
- [`renderer-port.md`](../subsystems/renderer-port.md#frame-profiler) - the stages and the profiler's own switches.
- [`browser-host.md`](../subsystems/browser-host.md) - what the play page calls per frame.
- [`shipped-bundle-freshness.md`](shipped-bundle-freshness.md) - which bundle a local site is serving.

## Pauses when starting the game

`scripts/ci/start-stall.py` and `scripts/ci/start-stall-web.mjs` drive one start as a
player does - past the logos, New Game, presses on the rules screen, Begin, the opening -
on a new profile, and print for each screen the longest time the picture stood still, how
long each press took to be answered, the longest hole in the music and the time from Begin
to the game. `--check` exits 1 when a screen that takes presses stands still for over
150 ms or the music stops. They need the disc and skip without it.

The window's half runs on an Xvfb screen and records a null sink. `--cold` salts every
shader, `--icd lvp` uses the CPU renderer, `--cpus` limits the processor, `--path continue`
and `--path resume` take a `--save`, and a second run on one `--home` is a start with full
caches, as after the launcher's preparing step. The page's half takes `--gl egl`, `vulkan`
or `swiftshader`, `--cpu-throttle`, `--cache` for a second visit and `--no-prepare`.
`--sync-draws` waits for the graphics process after each draw and lists the draws over
30 ms: a driver that compiles at the draw is charged there and not to a later call.
Its other figures are not a player's.

The page's half opens a second browser with an empty page beside the game. A freeze that the
empty page shares for at least half its length comes from the machine: another process on the
GPU, the disk or the CPUs. `--check` prints it as `MACHINE` and runs again, three times at
most; with no clean run by then it exits 2, which is not a pass. A freeze that the empty page
does not share fails at once. `--fault main` and `--fault gpu` put a freeze on the rules
screen to test that. `--trace` writes a Chromium trace from the logos to Begin.

The browser drivers keep Chromium's shared memory in `/dev/shm`, as a player's browser does.
Playwright's default puts it in files under `/tmp`, where the page and the GPU process wait
for the disk whenever another process writes to it.

Read the longest gap against the machine's load, and the music's hole against the
recorder's own wait, which is printed beside it. The window's lines come from
`LEGAIA_DIAG_STALL_TRACE=<file>`, one per redraw, written by a thread of their own: a write
on the event loop waits for the disk's journal and shows as a stall every five seconds.

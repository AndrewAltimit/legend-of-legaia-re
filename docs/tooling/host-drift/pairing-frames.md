# Host drift: pairing frames

Part of [host drift](../host-drift.md): what a screenshot adds, native children that die or hang, and frames paired against retail.

A gate compares code and not pixels. Two hosts can pass every gate and still draw different
frames, so a difference that was closed by a gate should also be checked once with a picture from
each host at the same state.

<a id="a-second-pass-frames-matched-by-engine-frame-with-retail-as-the-third"></a>

| Source | Driver |
|---|---|
| browser play page | headless Chromium (`playwright-core`) against `python3 -m http.server` over `site/`; `window.__playRuntime` / `window.__playState` report the state; screenshot `.play-canvas-wrap` (GL canvas plus overlay canvas) |
| native window | `legaia-engine play-window --screenshot <png> --screenshot-tick N` or `--screenshot-every N --screenshot-dir`, with `--pad-script` / `--key-script` - an offscreen readback, not a screen-scrape |
| retail | `mednafen-state vram-dump --display-crop` on a library state; PCSX-Redux states through `scripts/pcsx-redux/extract_vram_from_sstate.py` |

The most reliable comparison drives both hosts with the same pad script on the same world tick.
Natively that is `--pad-script` (`TICK:BUTTON` edge or `A-B:BUTTON` hold). On the page, pause the
view before its first frame (a setter on `window.__playView` calls `setPaused(true)`), then step
one tick per frame through `view.step()` while writing the page's held and pulse key sets from the
same script.

Each of these has caused a false report of a difference:

| Trap | Rule |
|---|---|
| stale bundle | The served `wasm/SOURCE_STAMP.json` must equal the tree's own (`check-wasm-freshness.py`). A detached `http.server` on a port another worktree's server holds exits silently and the driver reads that other tree. |
| wall-clock waits | Match by engine frame: `window.__playState.frame` counts the sim ticks `--screenshot-tick` names. In a scripted span pair by state (which prompt is up), not by tick. |
| canvas size | Clip to the canvas at a device scale that makes it 960 wide; at its CSS size every glyph is resampled. |
| native stage | Take the pair at a window the stage fits a whole number of times (960x720), or the text is filtered at the odd fraction; then crop the stage out and reduce it by its scale. The 3D pass draws inside the same rect. |
| page key layout | `Mapping::web_default`: `X` is Circle, `V` Square, `C` Triangle, the d-pad `WASD`. |
| title confirm | `--pad-script` cannot confirm a boot-title row; the confirm lives in the keyboard handler, so use `--key-script "<tick>:Z"`. |
| `F12` panel cursor | A scripted run's pad word goes to the game, never to the panel, so `--pad-script` moves nothing on it. `LEGAIA_PANEL_FOCUS_ROW=N` steps each page's cursor `N` rows down as it is shown; `tools=11:RX` keeps that to one page and then presses the lettered buttons (`L` `R` `U` `D`, `X` for Cross). `--key-script` still opens the panel (`F12`) and flips its pages (`Tab`). |
| `Esc` | `--key-script "<tick>:Esc"` takes the window's own arm: it closes the hotkey panel, or raises the quit prompt. A scripted run never quits on it; `--screenshot-last-tick` ends the run. |
| multi-save `.mcr` | The page's import raises a block picker in `#save-status`; until one is clicked no card session exists and CONTINUE stays dim by design. |
| persisted options | Each host persists the camera-distance preset itself (`legaia-options.toml` in the working directory; `localStorage`). Pin it on both. Scripted native runs write neither options nor bindings. |
| `--seed-party` | Resets story flags to a fresh New Game, which changes a scene's entry script; the page's picker has no such seed. |
| play clock | Counted per claimed tick (`World::count_play_tick`), so two hosts paired by engine frame show one `TIME`; a free-running host is ahead by the ticks it ran. |
| battle backdrop | `SceneHost::battle_stage_entry` picks the stage variant the region reader stored on the last field step (`_DAT_8007BD60`), else the scene default. Compare two hosts' battles only from the same region state (`LEGAIA_BATTLE_STAGE` forces one natively). |
| headless GPU | `--use-angle=swiftshader` runs a few frames a second; `--use-angle=vulkan` keeps a run to minutes. |
| real-GPU page frames | `--gl egl` on an NVIDIA GB10 drops every textured draw from scattered page frames: the slot cabinet, a venue, a battle stage come back black for one frame while untextured lines, the 2D layers and the trace agree, and which frames moves with `--every`. The same pairs on SwiftShader agree to a few tenths of a percent. The pattern is tied to the page's antialiased drawing buffer: the same pairs under `--no-msaa` agree on `--gl egl` too, to a hundredth of a percent in the field and in a fight. The driver path and the page's rule for it are under [black copies](host-pair.md#black-copies-of-a-multisampled-canvas). A pair that fails on isolated frames with the trace agreeing is re-run with `--no-msaa` (or on SwiftShader) before it is read as drift. |
| startup `SIGSEGV` | A native child killed by `SIGSEGV` with empty stdout and stderr died in libXi before its event loop opened; spawn it through `legaia_parity::window_child`, which retries exactly that death once ([below](#a-native-child-that-dies-before-its-event-loop-opens)). |
| exit `SIGSEGV` / `SIGABRT` | A native child killed by `SIGSEGV`, or by `SIGABRT` with `double free or corruption (!prev)` on stderr, after its frames were written ended under a pipeline compile, the game's own or one of the driver's; a cold or full driver shader cache makes it likely ([below](#a-native-child-that-dies-on-exit)). |
| startup hang | A native child at 0 CPU that never maps is waiting on a wedged input-method server; scripted windows opt out of XIM ([below](#a-native-child-that-hangs-before-its-window-maps)). |

<a id="a-native-child-that-dies-before-its-event-loop-opens"></a>

## Native process that exits at startup

On an X11 display, `play-window` can die of `SIGSEGV` inside
`EventLoop::new`, before it has written a byte to stdout or stderr. The fault
is in libXi's lazy per-display setup, raced by `winit` 0.30's own ordering:

1. `EventLoop::new` selects XInput2 raw pointer and key events on the root window
   (`update_listen_device_events`), then makes its first libXi call, `XIQueryDevice`
   (`init_device`).
2. That first call runs `_XiCheckExtInit`, which `malloc`s libXi's extension
   record and fills its `vers` pointer only when an `XGetExtensionVersion`
   round trip returns.
3. A raw event that arrives during that round trip is converted at once: `_XReply` -> `_XEnq` ->
   `XInputWireToCookie` -> `wireToRawEvent`, which calls `_XiCheckVersion` to decide whether to
   copy the event's flags. That call dereferences `vers` before it is written, and the pointer is
   garbage if the allocator reused the memory.

The trigger is anything that moves the pointer or presses a key on the shared display while a
child is inside those few hundred microseconds, such as a person at the desktop or a
remote-desktop input device. Processes started together therefore fail together. On a private
`Xvfb` with pointer motion flooded through XTest, about half of all launches fail; with no input
on the display, none do. Flooding `XI_HierarchyChanged` does not reproduce it, because the
hierarchy converter never asks for the version. Every frame of the chain is in the backtrace of a
caught crash, and the libXi offsets resolve by disassembly to the `malloc` in `_XiCheckExtInit`
and the `_XiCheckVersion` call in the raw-event converter.

The engine cannot prevent this. The `Display` is opened, the raw events are selected and the first
libXi call is made inside `EventLoop::new`, and the latest `winit` 0.30 release keeps this order.
The builder takes no device-event filter, and `listen_device_events` exists only once `new` has
returned. Running the child with
`GLIBC_TUNABLES=glibc.malloc.tcache_count=0:glibc.malloc.perturb=255` fills every `malloc` with
zeros, so the unwritten `vers` reads as null and the version check fails safely. This removes the
crash under the same flood and confirms the cause, but it slows the allocator for the whole
process, so no host sets it.

A fix in `winit`'s X11 `EventLoop::new` would make the first libXi call before any XInput2
selection on the root window, or query devices over its XCB connection (`xinput_xi_query_device`)
instead of Xlib's `XIQueryDevice`. In libXi, `_XiCheckExtInit` would need to clear `vers` before
its round trip.

### Automatic restart

Until then the programs restart themselves. `legaia-engine` (the play window and the launcher),
Legaia Explorer and the asset viewer create their event loops under
`legaia_app_theme::startup_guard`. While `EventLoop::new` runs, a `SIGSEGV` replaces the process
with a fresh copy of itself (`execve` of `/proc/self/exe`, same arguments). The pid and the
standard streams are kept, so a launcher, a capture driver or a film run sees one child that wrote
a `[retry]` line on stderr before its ordinary output. Nothing has been drawn, played or written
by then.

`LEGAIA_DIAG_X11_STARTUP_RETRY` counts the starts across the `execve`, and after five fresh starts
the fault ends the process as before. With pointer motion flooded through `xdotool` on a private
`Xvfb`, eight launch loops at once, about one start in eight fails in libXi; with the guard every
launch opens its event loop.

The launchers that wait on `play-window` also relaunch it once, for a child built without the
guard or one that has used up its starts. The child writes `play-window: event loop open` to stderr
as soon as `EventLoop::new` returns, whatever the log level, so a `SIGSEGV` without that line is
this fault, and a `SIGSEGV` after it is a different crash and is never relaunched. The line was
once a log record, and the retail-compare driver runs its children under `RUST_LOG=error`, so
every later crash there was relaunched as this one.

| Launcher | Where | On a second startup death |
|---|---|---|
| `native_minigame_ladder`, the retail-compare image channel | `legaia_parity::window_child::output_retrying_startup_race`, reading the child's stderr | returns the failure; a `[retry]` line names the first |
| Legaia Explorer's Play button | `legaia_explorer::launch::Game::poll`, reading the game's log file | an error line saying the game crashed twice while opening its window and can be started again |

The film driver (`scripts/ci/cast-sequence.py`) has no relaunch of its own and relies on the
guard. Legaia Explorer builds its event loop under the guard and passes it to `eframe`, and each
of the asset viewer's windows does the same.

<a id="a-native-child-that-dies-on-exit"></a>

## Native process that dies on exit

A play window that ends while its pipeline warm-up thread (`legaia-pipelines`,
`engine-render::renderer::pipes`) is still compiling dies of `SIGSEGV`. The main thread runs the
GPU driver's library destructors (`_dl_fini` into `libGLX_nvidia`), and the warm-up thread,
inside `vkCreateGraphicsPipelines`, faults in `libnvidia-glcore` on a lock those destructors have
freed. Every core caught shows that pair of stacks.

The thread is still compiling only when the driver's own shader cache is cold, as on a first
launch, after a driver update or on the first runs of a fresh build (the cache is kept per
executable), and that is why the rate varies by machine and by hour. On a warm cache the warm-up
ends in about 300 ms and exits are clean. Pointing `__GL_SHADER_DISK_CACHE_PATH` at a directory
that does not exist keeps the cache cold, and a two-second capture run without the join below dies
on exit on most runs.

The renderer's drop stops the warm-up and joins it, so the pipeline being compiled finishes
and the rest are skipped, and `window::exit_process` does the same first
(`legaia_engine_render::stop_pipeline_warmup`).

### The driver's own compiler threads

That join does not cover every compile. NVIDIA's Vulkan driver (`580.142` on the GB10) compiles on
threads of its own as well: in the cores the main thread is inside `libnvidia-glcore` under
`_dl_fini`, and a thread the driver started is inside `libnvidia-gpucomp`, under
`libnvidia-glvkspirv`. The destructors free the compiler's state
beneath that thread. What follows depends on timing:

| Outcome | Where it shows |
|---|---|
| `SIGABRT`, `double free or corruption (!prev)` | the compiler thread's next `free` in `libnvidia-gpucomp` |
| `SIGSEGV` in `malloc_consolidate` | the main thread, still in `_dl_fini` |

The frame is already written by then, so a capture driver scores the child as a success and only
the system's crash log shows the deaths. Four long fights replayed `200` times at eight at once
ended in `24` such deaths. A single warm-up thread does not change the rate, and a field capture,
which ends before the driver recompiles anything, does not show it.

glibc's checking allocator (`libc_malloc_debug.so`, `glibc.malloc.check=3`) is no help here. libc's
own arena stays in use beside the library's in this process, both grow one `brk`, and one's trim
cuts off the other's top chunk, so a few percent of checked starts die in `malloc` with nothing
wrong in the game.

So on Linux a process that opened a window ends through `_exit`, which runs no library destructor:
`window::exit_process` for the captures and the launcher's return, and the same call from the
binary's `main` after a window closes (`platform::window_opened`). Standard output is flushed
first. The same `200` replays then all end cleanly. A subcommand that opens no window still returns
from `main`. Legaia Explorer and the asset viewer draw through `eframe` with no engine renderer;
Explorer's Play button runs the game window as a child process, which takes the fix above.

### Two threads in the driver at once

A start can die before it exits as well, about once in a thousand on the GB10's NVIDIA driver
with the warm-up running: a warm-up thread faults in `libnvidia-glcore` inside
`vkCreateGraphicsPipelines` while a second thread is in the driver too, another warm-up thread
creating a pipeline or the main thread making the window's swapchain (`Renderer::resize`). A
stand-alone program that only builds the renderer and lets its four warm-up threads run shows
the same fault at the same rate, so nothing in the game takes part.

On an NVIDIA adapter every pipeline is therefore created under one lock, which a surface
configure takes as well (`pipes::driver_lock`; `LEGAIA_DIAG_PIPELINE_SERIAL` overrides it), and
so does a pass that makes its pipelines on its first use (`pipes::create_pipeline`). The
warm-up threads parse the shader modules in parallel, then one of them builds the pipelines: the
2D screens' first, the 3D scene's next, the ones only a battle needs last. A thread drawing a
frame takes the lock ahead of the warm-up, so it waits for one pipeline at most.

The driver's own compiling is nearly all of a pipeline's build, so a cold warm-up is as long as
the shaders are large. The scene shaders draw every picture mode, and most of their code is the
PCSX-Redux scoring rules no player sees. Each scene pipeline is therefore built once per mode
(`renderer::look`), from the source with that mode's switch written in as a constant: the VRAM
mesh takes about a tenth of the time it took whole, and the pixels are the same. The window's own mode
is built in tier order and the other one last, so a switch of *PlayStation pixel look* finds it
ready, or waits behind the loading picture. The PCSX-Redux set is built only when drawn with.

The logos and the title need only the first tier. With several threads queueing on an ordinary
mutex its last pipeline came up after 15 seconds, behind 3D ones, which is why the lock serves
a frame first and one thread builds in order.

`LEGAIA_DIAG_PIPELINE_SALT=<number>` makes a cold start on demand: the number goes into every
shader, so no driver cache holds it, and the engine's own cache is neither read nor written. A
new number is a new cold start. `LEGAIA_DIAG_SHADER_LOOKS=0` builds the scene shaders whole, for
an A/B. `legaia-engine prepare-graphics` builds the same set with no window, and the log line
`loading screen done after N frames, the longest still M ms` says how the wait looked.

The lock does not cover what each frame does in the driver: acquiring and presenting the window's
image, and submitting its work. Vulkan allows all of it beside a compile, and holding the lock
there stands the picture still for as long as one pipeline compiles. A window's warm-up leaves a
`.warming` file beside the cache for as long as it runs. A start that finds one follows a start
that never finished, which on a desktop is most often a driver fault, and that start is a careful one:
frames take the lock as well (`pipes::frame_lock`), on any vendor's driver.
`LEGAIA_DIAG_PIPELINE_CAREFUL=1` forces it.

The desktop game keeps a `VkPipelineCache` in the user's cache directory
(`launcher::pipeline_cache_dir`), and a start after the first finds its
pipelines there.

The launcher fills that cache while it is open, in a process of its own (`legaia-engine
prepare-graphics`, `launcher_window::prepare`), so a driver fault or a compile's lock never
reaches its window. *Play* closes the process, which keeps what it has built. A `.ready` file
beside the cache holds the adapter, the surface format and the program it was filled for; while
it matches, nothing is started.

<a id="a-native-child-that-hangs-before-its-window-maps"></a>

## Native process that hangs at startup

The second startup failure is a hang. `winit`'s X11 backend opens an XIM input context at startup
and waits for the input-method server (`XMODIFIERS=@im=ibus` on a GNOME desktop) to reply. When
that server stops answering, every new window sits in `poll` at 0 CPU-seconds with one socket to
the X server, never maps and logs nothing, while `xdpyinfo` and the windows already open keep
working. A hung `ibus-x11` has stopped the full gate's smoke captures and a CI job's minigame
ladder in this way. Pausing it (`kill -STOP` on `ibus-x11`) reproduces the hang.

A scripted `play-window` (`--screenshot`, `--screenshot-every`, `--pad-script` or `--key-script`)
sets `XMODIFIERS=@im=none` for itself in `main`, before any thread starts. A window that a person
plays keeps the desktop's input method. A hang in an older binary is cleared with `ibus restart`,
but a window that is already waiting stays stuck.

## Screens that have been paired

These match frame for frame in a tick-locked pair: field walk and camera, the dialogue box
(typewriter, page hand, row scroll), the pause menu's Items / Magic / Equip / Status / Options
screens, the battle open (`Begin | Run`, the command ring, `Auto | Command`, the arts arm,
`Begin | Reselect`), the swing with its numerals and `HIT` / `TOTAL` cluster, the spoils banner
and the field return, the overworld leader, and the title card.

## Frames paired against retail

| Screen | Retail reference | Pairs | Differs |
|---|---|---|---|
| battle spoils banner | `noa_levelup_banner` | window rect `(9..309, 153..207)`, right-aligned XP / gold columns, text ink `(206, 206, 206)` (CLUT-7) | interior is flat where retail is a vertical gradient (the menu-window approximation) |
| battle letterbox | none (retail has no letterbox) | native letterbox is black | - |
| overworld walk | `keikoku_chest_preload`, `sebucus_overworld_resident`, `karisto_overworld_resident` | party panel position and rows | both hosts frame the walk from a higher, farther camera than retail's behind-the-leader view |
| field VRAM fog page | nine PCSX-Redux field / world-map states | effect-pool fog cells and CLUT row hash-identical; `dolk`'s own texels survive on the `(448, 0)` page | nothing |
| narration crawl | `captures/crawl1_capture` | stage-sized glyphs on a 16-line pitch | - |
| battle command phase | `v0_1_battle_command_menu` | bare gravel under the ring | - |
| dialogue box | `v0_1_tetsu_dialogue_accept` (border rows 9 and 63, columns 31..287, ink `(206, 206, 206)`) | no port frame: a talk needs a positioned walk-to-NPC input no harness provides | not paired |

Not frame-paired: the inn, FMV, the boot title and New Game, the Koru strip (no
formation-`0xB6` entry short of the dome) and scripted battles (op `0x3E`). The
[host pair](host-pair.md#the-host-pair-run) carries shops, dialogue, the minigames and retail
card saves.

<a id="gaps-the-tiers-were-blind-to-closed-by-reading-the-two-hosts-side-by-side"></a>

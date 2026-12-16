# Host drift: pairing frames

Part of [host drift](../host-drift.md): what a screenshot adds, native children that die or hang, and frames paired against retail.

A row closed by a tier is a claim about code, not pixels. Two hosts can be
paired by a gate, reach a kernel by a ladder, and still draw different frames,
so a closed row deserves a pair of pictures at the same state at least once.

<a id="a-second-pass-frames-matched-by-engine-frame-with-retail-as-the-third"></a>

| Source | Driver |
|---|---|
| browser play page | headless Chromium (`playwright-core`) against `python3 -m http.server` over `site/`; `window.__playRuntime` / `window.__playState` report the state; screenshot `.play-canvas-wrap` (GL canvas plus overlay canvas) |
| native window | `legaia-engine play-window --screenshot <png> --screenshot-tick N` or `--screenshot-every N --screenshot-dir`, with `--pad-script` / `--key-script` - an offscreen readback, not a screen-scrape |
| retail | `mednafen-state vram-dump --display-crop` on a library state; PCSX-Redux states through `scripts/pcsx-redux/extract_vram_from_sstate.py` |

**Tick-locked pairs** are the strongest form: drive both hosts with the same
pad script on the same world tick. Natively that is `--pad-script`
(`TICK:BUTTON` edge or `A-B:BUTTON` hold). On the page, pause the view before
its first frame (a setter on `window.__playView` calls `setPaused(true)`), then
step one tick per frame through `view.step()` while writing the page's held /
pulse key sets from the same script.

Traps, each of which has produced a false drift report:

| Trap | Rule |
|---|---|
| stale bundle | The served `wasm/SOURCE_STAMP.json` must equal the tree's own (`check-wasm-freshness.py`). A detached `http.server` on a port another worktree's server holds exits silently and the driver reads that other tree. |
| wall-clock waits | Match by engine frame: `window.__playState.frame` counts the sim ticks `--screenshot-tick` names. In a scripted span pair by state (which prompt is up), not by tick. |
| canvas size | Clip to the canvas at a device scale that makes it 960 wide; at its CSS size every glyph is resampled. |
| native stage | The stage is integer-scaled and centred (2x at 960x699): crop it out and halve before comparing. The 3D pass draws inside the same rect. |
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
| real-GPU page frames | `--gl egl` on an NVIDIA GB10 drops every textured draw from scattered page frames: the slot cabinet, a venue, a battle stage come back black for one frame while untextured lines, the 2D layers and the trace agree, and which frames moves with `--every`. The same pairs on SwiftShader agree to a few tenths of a percent. The pattern is tied to the page's antialiased drawing buffer: the same pairs under `--no-msaa` agree on `--gl egl` too, to a hundredth of a percent in the field and in a fight. A pair that fails on isolated frames with the trace agreeing is re-run with `--no-msaa` (or on SwiftShader) before it is read as drift. |
| startup `SIGSEGV` | A native child killed by `SIGSEGV` with empty stdout and stderr died in libXi before its event loop opened; spawn it through `legaia_parity::window_child`, which retries exactly that death once ([below](#a-native-child-that-dies-before-its-event-loop-opens)). |
| startup hang | A native child at 0 CPU that never maps is waiting on a wedged input-method server; scripted windows opt out of XIM ([below](#a-native-child-that-hangs-before-its-window-maps)). |

<a id="a-native-child-that-dies-before-its-event-loop-opens"></a>

## Native process that exits at startup

On an X11 display, `play-window` can die of `SIGSEGV` inside
`EventLoop::new`, before it has written a byte to stdout or stderr. The fault
is in libXi's lazy per-display setup, raced by `winit` 0.30's own ordering:

1. `EventLoop::new` selects XInput2 raw pointer and key events on the root
   window (`update_listen_device_events`), then makes its first libXi call,
   `XIQueryDevice` (`init_device`).
2. That first call runs `_XiCheckExtInit`, which `malloc`s libXi's extension
   record and fills its `vers` pointer only when an `XGetExtensionVersion`
   round trip returns.
3. A raw event read off the socket during that round trip is converted on the
   spot: `_XReply` -> `_XEnq` -> `XInputWireToCookie` -> `wireToRawEvent`,
   which asks `_XiCheckVersion` whether to copy the event's flags. That
   dereferences the unwritten `vers`; when the allocator recycled the chunk,
   the pointer is garbage.

Every frame of that chain is in the backtrace of a caught crash, and the
libXi offsets resolve by disassembly to the `malloc` in `_XiCheckExtInit` and
the `_XiCheckVersion` call in the raw-event converter. The trigger is anything
that moves the pointer or presses a key on the shared display while a child is
inside those few hundred microseconds: a person at the desktop or a
remote-desktop input device. That is why rungs launched together die
together. On a private `Xvfb` with pointer motion flooded through XTest, about
half of all launches die this way; with no input on the display, none do.
Flooding `XI_HierarchyChanged` instead does not reproduce it, because the
hierarchy converter never asks for the version.

Nothing in the engine can close the window. The `Display` is opened, the raw
events are selected and the first libXi call is made all inside
`EventLoop::new`, and the latest `winit` 0.30 release keeps this order. The
builder takes no device-event filter, and `listen_device_events` only exists
once `new` has returned, after the race. The pointer read at the fault is
ASCII text left in a recycled heap chunk, and running the child with
`GLIBC_TUNABLES=glibc.malloc.tcache_count=0:glibc.malloc.perturb=255` (every
`malloc` zero-filled, so the unwritten `vers` reads as null and the version
check fails safely) removes the crash under the same flood. That confirms
the mechanism, but it trades allocator speed in the whole process for one
startup window, so no host sets it.

The upstream fix belongs in `winit`'s X11 `EventLoop::new`: make the first
libXi call before any XInput2 selection on the root window, or query devices
over its XCB connection (`xinput_xi_query_device`) instead of Xlib's
`XIQueryDevice`, which takes libXi's lazy setup off the path. On the libXi
side, `_XiCheckExtInit` would need to clear `vers` before its round trip.

Until then the programs start over by themselves. `legaia-engine` (the play
window and the launcher), Legaia Explorer and the asset viewer create their
event loops under `legaia_app_theme::startup_guard`: while `EventLoop::new` runs, `SIGSEGV`
replaces the process image with a fresh copy of itself (`execve` of
`/proc/self/exe`, same arguments). The pid and the standard streams carry
over, so a launcher, a capture driver or a film run sees one child that wrote
a `[retry]` line on stderr before its ordinary output. Nothing has been drawn,
played or written by then, so the second start repeats nothing.
`LEGAIA_DIAG_X11_STARTUP_RETRY` counts the starts across the `execve`; after
five fresh starts the fault kills the process as before, which bounds a defect
that repeats. With pointer motion flooded through `xdotool` on a private
`Xvfb`, eight launch loops at once, about one start in eight dies in libXi;
with the guard every launch opens its event loop.

The launchers that wait on `play-window` still relaunch this death once, for a
child built without the guard or one that used up its starts. The child logs
`play-window: event loop open` as soon as `EventLoop::new` returns, and a
`SIGSEGV` without that line is the startup race:

| Launcher | Where | On a second startup death |
|---|---|---|
| `native_minigame_ladder`, the retail-compare image channel | `legaia_parity::window_child::output_retrying_startup_race`, reading the child's stderr | returns the failure; a `[retry]` line names the first |
| Legaia Explorer's Play button | `legaia_explorer::launch::Game::poll`, reading the game's log file | an error line saying the game crashed twice while opening its window and can be started again |

The film driver (`scripts/ci/cast-sequence.py`) has no relaunch of its own and
relies on the guard. Legaia Explorer builds its event loop itself under the
guard and hands it to `eframe`, and each of the asset viewer's windows does the
same, so no desktop program opens its window outside it.

A `SIGSEGV` after the line is a different crash and is never relaunched.

<a id="a-native-child-that-hangs-before-its-window-maps"></a>

## Native process that hangs at startup

The second startup failure is a hang, not a death. `winit`'s X11 backend opens
an XIM input context at startup and waits for the input-method server
(`XMODIFIERS=@im=ibus` on a GNOME desktop) to reply. When that server stops
answering, every new window sits in `poll` at 0 CPU-seconds with one socket
to the X server. It never maps and logs nothing, while `xdpyinfo` and the
windows already open keep working. A wedged `ibus-x11` hung the full gate's
smoke captures and a CI job's minigame ladder this way. Pausing it
(`kill -STOP` on `ibus-x11`) reproduces the hang on demand.

A scripted `play-window` (`--screenshot`, `--screenshot-every`,
`--pad-script` or `--key-script`) sets `XMODIFIERS=@im=none` for itself in
`main`, before any thread starts, so a capture never waits on an input
method. A window a person plays keeps the desktop's input method. A hang in
an older binary clears with `ibus restart`, but a window already waiting stays
stuck on its dead connection.

Paired tick-locked and matching frame for frame: field walk and camera, the
dialogue box (typewriter, page hand, row scroll), the pause menu's Items /
Magic / Equip / Status / Options screens, the battle open (`Begin | Run`, the
command ring, `Auto | Command`, the arts arm, `Begin | Reselect`), the swing
with its numerals and `HIT` / `TOTAL` cluster, the spoils banner and the field
return, the overworld leader, and the title card.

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

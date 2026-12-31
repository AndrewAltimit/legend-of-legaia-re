# legaia-engine-shell

Top-level driver for the from-scratch engine reimplementation (Track 2). This
is the crate that turns extracted-disc bytes into a running, rendered scene:
it runs the shared game session (`legaia-engine-session`'s `BootSession`)
over the native outputs - `legaia-engine-render` (wgpu + software PSX VRAM)
and `legaia-engine-audio`'s cpal mixer - draws the shop-family screens
through `legaia-engine-screens`, and ships the `legaia-engine` command-line
tool.

End-user model: ship the engine, the user supplies the disc image. The
`--disc <bin>` flag on most subcommands reads `PROT.DAT` + `CDNAME.TXT`
straight out of a `.bin` image; `--extracted-root <dir>` reads the output of
`legaia-extract` instead.

## Library: the wiring layer

The session this host runs is `legaia-engine-session`'s, over the cpal
output: `legaia_engine_session::native::NativeSession`
(`BootSession<AudioOut>`) and `NativeAudioDirector`
(`AudioDirector<AudioOut>`), opened from an extracted tree or a disc image
([`native`](../engine-session/src/native.rs)). The crate root (`src/lib.rs`)
holds the glue around it:

- [`cutscene_av`](src/cutscene_av.rs) - STR (MDEC video + interleaved XA
  audio) windowed playback over the shared `psx_mdec::str_av` demux (the
  play page's too), paced by `engine-system::movie::cutscene::MovieClock`.
- [`replay`](src/replay.rs) - the `j-replay-v1` record/replay format
  (pad-transition capture + deterministic playback).
- [`scenarios`](src/scenarios.rs) - the engine integration-scenario manifest
  runner (boot a scenario headlessly, assert the SHA-256 of its `SaveFile`).
- [`xa_clip`](src/xa_clip.rs) - XA voice-clip dispatch arithmetic behind the
  `xa-cue` census.
- [`app`](src/app.rs) - the `legaia-engine` program itself: the clap
  command line, the subcommands and the launcher window. The binary is its
  `main`; the Android app runs the launcher and the game through
  `app::run_on_platform`, in one process.
- [`platform`](src/platform.rs) - the seam a host that is not a desktop fills
  in (`crates/android`): the input it reads, the file picker, the share sheet,
  the one event loop the windows take turns on. With nothing installed every
  window keeps its desktop path.
- [`touch_host`](src/touch_host.rs) - the on-screen controls
  (`legaia-engine-touch`) and the platform's input for either window: a touch
  on a button holds it, a touch elsewhere is a tap, a hold or a drag for the
  screen under it, and the controls' picture goes over the frame.
- [`window`](src/window.rs) - the `play-window` app and the `play-str`
  player. Its `F12` panel (`window::settings_panel`, also `Select` + `Start`)
  is a settings page over the launcher's live rows, a cheats page over the
  shared cheat list (`window::cheats_panel`, the play page's Cheats panel's
  twin), a scene list that enters any town, field area or overworld
  (`window::scenes_panel`, the play page's Scenes list's twin), a tools page
  of session-only debug switches and minigame entries
  (`window::tools_panel`) and the key list. [`window_placement`](src/window_placement.rs) reopens the launcher
  and the game window where they last closed. `window::HeadlessPlayWindow` is the same app with no window or
  renderer, stepped one display frame at a time with a given pad word and
  tick count: what `tests/host_frame_parity.rs` drives against the browser
  play page.

### Parity oracles

The "engine vs. retail" harnesses the trace subcommands drive - the VRAM,
mode, audio and PCM oracles, the recomp differential's `sim_trace`, and the
retail comparison corpus - live in
[`legaia-parity`](../parity/README.md).

The subcommands that call into it (`vram-oracle`, `mode-trace`, `sim-trace`,
`audio-trace`, `pcm-trace`, `retail-compare`, `cast-sequence-score`,
`audio-sweep`, `pcm-retail`, `seq-differential`, `cue-differential`) and the
play window's `LEGAIA_DIAG_CAST_SEQ` frame shots build only with the
default-off `oracles` feature:

```bash
cargo build -p legaia-engine-shell --profile release-test --features oracles --bin legaia-engine
```

Leaving parity out of the default build takes it off the host build's
critical path (`engine-core` -> `engine-session` -> `parity` ->
`engine-shell`), so an edit below the session relinks the play window
without the tool crate. A build without the feature names the feature when
asked for one of those subcommands. The capture drivers
(`scripts/ci/retail-compare.py`, `scripts/ci/cast-sequence.py`) pass it
themselves; the crate's tests name parity as a dev-dependency and run either
way.

## DLSS builds

`play-window`'s *Temporal AA* row can hand its resolve to NVIDIA DLSS Super
Resolution ([renderer-port](../../docs/subsystems/renderer-port.md#temporal-anti-aliasing-and-upscaling-enhancement-not-retail)).
The backend is the default-off `dlss` feature (engine-render's `dlss`, over
the `dlss_wgpu` crate), because the NVIDIA DLSS SDK it links cannot be
redistributed: no default build, CI job or wasm bundle needs or contains it.

Building one needs, on Linux or Windows (x86_64 or aarch64 - the SDK ships
`Linux_aarch64` and Windows arm64 libraries too, and the backend runs on an
aarch64 Linux NVIDIA GB10):

- the [DLSS Super Resolution SDK v310.9.1](https://github.com/NVIDIA/DLSS/tree/v310.9.1)
  cloned **outside this repository** under its licence, with `DLSS_SDK` set to
  its absolute path;
- the Vulkan headers, with `VULKAN_SDK` set to the folder holding their
  `include/` (the LunarG SDK, or `/usr` for a distro's `libvulkan-dev`), and
  clang (the bindings are generated at build time).

```bash
DLSS_SDK=/abs/path/to/DLSS VULKAN_SDK=/abs/path/to/vulkan/x86_64 \
  cargo build --release -p legaia-engine-shell --features dlss --bin legaia-engine
```

**Shipping it.** Copy the runtime library beside the binary -
`$DLSS_SDK/lib/Linux_<arch>/rel/libnvidia-ngx-dlss.so.310.9.1` on Linux,
`$DLSS_SDK/lib/Windows_x86_64/rel/nvngx_dlss.dll` on Windows - and include the
copyright and licence text from section 9.5 of
`$DLSS_SDK/doc/DLSS_Programming_Guide_Release.pdf` with the archive. Neither
the SDK nor the library is ever committed; the project's release archives are
built without the feature.

**At run time** the window first opens a Vulkan device through `dlss_wgpu`
(NGX's instance and device extensions) on an NVIDIA adapter and starts NGX.
Any step that fails - another vendor's card, no RTX, no library beside the
binary, a driver too old - opens the ordinary device instead, logs one line,
and the row reads *DLSS (uses TAA)*; a `Dlss` setting then resolves
with the engine's TAA. `LEGAIA_DLSS=0` skips the attempt;
`LEGAIA_DLSS_JITTER_SIGN=-1` flips the jitter sign handed to NGX, a check for
the convention on hardware. The *Upscale quality* row maps to DLSS's modes
(Native = DLAA, Quality, Balanced, Performance, Ultra Performance).

**The seam.** The renderer names no `dlss_wgpu` type outside
`renderer/dlss.rs`: the temporal pass hands its prep outputs (colour,
inverted depth, motion, jitter, exposure, reset, render and output sizes) to
a `TemporalUpscaler`, so another backend - a Streamline path for later DLSS
generations, for one - plugs in beside the NGX one without touching the TAA
plumbing.

The dependency is pinned at `dlss_wgpu` 6.0.0 by the publish cooldown
([dependency-policy](../../docs/tooling/dependency-policy.md)); 6.0.1 fixes
its `render_resolution` returning the minimum size, which the backend does
not rely on (it sizes the render rect from the engine's ladder inside
NGX's accepted range). The crate's own `mock` feature compiles it to an
empty crate (for its docs build), so it cannot stand in for the SDK here.

## Binary: `legaia-engine`

The CLI is the user-facing entry point. Run `legaia-engine --help` for the
authoritative list; the broad groups are:

| Group | Subcommands | What they do |
|---|---|---|
| Scene inspection | `info`, `list-scenes`, `clut-trace`, `man-scripts`, `xa-cue`, `config dump-cutscene-map` | Headless reports on a scene's resolved asset chain / dropped CLUTs / MAN field-VM scripts / XA voice-cue slots, plus the CDNAME→`MV*` map as an editable TOML. |
| Launch | *(no subcommand)* | The launcher screen: disc status and picker (native dialog, drag-and-drop, typed path), mod installs (a dropped `.lxpack` copied into `packs/`, a dropped `.ppf` applied to a copy in `patched/`) and the Mods page (packs on in order, passed as repeated `--expansion`; patched copies with their removal), the enhancement options, the key table that rebinds keys, *Play* boots `play-window --boot-ui` in a child process. |
| Launch | `launch --disc <bin>` | What the launcher's *Play* starts on that disc, with no screen; Legaia Explorer's *Play* runs it. |
| Run | `play`, `play-window`, `play-str`, `record` | Boot a scene headless (`play`) or in a wgpu window (`play-window`); play an MDEC movie (`play-str`); capture pad input to a replay (`record`). |
| Asset export | `export-glb` | Bake a scene (or `--all-scenes`) into textured world / NPC / animated-prop `.glb`s + a placement manifest for Unity/VRChat or Blender; `--items` exports every equipment item as animated item-alone / with-limb `.glb`s, `--party` the party's field forms as villager-shaped `.glb`s ([`docs/tooling/vrchat-world-export.md`](../../docs/tooling/vrchat-world-export.md)). |
| Mesh catalog | `mesh-catalog` | Measure a field scene's geometry pack into the expansion-pack borrowed-mesh catalog (labels kept) and draw a numbered contact sheet to label from ([`expansion-pack-maps.md`](../../docs/formats/expansion-pack-maps.md#the-mesh-catalog)). |
| Save / config | `save`, `load`, `config` | Disk-save smoke round-trip + the keyboard→pad input mapping. The window's own Save writes a block of `saves/memcard1.mcr` with the loaded scene as its resume point, and Continue / Load re-enter that scene before hydrating the world, as retail does; `save` / `load` / `--resume-save` still read and write LGSF slot files. `load --card <image>` reads a block out of a real PSX memory-card image instead ([below](#memory-card-images)). |
| Parity oracles | `vram-oracle`, `mode-trace`, `audio-trace`, `pcm-trace`, `sim-trace`, `retail-compare`, `cast-sequence-score`, `audio-sweep`, `pcm-retail`, `seq-differential`, `cue-differential` (these behind `oracles`), `replay`, `scenarios` | The harnesses above, plus the recomp differential's engine-side emitter, deterministic replay, the scenario-hash suite, the [retail comparison corpus](../../docs/tooling/retail-compare.md) and the [cast-sequence oracle](../../docs/tooling/cast-sequence-oracle.md). |
| Synthetic sessions | `inventory`, `equip`, `title`, `save-select`, `encounter`, `target-pick`, `chain-editor`, `seru-capture`, `gte-replay` | Drive one engine subsystem's state machine headless from a scripted input string - no disc required. |

### Memory-card images

The save screen's rack is retail's **two card ports**, each a memory-card
image. Port 1 is the window's own card, `memcard1.mcr` in the save directory
(the twin of the card the browser play page keeps in its storage), formatted
on first use - with every LGSF `slot_NN` file an older build left in the
directory written into it once, slot `N` into grid cell `N`. Port 2 is empty
until `--card <image>` mounts a real PSX memory-card image in it (`.mcr` /
`.mcd` / `.gme` / `.mcs`, whatever `legaia_save::emu::detect` recognises).
Both ports' fifteen blocks fill the preview grid off the same
`SaveFile::from_retail_sc_block` lift the browser rack uses; Load reads the
block's save, resuming into its own scene when it carries one, and Save
writes through `engine-menu-runtime::card_write::write_save_into_card` and writes the
image back to its file.

`legaia-engine load --card <image> [--block N]` is the headless half: it
prints the same world summary the slot path prints, off a card block instead
of an LGSF file. Without `--block` it takes the lowest block the card's
directory files a save in.

```bash
cargo build --release
# Boot town01 in a window, straight from a disc image:
./target/release/legaia-engine play-window --disc "Legend of Legaia (USA).bin"
# Headless 600-frame tick, logging scene transitions + BGM events:
./target/release/legaia-engine play --scene town01 --disc <bin> --frames 600
# Play a cutscene movie with synced audio:
./target/release/legaia-engine play-str MOV/MV1.STR --disc <bin>
# Deterministic headless-ish screenshot (offscreen readback, no scrot/xdotool):
# open the pause menu, walk down to Status, capture at tick 140.
./target/release/legaia-engine play-window --disc <bin> --scene town01 \
  --screenshot status.png --screenshot-tick 140 \
  --pad-script "40:Start,60:Down,64:Down,68:Down,72:Down,80:Cross"
```

`--screenshot PATH` renders one frame into an offscreen `COPY_SRC` texture
(`Renderer::capture_rgba`) at `--screenshot-tick N` and writes a PNG, then exits -
no `scrot` screen-scrape. `--pad-script "TICK:BUTTON,..."` injects one-tick pad
edges keyed on the world-tick counter, replacing `xdotool` for menu navigation.
A screenshot run ignores host keyboard, mouse and focus events, and opens no
gamepad, so a window that takes focus on a shared desktop captures the same
frame every time.

An interactive `play-window` reads every connected gamepad through gilrs
(`window::gamepad`, default `gamepad` feature; Linux links libudev), folded
through the player's controller table (`legaia_engine_system::gamepad::GamepadMapping`,
the `[gamepad]` half of `legaia-input.toml`, rebound on Key Config) at the
options' stick dead zone - the fold the browser pages run too. Controllers
that come and go are named on the notice line; every connected one drives the
player. `window::pad_watch` decides per controller whether gilrs' button names
hold. A controller with neither a database row nor a driver that names its
buttons folds through the table's raw half, and each controller's ids, reader,
layout and first inputs go to the log. `--no-default-features` builds a
keyboard-only window. `window::rumble` drives the motors, with gilrs' own force
feedback off: gilrs writes to every controller 20 times a second, idle or not.
The launcher closes the controllers while the game it started runs.
Pair with `mednafen-state vram-dump --display-crop` to diff engine output against
retail framebuffers.

In `play-window`, the `F2` key toggles a master audio mute: the mixer's output
gate zeroes the rendered frames while the sequencer / SPU / XA stream keep
ticking, so unmuting resumes mid-track in sync. The state persists in
`legaia-options.toml` (the engine-only `muted` knob next to the retail
options rows) and the HUD status line reflects it. The runtime toggles are
function keys where they can be: a letter is a pad-bindable key name, so
binding one to a toggle takes that pad button from the player (`V` is Square in
the browser page's default table).
Four option hotkeys stay letters (`I`, `R`, `T`, `Y`), and the window's dev and
minigame keys are `Ctrl` chords on their letter, so every other letter can
carry a button.

`F11` or `Alt+Enter` toggles borderless fullscreen (`Enter` alone stays
Start) and remembers it in `legaia-options.toml` beside the window size, a
multiple of 320x240. `--fullscreen` / `--windowed` / `--window-scale N`
override both for one session; a `--screenshot` run ignores them.

In `play-window`, five minigames run as suspending scene modes driven by their
from-scratch rules engines. Each shows its own HUD and restores the interrupted
scene when it ends; press the same chord again to quit. Each key is a `Ctrl`
chord so its letter stays free for the pad bindings.

| Key | Minigame | Rules engine | Table source | Controls |
|---|---|---|---|---|
| `Ctrl+K` / `Ctrl+U` | Noa dance rhythm (`Ctrl+U` = the how-to dance with the Disco King tutorial) | `legaia_engine_minigames::dance` | dance overlay PROT 0980 | Square/Circle/Triangle are the three arrows (the retail pad bits) |
| `Ctrl+L` | Fishing | `legaia_engine_fishing::fishing` | fishing overlay PROT 0972 | Cross casts then reels, Square is the second reel button; `Ctrl+P` opens the point-exchange prize list |
| `Ctrl+O` | Casino slot machine | `legaia_engine_minigames::slot_machine` | slot overlay PROT 0975 | Square / Cross / Circle spin and stop the reels / Cross collects |
| `Ctrl+B` | Baka Fighter duel | `legaia_engine_minigames::baka_fighter` | Baka Fighter overlay PROT 0976 | Square / Circle / Cross throw the three rock-paper-scissors attacks (the special is the auto-finisher, no button); Left / Right pick NEXT GAME / PAY OUT after a win |
| `Ctrl+M` | Muscle Dome contest | `legaia_engine_minigames::muscle_dome` (the leg session is `legaia_engine_battle_menus::muscle_dome_session`) | hand tables from battle overlay PROT 0898; card costs from the lead's player-file swing records | Left/Right/Up/Down queue the four direction commands under the AP budget, Cross confirms/continues |

Payouts and rewards land in real party state: a slot spin is the retail flat
3-coin bet across all five paylines (1 coin during a feature) and quitting
cashes the balance out into the casino coin bank; a best-of-3 Baka Fighter
match win's prize runs through the retail tally into the casino coin bank
(NEXT GAME climbs the ladder, PAY OUT or a loss ends the visit); a Muscle
Dome win credits the reward Seru through the capture kernel.

In `play-window`, when the booted disc was randomized with `--seru-trade`,
talking to a shop merchant (the field-VM op-`0x49` trigger) shows a top-level
**Buy / Sell / Trade / Exit** menu; the **Trade** row opens that vendor's
seru-for-seru offers (pick an offer, confirm yes/no) - the from-scratch UI for the
randomizer's swaps, keyed to the shop you're standing in.

### Binary source layout

The native window is library code: [`window`](src/window.rs) + `src/window/`
holds the winit + wgpu drivers - the `play-window` / `record` engine viewer
(`PlayWindowApp`, its `event_handler/` for input and the redraw passes, and
per-screen modules such as `battle`, `hud`, `minigames`, `screens`) and
the `play-str` movie player (`str_player`), plus their geometry / asset
helpers - and [`host_setup`](src/host_setup.rs) the session helpers it shares
with the headless subcommands. The program is split into modules under
`src/app/` (the module root `src/app.rs` keeps only
`main` + the clap dispatch):

- `cli.rs` - the clap `Cli` / `Cmd` / `ConfigCmd` definitions (the help text
  doubles as the user-facing per-subcommand docs).
- `control.rs` (feature `test-control`, never in a release) - the test control
  server a script drives a running game through
  ([android.md](../../docs/tooling/android.md#test-control)); its commands on
  the play window are `window/control_host.rs`
- `commands.rs` + `commands/` - the headless subcommand implementations
  (`info`, `run`, `replay`, `trace`, `vram`, `sessions`, `export_glb`: scene
  inspection, the oracle drivers, save/load, and the synthetic-session
  drivers).
- `launcher_window.rs` - the no-subcommand launcher screen (engine
  text overlay + `rfd` native file dialog). Its settings / validation / option rows /
  decision logic is the library module `launcher` (`src/launcher.rs`), unit
  tested without a display or a disc; the user-facing description is
  [`launcher.md`](../../docs/guides/launcher.md).
  The file dialog runs on its own thread (`FileQuestion::ask_in_background`),
  so the window keeps drawing and says what it waits for; `Esc` drops the
  wait and opens the in-window finder.
  On a Wayland session the picker opens through XWayland (winit has no
  Wayland drag-and-drop; `legaia_app_theme::drop_backend`, which Explorer
  shares); on Windows a double-clicked engine frees the console
  Explorer gave it. A `launcher.toml` that does not parse is set aside as
  `launcher.toml.broken` before anything is saved (`launcher::open_settings`,
  over `legaia_app_theme::settings_file`), and the disc card names it.

A second binary, `legaia-launch` (`src/bin/legaia-launch.rs`), is the
double-click entry the release archive ships as `Legend of Legaia` (Linux)
and `Legend of Legaia.exe` (Windows): a stub that starts `legaia-engine` from
the archive's `command-line-tools/` folder (or beside it, in a `cargo
build`), so the archive's top folder holds only what a player opens. On
Windows it is a `windows`-subsystem program and starts the engine with no
console window; [`releases.md`](../../docs/tooling/releases.md#windows-the-console-window)
says why it is a stub rather than a subsystem switch on the engine. A lone
file argument (what "Open with" or a drop on the icon passes) goes to the
launcher as the hidden `--open <file>`, which takes it as a drop on its
window; any other arguments pass through unchanged. A failure of its own (no
engine found, the engine would not start) goes to a message box, on Linux too
when standard error is not a terminal; on Windows, where it runs the engine as
a child, a failure the engine did not report itself is told in
`legaia_app_theme::game_exit`'s words with the reason from the engine's
standard error.

`build.rs` embeds the game icon into both Windows executables
(`legaia_app_theme::win_icon`), and `legaia-engine` gives every window it
opens the same icon (`legaia_engine_render::window::set_app_icon`).

## Tests

Integration tests live in `tests/`. The disc-gated ones (scene-asset chains,
VRAM / audio / PCM parity, world-map liveness) skip and pass when
`LEGAIA_DISC_BIN` is unset; the save round-trips key on `~/.mednafen/sav/`.
See the disc-gated-test note in the top-level `CLAUDE.md`.

## See also

- [`docs/subsystems/engine.md`](../../docs/subsystems/engine.md) - from-scratch
  engine architecture and boundaries.
- [`docs/subsystems/boot.md`](../../docs/subsystems/boot.md) - the retail
  boot sequence this mirrors.
- [`docs/tooling/determinism-replay.md`](../../docs/tooling/determinism-replay.md)
  - the `j-replay-v1` format and the determinism cargo-test.

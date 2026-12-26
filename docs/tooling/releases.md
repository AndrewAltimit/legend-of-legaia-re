# Tagged-release binary pipeline

Pushing a `v*` tag builds the project's programs for each platform and attaches
them to that tag's GitHub release. GitHub releases are the only distribution
channel, and nothing is published to crates.io.

The archives contain compiled programs and the project's own text files. No step
reads a disc image, and no game data is ever packaged.

| Piece | Lives in | Role |
|---|---|---|
| Release workflow | [`.github/workflows/release.yml`](../../.github/workflows/release.yml) | Tag trigger, test gate, the two build jobs, publish |
| Toolchain provisioning | [`scripts/ci/setup-cross-toolchain.sh`](../../scripts/ci/setup-cross-toolchain.sh) | Per-target cross toolchain, idempotent |
| Build + package | [`scripts/ci/release-build.sh`](../../scripts/ci/release-build.sh) | Per-target build, staging, archive, checksum |
| Android APK | [`scripts/android/build-apk.sh`](../../scripts/android/build-apk.sh), [`setup-android-sdk.sh`](../../scripts/android/setup-android-sdk.sh) | The signed arm64 APK ([android.md](android.md)) |
| Android signing | [`scripts/ci/setup-android-signing.sh`](../../scripts/ci/setup-android-signing.sh), [`android-sign-apk.sh`](../../scripts/ci/android-sign-apk.sh) | The key, its secrets, and the signer check ([below](#the-android-signing-key)) |

## Cutting a release

```bash
git tag v0.2.0
git push origin v0.2.0
```

The workflow runs the tests, builds each target, creates the release for the tag
if it does not exist, and attaches the archives to it.

The release's notes are written for players, from the bodies of its pull requests
([`release-notes.md`](release-notes.md)).

The workflow has five jobs:

| Job | Runner | Does |
|---|---|---|
| `verify` | self-hosted | `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace` |
| `build-cross` | self-hosted (arm64 Linux) | the two Linux targets and Windows; uploads the archives as a workflow artifact |
| `build-macos` | GitHub-hosted `macos-15` | the universal macOS archive; uploads it as a workflow artifact |
| `build-android` | self-hosted | the Android APK, after `verify` ([android.md](android.md)) |
| `publish` | self-hosted | `needs` all the others; checks every archive's hash, writes `SHA256SUMS`, makes the one release edit with the runner's `gh` |

Only `publish` edits the release. It waits for the tests and for every build job,
so a release never has a platform missing, and `SHA256SUMS` covers every archive. `publish` also
fails if any of the five expected files is absent. `build-macos` runs
in parallel with `verify`. The repository is public, so the hosted macOS minutes
are free, and nothing it builds is published until the tests pass. A tag containing `-` (say `v0.2.0-rc1`) is
marked as a prerelease.

To rehearse without touching a release, use the `workflow_dispatch` trigger
(Actions tab, or `gh workflow run release.yml -f tag=<ref>`). It runs every job
(the tests, all four builds and the checksums) and leaves the archives as
workflow artifacts. It publishes nothing unless the `publish` input is checked.
A dry run takes any ref, including a branch (a `/` in it becomes `-` in the
archive names). Publishing takes only an existing tag. `publish` refuses anything
else before the release step, because the release action would otherwise create a
new tag.

## Target matrix

The self-hosted runner is arm64 Linux, so the Windows and x86_64 Linux builds are
both cross-compiles.

| Target | Toolchain | Contents |
|---|---|---|
| `aarch64-unknown-linux-gnu` | Native | `Legend of Legaia`, `Legaia Explorer`, every command-line binary |
| `x86_64-pc-windows-gnu` | mingw-w64 cross | `Legend of Legaia.exe`, `Legaia Explorer.exe` (both GUI-subsystem), every command-line binary |
| `x86_64-unknown-linux-gnu` | `cargo-zigbuild` cross + amd64 ALSA / libudev sysroot, glibc pinned to 2.28 | As `aarch64-unknown-linux-gnu` |
| `aarch64-linux-android` | NDK r29 sysroot with the system clang; x86_64 build tools under `qemu-x86_64` | `legend-of-legaia-<version>-android-arm64.apk`: the launcher and the game in one app |
| `universal-apple-darwin` | Native on a macOS runner: `aarch64-apple-darwin` + `x86_64-apple-darwin`, fused by `lipo` | `Legend of Legaia.app`, `Legaia Explorer.app`, every command-line binary |

The per-target binary list is declared explicitly in `release-build.sh`, and
the script fails if an expected binary is missing from the build output.

## Archive layout

The top folder of an archive contains only what a user should open: the game and
Legaia Explorer, `README-PLAY.txt`, the license files, the bundled `packs/`
and `languages/`. Every command-line
program is in `command-line-tools/` below it:

```
legaia-tools-<version>-<target>/
    Legend of Legaia            (.exe on Windows, .app on macOS)
    Legaia Explorer             (.exe on Windows, .app on macOS)
    README-PLAY.txt
    LICENSE  LICENSE-MIT  THIRD-PARTY-LICENSES.txt
    packs/
        sample.lxpack          the Sample Expansion Pack
    languages/
        de.yaml  es.yaml  ...   the community language packs
    command-line-tools/
        README.txt              every tool, one line each
        legaia-engine           the engine: launcher, play-window, every subcommand
        asset-viewer
        legaia-extract  legaia-mod  legaia-patcher  asset  tim  tmd  vab  ...
```

`Legend of Legaia` on Linux and Windows is the `legaia-launch` stub
(`crates/engine-shell/src/bin/legaia-launch.rs`): it starts
`command-line-tools/legaia-engine` with the same arguments (a single file
argument, from "Open with" or a file dropped on the icon, becomes `--open
<file>` for the launcher). On Linux it uses `exec`, so a terminal sees the
engine's own output and exit status. On Windows it starts the engine as a child
of a GUI-subsystem program ([below](#windows-the-console-window)). The
engine stays in the tools folder because it is also the archive's largest
command-line program; one copy serves both uses. `Legaia Explorer` is the
`legaia-explorer` binary under a readable name. On macOS both are `.app`
bundles and no bare GUI binary sits at the top.

The stub and Explorer's *Play* button find the engine through
`legaia_app_theme::release_layout::find_engine`: in each of the four folders
above the program, the engine in that folder (a `cargo build` puts every
binary side by side), in its `command-line-tools/`, then inside a `Legend of
Legaia.app` there. Explorer inside `Legaia Explorer.app/Contents/MacOS/`
reaches the archive folder three levels up. The release smoke-runs the staged
`Legend of Legaia --version` on the native row, which exercises that lookup.

### The bundled expansion pack

`packs/sample.lxpack` is [`packs/sample/`](../../packs/sample/README.md)
bundled by `asset expansion bundle` while the archive is staged. The bundler's
output is deterministic, so every archive has the same bytes. It refuses a pack
that fails validation, which includes the
[no-disc-bytes rule](../formats/expansion-pack.md#the-no-disc-bytes-rule), so
the pack contains only disc coordinates and its own art and audio. A cross
target cannot run its own `asset`, so its row bundles with a
host build; the native and universal macOS rows use the staged binary.

The game finds the folder through
`legaia_app_theme::release_layout::find_bundled_packs`: the first `packs/`
folder in the four folders above the running program. This is the same search as
`find_engine`, and it reaches the archive's top level from
`command-line-tools/` and from inside a `.app`. A `cargo build` in
`target/<profile>/` reaches the checkout's `packs/` the same way. The
launcher's *Mods* page lists the packs it finds there
and in the per-user packs folder (an installed copy of a pack id hides the
bundled one), `legaia-engine packs` lists both folders, and
`play-window --expansion sample` resolves the id in the same order.

### The language packs

`languages/` holds the community language packs of `site/lang/`, copied
unchanged. They contain translations and disc coordinates, no text of the
game's own. `legaia_app_theme::release_layout::find_bundled_languages` finds the
folder with the same search, and the launcher's *Mods* page lists one row per
pack ([Playing in another
language](../guides/installing-mods.md#playing-in-another-language)).

### Updating in place

The launcher and Explorer look for a newer release when they start
([`crates/updater`](../../crates/updater/README.md)): the GitHub API's latest
release, compared with the version the build was made for. When it is newer and
has this platform's archive and `SHA256SUMS`, the launcher shows
an *Update to x.y.z* button beside *Play online* (with a controller, press Down
from *Play online*). Explorer shows the button in its top bar, beside *Play*.
One click downloads the archive, checks its SHA-256 against `SHA256SUMS`,
unpacks
it in `.legaia-update` inside the release folder and moves each file over its old copy; the
program then starts again from the same path. A running program's file is
renamed aside (`.update-old`) rather than overwritten, which Windows
allows, and the next start removes it.

No file in the archive has the name of a player's file: settings, saves and logs
are in the per-user folders, or in `portable-data` beside a `portable.txt`
([portable mode](../guides/playing-and-viewing.md#portable-mode)). An update
replaces only what the archive ships and leaves anything added there. The folder keeps its name, with the
old version in it. Only a release build in an unpacked archive offers
updates; `LEGAIA_NO_UPDATE_CHECK=1` turns the check off, and
`LEGAIA_UPDATE_AS_VERSION=<x.y.z>` checks as that release, so that a local build
can show the button. The Android app runs the same check and button and
installs the release's APK through the system's package installer instead
([android.md](android.md#updates)). The programs fetch and unpack through the
system's `curl` and `tar` (Windows' own, in `System32`), so they link no TLS
stack, and they accept only assets served from this repository's release
downloads.

The site's launcher picture (`site/img/desktop/port-launcher.jpg`) is a
scripted capture: `LEGAIA_LAUNCHER_SCREENSHOT=<png>` writes the launcher's
first frame and exits, and with `LEGAIA_UPDATE_AS_VERSION` set it waits for
the check, so the *Update* button is in the frame. The program must sit in a
`command-line-tools/` folder for the check to run, and a build with
`LEGAIA_RELEASE_VERSION=<x.y.z>` heads the screen with that version. Run it
under `xvfb-run` with `HOME` (and `XDG_CONFIG_HOME` / `XDG_DATA_HOME`) on a
scratch folder holding the disc as `Downloads/Legend of Legaia (USA)/...`,
so the disc card shows no real home folder or user name.

## Icons

The game and Legaia Explorer have their own icons, original artwork in
[`crates/app-theme/icons/`](../../crates/app-theme/README.md#icons-and-program-locations)
(no game asset is drawn from). `make_icons.py` there draws them and writes the
SVG, PNG, `.ico` and `.icns`; the outputs are committed, so a release build
never runs it.

| Where | How |
|---|---|
| Windows executables | `build.rs` in `engine-shell` and `explorer` calls `legaia_app_theme::win_icon::embed_in_bins`, which compiles a one-icon resource with `x86_64-w64-mingw32-windres` (part of mingw-w64, already a provisioning requirement) and links it into `Legend of Legaia.exe`, `legaia-engine.exe` and `Legaia Explorer.exe`. Other targets skip it; no crate dependency is added. |
| macOS bundles | `make_app` copies the `.icns` into `Contents/Resources/` and names it in `CFBundleIconFile`. |
| Window icons | The engine (`legaia_engine_render::window::set_app_icon`, from the PNG) and Explorer (`ViewportBuilder::with_icon`) set it at runtime: the title bar and task switcher on Windows and X11. macOS shows the bundle's icon and Wayland the desktop entry's, so neither takes a window icon. |

`release-build.sh` reads the `.rsrc` section of the three Windows executables
and fails unless each contains an icon group (`RT_GROUP_ICON`), because a build
host without a resource compiler only warns at build time.

### macOS

Apple's SDK cannot be redistributed onto a Linux runner, so macOS builds on a
GitHub-hosted macOS runner instead. `universal-apple-darwin` is not a rustc
triple; it is the release's name for "both macOS slices in one file".
`release-build.sh` builds the workspace for `aarch64-apple-darwin` and
`x86_64-apple-darwin`, then `lipo -create` fuses each binary into
`target/universal-apple-darwin/release/`, and the rest of the script stages it
like any other target. The deployment target is macOS 11, the arm64 floor.
cpal's macOS backend is CoreAudio, so ALSA is not needed.

The archive's top folder contains `Legend of Legaia.app`, a minimal bundle
(an `Info.plist`, the icon and a copy of `legaia-engine`) so a Finder user
double-clicks an app. Started without arguments the engine runs its launcher,
which needs no terminal. `Legaia Explorer.app` wraps `legaia-explorer` the
same way; one `make_app` helper in the script builds, lints and signs both. `CFBundleVersion` takes the version with any prerelease suffix cut
(macOS wants dot-separated integers there); `CFBundleShortVersionString` keeps
the full string. The script lints the `Info.plist` with `plutil` and verifies
the seal with `codesign --verify --deep --strict` after signing, so a malformed
bundle fails on the runner. The bundle is ad-hoc signed
(`codesign --sign -`): arm64 macOS
refuses to run unsigned code, and an ad-hoc signature is enough for it. The
bundle is not notarised, because that needs a paid Apple Developer identity.
Gatekeeper therefore asks the user to confirm the first launch, and
`README-PLAY.txt` gives the steps.

The script stays inside bash 3.2 and BSD userland on this path: archives are
written with plain `tar -czf` when the host tar is not GNU tar (the GNU
normalising flags do not exist on BSD tar), and checksums fall back to
`shasum -a 256`, which writes the same `hash  name` lines as `sha256sum`.

### Windows: the console window

`legaia-engine.exe` is a console program, and a console program started
from Explorer gets a console window of its own. The Windows archive therefore
has `Legend of Legaia.exe` at its top level. This is the `legaia-launch` binary,
renamed at staging. It is a `windows`-subsystem stub that starts
`command-line-tools\legaia-engine.exe` with `CREATE_NO_WINDOW` and returns its
exit status. Being a GUI program, the
stub never gets a console, and the engine (and the game process its launcher
spawns, which inherits the engine's hidden console) never shows one. A failure
to start the engine, or a non-zero exit, is reported in a message box, since
the stub has nowhere to print. `README-PLAY.txt` points players at the stub.

The engine itself is not a GUI program (`#![windows_subsystem = "windows"]` with
`AttachConsole(ATTACH_PARENT_PROCESS)` for use in a terminal) because its
subcommands would stop working properly there. `cmd.exe` does not wait for a
GUI-subsystem program, so the output appears after the next prompt and
`%ERRORLEVEL%` is lost, and the engine's trace subcommands are often used in
pipes. A second, GUI build of the engine would double the archive's largest file.
The stub adds a few hundred kilobytes.

A double-click on `legaia-engine.exe` itself also works: with no
subcommand, when the engine is its console's only process (Explorer made the
console for it), it calls `FreeConsole` and starts the game child with
`CREATE_NO_WINDOW`. The console still appears for a moment, which the stub avoids.
`LEGAIA_KEEP_CONSOLE` keeps the console for debugging. When the engine is started
from a terminal, the console is shared and stays.

`asset-viewer.exe` is a `windows`-subsystem program, so File Explorer never makes
a console for it. Every one of its subcommands opens a window, its output is not
used in pipes, and a double-click with no extraction beside it shows a dialog
(`first_run` in `crates/asset-viewer`). At start it calls
`AttachConsole(ATTACH_PARENT_PROCESS)` and opens `CONOUT$` / `CONIN$` for
any standard handle that is not already a file or a pipe, so `--help`, the
printed first-run guide, the log and errors still reach the terminal it was
typed into, and redirection (`> help.txt`, `| more`) keeps working. The
drawback is the one described above: `cmd.exe` returns its prompt while the viewer
runs and does not see its exit code. `start /wait asset-viewer ...` restores
both, and the tools folder's `README.txt` says so.

`release-build.sh` reads the PE optional header of the staged files and fails
unless the stub is subsystem 2 (Windows GUI) and the engine subsystem 3
(console). The same check requires subsystem 2 for `Legaia Explorer.exe` and
`asset-viewer.exe` (see below), and the [icon check](#icons) runs over the same
three files.

### Legaia Explorer

`legaia-explorer` ([`crates/explorer`](../../crates/explorer/README.md)) is the
desktop asset browser and extractor, the archive's entry point for a user who
does not want a terminal. It ships on every target and differs from the other
GUI binaries in three ways:

- It has no console on Windows. Its command line takes one optional path to
  open, `--version` and `--help`, so unlike the engine it is a
  `windows`-subsystem program itself (`#![cfg_attr(windows,
  windows_subsystem = "windows")]`) and needs no launcher stub. Its
  `--version` prints only when a console is attached.
- It uses OpenGL and not wgpu. It draws through `eframe` on the glow backend: it
  draws only egui's own meshes, so it links no wgpu at all. On Linux it opens
  libGL / libEGL and X11 / Wayland at runtime (dlopen), so the cross builds
  need nothing beyond the ALSA sysroot the engine already uses; on Windows it
  imports only system DLLs (`opengl32.dll` among them).
- It has its own bundle on macOS. `Legaia Explorer.app` sits beside `Legend of
  Legaia.app`; Gatekeeper's first-launch confirmation applies to it the same
  way. On Linux and Windows it ships as `Legaia Explorer` / `Legaia
  Explorer.exe`, at the top level rather than in `command-line-tools/`.

`README-PLAY.txt` has a "browse and extract" section that points at it,
and the release smoke-runs `legaia-explorer --version` next to the engine's.

<a id="why-windows-is--gnu-rather-than--msvc"></a>

### The Windows ABI

`x86_64-pc-windows-gnu` links through mingw-w64, which apt packages as an
arm64-hosted compiler emitting x86_64 PE objects. The whole workspace crosses
cleanly this way, GUI binaries included: wgpu, winit and cpal all build, and
cpal's Windows backend is WASAPI, so there is no ALSA dependency to satisfy.
The MSVC ABI would need `cargo-xwin` and a downloaded Microsoft SDK; the gnu
ABI produces working `.exe`s with a toolchain the runner already has.

### The engine's main-thread stack

The play window's event loop runs on the main thread, and its first scene
load needs more than 1 MiB of stack. An MSVC link reserves 1 MiB, mingw
2 MiB, and Linux and macOS give the main thread 8 MiB, so an MSVC build
overflowed on the first scene, and the mingw build had twice that. `crates/engine-shell/build.rs` reserves 8 MiB
for `legaia-engine` on every Windows link (`/STACK` for msvc,
`-Wl,--stack` for gnu); `objdump -p` on the cross-built exe reads
`SizeOfStackReserve 0x800000`.

### Checking a Windows build on a desktop

An MSVC build on a Windows machine (`cargo build --release -p
legaia-engine-shell --bin legaia-engine`) is the quickest check of a change to
the desktop program there. Two things go wrong easily:

- A program started over SSH runs in session 0, which has no visible
  desktop. The window opens but never receives a redraw, so a
  `--screenshot` run builds its pipelines and then never finishes. Start it
  in the logged-on user's session instead, through a scheduled task with an
  interactive principal (`New-ScheduledTaskPrincipal -LogonType
  Interactive`).
- A script that is not DPI-aware reads scaled coordinates. PowerShell's
  `GetWindowRect` on a monitor at 125 % reports 2048 x 1152 where the engine
  (DPI-aware) and `window-placement.toml` hold 2560 x 1440 physical pixels.

`--key-script` and `--pad-script` drive the game in such a run (a
`Ctrl+N` opens the name entry, a pad route reaches the Key Config screen,
a key press binds there), but they inject keys past winit. Windows' own
key path is reached by posting `WM_KEYDOWN` / `WM_KEYUP` to the game
window with the key's scan code (and the extended bit for the arrows and
keypad `Enter`) in `lParam`: winit maps the scan code to its physical key as it
does for a keyboard, and no other window receives the key. That covers the bound
keys, the option hotkeys and a
whole Key Config rebind (keypad `Enter` onto Cross, written to
`legaia-input.toml`, then pressed as Cross). It does not cover `Ctrl`
chords: winit reads modifiers with `GetKeyState`, which a posted message
does not change. Those need `SendInput` and the keyboard focus, so test them only
on a desktop that nobody else is using.

Taking the picture with `PrintWindow` (flag `PW_RENDERFULLCONTENT`)
rather than a screen copy captures the game window even while another
window covers it.

Fullscreen on a second monitor is checked by a script and not by a test, because it
needs two monitors under a real window manager. With
`LEGAIA_ENGINE_CONFIG_DIR` pointing at a scratch folder, a
`window-placement.toml` saved on the second monitor and a non-scripted
`play-window --fullscreen`, the window must open filling that monitor; moved
to the other monitor (`SetWindowPos`) and closed with two `WM_CLOSE`s (the
first only asks), the saved corner must move onto it, and the next start
must open there. Linux has no automated version of this check: winit enumerates X11 monitors
by RandR CRTC, Xvfb has one, and it refuses virtual monitors
(`xrandr --setmonitor`), so unit tests
(`legaia_app_theme::placement::fullscreen_close_position`) cover the rule and the
Windows script covers the window handling.

<a id="why-x86_64-linux-needs-an-alsa-sysroot"></a>

### The ALSA sysroot for x86_64 Linux

`legaia-engine` and `asset-viewer` reach cpal, whose Linux backend binds
`alsa-sys`. `alsa-sys` resolves `libasound` through `pkg-config` at build
time, so cross-compiling it to x86_64 needs an **x86_64** `libasound`. An
arm64 runner has only the arm64 one, and pkg-config refuses to use a library of
another architecture in an x86_64 link. `legaia-engine`'s
controller input (gilrs, behind its default `gamepad` feature) binds
`libudev-sys` the same way and needs an x86_64 `libudev`, so the sysroot
contains both. The rest of the workspace is ALSA- and udev-free and crosses
without any of this.

apt cannot supply the x86_64 copy on an arm64 Ubuntu. Arm64 Ubuntu uses
`ports.ubuntu.com`, which publishes no amd64 packages, so the usual multiarch
commands fail:

```text
dpkg --add-architecture amd64 && apt update
  N: Skipping acquire of configured file 'main/binary-amd64/Packages' as
     repository '...ubuntu-ports... noble InRelease' doesn't support
     architecture 'amd64'
apt install libasound2-dev:amd64
  E: Unable to locate package libasound2-dev:amd64
```

The amd64 packages live on `archive.ubuntu.com` instead. Making multiarch work
would mean pinning the existing `ports` entries to `arm64` and adding a second
`archive.ubuntu.com` source restricted to `amd64`. That is a permanent change to
the runner's apt configuration and needs root.

`setup-cross-toolchain.sh` avoids that: it fetches the four amd64
`.deb`s (`libasound2-dev`, `libasound2t64`, `libudev-dev`, `libudev1`) straight from `archive.ubuntu.com` and unpacks them with `dpkg -x`
into `$LEGAIA_RELEASE_CACHE/sysroot-amd64`. This needs no root, does not change the
apt sources and installs nothing system-wide. `release-build.sh` then points pkg-config at
that sysroot (`PKG_CONFIG_SYSROOT_DIR` + `PKG_CONFIG_LIBDIR`, with
`PKG_CONFIG_ALLOW_CROSS=1`).

Two details matter:

- Package versions are looked up in the `noble` suite index and are not
  hardcoded. Ubuntu drops superseded `.deb`s from the pool, so a literal
  filename would 404 the first time a security update landed. The suite is
  pinned to `noble` rather than tracking the host: linking against an older
  libasound is the safe direction, since a binary linked against a *newer* one
  can reference a symbol the user's runtime lacks.
- The link needs `-Wl,--allow-shlib-undefined`. libasound is built against a
  newer glibc than the 2.28 pin, so its own internal references
  (`pow@GLIBC_2.29`, `dlclose@GLIBC_2.34`, ...) cannot resolve in this link.
  libasound is a shared dependency, so the user's own copy and glibc supply them at
  runtime. The flag relaxes the check only for symbols undefined inside shared
  libraries, and undefined references from the project's own objects still fail
  the link. The glibc pin still holds: `release-build.sh` checks it in the built
  symbol table (`objdump -T`).

The binaries record `NEEDED libasound.so.2` (and `legaia-engine` also
`libudev.so.1`) and bind them at runtime, so a user needs ALSA and udev, which
every mainstream desktop Linux has. A sysroot built before libudev joined
it is topped up on the next run: the script keys on both `.pc` files.

With an x86_64 Linux runner none of this would be needed: the target would not
be a cross-compile, and `setup-cross-toolchain.sh` skips both zig and the
sysroot as soon as it detects the host triple.

## Artifacts

Each target produces one archive plus an entry in a single aggregate
`SHA256SUMS`:

```
legaia-tools-<version>-aarch64-unknown-linux-gnu.tar.gz
legaia-tools-<version>-x86_64-pc-windows-gnu.zip
legaia-tools-<version>-x86_64-unknown-linux-gnu.tar.gz
legaia-tools-<version>-universal-apple-darwin.tar.gz
legend-of-legaia-<version>-android-arm64.apk
SHA256SUMS
```

The APK is the one artifact that is not an archive: it contains the program,
`LICENSE`, `LICENSE-MIT` and `THIRD-PARTY-LICENSES.txt` (under `assets/`), and
is signed ([below](#the-android-signing-key)).

`<version>` is the tag with its leading `v` stripped, so `v0.2.0` yields
`legaia-tools-0.2.0-x86_64-pc-windows-gnu.zip`. Linux and macOS ship
`.tar.gz`, Windows ships `.zip`.

The programs report the same `<version>`. `release-build.sh`
exports it as `LEGAIA_RELEASE_VERSION` before it builds, and
`legaia_release_version::VERSION` ([`crates/release-version`](../../crates/release-version/README.md))
reads that at compile time: every shipped program's `--version` (the game,
Explorer, the asset viewer and each command-line tool), the launcher's header,
Explorer's About box, the version line of every copied bug report, and the
netplay room's build check. A build without it (any local `cargo build`)
names the workspace's crate version instead, which is not a release number.

Both versions come from `scripts/ci/release-version.sh`. `release.yml` passes it
the tag, and `build-wasm.sh` gets from it the `v*` tag on the commit it builds,
so the site's play bundle of a release names the same release as
its archives and their netplay rooms admit each other
([the engine build id](../subsystems/netplay.md#the-engine-build-id)). Once
`publish` has attached the archives, it dispatches a pages-only `main-ci.yml`
run when main is still the release's commit, which rebuilds the site with the
tag in place.

Every archive contains a single top-level
`legaia-tools-<version>-<target>/` directory. Inside it, laid out as
[above](#archive-layout): the programs, `LICENSE` and `LICENSE-MIT` (the
project is `MIT OR Unlicense`), and three generated text files:

- `README-PLAY.txt` (top level), for players: which two programs
  to open and that `command-line-tools/` is not needed to play; start
  `Legend of Legaia`, pick your own Legend of Legaia disc image (the USA disc,
  or the French, German, Italian or Spanish one, experimental) once in
  the launcher, set its display options, and press Play. It
  restates that no game data is included and where
  settings and saves live, and lists the keyboard controls (every pad
  button, the Escape-twice quit) and the display toggles. The launcher itself is described in
  [`launcher.md`](../guides/launcher.md).
  It also points asset users at Legaia Explorer and the extraction guide, and
  says how to play the bundled sample pack.
- `command-line-tools/README.txt`: the target, every command-line program
  with a one-line role, and the same bring-your-own-disc rule.
- `THIRD-PARTY-LICENSES.txt` (top level): the license texts and notices of every crate
  the binaries link (see below).

### Third-party notices

Most of the linked crates' licenses (MIT, Apache-2.0, BSL-1.0, Zlib,
Unicode-3.0, the OFL / Ubuntu font licenses of egui's bundled fonts, ...)
require their notice to travel with the binary.
[`scripts/ci/third-party-licenses.py`](../../scripts/ci/third-party-licenses.py)
writes the file at staging time from the crates themselves:

- Crates: the closure of every workspace package that builds a
  binary over normal dependency edges, from `cargo tree --workspace -e normal
  --target <triple>` (both slices for the universal macOS row), so features
  resolve exactly as in the release build and build-only or dev-only crates
  are left out. `cargo metadata`'s own resolve is not used for the set: it
  lists optional dependencies no feature enables (eframe's unused wgpu
  backend).
- Texts: the license files each crate ships (`LICENSE*`,
  `COPYING*`, `NOTICE*`, `COPYRIGHT*`, the manifest's `license-file`, and
  notices below the root such as a font's licence next to the font). An OR
  expression is satisfied by a branch the crate ships text for; when a crate
  ships none, the Apache-2.0 text (no copyright holder in its wording) or a
  canonical template (MIT, BSL-1.0, Zlib) is borrowed rather than another
  crate's copyright line. Public-domain dedications (CC0-1.0) need no text.
- Layout: each distinct text once, with every crate that uses it listed above
  it, after a crate / version / license / repository table.

The script exits non-zero when a linked crate declares no license or an id
has no text anywhere, which fails the release. It needs only `cargo` and the
Python 3 standard library.

A build smoke-runs `legaia-engine --version`, the game entry's `--version`
(the stub on Linux, the bundle's binary on macOS) and Explorer's `--version`
from the staged archive whenever the build host can execute it (the native Linux row and the
universal macOS row), so a binary that cannot start fails the release. The same step fails when the `--version` of the engine,
Explorer, the asset viewer or any command-line tool does not end in the
release's `<version>`.

Verify a download against the published manifest:

```bash
sha256sum -c SHA256SUMS --ignore-missing
```

## The Android signing key

Android installs an update only over an app signed with the same key, so every
version of the APK is signed with one project key. The key is stored in two
repository secrets, whose names are defined in
[`scripts/ci/android-signing-names.sh`](../../scripts/ci/android-signing-names.sh):

| Secret | Contents |
|---|---|
| `LEGAIA_ANDROID_KEYSTORE_BASE64` | the PKCS#12 keystore, base64 |
| `LEGAIA_ANDROID_KEYSTORE_PASSWORD` | its password |

`release.yml`'s `build-android` job reads them when it publishes (a tag push,
or a dispatch with `publish`), and fails at the signing step, naming the
missing secret, when they are absent. A dry run signs with a throwaway key
and publishes nothing. After signing, `android-sign-apk.sh` checks the APK
with `apksigner verify --print-certs` and compares the signer's SHA-256 with
the committed pin, `scripts/ci/android-signing-cert.sha256`, so a release
signed with any other key fails. `main-ci.yml` runs
`check-android-signing.py` (the workflow names the same secrets as the names
file) and `test_android_signing.py` (the setup script against a stub `gh`).

### Creating the key (once, by the repository owner)

Needs `keytool` (any JDK), `gh` logged in with admin rights on the
repository. From a clone of the repository:

```bash
scripts/ci/setup-android-signing.sh --dry-run    # optional: shows the plan, writes nothing
scripts/ci/setup-android-signing.sh
```

The script shows the repository, the backup folder and the two secret names,
then asks you to type `yes`. It then:

1. generates a random 64-character password and an RSA 4096 key valid for
   50 years, with `CN=Legaia Engine` as its only name field;
2. keeps the keystore and password in the backup folder
   (`~/.config/legaia-android-signing`, or `--backup-dir` /
   `LEGAIA_ANDROID_SIGNING_DIR`; folder mode 0700, files 0600);
3. sets the two secrets through `gh secret set`, reading the values from
   standard input, so the password never appears in a command line, the
   output or the shell history;
4. prints the certificate's SHA-256 and writes it to
   `scripts/ci/android-signing-cert.sha256`.

Then two steps are yours: copy the backup folder somewhere safe (a password
manager or an offline drive, because GitHub never gives a secret back and nobody
can update the app in place if the key is lost), and commit the pin file.

Running it again never overwrites anything. `--reupload` sets the secrets
again from the backup (a new repository, a deleted secret). `--replace-key`
makes a new key after you type `replace`, and warns first: everyone who
installed an earlier APK has to uninstall it, losing the saves stored in the
app, before the next one installs. A run that stopped between the backup and
the last secret is finished by running it again.

## Runner provisioning

Most of what the pipeline needs installs without root and is handled
automatically by `setup-cross-toolchain.sh`, which does nothing on a runner that
already has everything.

| Requirement | How it is installed | Root? |
|---|---|---|
| `mingw-w64` | `sudo apt install mingw-w64` | Yes - one-time |
| Rust target std | `rustup target add`, automatic | No |
| `zig` | pip wheel into a cache venv, automatic | No |
| `cargo-zigbuild` | `cargo install`, automatic | No |
| amd64 ALSA / libudev sysroot | `.deb`s unpacked into the cache, automatic | No |
| `libasound2-dev`, `libudev-dev` | Already present; the native build needs them | Yes - one-time |

`mingw-w64` is the only piece the pipeline cannot install for itself. Without
it the Windows target fails early with a message that names the package. `curl`, `gunzip` and `dpkg` are needed to build the ALSA sysroot and are
checked up front for the same reason.

Root-free tooling is cached under `$LEGAIA_RELEASE_CACHE`, defaulting to
`~/.cache/legaia-release`. Deleting that directory forces a clean reinstall on
the next run.

zig is installed from the `ziglang` pip wheel and not from apt, into a venv
inside the cache. The venv avoids PEP 668's
"externally managed environment" refusal on Debian and Ubuntu without
`--break-system-packages`. zig is used purely as a cross-linker
with bundled glibc stubs; no Zig code is involved.

The macOS job is the one piece on a GitHub-hosted image, and it names that
image by version (`macos-15`), so the build stays reproducible. When GitHub
retires the image, the job fails before its first step with a single
annotation, `The configuration 'macos-NN-arm64-...' is not supported`, and
the release run shows it cancelled with no log. Move `runs-on` to a supported
`macos-*` label, then rehearse with a build-only `workflow_dispatch` on the
branch before tagging.

## Interaction with `main-ci.yml`

`main-ci.yml` does not run on tags; only `release.yml` does. Two workflows on one
tag would compete for the single self-hosted runner and double the time a release
takes, with the same checks.

The release is still tested: `release.yml`'s `verify` job
reproduces the same `cargo fmt --check`, `cargo clippy -D warnings` and
`cargo test --workspace --profile release-test` gates that `main-ci.yml` runs, and the
`publish` job `needs` it. Disc-gated tests skip in `verify`, as they do in CI,
because `LEGAIA_DISC_BIN` is not set there.

## Local rehearsal

Both scripts run outside CI. Use them to check a change to the targets before
tagging:

```bash
scripts/ci/setup-cross-toolchain.sh x86_64-pc-windows-gnu
scripts/ci/release-build.sh 0.0.0-test x86_64-pc-windows-gnu
```

On a Mac the same pair works for the macOS row:

```bash
scripts/ci/setup-cross-toolchain.sh universal-apple-darwin
scripts/ci/release-build.sh 0.0.0-test universal-apple-darwin
```

The archive and its `.sha256` are written to `target/dist/`, which is inside the
already-gitignored `target/`, so a rehearsal leaves no untracked files behind.
Pass a third argument to choose a different output directory. The workflow's
only extra step is `publish` folding the per-archive `.sha256` files into the
aggregate `SHA256SUMS`.

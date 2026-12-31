# The Android build

This page covers how the arm64 APK is built, signed and tested, and how the app
differs from the desktop build. For installing and playing it, see
[`guides/android.md`](../guides/android.md). The code is in
[`crates/android`](../../crates/android/README.md) (the JNI code and the Java
activity) and [`crates/engine-touch`](../../crates/engine-touch/README.md)
(the on-screen controls).

## Building

```bash
scripts/android/setup-android-sdk.sh --accept-licenses   # once; prints ANDROID_HOME
export ANDROID_HOME=...
scripts/android/build-apk.sh [--test] [--profile P] <version> <release|throwaway> <out.apk>
```

`setup-android-sdk.sh` downloads build-tools 36, platform 36 and NDK r29 from
Google's repository, checking each archive against the SHA-1 in Google's own
manifest. Running it accepts the Android SDK License. On an aarch64 host,
where Google ships x86_64 build tools only, it also unpacks a private x86_64
glibc so `aapt2` and `zipalign` run under `qemu-x86_64`
(`scripts/android/android-env.sh` wires that up and points the NDK's sysroot
at a clang wrapper).

`build-apk.sh` builds without Gradle: `cargo build --target
aarch64-linux-android`, `javac --release 11`, `d8`, `aapt2 compile/link`, the
native library stored uncompressed, `zipalign -P 16`, then
`scripts/ci/android-sign-apk.sh`. The version code is `major * 1000000 +
minor * 1000 + patch`. `--test` builds `org.legaiaengine.app.test`, labelled
`(test)` and debuggable, so it installs beside the release app and
`run-as` can read its files. It is also the only build with the
[test control server](#test-control).

| Signing mode | Key | Use |
|---|---|---|
| `release` | the project key from `LEGAIA_ANDROID_KEYSTORE_BASE64` / `_PASSWORD`; fails without them | a published release |
| `throwaway` | a fresh key, or the one kept in `LEGAIA_ANDROID_DEV_KEY_DIR` | dry runs, test builds, local work |

`android-sign-apk.sh` verifies the result with `apksigner verify
--print-certs`, and in `release` mode checks the signer against the
committed fingerprint pin. Setting up the key is in
[`releases.md`](releases.md#the-android-signing-key).

Settings in the manifest: package `org.legaiaengine.app`, minSdk 29 (Android 10),
targetSdk 35 (the tested floor is Android 14, see
[Android versions](#android-versions)), landscape only, `allowBackup="false"` (the saves are exported
by the launcher's *Back up* instead), and the predictive back gesture off, so
Back reaches the game.

## End-to-end tests

`scripts/android/e2e.py` drives the app on an emulator the way a player
does. It takes the device's serial number and does not touch any other device.

```bash
python3 scripts/android/e2e.py --serial 127.0.0.1:6520 --apk app.apk [--tier disc] [--out DIR]
```

Controllers are virtual kernel devices made with Android's `uinput`
command, so they go through the system's input stack and the app's own
detection; the harness builds a Retroid-like pad (vendor `0x2022`, Nintendo
arrangement), two Xbox pads (one with an id that other makers' pads borrow,
which shows the PlayStation's buttons), a DualSense, a keyboard-like button
device, a fingerprint reader and a multi-touch screen. What it checks comes from
screenshots and from the `state:` lines the app writes to logcat while the
`debug.legaia.state` property is `1` (focus, panel, touch visibility, the
last controller, the play window's screen, scene, frame count and rate, the
lead's position).

| Tier | Needs | Covers |
|---|---|---|
| `nodisc` | nothing | first launch, the picker opened and cancelled, touch and pad navigation, every controller kind, unplug and replug, Back, suspend, sleep and wake, the touch settings, the three-finger way back, persistence, swiped out of recents and launched again |
| `disc` | `LEGAIA_DISC_BIN`; optional `LEGAIA_ENGINE_BIN` (a desktop `legaia-engine`) | the disc picked through the system picker and remembered, the title, New Game, the first field, a walk, the field menu, the interrupted-game save, kill and continue, suspend, sleep, unplug in the game, the field's frame rate, the title compared with the desktop build |

The `disc` tier is local only: it copies the disc onto the emulator and its
screenshots show game content, so neither is ever uploaded.
`scripts/android/frame_compare.py` compares a phone screenshot with a
desktop capture by area-averaged difference, searching a few picture sizes.

### In CI

The `android-e2e` job in `main-ci.yml` runs the `nodisc` tier on the
self-hosted runner: after a merge to `main`, on a dispatch, and on a pull
request labelled `android-e2e`. With warm caches it takes the runner for
about three minutes (the device boots in under one, the tests take two and a
half), plus the APK's native build when engine code changed (four minutes
from cold) and, once per device build, a 2 GB fetch; that is why it does not
run on every pull-request push. It builds the test APK
(`build-apk.sh --test --profile release-test`), boots the device, runs
`e2e.py`, uploads the `nodisc` report and screenshots (the launcher only, no
game data), and tears the device down whatever happened. The `disc` tier runs
only where the disc tests run, on a dispatch or a label with the
`LEGAIA_DISC_BIN` variable set; its output goes to the runner's temporary
directory and is deleted, never uploaded. It takes about a quarter of an hour
on this device, whose field draws at one or two frames a second. Its waits
are counted in the game's own frames (the state line's `frames`), so a loaded
host slows the tier without failing it; the wall clock only bounds each
search.

<a id="in-the-full-gate"></a>

### In the full gate

[`full-gate.py`](build-and-test-speed.md#the-full-gate) runs the `nodisc` tier before a merge, with the job's own build and test commands. `--only 'android-*'` runs it alone.

| Setting | What it names | Default |
|---|---|---|
| `ANDROID_HOME` | The SDK, with the NDK and build tools | `~/.cache/legaia-android/sdk` |
| `LEGAIA_CF_CACHE` | The unpacked device build | `~/.cache/legaia-android/cuttlefish` |

`scripts/android/device-test-ready.sh` checks for the SDK, the Rust target, `javac`, Docker, `/dev/kvm`, `/dev/net/tun` and the unpacked device build. If one is missing, both steps print `[skip] Android device test NOT RUN:` with its name, they show as `SKIP`, and the gate's verdict is `PARTIAL`. The gate does not fetch the device build. `cuttlefish.sh up` does that once, and a run by hand fills the cache.

### The device

The device is Cuttlefish (`aosp_cf_arm64_only_phone`, Android 17), because
Google's emulator has no aarch64 Linux build, run in a container by
[`scripts/android/cuttlefish/cuttlefish.sh`](../../scripts/android/cuttlefish/cuttlefish.sh):

```bash
scripts/android/cuttlefish/cuttlefish.sh up <name> <workdir>   # boot; writes <workdir>/env
source <workdir>/env                                           # LEGAIA_CF_SERIAL, a private adb
python3 scripts/android/e2e.py --serial "$LEGAIA_CF_SERIAL" --apk app.apk
scripts/android/cuttlefish/cuttlefish.sh down <name> <workdir>
```

| Piece | What is pinned |
|---|---|
| Device build | `ci.android.com` build id, target and the SHA-256 of both archives (`cuttlefish.sh`); fetched once into `$LEGAIA_CF_CACHE` (CI: the runner's tool cache) |
| Container | `scripts/android/cuttlefish/Dockerfile`: the Ubuntu base by digest and `cuttlefish-base` by version; tagged by the hash of its files, so a change builds a new image |
| Network | `container-init.sh` makes the launcher's taps inside the container's own network namespace; the host needs only `/dev/kvm` and `/dev/net/tun`, no root |

Each run works on a hard-linked copy of the unpacked build, because the
launcher writes beside the images and into the host package. ADB reaches the
device through one port published on `127.0.0.1` and talks to it with the
container's own `adb` on a private server port, so no other ADB server on the
machine is touched. A build that `ci.android.com` no longer serves fails the
fetch with that message; bumping it means the build id and both checksums
together.

The launcher sometimes gives up on a boot that the next one completes, so `up`
tries twice, each time from scratch. A failed attempt leaves the launcher,
kernel and Android logs in `<workdir>-logs/attempt-<n>`, which `down` keeps;
CI uploads them as `android-e2e-boot-logs`, also when the second attempt boots.

The device's GPU is SwiftShader, a CPU renderer: the launcher and the title
hold 60 fps, the 3D field runs at a fraction of that, so its frame rates
say nothing about a phone.

<a id="test-control"></a>

## Driving a phone from the development machine

A `--test` build contains a test control server: a script on the development
machine opens scenes and fights, freezes and steps the clock, presses
buttons, changes settings and reads back the exact picture.
`scripts/android/phone.py` is that script. It works on a real phone, on the
emulator, and on a desktop game.

```bash
LEGAIA_ANDROID_DEV_KEY_DIR=~/.config/legaia-android-dev-key \
  scripts/android/build-apk.sh --test --profile release-test dev throwaway legaia-test.apk

scripts/android/phone.py pair                    # what to tap on the phone
scripts/android/phone.py pair IP:PORT CODE       # once per phone
scripts/android/phone.py connect IP:PORT
export LEGAIA_PHONE_SERIAL=IP:PORT
scripts/android/phone.py install legaia-test.apk # or update, saves kept
scripts/android/phone.py disc                    # LEGAIA_DISC_BIN into the app
scripts/android/phone.py start
scripts/android/phone.py do help                 # every command
```

Keep one signing key in `LEGAIA_ANDROID_DEV_KEY_DIR`: Android updates an app
in place only when the same key signed it. The phone must be awake and
unlocked, because an app that is not on the screen draws nothing.

### What it can reach

The server listens on an abstract Unix socket, which other machines cannot
reach, and `adb forward` brings it here. It answers only the app itself, root
and the debugging shell, so another app on the phone is turned away. The app
gains no permission. `phone.py` names one device in every call and touches
only `org.legaiaengine.app.test`; it refuses to install any other package.

The code sits behind the cargo feature `test-control`, off by default and
turned on only by `--test`. `scripts/ci/check-no-test-control.py` reads every
release archive for the server's marker, and an APK also for a permission the
manifest does not list. CI runs the same script with `--test-build` on the
test APK, where the marker must be present.

### Commands

`do COMMAND key=value ..` sends one command and prints the answer.

| Commands | What they do |
|---|---|
| `state`, `log`, `ping`, `help` | the screen, scene, tick, fight, party, GPU and driver, surface size; recent log lines; the command list |
| `title`, `new_game`, `scene`, `launcher` | go to a screen or a scene; the first three end a movie that plays |
| `skip_movie` | end the movie that plays, whether or not the original lets a player skip it |
| `battle`, `cast`, `monster_cast`, `auto_battle` | start a fight by formation row or monster ids; play a spell |
| `save`, `load`, `saves` | named copies of the game, kept apart from the player's saves |
| `party`, `member`, `cheat`, `flag`, `rng` | who is in the party, their HP, MP and spells, the cheat menu's rows, a story flag, the random stream |
| `shop`, `movie`, `tool`, `panel` | open a scene's shop; play a movie, held on one picture if asked; press a row of the `F12` Tools page (the minigames are there); open a page of that panel |
| `press`, `wait` | hold pad buttons for a number of ticks; run until a screen, scene, mode or command prompt is up |
| `freeze`, `step`, `resume` | stop the clock, run a number of ticks, let it go |
| `options`, `option` | the settings panel's rows; a change lasts until the game ends |
| `toggles`, `toggle` | each thing that darkens or tints the picture, by itself |
| `shot` | the picture as a PNG |
| `perf` | frame and processor times over a number of frames, and GPU pass times where the driver has timestamps; a phone runs at half its rate while they are taken, so ask for frame times alone |

`shot` returns the presented picture, copied out of the swapchain before it
is shown, with the touch controls and everything else on it. `shot
source=offscreen` draws the frame again at the game's render size, without
the touch controls, which is the one to compare between devices.

While the game is frozen, two shots are the same picture. A step runs one
tick per drawn frame unless `per_frame` says more. A movie runs by its own
clock and cannot be stepped: `step` says so.

### Suites

A suite is a TOML file of cases, each a list of commands with the values
their answers must have, and pictures that must show something, equal an
earlier one or differ from it. The format is described in `phone.py`.
`scripts/android/suites/starter.toml` covers the title, the New Game rules, a
town, the world map, three fights and a summon.
`scripts/android/suites/battle-shadows.toml` is for the ground shadows of a
fight, still and through an attack; use it with `compare`, because a driver
that loses colours draws them wrong the same way every time.
`scripts/android/suites/enhancements.toml` has every picture enhancement on over
plants, railings and trees, whose clear texels each pass has to leave out; use it
with `compare` too.

```bash
scripts/android/phone.py run scripts/android/suites/starter.toml
scripts/android/phone.py --out DIR --case summon run SUITE.toml
scripts/android/phone.py compare SUITE.toml    # desktop and phone, picture by picture
scripts/android/phone.py compare DIR DIR       # two results folders made earlier
scripts/android/phone.py record 20 film.mp4    # Android's own screen recorder
```

`run` and `compare` start the game afresh with its clock stopped from the
first tick, and only a suite's own steps move it. Some of what is drawn (mist, a
fight's backdrop, a cutscene's place in its script) turns with counters that no
scene change resets, so two machines have to count the same ticks from the
start.

The results folder holds the pictures, the state at each of them, the game's
log and `results.json`. `compare` adds a difference picture for each pair and
fails when more than `--limit` of the pixels differ, or when the two were not
at the same moment of the game. A field scene differs in under 0.2% of the
pixels, all of them on edges and texel borders, with every enhancement on or
off; in PSX mode up to 2%, in the single texel rows a tie can round either way.
Hint lines name each host's own keys.
Read the difference picture before calling a pair right or wrong. The pictures
show game content: keep them out of commits and uploads.

### On the desktop

```bash
cargo build -p legaia-engine-shell --features test-control --profile dev-fast
scripts/android/phone.py --desktop run scripts/android/suites/starter.toml
```

`--desktop` starts `play-window` in a temporary folder and ends it
afterwards. A desktop game listens only when `LEGAIA_DIAG_CONTROL_SOCKET`
names the socket; `--desktop --socket NAME` then talks to that running game.

<a id="only-a-device-can-confirm"></a>

## What needs a real device

The emulator tests cannot check:

- frame rate, pacing and heat on a real GPU, and a 120 Hz display;
- audio latency, Bluetooth audio, and audio focus taken by a call;
- the Retroid / AYN / Anbernic built-in buttons themselves (their identity
  and layout come from community databases), and real Bluetooth pads
  connecting and dropping;
- rumble on a controller and the phone's vibration motor;
- real display cut-outs and rounded corners;
- the Android picker's providers (SD cards, USB, cloud) beyond the local
  Download folder.

<a id="shape-of-the-app"></a>

## Structure of the app

The app is one process, one `NativeActivity` subclass (`legaia.android.MainActivity`),
one native library (`liblegaia_android.so`, the `legaia-android` cdylib).
The Rust side runs the same launcher and play window as the desktop
(`legaia_engine_shell::app::run_on_platform`) under winit's
`android-native-activity` backend; the parts that differ between the two go
through `legaia_engine_shell::platform`:

| Part | Desktop | Android |
|---|---|---|
| Input | winit keys, gilrs pads | Java's dispatch, folded to the W3C standard layout in `crates/android/src/input.rs` |
| Files | `rfd` dialogs | the system picker (`ACTION_OPEN_DOCUMENT`), the pick copied into app storage |
| Clipboard, share | `arboard` | `ClipboardManager`, `ACTION_SEND` |
| Event loop | one per window | one loop the launcher and the game take turns on (`LoopLease`) |
| Surface | lives as long as the window | released on `Suspended`, taken again on `Resumed` |
| Updates | `curl` + `tar`, the release folder's files replaced | `HttpURLConnection`, the APK handed to `PackageInstaller` ([below](#updates)) |

When no platform is installed, every window uses the desktop code, so the desktop
and browser builds are not affected.

Java takes the input queue (`takeInputQueue(null)`), so keys, motion and
device changes reach `dispatchKeyEvent` / `dispatchGenericMotionEvent` /
`InputManager.InputDeviceListener` and are handed to Rust as short text lines
(`crates/android/src/wire.rs`). Rust calls back into the activity through
one `engine(cmd, arg)` method for everything the system provides: picking files,
sharing, rumble, the device report, finishing, and the update's download and
install.

### One activity per process

winit allows one event loop per process, so the process has to end with its
activity. `MainActivity.onDestroy` calls `Process.killProcess` before
`super.onDestroy()`. A second `onCreate` in a process that already ran one ends it
before the native side starts, and the system then starts the launch in a new
process. `android_main`'s `STARTED` guard is the last fallback.

The order of the two calls matters. `NativeActivity.onDestroy` unloads the native
code, and android-activity's destroy handler waits there, on the main thread, for
`android_main` to return, which winit's loop never does on a destroy. If the kill
came after `super.onDestroy()`, it would never run: an app swiped out of recents
would keep its main thread in that wait, and the next launch would stay on the
splash screen until a force stop. AOSP hides this by killing the process after its
remove-task destroy timeout (`Destroy timeout of remove-task` in the system log),
but not every phone does. The `nodisc` test tier swipes the app out of recents and
checks that the process ends without that timeout and that the next launch draws
the launcher.

## Controller detection

A device is a controller when it reports `SOURCE_GAMEPAD` or
`SOURCE_JOYSTICK` and is neither virtual nor on the exclusion list, or as
soon as it sends a gamepad button. The second rule covers built-in buttons that
register late or as a keyboard. Excluded: fingerprint readers
(`uinput-fpc`, `uinput-goodix`, after SDL), remotes and the system's volume
keys.

Buttons are read by position. Android's `KEYCODE_BUTTON_A` is the south
button on most pads but the east button on the Retroid / AYN default mode
(vendor `0x2022`), which sends the Nintendo arrangement; those buttons are
mapped back to their positions, following the RetroArch autoconfig profiles and SDL's
`gamecontrollerdb`. The d-pad is read from `AXIS_HAT_X/Y` and the d-pad
keys, the triggers from `AXIS_LTRIGGER/RTRIGGER`, `AXIS_BRAKE/GAS` and the
L2/R2 keys, whichever the device sends.

## Startup

A phone's GPU driver compiles each render pipeline when it is created and
keeps nothing between launches. Building them all before the first frame would
delay it, so the renderer spreads the work out
(`legaia_engine_render::renderer::pipes`):

- Every pipeline is declared with its descriptor and a tier, and is built by its
  first draw or earlier by a warm-up thread. The thread builds the pipelines of the
  2D screens first (text, textured quad, screen overlay), then those of the 3D
  scene, then those only a battle draws with. The ambient-occlusion pass and the
  asset viewer's single-mesh pipelines are left to their first draw.
- The launcher's window draws only a few text pipelines, so its renderer builds no
  others. While it is on the screen and the cache still lacks some, a thread
  builds the game's into the cache (`launcher_window::prepare`; the header says how
  far it is). It stops at *Play* and in the background; the game goes on from what
  it kept. The game's window shows a loading screen (the launcher's background
  and accent colour from the *Menu colours* palette, with a progress bar) until the
  pipelines it needs are built. The logos, title and save list wait for the 2D
  pipelines, a battle for all of them, and every other screen for the 3D scene's.
  The game does not advance behind the loading screen, so no game frame is changed
  or skipped.
- The app sets `files/pipeline-cache/` as the folder for a `VkPipelineCache`
  (`set_pipeline_cache_dir`). The cache is written after the 2D pipelines,
  after every slow one, after the warm-up and when a renderer is dropped, so the
  second launch finds the compiled pipelines.

Shader modules are loaded the same way. Each is parsed and validated when the first
pipeline that uses it is built, so the launcher loads only the text shader.

Pressing Play shows a *Starting the game...* frame at once, which
stays until the game's loading screen replaces it. The desktop
launcher, whose game runs in a second process, keeps its window on the same
frame until the game prints `legaia-engine: game window up` on its output.

The `startup:` debug lines in the log time each step from the launcher's
settings read to the game's first frame, and a `pipeline <label>: <ms> on
<thread>` line times each pipeline build. The `nodisc` tier of the
end-to-end tests requires the launcher's first frame within 10 s, and the `disc`
tier requires the game's first frame within 60 s of Play. These limits are set for
SwiftShader. The tests also write the measured steps to `startup.json`. SwiftShader writes no pipeline-cache data
(the file holds only its header), so the emulator times every launch as a
first one.

## Frame rate

The game runs one tick a retail vsync, 60 a second. A display at a whole
multiple of that (60, 120 Hz) shows each tick for the same number of
refreshes; a 144 Hz panel shows one for 2.4 on average, alternating between 2 and 3, which is
visible as judder. The activity therefore asks for 60 Hz three
ways: the window's `preferredRefreshRate`, its `preferredDisplayModeId` (the
mode at the current resolution with the lowest refresh that is a multiple
of 60), and `Surface.setFrameRate(60, FIXED_SOURCE)` on the surface
(Android 11+; with `CHANGE_FRAME_RATE_ALWAYS` on 12+, so the system may
switch modes even when the switch is not seamless). The surface presents
through FIFO (`PresentMode::AutoVsync`), one frame a vsync, never mailbox.

The frame step locks to the display once its period settles on a whole
relation to the tick (`legaia_engine_field::frame_step::SimStepper`), so
the redraw's measuring jitter cannot move a tick to a neighbouring frame;
the play window logs a `frame pacing:` line (frames between ticks) every
600 frames.

## Updates

The launcher's *Update* button works on Android as on the desktop
([`crates/updater`](../../crates/updater/README.md)): the same check of the
latest GitHub release, the same version comparison and `SHA256SUMS` check,
the same button and states. The download and the install differ. They
go through `legaia_updater::Host`, implemented by the activity:

| Step | Where | What |
|---|---|---|
| Enabled | `legaia_updater::host_enabled` | the release package `org.legaiaengine.app` of a build for a release version; never the `.test` build (another key), a development version, or with `debug.legaia.no_update_check` set |
| Check | `fetch` (`HttpURLConnection`) | the latest release's JSON; the APK asset `legend-of-legaia-<version>-android-arm64.apk` is the one offered (`asset_name` for the `android-arm64` target) |
| Download | `download`, into `cache/update/` | progress read from the growing file, as the desktop reads curl's |
| Verify | Rust (`install_on`) | the SHA-256 against `SHA256SUMS`; a mismatch is refused and the file deleted before the installer sees it |
| Refuse early | `refusal` in the activity | a package that is another app, not newer, or signed with another key (the installer would refuse it, and the only way past that is an uninstall, which deletes the saves) |
| Permission | `ACTION_MANAGE_UNKNOWN_APP_SOURCES` | when `canRequestPackageInstalls()` is false the activity opens that page for its own package with a toast, waits for the player to come back, then goes on either way (the installer explains a refusal itself) |
| Install | `PackageInstaller` session | the APK written into a `MODE_FULL_INSTALL` session and committed; `STATUS_PENDING_USER_ACTION` starts the system's confirm screen, `STATUS_FAILURE_ABORTED` is a cancel (the offer stays), any other failure shows its message |

No `FileProvider` is needed: the session reads the file the app writes into
it. The result comes back as a broadcast to a receiver the activity
registers for the install (not exported, through a mutable `PendingIntent`
naming the package). A successful install of the running app ends its
process, so the success answer is rarely seen: on the Android 17 emulator the
system brings the activity straight back in the new version. Android 16 and
older leave the home screen, and the app cannot reopen itself there: a start
from a `MY_PACKAGE_REPLACED` receiver is a background activity launch, which
the system blocks ("Background activity launch blocked" in the log, measured
on the Android 16 emulator), so the player opens it again from the app list. The next start
empties `cache/update/` of anything an interrupted install left. Same-key updates keep `files/` (the disc copy, the saves, the
settings) as any in-place update does.

The manifest asks for `INTERNET` and `REQUEST_INSTALL_PACKAGES` for this,
and its network security config allows plain HTTP only to the device's own
loopback (`127.0.0.1`, `localhost`).

### Testing the update

`scripts/android/e2e_update.py` runs the whole path on an emulator against a
fake release: a local HTTP server with GitHub's URL shapes, reached through
`adb reverse` and the `debug.legaia.update_server` property (which the app
turns into `LEGAIA_DIAG_UPDATE_SERVER`). It needs two release-package builds
of two versions signed with the same key, and `adb root`:

```bash
scripts/android/build-apk.sh 1.69.0 throwaway legend-of-legaia-1.69.0-android-arm64.apk
scripts/android/build-apk.sh 1.70.0 throwaway legend-of-legaia-1.70.0-android-arm64.apk
python3 scripts/android/e2e_update.py --serial "$LEGAIA_CF_SERIAL" \
    --old legend-of-legaia-1.69.0-android-arm64.apk --new legend-of-legaia-1.70.0-android-arm64.apk
```

(`LEGAIA_ANDROID_DEV_KEY_DIR` keeps the throwaway key the same for both.) It
installs the older build, changes a setting and plants a file in the app's
storage, offers the newer release, presses *Update*, allows the
install-unknown-apps setting, cancels the installer's screen once (the offer
stays), accepts it the second time, and checks that the app is back in front
(Android 17; on older versions the app or the home screen, never a page the
update left), that a cold start runs the newer version,
every file is unchanged, the cached APK is gone and nothing newer is offered.
It then offers a release whose `SHA256SUMS` does not match its APK and
checks the install is refused and the app keeps its version. It is for
local use only: it uninstalls the release package from the device first, and closes
Settings, Files and the installer before it starts, so no page of an earlier
run sits under the app. It presses the launcher's buttons where the
launcher's `state:` line says they are (`update_at`, `vibrate_at`, in
surface pixels), so it works on any screen shape: a tall phone with the touch
controls shown centres a 4:3 stage.

## Android versions

The release APK installs through the system installer, from the Files app as
a player opens it, and launches on stock Android 14, 15, 16 and 17. On
Android 10 and 13 the installer parses it and asks to install; the emulator
images there have no arm64 support, so the install stops at
`INSTALL_FAILED_NO_MATCHING_ABIS`, which says nothing about an arm64 phone.
For that reason the guide gives Android 14 as the minimum, while the manifest keeps
minSdk 29.

| Android | System | Result |
|---|---|---|
| 10, 13 | Google emulator, x86_64 `google_apis` | parsed, install prompt shown; no arm64 ABI |
| 14, 15, 16 | Google emulator, x86_64 `google_apis` with ARM translation | installed from the Files app, launched |
| 14 | Cuttlefish `aosp_cf_arm64_phone`, arm64, edited to run 64-bit only | `pm install`, launched |
| 17 | Cuttlefish `aosp_cf_arm64_only_phone`, arm64 | `pm install` and the installer UI, launched |

A RedMagic phone on Android 15 refused the same file with "There was a
problem parsing the package" and installed it after its update to Android 16.
Stock Android 15 accepts it through both `pm install` and the installer UI,
so the refusal comes from that phone's installer app. Nothing in the APK
has been found to explain it: the v1, v2 and v3 signatures verify for every
platform from 29, `resources.arsc` is classic encoding, stored and aligned,
the manifest is ordinary binary XML, and the zip headers agree.

When you test the installer on an emulator, note that it
refuses an install it attributes to the shell ("Requesting uid 2000 needs to
declare permission android.permission.REQUEST_INSTALL_PACKAGES"). A `VIEW`
intent sent with `adb shell am start` is attributed to the shell on Android
14, and on Android 13 so is a file that `adb push` wrote into `Download`
even when the Files app opens it, because the media database records the
shell as its owner. Copying the file into `/data/media/0/Download` as root
(`adb root`), owned by `media_rw`, and scanning it leaves it without an
owner, and the Files app then opens the installer as a player would see it.

Google's emulator has no aarch64 Linux build, and the only public
pre-Android-17 Cuttlefish image (`aosp_cf_arm64_phone`, Android 14) runs
32-bit services that an arm64 host without AArch32 cannot execute. The
Android 14 row above comes from an edited copy of that image (the 64-bit
zygote only, the Android 14 emulator's arm64 audio HAL in place of the 32-bit
one, SELinux permissive); the other older versions are checked on an x86_64
host.

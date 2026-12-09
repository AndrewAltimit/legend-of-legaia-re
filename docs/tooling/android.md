# The Android build

How the arm64 APK is put together, signed and tested. The player's side is
[`guides/android.md`](../guides/android.md); the code is
[`crates/android`](../../crates/android/README.md) (the JNI glue and the Java
activity) and [`crates/engine-touch`](../../crates/engine-touch/README.md)
(the on-screen controls).

## Shape of the app

One process, one `NativeActivity` subclass (`legaia.android.MainActivity`),
one native library (`liblegaia_android.so`, the `legaia-android` cdylib).
The Rust side runs the same launcher and play window as the desktop
(`legaia_engine_shell::app::run_on_platform`) under winit's
`android-native-activity` backend; what differs between the hosts goes
through the small `legaia_engine_shell::platform` seam:

| Seam | Desktop | Android |
|---|---|---|
| Input | winit keys, gilrs pads | Java's dispatch, folded to the W3C standard layout in `crates/android/src/input.rs` |
| Files | `rfd` dialogs | the system picker (`ACTION_OPEN_DOCUMENT`), the pick copied into app storage |
| Clipboard, share | `arboard` | `ClipboardManager`, `ACTION_SEND` |
| Event loop | one per window | one loop the launcher and the game take turns on (`LoopLease`) |
| Surface | lives as long as the window | released on `Suspended`, taken again on `Resumed` |

With no platform installed every window keeps its desktop path, so the
desktop and browser builds behave as before.

Java takes the input queue (`takeInputQueue(null)`), so keys, motion and
device changes reach `dispatchKeyEvent` / `dispatchGenericMotionEvent` /
`InputManager.InputDeviceListener` and are handed to Rust as short text lines
(`crates/android/src/wire.rs`). Rust calls back into the activity through
one `engine(cmd, arg)` method for everything the system owns: picking,
sharing, rumble, the device report, finishing.

## Controller detection

A device is a controller when it reports `SOURCE_GAMEPAD` or
`SOURCE_JOYSTICK` and is neither virtual nor on the exclusion list, or as
soon as it sends a gamepad button, whatever it said of itself (built-in
buttons that register late or as a keyboard). Excluded: fingerprint readers
(`uinput-fpc`, `uinput-goodix`, after SDL), remotes and the system's volume
keys.

Buttons are read by position. Android's `KEYCODE_BUTTON_A` is the *south*
button on most pads but the *east* button on the Retroid / AYN default mode
(vendor `0x2022`), which sends the Nintendo arrangement; that family is
turned back to positions, after the RetroArch autoconfig profiles and SDL's
`gamecontrollerdb`. The d-pad is read from `AXIS_HAT_X/Y` and the d-pad
keys, the triggers from `AXIS_LTRIGGER/RTRIGGER`, `AXIS_BRAKE/GAS` and the
L2/R2 keys, whichever the device sends.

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
`run-as` can read its files.

| Signing mode | Key | Use |
|---|---|---|
| `release` | the project key from `LEGAIA_ANDROID_KEYSTORE_BASE64` / `_PASSWORD`; fails without them | a published release |
| `throwaway` | a fresh key, or the one kept in `LEGAIA_ANDROID_DEV_KEY_DIR` | dry runs, test builds, local work |

`android-sign-apk.sh` verifies the result with `apksigner verify
--print-certs`, and in `release` mode checks the signer against the
committed fingerprint pin. Setting up the key is in
[`releases.md`](releases.md#the-android-signing-key).

The app's choices: package `org.legaiaengine.app`, minSdk 29 (Android 10),
targetSdk 35 (the supported floor is Android 16: on Android 15 the system
installer refuses the release APK as unparseable, for a cause not yet found,
while the same file installs on 16 and 17), landscape only, `allowBackup="false"` (the saves are exported
by the launcher's *Back up* instead), and the predictive back gesture off, so
Back reaches the game.

## End-to-end tests

`scripts/android/e2e.py` drives the app on an emulator the way a player
does, by serial number, touching no other device.

```bash
python3 scripts/android/e2e.py --serial 127.0.0.1:6520 --apk app.apk [--tier disc] [--out DIR]
```

Controllers are virtual kernel devices made with Android's `uinput`
command, so they go through the system's input stack and the app's own
detection; the harness builds a Retroid-like pad (vendor `0x2022`, Nintendo
arrangement), an Xbox pad, a DualSense, a keyboard-like button device, a
fingerprint reader and a multi-touch screen. What it checks comes from
screenshots and from the `state:` lines the app writes to logcat while the
`debug.legaia.state` property is `1` (focus, panel, touch visibility, the
last controller, the play window's screen, scene, frame count and rate, the
lead's position).

| Tier | Needs | Covers |
|---|---|---|
| `nodisc` | nothing | first launch, the picker opened and cancelled, touch and pad navigation, every controller kind, unplug and replug, Back, suspend, sleep and wake, the touch settings, the three-finger way back, persistence |
| `disc` | `LEGAIA_DISC_BIN`; optional `LEGAIA_ENGINE_BIN` (a desktop `legaia-engine`) | the disc picked through the system picker and remembered, the title, New Game, the first field, a walk, the field menu, the interrupted-game save, kill and continue, suspend, sleep, unplug in the game, the field's frame rate, the title compared with the desktop build |

The `disc` tier is local only: it copies the disc onto the emulator and its
screenshots show game content, so neither is ever uploaded.
`scripts/android/frame_compare.py` compares a phone screenshot with a
desktop capture by area-averaged difference, searching a few picture sizes.

The `nodisc` tier needs no game data, so CI can run it, but no workflow does
yet: it needs an emulator on the runner, which the self-hosted runner does
not provision. The release job builds and signs the APK without running it.

The emulator used is Cuttlefish (`aosp_cf_arm64_only_phone`, run under
Docker on an aarch64 KVM host), because Google's emulator has no aarch64
Linux build. Its GPU is SwiftShader, a CPU renderer: the launcher and the
title hold 60 fps, the 3D field runs at a fraction of that, so frame-rate
numbers from it bound nothing about a phone.

### Only a device can confirm

- frame rate, pacing and heat on a real GPU, and a 120 Hz display;
- audio latency, Bluetooth audio, and audio focus taken by a call;
- the Retroid / AYN / Anbernic built-in buttons themselves (their identity
  and layout come from community databases), and real Bluetooth pads
  connecting and dropping;
- rumble on a controller and the phone's vibration motor;
- real display cut-outs and rounded corners;
- the Android picker's providers (SD cards, USB, cloud) beyond the local
  Download folder.

# legaia-android

The Android app: the desktop's launcher and play window
(`legaia-engine-shell`) under a `NativeActivity`, built as
`liblegaia_android.so` into an APK by
[`scripts/android/build-apk.sh`](../../scripts/android/build-apk.sh). The
player supplies their own disc image through the system's file picker; the
APK carries no game data. Players read [the Android guide](../../docs/guides/android.md);
the build, the signing and the emulator tests are in
[`docs/tooling/android.md`](../../docs/tooling/android.md).

| Module | Scope |
|---|---|
| `wire` | The text lines the Java activity hands over on each poll: touches, keys, a joystick's axes, input devices coming and going, the app leaving the screen, audio focus, the safe area, the file pick. |
| `input` | Android's input devices as controllers. What counts as one (Android's guide and SDL's rule, less fingerprint readers and remotes), each key code and axis at its W3C standard position, the hat and the trigger axes as buttons, and the handhelds whose default mode reports Nintendo positions (Retroid, AYN Odin) turned back to positions. A joystick whose buttons Android only numbers goes through the table for unknown pads. |

Android-only (not built on a desktop): `app`, the `android_main` entry, the
JNI call into the activity (`engine(cmd, arg)`) and the
`legaia_engine_shell::platform::Platform` the windows read.

`java/` holds `MainActivity`, a `NativeActivity` that takes input through
Java's ordinary dispatch (so the device, the axes and the Back key arrive as
Android reports them), the file picker and copy-in, the share sheet, the
clipboard, vibration, audio focus, the device report, and the launcher
update's download and install (`PackageInstaller`).
`AndroidManifest.xml` and `res/` are the rest of the package.

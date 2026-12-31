# Playing on Android

How to install the Android app, choose your disc, and set up touch controls or
a controller. The app contains the launcher and the game, and it includes no
game data.

## What you need

- A phone, tablet or handheld with an arm64 processor, Android 14 or later and
  a Vulkan driver. Most devices from the last several years qualify. The app
  installs on Android 10 or later but has been tested only on 14 to 17.
- Your disc image: the single-track `.bin` of the USA release, or of the
  French, German, Italian or Spanish one ([PAL
  builds](../reference/pal-builds.md#supported-features)). Put it where the system's
  file picker can reach it, such as the Download folder, an SD card, a USB
  stick or a cloud folder.
- Free space of about twice the disc's size. The app's copy takes about 470 MB, and
  copying needs some room as well.

## Installing

1. Download `legend-of-legaia-<version>-android-arm64.apk` from the project's
   [release
   page](https://github.com/AndrewAltimit/legend-of-legaia-re/releases).
   `SHA256SUMS` on the same page has its checksum.
2. Open the file. The first time, Android asks whether the browser or file
   manager may install apps. Allow it.
3. Start **Legend of Legaia** from the app list. It runs full screen, in
   landscape.

![Three Android dialogs over the Files app: Files saying the phone is not allowed to install unknown apps from this source, with Cancel and Settings; Legend of Legaia asking Do you want to install this app?, with Cancel and Install; and Legend of Legaia saying App installed., with Done and Open](../../site/img/guides/android-install.png)

Opening the APK from Files on Android 16. *Settings* on the first dialog leads
to *Allow from this source*. The installer then asks to install, and *Open*
starts the app.

## Choosing the disc

On the first start, tap **Choose disc** and pick your disc image in the system
file picker. The app copies the file into its own storage, checks it, and
shows *Disc ready*. It uses that disc from then on, and you can delete the
original file.

![Left: the launcher on its first start, under the touch controls, with Choose your Legend of Legaia disc image at the top, the Choose disc button focused, a help box saying the .bin of about 470 MB is copied into the app once, and the option list. Right: the system file picker on Downloads, listing Legend of Legaia (USA).bin, 467 MB, above the APK](../../site/img/guides/android-choose-disc.png)

The first start (left), and the file picker that **Choose disc** opens
(right). Tap the `.bin`.

**Change disc** picks another disc. Removing a disc from **Recent** deletes
the app's copy of it.

### Mods

To add an expansion pack, choose *Mods*, then *Add a pack...*, and pick an
`.lxpack` file. Tap a pack to select it and tap again to turn it on or off. To
use a disc patch (`.ppf`, `.xdelta`) or a language pack (`.yaml`), choose it
through *Change disc*, and the app makes a patched copy of your disc
([installing mods](installing-mods.md)).

## Controls

### Touch controls

When no controller is in use, the screen shows a d-pad, the four face buttons,
L1/L2, R1/R2, Select, Start and a menu button (three lines) that opens the
settings. On a wide screen Select, Start and the menu button are at the sides,
under the shoulder
buttons, so that they do not cover the game's text at the top and bottom. The
controls disappear when you press a button on a controller and come
back when you touch the screen.

![The overworld on a phone: Vahn at a town gate, the party HUD at the top, and the touch controls at the sides: L2 and L1 top left with Select and the menu button under them, R1 and R2 top right with Start under them, the d-pad bottom left and the four face buttons bottom right](../../site/img/guides/android-touch.jpg)

The touch controls in the game, at the default 50% opacity.

![The in-game settings over the village: Look and feel and Picture, then the touch controls' rows, On-screen controls Auto and focused, Show them on touch, Hide them for a controller, Controls opacity 50%, Controls size 100% and Vibrate on touch, then the window's rows, with the focused row's help under them](../../site/img/guides/android-settings.jpg)

The settings that the menu button opens. The *Touch controls* rows come near the top.

You can change them in the **Touch controls** section of the launcher's
options or of the in-game settings:

| Setting | What it does | Default |
|---|---|---|
| On-screen controls | Auto (shown until a controller is used), Always, Never | Auto |
| Show them on touch | A touch on the screen brings them back | On |
| Hide them for a controller | A controller press hides them | On |
| Controls opacity | How solid they are drawn | 50% |
| Controls size | Larger or smaller buttons | 100% |
| Vibrate on touch | A short buzz per press | On |
| Pause when not focused | Stop the game and its sound in the background | On |

If you set the controls to *Never* and have no controller, **hold three
fingers on the screen for about a second** to open the settings. Android's
Back button or gesture also opens them during the game. When the last
controller disconnects, the touch controls return unless they are set to
*Never*.

The touch controls cover the sides of the screen, where the *Wide Large* UI
layout places the battle HUD and menus. The **UI layout** setting therefore
starts on **Auto**, which uses the original 4:3 layout while the touch
controls are shown and *Wide Large* while they are hidden. A change takes
effect at the next menu, battle or area. If you choose a layout yourself, it
stays.

### Controllers and handheld buttons

Built-in buttons and USB or Bluetooth controllers work without setup, and you can connect
one during a game. Buttons work by position and not by their label: the bottom face button
is Cross and the right one is Circle. The
prompts show the buttons of the controller you last pressed, such as A and B on
an Xbox controller, or PlayStation buttons when the game is not sure which
controller it is.

- The left stick moves, like the d-pad.
- **Back** (or Select) together with **Start** opens the settings.
- The d-pad can be reported as keys or as a hat, and L2 and R2 as buttons or
  as analogue triggers.

Android does not know the buttons of every controller. The game then guesses
them and says so when the controller connects. If the buttons of an unusual
controller are in the wrong places, assign them under **Controls** in the
launcher. Fingerprint readers, TV remote keys and
volume keys are not treated as controllers.

The built-in buttons of the Retroid Pocket 5 and Mini and the AYN Odin
identify as `Retroid Pocket Controller` in their default *Android* mode and
use the Nintendo arrangement, with A on the right. The port still reads them
by position, so the bottom button confirms. In *Xbox* mode they identify as an
Xbox controller and work the same way.

<a id="back-and-leaving"></a>

### Back button and quitting

Android's Back button does not end a game. During play it opens or closes the
settings. In the launcher it closes the current page, and on the main page it
sends the app to the background. To close the app, use **Quit** in the
launcher or swipe the app away in the recent-apps view.

## Saves and settings

Memory-card saves and settings are kept in the app's private storage. They
survive restarts and updates, but uninstalling the app deletes them, and
Android's cloud backup does not include them. To keep a copy, use **Back up**
in the launcher and pick a folder, which can be a cloud folder.

If you leave during a game, for example for a call or when the screen turns
off, the game pauses and keeps a copy of where you were. If Android closes the
app in the meantime, the next start says *Your game was interrupted*, and
**Resume game** continues from that point. **Title screen**, beside it, opens
the title for a new game or another save. The interrupted game is kept: it
moves to the **Continue** page, where you can tap it to go back to it, or hold
it twice to delete it. The copy is made only where the game
itself could save (the field and the world map), and it never replaces your
memory-card saves.

## Updating

When a newer release is out, the launcher shows an **Update** button beside
*Play online*. Tap it, and the app downloads the new version, checks it
against the release's `SHA256SUMS` and asks Android to install it. Your disc
copy, saves and settings are kept.

![Left: the launcher on a phone with a blue-framed Update button beside Play online. Right: Android 17's Install apps page for Legend of Legaia 1.90.0, with Always allow not chosen yet](../../site/img/guides/android-update.png)

The **Update** button beside *Play online* (left). The first time, the app
opens Android's page for apps that install other apps (right). Choose
*Always allow*, or *Allow from this source* before Android 17, and go back.

- On Android 17 the app opens again by itself after the update. If it closes
  instead, open it from the app list.
- If you cancel, nothing changes and the button stays. If the download fails
  or does not match its checksum, it is not installed and the button says
  *Retry update*.

![Left: Android's dialog over the dimmed launcher, Update this app?, Legend of Legaia, with Cancel and Update. Right: the launcher afterwards, its header reading version 1.91.0, up to date, and no Update button](../../site/img/guides/android-update-done.png)

Android's confirmation (left), and the launcher in the new version (right).
These two are test builds numbered 1.90.0 and 1.91.0.

You can also update by hand: download the newer APK and install it over the
old one. You never need to uninstall a release first.

<a id="if-something-goes-wrong"></a>

## Troubleshooting

### The installer reports a problem parsing the package

An incomplete download can cause this message, so check the file against
`SHA256SUMS` first. Otherwise the phone's installer app has refused the file.
Open it from another file manager, or install it from a computer with `adb
install`, which does not use the phone's installer. Stock Android 15 installs
the file; one RedMagic phone on Android 15 refused it, and accepted the same
file after an update to Android 16.

### The disc is not accepted

The app accepts the USA release, a randomized or translated copy of it, and
the French, German, Italian and Spanish releases. It refuses the English
European and Japanese discs, a patched copy of a PAL disc, and a damaged
image, and says why.

### A controller does not work

Open **Controls › Test controllers, device report** in the launcher. It lists
every input device the app detects, what kind of device it thinks each one is,
and the live button and axis values. Use *Share* or *Copy* to include the list in a bug
report. A controller's buttons are only shown there: hold Cross to choose a
line, or Circle to go back.

### The game closed unexpectedly

The next start explains what happened. Tap the message box to share a report.
It contains the app and Android versions, the GPU and the game's log, with
nothing personal, and it is sent only if you send it.

### The app closes every time a game starts

Some phone graphics drivers crash while they prepare one of the game's
graphics pipelines. Open the app again: it remembers the failed start and
applies a workaround, in up to two steps. The picture is the same with each of
them. The launcher says when a workaround is in use. If it says that none is
left, send the report from the message box.

An Adreno 7xx phone uses both steps at once, because the first does not help
there. An Adreno 8xx phone uses the second only when the same pipeline crashes
again after the first. The app starts over without workarounds when Android
updates the GPU driver.

To find the name of the failing pipeline for a bug report, use a computer with
`adb`:

1. Run `adb shell setprop debug.legaia.pipeline_probe 1`, start the app, and
   read `adb logcat`.
2. After each crash, start the app again. It tests the pipelines one piece at
   a time and continues from where it stopped, until it reports the piece that
   the driver cannot compile.
3. Run `setprop debug.legaia.pipeline_probe 0` to turn the test off, or
   `setprop debug.legaia.pipeline_probe reset` to start the record again.

## Test builds

A test build is an APK from a pull request or a dry run, and is named *(test)*
on the home screen. It has a separate app id, `org.legaiaengine.app.test`, so
it installs beside the release app and does not replace it. It does not show
the *Update* button.

Android installs an update only over an app signed with the same key. Releases
are always signed with the project's own key. Test builds use a temporary key,
so you may have to uninstall an old test build before installing a newer one,
which deletes the test build's saves.

<a id="confirmed-on-an-emulator-not-yet-on-a-device"></a>

## Testing status

This guide has been tested on an Android emulator (an arm64 phone image,
Android 17, with a software GPU) with virtual controllers. These things can
only be confirmed on a real device:

- frame rate and battery use on a real GPU and on 120 Hz screens;
- sound latency and Bluetooth audio;
- the built-in buttons of Retroid, AYN and Anbernic devices, whose names and
  layouts come from the community controller databases;
- vibration;
- Bluetooth controllers connecting and dropping out;
- the shape of real screen cut-outs.

## See also

- [playing-and-viewing.md](playing-and-viewing.md) - the game's controls and
  options in detail.
- [../tooling/android.md](../tooling/android.md) - building the APK and its
  tests.

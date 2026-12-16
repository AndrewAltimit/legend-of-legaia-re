# Playing on Android

The port runs on Android 14 or later, on phones, tablets and handhelds, as
one app: the launcher and the game, with on-screen touch controls and support for built-in buttons and
Bluetooth controllers. Like every other build it contains no game data: you
choose your own Legend of Legaia disc image once and the app keeps a
copy of it.

The site page `guides/android.html` mirrors this guide.

## What you need

- An **arm64** device (every phone and handheld from the last several years)
  running **Android 14 or later**, with a Vulkan driver. The app asks for
  Android 10 or later, but it has been tested on 14 to 17 only.
- Your disc image: the single-track `.bin` of the US release, or of the
  French, German, Italian or Spanish one, which play as an experiment as on the
  desktop ([PAL builds](../reference/pal-builds.md#what-works)). Put it anywhere the
  system's file picker can reach: the Download folder, an SD card, a USB
  stick, or a cloud folder that offers files to other apps.
- About twice the disc's size free (450 MB for the app's copy, plus room
  while it copies).

## Installing

1. Download `legend-of-legaia-<version>-android-arm64.apk` from the
   project's GitHub release page. `SHA256SUMS` beside it lists its checksum.
2. Open the file. Android asks once whether the app you downloaded it with
   (the browser or a file manager) may install apps; allow it.
3. Start **Legend of Legaia** from the app list. It always runs in landscape,
   full screen.

![Three Android dialogs over the Files app: Files saying the phone is not allowed to install unknown apps from this source; Legend of Legaia asking Do you want to install this app?; and App installed., with Done and Open](../../site/img/guides/android-install.png)

*Opening the APK from Files on Android 16: Settings on the first dialog
leads to Allow from this source, then the installer asks, and Open starts
the app.*

If the installer answers "There was a problem parsing the package", the
phone's own installer app refused the file. Stock Android 15 installs it; one
RedMagic phone on Android 15 did not, and installed the same file once it was
updated to Android 16. Check the file against `SHA256SUMS` first (a cut-off
download can give the same message), then try opening it from another file
manager, or install it from a computer with `adb install`, which goes around
the phone's installer app.

The release APK is signed with the project's own key. Android installs an
update only over an app signed with the same key, so an update installs in
place and keeps your saves.

A **test build** (an APK from a pull request or a dry run, named
`(test)` on the home screen) uses a separate app id,
`org.legaiaengine.app.test`, so it installs beside the release app and never
replaces it. Test builds are signed with a throwaway key: to install a newer
test build signed with a different throwaway key, uninstall the old test
build first, which deletes the test build's saves.

## Choosing the disc

On the first start the launcher's top button is **Choose disc**. Tap it (or
press the confirm button) and the system file picker opens; pick your disc
image. The app copies it into its own storage, checks that it is a disc the
game plays, and shows *Disc ready*. From then on it starts with that disc; **Change
disc** picks another, and forgetting a disc in **Recent** deletes the app's
copy. The original file is never changed and can be deleted after the copy.

![Left: the launcher on its first start with Choose disc focused under the touch controls. Right: the system file picker on Downloads, listing Legend of Legaia (USA).bin, 467 MB](../../site/img/guides/android-choose-disc.png)

*The first start (left) and the file picker that Choose disc opens (right):
tap the `.bin`.*

Nothing on the way to playing asks you to type: every screen from the first
start to the game is buttons and lists.

**Mods:** *Mods...* > *Add a pack...* picks an `.lxpack` and copies it into
the app; tap a pack to pick it and again to turn it on or off. A `.ppf` patch
goes through *Change disc*: choose the patch there, and it makes a patched
copy of your disc ([installing mods](installing-mods.md)).

## Controls

### Controllers and handheld buttons

Built-in buttons and controllers connected by USB or Bluetooth work without
setup, including connecting or disconnecting one in the middle of a game.
Buttons are read by their **position**: the bottom face button is Cross, the
right one Circle, and so on, whatever is printed on them, and the prompts
show the labels of the controller you last pressed (A/B on an Xbox pad,
Cross/Circle on a PlayStation pad, B/A on a Nintendo-style layout).

- The d-pad works whether the device reports it as keys or as a hat.
- L2 and R2 work as buttons or as analogue triggers.
- The left stick moves, as the d-pad does.
- **Back** (or Select) together with **Start** opens the settings, as on the
  desktop.

**Retroid Pocket 5 and Mini, AYN Odin:** in their default *Android* mode the
built-in buttons identify as `Retroid Pocket Controller` and send the
Nintendo arrangement (A on the right). The port turns them back into
positions, so the bottom button confirms. In *Xbox* mode they identify as an
Xbox controller and work the same way.

A device that no list knows (a cheap Bluetooth pad, a keyboard-like
controller) still works: its buttons count as soon as one is pressed, and
**Controls** in the launcher reassigns any button. A fingerprint reader,
the TV remote keys and the system's volume keys are never taken for a
controller.

### Touch controls

With no controller the screen shows a d-pad, the four face buttons, L1/L2,
R1/R2, Select, Start and a menu button (three lines) for the settings. They
follow the screen's rounded corners and cut-outs, work with several fingers
at once (a thumb can roll from one face button to the next), and vibrate
lightly on a press.

The **Touch controls** section of the launcher's options, and of the in-game
settings, holds their switches. Each row shows only on a touch screen.

![Rim Elm on a phone: Vahn by the village tree, the party HUD at the top left, and the touch controls over the picture: L2 and L1, the menu button, R1 and R2 along the top, the d-pad bottom left, Select and Start bottom centre, the face buttons bottom right](../../site/img/guides/android-touch.jpg)

![The in-game settings on the Touch controls section: On-screen controls Auto focused, Show them on touch, Hide them for a controller, Controls opacity 50%, Controls size 100%, Vibrate on touch](../../site/img/guides/android-settings.jpg)

*The touch controls in the game, and the settings their menu button (three
lines) opens, Touch controls rows first.*

| Setting | What it does | Default |
|---|---|---|
| On-screen controls | Auto (shown until a controller is used), Always, Never | Auto |
| Show them on touch | A touch on the screen brings them back | On |
| Hide them for a controller | A controller press hides them | On |
| Controls opacity | How solid they are drawn | 50% |
| Controls size | Larger or smaller buttons | 100% |
| Vibrate on touch | A short buzz per press | On |
| Pause when not focused | Stop the game and its sound in the background | On |

So a phone shows the controls from the first start, and a handheld hides them
at the first button press.

**The HUD and the controls.** The controls sit on the wide sides of the
screen, where the *Wide Large* UI layout puts the battle HUD and the menus.
So on Android the **UI layout** row starts on **Auto**: while the touch
controls show, the HUD, boxes and menus keep the original 4:3 layout in the
middle; with them hidden for a controller, they use *Wide Large*. A change
takes effect at the next screen (a menu, a battle, a new area), not
mid-screen. Picking a layout on the row keeps it whatever the controls do,
and *Auto* is one step along the row.

**The way back.** With the controls set to *Never* and no controller,
**hold three fingers on the screen for about a second**: the settings open,
where *On-screen controls* can be set back. Android's Back button (or gesture)
also opens and closes the settings in the game. When the last controller
disconnects, the touch controls come back on their own unless they are set
to *Never*.

### Back and leaving

Back never ends a game: in the game it opens or closes the settings, in the
launcher it closes the page you are on, and on the launcher's main page it
sends the app to the background, like Home. **Quit** in the launcher closes
the app, and so does swiping it away in the recent-apps view: opening it
again starts it afresh.

## Saves and settings

The game's memory-card saves, the options and the launcher's choices live in
the app's private storage. They survive restarts and updates; uninstalling
the app deletes them (Android's rule for app storage). They are left out of
Android's cloud backup.

- **Back up** in the launcher writes a copy of the saves to a folder you pick
  with the system picker (a cloud folder works too).
- **Leaving in the middle of a game** (Home, a call, the screen turning off)
  pauses the game and its sound and keeps a copy of where you were. If
  Android then closes the app to free memory, the next start says *Your game
  was interrupted* and **Play** carries on from that point. This copy is
  only taken where the game itself could save (the field and the world map),
  and it never replaces your memory-card saves.

## Updating

When a newer release is out, the launcher shows an **Update** button beside
*Play online*, as on the desktop. Tap it (or reach it with the d-pad and
press the confirm button): the app downloads the new APK, checks it against
the release's `SHA256SUMS`, and hands it to Android, which shows its own
screen asking to install the update.

- The first time, Android asks whether Legend of Legaia may install apps:
  the app opens that setting for you. Allow it (*Allow from this source*, or
  *Always allow* on Android 17), go back, and Android then asks to install.
- Once you confirm, Android replaces the app. On Android 17 the app comes
  back at once in the new version; if it closes instead, open it again from
  the app list. The disc copy, the saves and the settings are kept.
- Cancelling Android's screen changes nothing, and the button stays for
  later. A download that fails or does not match `SHA256SUMS` is never
  installed; the button says *Retry update*.

![Left: the launcher on a phone with a gold Update button beside Play online. Right: Android's Install unknown apps page for Legend of Legaia, its Allow from this source switch still off](../../site/img/guides/android-update.png)

![Left: Android's dialog over the launcher, Do you want to update this app?, with Cancel and Update. Right: the launcher afterwards, its header reading engine port 1.91.0](../../site/img/guides/android-update-done.png)

*The Update button and, the first time, the Install unknown apps page the
app opens; then Android's question and the launcher in the new version
(test builds stamped 1.90.0 and 1.91.0).*

The button only appears on the release app (not a `(test)` build) and only
needs the network while it checks and downloads. You can still update by
hand: install the newer release APK over the old one, which updates in place
the same way. A release never needs an uninstall.

## If something goes wrong

- **The game closed unexpectedly**: the next start explains what happened;
  tap the message box to share a report (it holds the app and Android
  version, the GPU and the game's log, and nothing personal; nothing is
  sent unless you send it).
- **The app closes while the game starts, every time**: some phone GPU
  drivers crash while preparing one of the game's graphics pipelines. Open
  the app again: each start that died that way is remembered, and the next
  one prepares that pipeline with a workaround, one step further each time
  (up to two steps). An Adreno 7xx phone takes both steps at once, since the
  first does not help there; an Adreno 8xx phone takes the second only when
  the same pipeline crashes again after the first. The picture is the same
  at every step. While a workaround is in force the launcher says so in one
  line, and it starts over when Android updates the GPU driver. If the
  launcher says no workaround is left, send the report from the message box.
- **Naming the failing pipeline** (for a bug report, with a computer and
  `adb`): `adb shell setprop debug.legaia.pipeline_probe 1`, start the app,
  and read `adb logcat`. The probe creates the game's pipelines one piece at
  a time, records each in a file before it tries it, and after each crash
  picks up where it stopped, so a few starts in a row end on the name of the
  piece the driver cannot compile. `setprop debug.legaia.pipeline_probe
  reset` starts the record over, and `setprop debug.legaia.pipeline_probe 0`
  turns the probe off again.
- **Controls > Test controllers, device report** lists every input device the app sees, what it took
  each one for, and live button and axis values, with *Share* and *Copy*. It
  is the page to send when a controller does not work.
- **The disc is not accepted**: it must be the US release or the French,
  German, Italian or Spanish one. The English European or Japanese disc, a patched
  copy of a PAL disc, or a damaged image is refused with the reason; a
  randomized or translated US disc is accepted.

## Confirmed on an emulator, not yet on a device

Everything above is tested on an Android emulator (an arm64 Cuttlefish
phone, Android 17, with a software GPU) with virtual controllers made the way
the kernel makes real ones. Some things only a real device can confirm:

- the frame rate and battery use on a real GPU, and 120 Hz screens;
- sound latency and Bluetooth audio;
- Retroid, AYN and Anbernic built-in buttons (their names and layout come
  from the community controller databases, not from a device);
- rumble on a real controller and on the phone's motor;
- Bluetooth controllers connecting and dropping out;
- the shape of real screen cut-outs.

## See also

- [playing-and-viewing.md](playing-and-viewing.md) - the game's controls and
  options in detail.
- [../tooling/android.md](../tooling/android.md) - building the APK and its
  tests.

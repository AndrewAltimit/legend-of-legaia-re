# Troubleshooting

What to do when the game or the launcher does not start, stops with an error,
stays silent or ignores a key. For questions about the game itself, see the
[player
FAQ](https://andrewaltimit.github.io/legend-of-legaia-re/guides/faq.html).

## The game does not start

### The launcher refuses my disc

The launcher says what is wrong with the file. The common cases are a
2048-byte `.iso`, a compressed `.chd`, a disc from another region, and a
download that stopped early. [Accepted discs](launcher.md#accepted-discs)
lists them all.

### A translation or patch is not applied

The launcher says why. Most patches fit only the exact disc image their author
used, so choose that disc first, unpatched, and then the patch. [Playing in
another language](installing-mods.md#playing-in-another-language) covers each
kind of file.

### Windows or macOS blocks the program

The release is not signed, so both systems ask before they run it the first
time. The desktop apps guide has the steps for
[Windows](https://andrewaltimit.github.io/legend-of-legaia-re/guides/desktop-apps.html#windows)
and
[macOS](https://andrewaltimit.github.io/legend-of-legaia-re/guides/desktop-apps.html#macos).

### The launcher does not open

A message box says what is wrong. The usual cause is a graphics driver that
cannot draw the window, or a remote desktop session. Install the latest
driver. On Linux the message uses the desktop's own dialog (`zenity`) or,
without one, the terminal.

### `Legend of Legaia` cannot start the engine

The program starts `legaia-engine` from the `command-line-tools` folder beside
it. Keep the program and the folder together. If the engine stops with an
error, the message box shows the reason, and `Ctrl`+`C` copies it.

### The launcher says the settings file was broken

If `launcher.toml` cannot be read, the launcher renames it to
`launcher.toml.broken` (`.broken-2` and so on if there is already one) and
starts as on the first run. Your old settings are in the renamed file, and you
can copy them back by hand. Legaia Explorer does the same with its
`settings.json`.

## The game stopped with an error, or crashed

The launcher comes back and says how the game ended. If the disc is missing,
it asks for the disc. It also reads the whole disc image, and says so if [the
copy is damaged](launcher.md#damaged-copies).

### Continue where you were

While you play, the game keeps a copy of itself, renewed every 20 seconds.
After a crash the launcher says *The game crashed.* and *Resume game continues
from just before it stopped.* Press *Resume game* to continue there, or
`Delete` on it to forget the copy. *Title screen*, beside it, starts the game
at the title and keeps the copy on the *Continue* page.

The copy is `interrupted.lgsf` in the saves folder. It is made only while you
could save: in the field or on the world map, outside a fight, a cutscene, a
movie or an online room. A fight or cutscene therefore starts again from
before it began. When you quit normally, the game is kept as [the one to go on
with](launcher.md#continuing-where-you-quit) instead. A copy left by a power cut
is offered the next time the launcher opens.

The browser page keeps the same copy in the browser's storage, and also takes
one when you switch to another tab. After the tab was closed, or the phone's
browser dropped it, the title screen says *Your last game was interrupted*.
*Continue it* continues from there; *Discard* deletes the copy. If you start
another game instead, the copy moves to the page's saves as *Interrupted
game*. With the page open in two tabs, each game has a copy of its own. It is
not a memory-card save: clearing the browser's site data removes it.

### Report a crash

1. In the launcher, press `Ctrl`+`C` or click the help box. This copies how
   the game ended, the reason, the crash file and the end of the log, without
   the path of your home folder.
2. Paste it into your bug report.

`Ctrl`+`L` opens the crash file, or the log if there is none. If the launcher
itself crashed, or a game started without it, the launcher shows this the next
time it opens. During a game, use *Copy report* on the `F12` Tools page.
Explorer has a *Copy report* button on its error banner.

### The log and the crash file

Both are in the saves folder.

- `legaia-engine-game.log`: The full log. The launcher shows the reason from
  it, if there is one.
- `legaia-engine-last-crash.txt`: What went wrong and where in the program,
  the thread, the version, and your graphics card and driver.

On Windows the crash file includes crashes inside a graphics driver. On Linux
and macOS a crash in a driver leaves no such file, and neither does a crash
that Windows itself ends at once. The launcher then shows only how the game
ended.

If the game stopped within its first half minute, start it again. The first
start prepares the game's graphics while it draws, and the start after one that
did not finish does the two one after the other, which is slower and avoids
some driver faults.

## Problems while playing

### No battles start

Rim Elm and most scenes with a shop have no random encounters, as in the
original. The desktop version shows `no random encounters in this scene`
there. Go to the world map, or start with `--scene map03`. If battles do not
start anywhere, check the `F7` cheat and the `--no-live-loop` option. You can
also [start a battle](playing-and-viewing.md#start-a-battle) directly.

### There is no sound

In the browser, click or press a key on the page first. In the desktop
version, check *Mute* (`F2`, which the game remembers) and *Master volume*,
which starts at 25%.

### The game runs slowly

If the graphics card cannot keep up, the game turns its heaviest effects off
until you close it, and a line at the bottom of the picture says so. *Automatic
quality* on the `F12` panel shows what is off and which graphics card is in
use. On a laptop with two graphics chips, the game asks for the faster one, but
Windows can overrule that under *Settings > System > Display > Graphics*. The
FAQ has [more to
try](https://andrewaltimit.github.io/legend-of-legaia-re/guides/faq.html#slow-desktop).

### A key does nothing

- `F3`, `T`, `R` and `End` work only while you walk around.
- `Page Up` and `Page Down` do not work in some situations ([quick
  save](playing-and-viewing.md#quick-save-and-quick-load)).
- `Print Screen` may be taken by your desktop's own screenshot tool.
- A setting that shows *Original* is controlled by *No enhancements* and does
  not change while that is on.
- If you changed a key and cannot open the menu, reset the keys on the `F12`
  panel's [Keys page](playing-and-viewing-options.md#keys).
- The browser version uses [different keys](playing-and-viewing.md#keyboard).

### A controller does not work

In the launcher, open *Controls* and choose the last row, which ends in
*Test*. The page lists every controller found, and the buttons you press on
it. A press does nothing else there: hold Circle to go back, or hold Cross to
copy the report.

- **The controller is not in the list.** Check that the system itself sees it
  (on Windows: *Settings > Bluetooth & devices*). Then close Steam and other
  programs that take over controllers, and start the game again.
- **It says *buttons guessed*.** The game does not know this controller and
  assumes the usual button order. Press each button on the page. If one is
  wrong, go back to *Controls*, choose the row of the button you want and
  press it on the controller.
- **It says *known*, but nothing happens when you press a button.** Click the
  window once. Windows passes a controller's buttons only to the window in
  front.
- **The game says *Controllers stopped working*.** The part that reads the
  controllers failed. It is started again up to three times, and the keyboard
  works meanwhile. After the third time, restart the game.

*Copy this report* on that page copies each controller's name, its maker and
model numbers and how the game reads it. Add it to your bug report. The log
(`legaia-engine-game.log`) has the same lines from the game itself.

### The controller's buttons are wrong in the browser

Browsers do not recognise every controller, and two browsers can disagree about
the same one. The game then says that the buttons are guessed. Open *Controls*
above the game and press each button: the *Pressed* line shows which one
arrives. Change a wrong one under *Rebind keys and buttons*, or in *Key Config*
during the game (press Select on the pause menu's Options screen). What you set
is kept for every controller that this browser does not recognise.

If the page does not see the controller at all, press one of its buttons. If
the *Pressed* line stays at *nothing*, the browser gets nothing from the
controller: try it in another browser, or use the desktop game.

## Notes for one system

### Linux: file windows and dropping files

The file window uses the desktop's file-chooser portal. Without a portal, drop
the file on the window or type its path.

On Wayland, the launcher, Legaia Explorer and the asset viewer use XWayland,
because the window library does not support dropping files on Wayland. Without
XWayland (`DISPLAY` is not set), or with `LEGAIA_LAUNCHER_WAYLAND=1`,
`LEGAIA_EXPLORER_WAYLAND=1` or `LEGAIA_ASSET_VIEWER_WAYLAND=1`, they use
Wayland directly, and you cannot drop files. The game itself uses the desktop's default.

### Windows: a console window flashes

Start `Legend of Legaia.exe`, which opens
`command-line-tools\legaia-engine.exe` without a console window.
`legaia-engine.exe` is a console program, so a double-click on it shows a
console for a moment. Set `LEGAIA_KEEP_CONSOLE` to keep it open.

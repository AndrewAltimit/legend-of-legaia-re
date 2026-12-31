# The launcher

The launcher is the window that opens when you double-click *Legend of
Legaia*. You use it to choose your disc image, change the settings, keys and
mods, pick a save, and
start the game.

## What you can do in it

![The launcher: a disc card saying Legend of Legaia (USA) is ready; the Play button; Play online beside a blue-ringed Update button; Change disc, Options, Mods, Controls, Recent, Saves folder and Quit, with a help box under them; the version and the key reminder at the top right; and the option list with its search row and scroll bar, starting with Start here, Window and Graphics](../../site/img/desktop/port-launcher.jpg)

| Button | Does |
|---|---|
| *Play* | [Starts the game](#starting-the-game) at its title screen |
| *Resume game* and *Title screen* | Take the place of *Play* once you have [quit a game](#continuing-where-you-quit), after a game [stopped with an error](troubleshooting.md#continue-where-you-were), or when a session file is waiting. The first continues that game. The second opens the title screen and keeps that game for later |
| *Play online* | Starts the game at the [multiplayer screen](playing-online.md) |
| *Update to x.y.z* | Appears when a newer release is out. Installs it and opens the launcher again |
| *Choose disc...*, later *Change disc...* | [Chooses the disc image](#choosing-the-disc) |
| *Options* | Shows [the options](#finding-a-setting) on the right |
| *Mods* | Turns [expansion packs, translations and disc patches](installing-mods.md#the-mods-page) on and off. Reads *Mods: 1 on* while a pack is on, and *Mods: error* when the packs cannot load together |
| *Controls* | [Changes the keys and controller buttons](playing-and-viewing.md#change-the-keys-and-buttons) |
| *Recent*, or *Continue* when you have a save | Lists your [discs, saves and memory cards](#recent-discs-saves-and-cards) |
| *Saves folder* | Opens the folder with your saves |
| *Quit* | Closes the launcher |

*Options*, *Mods*, *Controls* and *Recent* change what is on the right, and a
blue bar marks the one that is open.

### Finding a setting

Type a word, such as *volume*, and the list shows only the settings with that word in
their name or help text. `Esc` shows every setting again.

You can also type a problem. The list then shows the settings that affect it:

| Type | Lists |
|---|---|
| *slow*, *lag*, *fps* | *Resolution*, *Automatic quality*, *Low latency* and the effects that cost the most |
| *delay*, *input lag* | *Low latency* and *Instant controls* |
| *fan*, *noise*, *battery* | *Frame rate limit* and *Resolution* |
| *blurry*, *jagged* | *Resolution*, the texture, anti-aliasing and sharpening settings |
| *black bars* | *Aspect*, *Pixel-exact scaling* and *Pillarbox cutscenes* |
| *dark*, *bright* | The lighting, colour and display filter settings |
| *text size* | *Window size* and *UI layout* |
| *quiet*, *loud* | The volumes |
| *controller* | *Stick dead zone* and the movement settings |
| *difficulty* | Enemy strength and attacks, experience and gold |

If you search for keys, languages or saves, the list tells you which page to open.

A grey setting has no effect at the moment, and its help says why. With *Look
and feel* on *Original*, most settings stay as in the original game and cannot
be changed until you set it to *Enhanced*.

The line above the list says how many settings you changed. Press `Enter` on
it, click it or press Cross to list only those. `Delete` or Square puts one
back on its default, and the last row puts back all of them.

Each option is described on [the options
page](playing-and-viewing-options.md#options). On a window much taller than
4:3 (1280x1024, for example), the help box also lists the option sections and
how many settings you changed in each. Click one to go to it.

### Updates

The version is at the top right, followed by *up to date* when the update
check finds nothing newer. The update button downloads the release, checks it
and installs it over the release folder. Settings and saves are kept
([releases](../tooling/releases.md#updating-in-place)). If the update cannot be
installed, the help box says why and the button tries again. The button reads
*Update x.y.z* where there is less room.

## Choosing the disc

On the first start the launcher looks for a disc image. If it finds one, the
card at the top reads *Found your disc: Legend of Legaia (USA)*. *Play* uses
it and starts the game. *Use this disc* selects it without starting.
If it finds none, the right side says how to get one: a link to [making the
disc image](getting-started.md#making-the-disc-image), a search through your
folders, and the options.

![The launcher on its first start: the disc card reads Found your disc: Legend of Legaia (USA), Legend of Legaia (USA).bin in .../Downloads/Legend of Legaia (USA); Play is selected and the third button reads Use this disc; the help box says Play starts the game on the found disc; the option list on the right](../../site/img/guides/launcher-first-run.png)

![The launcher on a first start that found no disc: Play is grey and Choose disc is selected; the right side reads 1. Copy your disc to this computer, with a How to copy the disc row, 2. Press Choose disc, with a Look for it in my folders row, and 3. Press Play, with a Look at the options row](../../site/img/guides/launcher-no-disc.png)

To choose a file yourself, use any of these:

- *Choose disc...* or `Ctrl`+`O` opens a file window. If you see none, press
  `Esc`: the launcher's own [file finder](#the-file-finder) opens instead.
- Drag the `.bin` or `.cue` onto the window. The help box says what dropping
  the file will do.
- Type or paste (`Ctrl`+`V`) the path and press `Enter`.
- On Linux and Windows, open the file with `Legend of Legaia`, or drop it on
  the program's icon.

The launcher remembers the disc. If the file has moved, or no longer opens as
the game, the launcher searches again and offers a good copy (*Found your disc
in another folder*). If the disc is on a drive that is not connected, connect
the drive: the launcher takes the disc again after a moment.

### Where it looks

It checks the discs you opened in Legaia Explorer, then its own folder,
Downloads, the Desktop, Documents and your home folder, and the folders
directly inside those. It looks for a `.bin` or `.cue` that is named for the
game or is in a folder named for it. When it finds several releases, it offers
the USA disc.

### Other files you can open

Expansion packs, disc patches (`.ppf`, `.xdelta`), language packs (`.yaml`),
memory cards and `.lgsf` session files can be opened in the same ways. A disc
patch or language pack is applied to a copy of your disc ([Playing in another
language](installing-mods.md#playing-in-another-language)). A session file starts the game from that point the
next time you press *Play*; `Delete` on *Play* cancels it.

### Accepted discs

The launcher accepts an image when all of these are true:

- it is a raw Mode 2/2352 image, or a `.cue` that leads to one;
- its `SYSTEM.CNF` starts `SCUS_942.54`, the USA game (serial `SCUS-94254`),
  or the French, German, Italian or Spanish one;
- it contains `PROT.DAT`, the game's main archive.

This reads the file table and a few sectors. The launcher then reads the
[whole image](#damaged-copies) while you go on. If a file fails, the launcher says why and keeps the disc you had (*Disc not changed*):

| What you picked | What the launcher says |
|---|---|
| A French, German, Italian or Spanish disc | Accepted: *Legend of Legaia (France) - ready* ([PAL builds](../reference/pal-builds.md#supported-features)). |
| The English European or Japanese disc | Refused: *Legend of Legaia (Europe) does not play here*, with its serial and the releases that play. |
| A disc that boots another executable | Refused, with the name of that executable and the releases that play. A randomized or translated USA disc is accepted: *Legend of Legaia (USA, patched) - ready*, or the language in place of *patched*. |
| A disc that is not a PlayStation game (no `SYSTEM.CNF`) | It is not a PlayStation game disc. |
| An image whose `PROT.DAT` is missing or whose `SCUS_942.54` is damaged | The image is damaged or partial; make it again. |
| An image shorter than its own file table says | The image is incomplete, with how much of the disc it contains. A copy or download probably stopped early. |
| A 2048-byte `.iso` | The file leaves out the movie and voice sectors. |
| A compressed `.chd`, an EBOOT `.pbp`, an ECM image, an archive | The type of file, and that it is not a raw disc image. |
| A `.cue` whose `.bin` was renamed | The name of the `.bin` beside it, if there is only one. |

### Damaged copies

A copy with a bad part in the middle opens like a good one and can stop the
game hours later. When you choose a disc, the launcher compares every sector
with the checksums on the disc. It takes a few seconds and says nothing if the
copy is good. If it is not, the card reads *damaged copy* and the help box
says how many sectors are bad and in which file. You can still play it, but
[make the image again](getting-started.md#making-the-disc-image) before a long
game. If you start the game before the check is done, the check stops, and
starts again when you come back to the launcher. If the copy cannot be read to
its end, the help box says why. The phone app does not check by itself.

*Check the disc for damage* on the *Recent* page does the same check at any
time and also says when the copy is good. A patched disc is checked only from
there, because some patches leave checksums that do not match and still play.
The row then reads *Changed by a patch*.

### The file finder

With a controller, or on a desktop without a file window, *Choose disc...*
opens the launcher's own file finder. From the keyboard, open it with *Find a
disc on this computer...* on the *Recent* page.

- It lists the folders, the `.bin` and `.cue` files, also `.img`, `.iso` and
  `.mdf`, and disc patches and language packs, starting in the folder of your last disc, or in Downloads or
  your home folder. A `.cue` with its `.bin` beside it is one row, the `.bin`.
- Below them are your home folder, Downloads, Desktop, Documents, the
  program's folder and each drive.
- Cross opens a folder or uses a disc, *Up one folder* or `Backspace` goes up,
  and Circle or `Esc` closes it.
- Disc images are checked as they are listed. *In use* is the current disc,
  *Wrong disc* is another release, and *Not usable* is a damaged or incomplete
  copy or no PlayStation image; the help box says which. The list also includes
  `.chd`, `.pbp` and `.ecm` files. If you choose one, the finder says
  why it cannot be used.

The finder also opens for memory cards (`.mcr` / `.mcd` / `.srm` / `.gme` /
`.mcs`) and expansion packs (`.lxpack` / `pack.toml`) when you use a
controller. For cards, it lists the card folders of the emulators you have:
DuckStation's `memcards`, Mednafen's `sav`, RetroArch's `saves` and ePSXe's
`memcards`.

## Recent discs, saves and cards

*Recent* (or *Continue*) lists what you used before:

| Group | Rows | `Enter` | `Delete`, `Shift`+`Enter`, right-click |
|---|---|---|---|
| Discs | The last few discs, marked *In use*, *Ready* or *Not found*, *Find a disc on this computer...*, and *[Check the disc for damage](#damaged-copies)* | Switch to it | Forget it |
| Continue your game / Continue from card 2 | The quick save, then every save on the card, longest played first, with leader, level, place and play time | Start the game on it, without the title screen (`play-window --resume-save`) | - |
| ... *Where you quit* | The game as you last quit it | Continue it | Delete it (press twice) |
| ... *Kept game* | A game you quit or that stopped, before you played a different one. Up to 20 | Continue it | Delete it (press twice) |
| Memory cards | The last few cards, and *Mount a memory card...* | Mount it as card 2, or take it out | Forget it |

To switch discs without opening the page, right-click *Choose disc...* or
press `Shift`+`Enter` on it. This goes to the next remembered disc that still
works.

## Starting the game

*Play* opens the title screen after a second or two. When you quit the game,
the launcher closes too. If the game stops with an error, the launcher comes
back and says why
([troubleshooting](troubleshooting.md#the-game-stopped-with-an-error-or-crashed)).

### Continuing where you quit

When you quit during a game, the launcher keeps a copy of it. The next time, the launcher
shows *Resume game* in place of *Play*, with the place and how long ago you
quit, and starts there without the title screen. If you quit during a fight or a
cutscene, the game continues from shortly before it. The quit prompt says which:
*The
launcher's Resume game goes on from here*, or *What you have not saved will be
lost* when nothing is kept.

This does not replace saving. The copy is `left-off.lgsf` in the saves folder,
and the next quit replaces it if you were continuing the same game. If it is a
different game, for example another save you loaded, the one that was there
moves to the *Continue* page as a *Kept game* instead. `Delete` on *Resume
game* also moves it there. The saves folder keeps up to 20 of these games. After
that, each new one replaces the
oldest, and the launcher warns you when there are 20.

*Back to title* on the `F12` Tools page and leaving an online room by quitting
keep the game in the same way.

Nothing is kept with *No enhancements* on, on the game-over screen, before the
first moment you could save, or in a game that was not started from the
launcher (from Legaia Explorer or a terminal, for example).

### Loading bars

The first time on a computer, or after a graphics driver update, the graphics
have to be prepared, which can take half a minute. The launcher does this while
it is open and shows *Preparing graphics* with a percentage at the top right.
You can press *Play* at any time. The game finishes the work during the logos and the
title, and shows a loading bar if you start a game or reach the first battle before it is
done.

Starting a New Game shows a small *Loading* window until the opening is ready,
with the title music still playing. A save shows one too when its scene takes
long enough to notice.

### If the saves folder cannot be written to

*Play* first checks that the saves folder can be written to. If it cannot (the
disk is full, or the folder is read-only), the help box says which folder it is
and what to do. Press *Play* again to start the game anyway.

### Other ways to start the same game

- *Play* in Legaia Explorer, or `legaia-engine launch --disc <bin>`, starts
  the game on that disc with the settings from the launcher, without opening
  it.
- *Game options* in Explorer (`Shift`+`F5`), or `legaia-engine --open <bin>`,
  opens the launcher on that disc.
- With `LEGAIA_LAUNCHER_DIRECT=1` set, the launcher starts the remembered disc
  at once.

### Window position and size

The launcher and the game open where you last closed them, at the size you
last gave the game window. A fullscreen game opens fullscreen on the monitor
it was last on. If the position is no longer on a connected monitor, the
desktop chooses one, and on Wayland the desktop always chooses. Neither window
opens larger than 90% of the monitor. On Wayland with several monitors, the size
is judged against the first one the desktop lists.

Changing *Window size* in the launcher, or passing `--window-scale`, replaces
the remembered size. Changing *Aspect* reshapes the window if you have not
dragged, maximized or made it fullscreen.

The launcher draws in whole steps (2x in its 960x720 window) so that it stays
sharp. If the window is slightly too short for a step, the launcher keeps the
step and uses a
slimmer header. A window under two steps, such as 640x480, uses a step of 3/2,
4/3 or 5/4. A taller window shows more options, and a wider one widens both
columns, up to a 16:9 layout.

## Keys and buttons in the launcher

You can use the mouse, the keyboard or a controller. The on-screen hints show
the buttons of the controller you last used (PlayStation buttons when the
launcher is not sure which controller it is), or the keys if you last pressed a
key.

| Key or mouse | Does |
|---|---|
| `Up` / `Down` | Move between every control |
| `Tab`, or `Right` on a button | Jump between the buttons and the option list, back to where you were in the other column |
| `Left` / `Right` on an option | Change it: a switch flips, a list steps, a volume moves a step |
| `Enter`, `Space`, click | Press the focused button, or step an option forward |
| `Shift`+`Enter`, right-click, a click on the `<` beside a value | Change an option back, or switch to the next remembered disc, pack or card |
| `Page Up` / `Page Down`, `Home` / `End` | Move through the list on the right a page at a time, or to its ends |
| `Shift`+`Up` / `Shift`+`Down` | Go to the previous or next section |
| Typing a word | [List only the settings](#finding-a-setting) it names. `Esc` shows them all |
| `Delete` (`Backspace` with nothing typed), middle-click an option | Reset it |
| `Shift`+`Delete` on an option | Reset its section |
| `Enter` twice on *All options back to default* (the list's last row) | Reset every option. Keys, the disc and saves are not changed |
| `Enter` or click on a *Controls* row | Wait for a new key for that button (`Esc` or a click cancels) |
| `Ctrl`+`O` | Open the file dialog |
| `Ctrl`+`V`; typing a path (`/...`, `C:\...`), or anything before a disc is chosen | Enter a disc path (`Enter` uses it, `Esc` clears it) |
| `Ctrl`+`C`, a click on the help box | Copy the report of a game that stopped with an error, for a bug report |
| `Shift`+`Up` / `Shift`+`Down` on the *Mods* page | Move a pack up or down in the order |
| `Ctrl`+`L` | After a crash, open the crash report, or the log if there is none |
| `Esc` | Go back a level (the disc finder to its page, a page or a search to the options, an option to the buttons on the left), or quit from the buttons |

With a controller:

| Controller | Does |
|---|---|
| D-pad or left stick | Move the focus and step an option |
| Cross | Press |
| Triangle | Change an option back, or switch to the previous disc on *Choose disc...* |
| Square | Reset an option, or forget a remembered disc or card |
| Circle | Go back: from a page to the options, from an option to the buttons on the left |
| Start | Play a ready disc |
| L1 / R1 | Scroll the list on the right by a page |
| L2 / R2 | Go to the previous or next section; on the *Mods* page, move a pack up or down |

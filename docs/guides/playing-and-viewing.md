# Playing and viewing

The full guide to playing the port on the desktop and in the browser: starting
it, the controls, saving, the New Game rules, cheats, minigames, online play
and troubleshooting. The settings have [a section of their own](#options), and
the asset viewer and other tools are at the end of this one.

## Ways to play

You need a disc image made from your own copy of the game: a raw `.bin`, with
or without its `.cue`. The USA release (`SCUS-94254`) and randomized or
translated copies of it work. The French, German, Italian and Spanish discs
play experimentally, in their own language. [Accepted discs](#accepted-discs)
has the details.

The desktop and browser versions run the same engine:

| Version | How to start it | Input | Notes |
|---|---|---|---|
| Desktop | Double-click `Legend of Legaia`, or run `./legaia-engine` ([the launcher](#the-launcher)), or `play-window` from [a terminal](#starting-from-a-terminal) | Keyboard, gamepad | Has every option on this page |
| Browser | The site's [play page](https://andrewaltimit.github.io/legend-of-legaia-re/play.html), or [a local build](#running-the-browser-version-locally) of it | Keyboard, gamepad, touch | Nothing to install; supports VR headsets (WebXR) |

[Desktop
apps](https://andrewaltimit.github.io/legend-of-legaia-re/guides/desktop-apps.html)
covers the download and the first start on each system.

### Command-line programs

The game is `legaia-engine`, and `asset-viewer` shows single textures, meshes
and sound banks. Both are in the release's `command-line-tools` folder.
Commands on this page are written as `./tool`, run in that folder; in a source
build the programs are in `target/release/`.

Every command that reads game data takes your disc image with `--disc`.
Without it, the command reads a folder made by `legaia-extract` ([getting
started](getting-started.md)). That folder is `extracted` in the current
directory unless you pass `--extracted-root`.

### On this page

- Playing: [the launcher](#the-launcher), [the
  browser](#the-browser-play-page), [a terminal](#starting-from-a-terminal),
  [controls](#controls), [long casts](#long-casts), [New Game
  rules](#new-game-rules), [saving and loading](#saving-and-loading),
  [options](#options), [the F12 panel](#the-f12-panel).
- Going somewhere directly: [a scene](#starting-in-a-scene-or-a-battle), [a
  battle](#starting-a-battle), [cheats](#cheats), [minigames](#minigames),
  [playing online](#playing-online), [expansion packs](#expansion-packs).
- Tools: [movies](#playing-the-movies), [record and
  replay](#recording-and-replaying), [the asset
  viewer](#browsing-assets-with-asset-viewer),
  [scripts](#reading-the-games-scripts), [the browser
  build](#running-the-browser-version-locally).
- Problems: [troubleshooting](#troubleshooting).

<a id="0-the-launcher"></a>

## The launcher

The launcher finds your disc, holds your options and starts the game. It opens
when you double-click `Legend of Legaia` (`.exe` on Windows, `.app` on macOS),
or run `legaia-engine` with no subcommand:

```bash
./legaia-engine
```

![The launcher: a disc card saying Legend of Legaia (USA) is ready, the Play button, then Play online beside a gold-ringed Update 1.53.0 button, then the Change disc, Mods, Controls, Recent, Saves folder and Quit buttons with a help box, the version and the key reminder at the header's right, and the grouped option list with its scroll bar, opening on Start here (Look and feel, Picture), then the Window and Graphics rows](../../site/img/desktop/port-launcher.jpg)

The launcher, with the disc at the top, the buttons on the left and the
options on the right. The button with the keyboard or controller focus has a
blue ring.

The buttons are *Play*, *Play online*, *Choose disc...* (*Change disc...*
after you choose one), *Mods...*, *Controls*, *Recent* (*Continue...* when you
have a save), *Saves folder* and *Quit*. The box under them explains the
selected item. The options are described in [their own section](#options).

The version is at the top right, followed by *up to date* when the update
check finds nothing newer. When a newer release is out, an *Update to x.y.z*
button appears beside *Play online* (*Update x.y.z* where there is less room).
It downloads the release, checks it, installs it over the release folder and
opens the launcher again. Settings and saves are kept
([releases](../tooling/releases.md#updating-in-place)).

### Choosing the disc

![The launcher on its first start: the disc card reads Found your disc: Legend of Legaia (USA), Legend of Legaia (USA).bin in .../Downloads/Legend of Legaia (USA); Play is focused and the third button reads Use this disc; the help box says Play starts the game on the found disc; the option list on the right](../../site/img/guides/launcher-first-run.png)

The first start with a disc image in Downloads. Press `Enter` on *Play* to use
it and start.

On the first start the launcher looks for a disc image. It checks the discs
you opened in Legaia Explorer, then its own folder, Downloads, the Desktop,
Documents and your home folder, and the folders directly inside those, for a
`.bin` or `.cue` that is named for the game or is in a folder named for it. If
it finds one, the card reads *Found your disc: Legend of Legaia (USA)*. When it
finds several releases, it offers the USA disc. *Play* uses it and starts the
game, and *Use this disc* selects it without starting.

To choose a file yourself, use any of these:

- *Choose disc...* or `Ctrl`+`O` opens a file window.
- Drag the `.bin` or `.cue` onto the window. The help box says what dropping
  the file will do.
- Type or paste (`Ctrl`+`V`) the path and press `Enter`.
- On Linux and Windows, open the file with `Legend of Legaia`, or drop it on
  the program's icon.

Expansion packs, disc patches, memory cards and `.lgsf` session files can be
opened in the same ways. A session file starts the game from that point the
next time you press *Play*; `Delete` on *Play* cancels it.

The launcher remembers the disc. If the file has moved, or no longer opens as
the game, the launcher searches the same folders and offers a good copy
(*Found your disc in another folder*).

### Accepted discs

The launcher accepts an image when all of these are true:

- it is a raw Mode 2/2352 image, or a `.cue` that leads to one;
- its `SYSTEM.CNF` starts `SCUS_942.54`, the USA game, or the French, German,
  Italian or Spanish one;
- it contains `PROT.DAT`, the game's main archive.

The check reads the file table and a few sectors. It does not compare the
whole file with a known fingerprint, as `disc-extract verify` does. If a file
fails, the launcher says why and keeps the disc you had (*Disc not changed*):

| What you picked | What the launcher says |
|---|---|
| A French, German, Italian or Spanish disc | Accepted as experimental: *Legend of Legaia (France) - ready, experimental* ([PAL builds](../reference/pal-builds.md#supported-features)). |
| The English European or Japanese disc | Refused: *Legend of Legaia (Europe) does not play here*, with its serial and the releases that play. |
| A disc that boots another executable | Refused, with the name of that executable and the releases that play. A randomized or translated USA disc is accepted. |
| A disc that is not a PlayStation game (no `SYSTEM.CNF`) | It is not a PlayStation game disc. |
| An image whose `PROT.DAT` is missing or whose `SCUS_942.54` is damaged | The image is damaged or partial; make it again. |
| An image shorter than its own file table says | The image is incomplete, with how much of the disc it contains. A copy or download probably stopped early. |
| A 2048-byte `.iso` | The file leaves out the movie and voice sectors. |
| A copy with subchannel data after each sector | What it is, and to copy the disc again as plain `.bin` and `.cue`. |
| A French, German, Italian or Spanish disc whose patch changed the size of the game program | That the patch did, and to use the unpatched disc or a patch for the USA one. A patch that keeps the size plays, as the Portuguese translation of the Spanish disc does. |
| A compressed `.chd`, an EBOOT `.pbp`, an ECM image, an archive, a patch file | The type of file, and that it is not a raw disc image. |
| A `.cue` whose `.bin` was renamed | The name of the `.bin` beside it, if there is only one. |

### Keys and buttons in the launcher

| Key or mouse | Does |
|---|---|
| `Up` / `Down` | Move between every control |
| `Tab`, or `Right` on a button | Jump between the buttons and the option list, back to where you were in the other column |
| `Left` / `Right` on an option | Change it: a switch flips, a list steps, a volume moves a step |
| `Enter`, `Space`, click | Press the focused button, or step an option forward |
| `Shift`+`Enter`, right-click, a click on the `<` beside a value | Change an option back, or switch to the next remembered disc, pack or card |
| `Page Up` / `Page Down`, `Home` / `End` | Move through the option list a page at a time, or to its ends |
| `Shift`+`Up` / `Shift`+`Down` | Go to the previous or next section |
| Typing a word | Find a setting by its name, or by a word of its help (*volume*, *flash*). The header shows what was typed; `Esc` clears it |
| `Delete` (`Backspace` with nothing typed), middle-click an option | Reset it |
| `Shift`+`Delete` on an option | Reset its section |
| `Enter` twice on *All options back to default* (the list's last row) | Reset every option. Keys, the disc and saves are not changed |
| `Enter` or click on a *Controls* row | Wait for a new key for that button (`Esc` or a click cancels) |
| `Ctrl`+`O` | Open the file dialog |
| `Ctrl`+`V`; typing a path (`/...`, `C:\...`), or anything before a disc is chosen | Enter a disc path (`Enter` uses it, `Esc` clears it) |
| `Ctrl`+`C`, a click on the help box | Copy the report of a game that stopped with an error, for a bug report |
| `Esc` | Take back a second press the screen is waiting for (a reset, a removal), then leave the disc finder, the *Controls*, *Recent* or *Mods* page, or quit |

With a controller:

| Controller | Does |
|---|---|
| D-pad or left stick | Move the focus and step an option |
| Cross | Press |
| Triangle | Change an option back, or switch to the previous disc on *Choose disc...* |
| Square | Reset an option, or forget a remembered disc or card |
| Circle | Leave the *Controls* or *Recent* page |
| Start | Play a ready disc |
| L1 / R1 | Scroll the option list by a page |
| L2 / R2 | Go to the previous or next section; on the *Mods* page, move a pack up or down |

The on-screen hints show the labels of the controller you last used, or the
keys if you last pressed a key.

### The file finder

With a controller, or on a desktop without a file window, *Choose disc...*
opens the launcher's own file finder. From the keyboard, open it with *Find a
disc on this computer...* on the *Recent* page.

It lists the folders and the disc images (`.bin`, `.cue`, and raw images named
`.img`, `.iso` or `.mdf`; a `.chd`, `.pbp` or `.ecm` shows too, and choosing it
says how to unpack it), starting in the folder
of your last disc (a `.cue` with its `.bin` beside it is one row, the
`.bin`), or in Downloads or your home folder. Below them are your
home folder, Downloads, Desktop, Documents, the program's folder and each
drive. Cross opens a folder or uses a disc, *Up one folder* or `Backspace`
goes up, and Circle or `Esc` closes it. Disc images are checked as they are
listed: *In use* is the current disc, *Wrong disc* is another release, and
*Unreadable* is not a PlayStation image.

The finder also opens for memory cards (`.mcr` / `.mcd` / `.srm` / `.gme` /
`.mcs`) and expansion packs (`.lxpack` / `pack.toml`) when you use a
controller. For cards, it lists the card folders of the emulators you have:
DuckStation's `memcards`, Mednafen's `sav`, RetroArch's `saves` and ePSXe's
`memcards`.

### Recent discs, saves and cards

*Recent* (or *Continue...*) lists what you used before:

| Group | Rows | `Enter` | `Delete`, `Shift`+`Enter`, right-click |
|---|---|---|---|
| Discs | The last few discs, marked *In use*, *Ready* or *Not found*, and *Find a disc on this computer...* | Switch to it | Forget it |
| Continue your game / Continue from card 2 | The quick save, then every save on the card, longest played first, with leader, level, place and play time | Start the game on it, without the title screen (`play-window --resume-save`) | - |
| Memory cards | The last few cards, and *Mount a memory card...* | Mount it as card 2, or take it out | Forget it |

To switch discs without opening the page, right-click *Choose disc...* or
press `Shift`+`Enter` on it. This goes to the next remembered disc that still
works.

<a id="playing"></a>

### Starting the game

*Play* opens the title screen after a second or two. The first time on a
computer, or after a graphics driver update, the game goes on preparing its
graphics behind the logos and the title. This can take half a minute, and
starting a game or meeting the first battle before it is done shows a loading
bar until it is. Starting a New Game shows a small *Loading* window until the
opening is ready, with the title music still playing. A save shows one too when its scene takes
long enough to notice.
When you quit the game, the launcher closes too. If the game stops with an
error, the launcher comes back and says why
([troubleshooting](#the-game-stopped-with-an-error-or-crashed)).

Other ways to start the same game:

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
sharp. A window slightly too short for a step keeps the step and uses a
slimmer header. A window under two steps, such as 640x480, uses a step of 3/2,
4/3 or 5/4. A taller window shows more options, and a wider one widens both
columns, up to a 16:9 layout.

## The browser play page

The [play page](https://andrewaltimit.github.io/legend-of-legaia-re/play.html)
runs the same engine in your browser. Choose your disc's `.bin` on the page;
it is never uploaded. The page works with a keyboard, a controller or a touch
screen ([controls](#controls)) and keeps its saves in the browser ([saving and
loading](#saving-and-loading)). The launcher's settings are in boxes and
panels below the picture.

![The play page with a disc loaded: the Scene picker, Saves, Mods and Controls buttons over the game's picture of Vahn beside the windmill in Rim Elm, with a line naming the keys, and under it the page's buttons: Reset camera, Back to title, Fullscreen, Touch pad, the master volume, Sound on and Dev menu](../../site/img/guides/play-page.jpg)

The play page during a game, with its buttons and settings around the picture.

<a id="what-a-browser-cannot-do"></a>

### Browser limits

The browser version differs from the desktop version in these ways:

- The disc must be a `.bin` file. The desktop version can also read an
  extracted folder.
- There is no sound until you click or press a key.
- A voice clip is read from the disc when it is first needed, so it can start
  a few frames late the first time.
- The engine, drawing and sound share one thread. On a slow computer the page
  lowers its quality to keep the frame rate, and a long pause can interrupt
  the sound.
- Saves are in the browser's storage, and clearing the browsing history,
  cache or site data can delete them. Export the memory card or a save to a
  file to keep it, or to load it in the desktop version.
- It can join an online room but cannot host one, and it cannot reload an
  expansion pack from a folder as you edit it.
- It has no DLSS: its *Temporal AA* offers off and TAA. On a slow graphics
  chip, lower *Upscale quality* (with TAA on) or *Resolution*.

<a id="1-boot-the-engine"></a>

## Starting from a terminal

`play-window` opens the game without the launcher:

```bash
./legaia-engine play-window --disc "/path/to/Legend of Legaia (USA).bin" --boot-ui
```

`--boot-ui` starts at the title screen. Without it, the game starts in Rim Elm
(the scene `town01`), and `--scene` starts in [another
scene](#starting-in-a-scene-or-a-battle).

A game started this way reads its options, keys and saves from the current
directory, not from the folder the launcher uses ([where your files
are](#saving-and-loading)).

### Encounters and battle control

- `--no-live-loop` turns random encounters off, which is useful for looking
  around a scene. A battle that has already started still continues.
- `--no-player-battle` attacks automatically on each party turn instead of
  opening the command menu.

## Controls

### Keyboard

In the desktop version the arrow keys are the D-pad, and the other keys are:

| Key | PlayStation button |
|---|---|
| `Z` | Cross |
| `S` | Circle |
| `A` | Triangle |
| `X` | Square |
| `Q` / `W` | L1 / R1 |
| `1` / `2` | L2 / R2 |
| `Enter`, `Space` | Start |
| Right `Shift` | Select |

The browser version uses other keys: `X` is Circle, `C` is Triangle, `V` is
Square, `E` is R1, and `W` `A` `S` `D` walk like the arrows.

- Start or Triangle opens the pause menu.
- Holding Select skips the New Game opening, as on the PlayStation. Cross and
  Start do not skip it.
- Select + Start opens the [settings panel](#the-f12-panel). With L1 and R1
  also held, it is the original game's soft reset.

A line at the bottom of the picture names the useful keys when the window
opens, on the title, while you can skip the opening, when you first walk, and
when a long cast starts. It shows the keys you have set, or the buttons of
your controller if you used that last.

### Quitting

Inside a menu `Esc` goes back, as Circle does: it closes the pause menu's
screens one at a time, backs out of the title's Continue and New Game rules
screens, and closes the `F12` panel. In the launcher it returns from a page
(and from the disc finder to the page that opened it).

On the field, in a battle or on the title, press `Esc` twice within three
seconds to quit the desktop version. The first press shows *Press Esc again to
quit*. If you started from the launcher, press
`Esc` and then `Backspace` to return to it, or use *Back to launcher* on the
`F12` Tools page. The window's close button and `Alt`+`F4` also ask first.

### Controller

Both versions work with a controller. The buttons work by position:

| On the controller | PlayStation button |
|---|---|
| Bottom / right / left / top face buttons | Cross / Circle / Square / Triangle |
| Bumpers | L1 / R1 |
| Triggers | L2 / R2 |
| Back / start | Select / Start |
| D-pad and left stick | D-pad (the stick past the *Stick dead zone* option, 50% by default) |

- You can connect a controller at any time, and the game shows *Controller
  connected*. A browser detects it only after you press a button on it.
- The game has one player, so every connected controller moves the same
  character. Online, each player uses their own computer.
- On the desktop, a controller works in the launcher, the game, the `F12`
  panel (Select + Start) and Legaia Explorer. On the play page it works in the
  game, but not for the page's own boxes and file buttons.
- The *Controls* card on the play page and the last line of the launcher's
  *Controls* page name the connected controller (*No controller yet: plug one
  in.* if there is none).

If the buttons are wrong in the browser, see
[troubleshooting](#the-controllers-buttons-are-wrong-in-the-browser).

### Touch screen

On a phone or tablet the play page shows an on-screen pad with a D-pad, the
four face buttons, L1 / L2 / R1 / R2, Select and Start. If you do not see it,
touch the picture once. Drag the picture outside the buttons to turn the
camera.

The pad is below the picture on an upright phone, beside it on a phone held
sideways, and over the picture on a tablet. In fullscreen it takes the black
bars beside or under the picture where they are wide enough. On the title and
menu screens it stays clear of the picture where there is room.

The *On-screen controls* setting in the **Controls** panel decides when it
shows. *Auto*, the default, hides it when you press a key or a controller
button and shows it again when you touch the picture. *Always* and *Never*
keep it on or off. The **Touch pad** button below the picture shows or hides
it directly. The panel also sets its opacity, its size and a vibration on each
press. The page remembers these settings.

<a id="casts"></a>

### Long casts

During a Seru spell, a summon or a long enemy special:

- Cross (`Z`) doubles the speed. Press it again for normal speed. Every cast
  starts at normal speed.
- Triangle (`A` on the desktop, `C` in the browser) skips to just before the
  hit. You still see the hit and the damage. The rest is skipped about a
  second later, or at once if you press Triangle again, and it stops only for
  a message such as a magic level gained.

Damage, drops, MP and spell experience are the same as if you had watched. The
on-screen pad labels the two buttons *2x* and *SKIP*. Fatal Decision and Death
Game, which you answer with the buttons, always run at their own speed.

The *Cast speed controls* setting turns this off. It is also off with *No
enhancements* and in an online room.

### Camera

| Mouse | Does |
|---|---|
| Left-button drag, horizontal | Orbit the camera around your character |
| Left-button drag, vertical | Tilt it |
| Wheel | Zoom in and out |
| Double-click | Reset the camera |

On the play page, **Reset camera** does the same as a double-click and also
turns the `F3` debug camera off. The mouse and the `T` key do not move the
camera during a cutscene or a conversation with its own camera. Afterwards the
camera stays where it is until you walk, then returns to your character. It
does not move while the pause menu is open.

### Other keys

These keys belong to the port. Most turn an enhancement on or off, and
[fidelity and enhancements](../subsystems/engine.md#fidelity-and-enhancements)
describes each one. "Remembered" means that the game keeps the setting for the
next time. The last column is the matching option for a terminal.

| Key | Setting or action | Default | Start-up flag |
|---|---|---|---|
| `I` | Enhanced lighting: a time-of-day mood, light at lamps and glowing props. Off uses the game's own shading. | on, remembered | `--no-dynamic-lighting` |
| `F8` | Lighting time of day: auto, day, dusk, night | auto, remembered | - |
| `Y` | Shadows cast by the enhanced point lights | on, remembered | `--no-dyn-shadows` |
| `F4` | See-through walls between the camera and your character, except in story scenes that move the camera | on, remembered | `--no-occlusion-fade` |
| `F9` | Volumetric ground fog | off, remembered | `--no-volumetric-fog` holds it off |
| `F10` | Bloom: lamps, glowing props, lit windows and bright sky glow softly, stronger at night | off, remembered | - |
| `Home` | Ambient occlusion: soft contact shadows where walls meet floors and at characters’ feet | on, remembered | `--no-ssao` |
| `Insert` | Temporal anti-aliasing: off, TAA, DLSS (DLSS needs a DLSS build and an NVIDIA RTX card, and runs TAA otherwise; the play page offers off and TAA) | off, remembered | `--temporal-aa` |
| `R` | Free-angle movement. Off uses the original's four or eight directions. | on, remembered | - |
| `T` | Camera distance preset: retail, far (up to 1.35x), farther (up to 1.8x); shorter where scenery stands behind the camera | far, remembered | - |
| `F3` | Wide debug orbit camera instead of the field camera | off | - |
| `F2` | Mute audio | off, remembered | `--no-audio` |
| `F1` | Diagnostic text: scene, mode, frame, position, sound, music, lighting, camera and changed enhancements. On the play page it is in the bar under the picture. | off | - |
| `F11`, `Alt`+`Enter` | Borderless fullscreen. On the play page `F11` alone puts the picture full screen, as its Fullscreen button does. | off, remembered | `--fullscreen` / `--windowed` |
| `F12`, `?` | Open [the in-game panel](#the-f12-panel) | - | - |
| `Page Up` / `Page Down` | [Quick save / quick load](#quick-save-and-quick-load) | - | - |
| `Print Screen` | [Save a screenshot](#screenshots) | - | - |
| `F6` / `F7` | Two [cheats](#cheats): fill the AP gauge / random encounters off | - | `--cheat-max-ap` / `--no-live-loop` |
| `End` | Reload the [expansion pack](#expansion-packs) in place | - | `--expansion-watch` does it by itself |
| `Tab` | Open the [multiplayer screen](#playing-online); in a room, the room screen | - | - |
| `` ` `` | The game-mode picker: the expansion pack's modes, or the built-in practice set | - | - |
| `\` | With an expansion pack that has cards: its card menu | - | - |

The [minigame keys](#minigames) are listed with the minigames. In the desktop
version, each press shows the new state at the bottom left (*Ground fog:
off*). `F3`, `T`, `R` and `End` work only while you walk around. The play page
uses the same keys while the picture has the focus.

#### Screenshots

`Print Screen` saves the picture as a PNG, with menus and text. The desktop
version writes it to `Legend of Legaia` in your pictures folder
(`~/Pictures/Legend of Legaia` on most Linux desktops, `Pictures\Legend of
Legaia` on Windows). The play page downloads it. The name contains the scene
and the time, such as `legaia-town01-1762750000.png`.

### Changing the keys

![The launcher with its Controls page in the right column: one row per pad button, Cross, Circle, Triangle, Square, the four d-pad directions, L1, R1, L2, R2, Start and Select, each with its keys and its controller button (Cross: Z / A, D-pad up: Up arrow / D-Up, Start: Enter, Space / Menu), then All keys and buttons back to default](../../site/img/guides/launcher-controls.png)

The launcher's *Controls* page: each PlayStation button with its keys and its
controller button.

You can change every key and controller button in three places, which all
change the same settings:

- the launcher's *Controls* page, or *Rebind keys and buttons* in the play
  page's Controls card;
- the in-game *Key Config* screen (press Select on the pause menu's Options
  screen);
- the `config` command in a terminal.

#### The launcher's Controls page

1. Open *Controls* and press `Right` or `Tab` to reach the table.
2. Press `Enter` or click on a row, then press the new key, or a button on the
   controller. `Esc` or a click cancels.

If the key or button already belongs to another row, the two swap. You can use
letters, digits, arrows, punctuation, the keypad and either `Shift`. The keys
that the port uses itself are refused: `I`, `R`, `T`, `Y`, the function keys,
`Tab`, `Backspace`, `Ctrl`, `Alt`, `Home`, `End`, `Insert`, `Delete`, `Page
Up`, `Page Down`, `/`, `\` and `` ` ``.

*All keys and buttons back to default* at the bottom of the table resets
everything. On the play page it is *Reset keys and buttons*.

#### The `config` command

```bash
./legaia-engine config show
./legaia-engine config set --binding Space=Cross
./legaia-engine config set --binding Enter=Start
```

`config show` prints the current keys. `KEY=BUTTON` takes key names such as
`Z`, `Up`, `Enter` and `RShift` in any case, or browser key codes such as
`KeyZ` and `NumpadEnter`, and the button names `Cross`, `Circle`, `Start`,
`L1` and so on. If a key cannot be used (`Tab`, `T`), the command lists the
names that can.

The desktop version stores the keys in `legaia-input.toml`, with the
controller buttons under `[gamepad]`. The browser keeps both in its own
storage.

#### Development keys

These keys start parts of the game that a script normally starts. `Ctrl`+`N`
opens the name-entry screen for the lead character. `F5`, `Ctrl`+`F`,
`Ctrl`+`G`, `Ctrl`+`H` and `Ctrl`+`J` show a debug effect, effect model,
summon, battle move effect or field effect at an actor.

<a id="6-saves-and-config-live-next-to-you"></a>

## Saving and loading

You save in the game as in the original, at save points and on the world map,
to a PlayStation memory card. The port keeps the card as an ordinary card file
that emulators can read. It also adds a second card slot for another
emulator's card, a quick save, and session files that move a running game
between the desktop and the browser.

### Quick save and quick load

`Page Up` saves the game to one quick-save slot (*Quick save: Rim Elm*). `Page
Down` loads it from the field, the world map or the title screen (*Quick load:
Rim Elm (saved 3 min ago)*). The next quick save replaces the last one, so use
the game's own Save for anything you want to keep.

- Neither key works during a fight, a movie, an open menu or an online room.
  You also cannot quick-save during a cutscene, because the slot does not
  record how far the scene has played.
- Quick saves are off in an ironman run and with *No enhancements* /
  `--retail`.
- The slot is `quicksave.lgsf` in the saves folder, or *Quick save* in the
  play page's save list. It is an ordinary session file, so each version can
  load the other's.
- The launcher's Recent page lists it first (*Quick save  Rim Elm 5 min ago*).

### Memory cards from other emulators

The save screen has two card slots. Slot 1 is the game's own card. Slot 2
takes a card from another emulator, and the game loads from it and saves to
it.

Accepted files are `.mcr`, `.mcd`, `.srm`, DexDrive `.gme`, VGS `.vgs`, and
single saves as `.mcs`, Action Replay `.psx` or raw. The [save
editor](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/save-editor.html)
can change the values on a card, and can convert a signed PSP / Vita `.vmp` or
PS3 `.psv` into a card the launcher reads.

#### In the launcher

Drop the card on the window, or right-click *Saves folder* (`Shift`+`Enter`,
or Triangle on a controller). The launcher says how many Legend of Legaia
saves the card has, and remembers it. Right-click again to switch to another
recent card, or after the last one to choose a file. `Delete` on the button
removes the card.

#### During the game

Drop a card on the game window, or use the *Memory card 2* row on the `F12`
Tools page. The row goes through the cards the launcher remembers and the card
files in the saves folder; Cross inserts one, and *No card* removes it.
*Memory card 1* does the same for slot 1, and *Own card* returns the game's
own card. These changes last until you quit.

### Session files

A session file (`.lgsf`) contains the game as it is at that moment. Both
versions can load it.

- To make one on the desktop, use *Export session* on the `F12` Tools page. It
  writes `session_<scene>_NNN.lgsf` to the saves folder. On the play page, use
  the export button.
- To load one on the desktop, drop it on the game window, on the title screen
  or in the field. On the play page, use *Import save*. From a terminal, use
  `play-window --resume-save`.
- You cannot load one during a fight, a movie, an open menu or an online room.

### Where your files are

When you start the game from the launcher or Explorer, its files are in your
user folders, and the launcher's *Saves folder* button opens them:

| Platform | Settings (`launcher.toml`, `window-placement.toml`) | Game data (keys, options, `saves/`) |
|---|---|---|
| Linux | `~/.config/legaia-engine` | `~/.local/share/legaia-engine` |
| Windows | `%APPDATA%\legaia-engine` | same folder |
| macOS | `~/Library/Application Support/legaia-engine` | same folder |

When you start the game from a terminal, it uses the current directory
instead. Use the same directory each time, or pass `--save-dir` (and `config
set --config-file` for the keys). `LEGAIA_ENGINE_CONFIG_DIR` and
`LEGAIA_ENGINE_DATA_DIR` change the two folders.

#### Portable mode

To keep everything in the game's own folder instead, put an empty text file
named `portable.txt` beside *Legend of Legaia*, then start the game again. The
launcher, the game and Legaia Explorer then write only to a `portable-data`
folder there:

| In `portable-data` | What it holds |
|---|---|
| `legaia-engine` | Settings, saves, keys, options, installed packs, patched discs, the game's log |
| `legaia-explorer` | Explorer's settings |
| `screenshots`, `exports` | Screenshots, and what Explorer exports with a controller |
| `cache` | Compiled shaders; safe to delete |

- Saves you already have stay where they are, and the launcher says where. To
  go on with them, copy the old `saves` folder into the folder that *Saves
  folder* opens.
- The folder can move to another drive or computer. A disc image or pack
  inside it is found again.
- An update keeps `portable.txt` and `portable-data`. If you download a new
  release by hand, copy both into the new folder.
- The folder must be one you can write to, so not `Program Files`. If it is
  not, the game says so and stops; it does not fall back to your user folders.
- To go back, delete `portable.txt`. The files in `portable-data` stay there.
- The graphics driver and the desktop keep small caches of their own in your
  user folders. No program can turn those off on Windows or macOS.
- On macOS, an app that was just downloaded may run from a temporary copy that
  cannot see the file. The `xattr` command in `README-PLAY.txt` ends that.

The two environment variables above take priority over `portable.txt`. A game
started from a terminal still uses the current directory.

- `saves/memcard1.mcr`: The memory card in slot 1. It is created with your
  first save. If there is no card yet, the game imports any `slot_NN` save
  files it finds in the folder.
- `legaia-options.toml`: Options: the camera, movement mode, enhancements,
  window size and sound levels ([options](#options)).
- `legaia-input.toml`: Keys and controller buttons.
- `launcher.toml`: The chosen disc, the recent discs and cards
  (`recent_discs`, `card`, `recent_cards`), and the settings that take effect
  when the game starts.
- `window-placement.toml`: The position and size of the windows (`game_size`).

In the browser, everything is in the browser's storage, so clearing the
site's data removes saves and settings alike; export the memory card to keep
the saves.

## Options

You can change the options in the launcher, on the [`F12`
panel](#the-f12-panel) during the game, and below the picture on the play
page. The two settings at the top of the list change many others at once, so
start with those.

### Look and feel, and Picture

*Look and feel* covers every option below it except the window, the menu
colours and the sound levels:

- *Enhanced* uses the defaults in the tables below.
- *Original* plays as on a PlayStation. It turns on *No enhancements* and
  *PlayStation pixel look*.
- *Custom* appears after you change any of the options it covers.

Going to *Original* and back keeps your own settings. `Delete` returns to
*Enhanced*.

*Picture* sets the [Graphics](#graphics) filters together: *Crisp* (no
filters, the default), *Smooth* (temporal AA, xBR textures and light
sharpening), *Scanlines*, *CRT* (the CRT filter with CRT gamma) or *LCD*. It
shows *Custom* after you change a single filter. It does not change the
PlayStation pixel look, the lighting or the upscale quality.

### Every option, by group

"In game" is the key that changes the option while you play. "Flag" is the
matching option of `play-window` in a terminal.

#### Window

| Option | What it does | Default | In game |
|---|---|---|---|
| Fullscreen | Fill the screen with a borderless window. | off | `F11`, `Alt`+`Enter` |
| Window size | The game window's size when not fullscreen: 480 to 1440 lines tall in steps of the PlayStation's 240, as wide as *Aspect* draws the picture. Dragging its edge still resizes it. | 720 lines (1280x720 on a 16:9 screen); 960 or 1440 on a first start on a 1440p or 4K screen the desktop leaves at 100% | - |
| Pixel-exact scaling | Hold the picture to a whole multiple of 320x240, black around it: 960 lines on a 1080p screen. Off: the picture reaches the edges. | off | - |
| Aspect | Widescreen: more of the world at the sides. Match window fills the window; a fixed shape may leave side bars. | Match window | - |
| Resolution | Pixels the picture is drawn with: the window's size, or the PlayStation's 240 lines (Native) and whole steps of it. | Window | - |
| UI layout | The HUD, menus and boxes in widescreen: kept 4:3, moved out to the edges, or moved and drawn larger. | Wide Large | - |
| UI layout file | Your own layout (a `.toml` file) in place of Wide and Wide Large. `Enter` chooses the file and Left goes back to the built-in layouts. | none | - |
| Pillarbox cutscenes | Play scripted scenes at 4:3 with black bars while the rest of the game stays widened. The bars ease in as a scene starts and out after. | off | - |
| Menu colours | The colours of the launcher, the game's settings and Legaia Explorer: System (follow your desktop), Light or Dark. | System | - |

[Window size and scaling](#window-size-and-scaling), [widescreen](#widescreen)
and [menu colours](#menu-colours) have more detail below.

#### Graphics

| Option | What it does | Default | In game | Flag |
|---|---|---|---|---|
| PlayStation pixel look | The PlayStation's own 240-line picture (320x240, wider in widescreen), magnified, with its wobbling vertices and dithering. Off draws clean edges. | off | - | `--psx-render` |
| Texture filter | Smooth the 3D scene’s textures: Bilinear blends them softly, xBR keeps them crisp and smooths their staircase edges. Text stays sharp. | Nearest | - | `--texture-filter` |
| Temporal AA | Smooths edges, fences and foliage by blending slightly shifted frames: TAA, or NVIDIA DLSS on a build made with it and an RTX card. | off | `Insert` | `--temporal-aa` `off`, `taa` or `dlss` |
| Upscale quality | How many pixels temporal AA draws the 3D with before it upsamples: Native down to a third per axis. | Native | - | `--temporal-aa-quality` |
| Anti-aliasing | Smooths the 3D picture's jagged edges: FXAA is light, SMAA keeps more detail. | off | - | `--spatial-aa` |
| Sharpening | Crisper 3D detail, strongest at 100%. Most useful at a lower Resolution or with anti-aliasing on. | off | - | `--sharpen` |
| Colour grade | Changes the colours of the 3D picture: Vivid, Warm, Cool, or CRT gamma (the darker midtones of an old television). | off | - | `--color-grade` |
| Display filter | A filter over the finished picture: crisp pixels at any size (Sharp bilinear), TV scanlines, a CRT television or an LCD grid. | off | - | `--display-filter` |

*Upscale quality* has no effect while temporal AA is off. Temporal AA,
anti-aliasing and the texture filter have no effect with the PlayStation pixel
look. The choices for *Upscale quality* are Native (Native (DLAA) in a DLSS
build), Quality, Balanced, Performance and Ultra Performance.

#### Lighting

| Option | What it does | Default | In game | Flag |
|---|---|---|---|---|
| Enhanced lighting | A time-of-day mood, real light at lamps and glowing props. Off draws the game's own baked shading. | on | `I` | `--no-dynamic-lighting` |
| Time of day | The mood enhanced lighting uses: auto follows the scene, or force day, dusk or night. | auto | `F8` | - |
| Lamp shadows | Shadows cast by the enhanced lamp lights. | on | `Y` | `--no-dyn-shadows` |
| Bloom | Bright lights and lit windows glow softly. | off | `F10` | - |
| Ambient occlusion | Soft contact shadows where walls meet floors and under characters. | on (off on Android) | `Home` | `--no-ssao` |
| Ground fog | A low drifting mist in misty and night scenes. | off | `F9` | `--no-volumetric-fog` |

*Time of day* and *Lamp shadows* have no effect while enhanced lighting is
off.

#### Camera and motion

| Option | What it does | Default | In game | Flag |
|---|---|---|---|---|
| Camera distance | How far the field camera sits behind your character: retail, far or farther. Retail is the original framing. | far | `T` | - |
| See-through walls | Walls between the camera and you fade, except in cutscenes. | on | `F4` | `--no-occlusion-fade` |
| Smooth motion | Cameras, walking, townsfolk and their animations, and the map screen move every frame. Off steps them 15 to 30 times a second, as the original does. | on | - | off = `--no-smooth-motion` |
| Living ground pulse | Keeps the living-flesh ground of a few scenes rolling, which the original leaves still. Applies from the next scene you enter. | on | - | off = `--no-entry-pulse` |

#### Play

| Option | What it does | Default | In game | Flag |
|---|---|---|---|---|
| Free-angle movement | Walk at any angle. Off keeps the original eight directions. | on | `R` | - |
| Action movement | A faster, platformer-style walk in towns and dungeons: Square jumps (twice in the air), R2 dashes. Not in the original. | off | - | `--action-movement` |
| Instant controls | Your character answers a button on the frame you press it. Off acts on it a frame late, as the original does. | on | - | off = `--no-instant-controls` |
| Skip loading pauses | Skips the black loading holds around menus, shops, doors and battles, which the original waits through. | on | - | off = `--load-pauses` |
| [Cast speed controls](#long-casts) | During a magic cast, Cross doubles its speed and Triangle skips to the hit and then to the next turn. Damage and results are the same. | on | Cross / Triangle during a cast | - |
| Smarter monsters | Monsters aim single-target attacks at your weakest party member, not at random. Harder than the original. | off | - | `--smart-monsters` |
| Saved-chain Arts list | In battle, Arts opens a list of your saved combos to pick from, instead of entering each press ([below](#the-saved-chain-arts-list)). | off | - | `--arts-saved-list` |
| Heal numbers | Show the amount, in green, over a character healed in battle. The original only counts the HP figure up. | off | - | on = `--heal-numerals` |
| Reduce flashing | Softens fast-flashing light effects (a photosensitivity guard). Off shows them exactly as the original does. | on | - | - |
| Pause when not focused | Hold the game and its music still while you are in another window (on the play page: another window or tab). Off keeps it running, for streaming. | off | - | - |
| Stick dead zone | How far a controller's stick moves before it walks or moves a cursor, 20% to 80%. Higher ignores a worn stick's drift; lower answers a lighter push. | 50% | - | - |

On the play page, *Smooth motion*, *Instant controls* and *Skip loading
pauses* are under *Gameplay tweaks*, and the stick dead zone is in the
*Controls* card.

#### Gameplay tweaks

| Option | What it does | Default | Flag |
|---|---|---|---|
| Shiny Seru | Now and then a Seru appears shiny: stronger, and its magic hits harder once caught. Not in the original. | on | off = `--no-shiny-seru` |
| Run-away EXP | Running away from a battle still earns a little experience. The original gives nothing for fleeing. | off | `--flee-exp` |
| Bonus equipment drops | Now and then a won battle also gives a random piece of equipment, on top of the normal drop. | off | `--equipment-drops` |
| Save anywhere | The pause menu's Save works everywhere, not only on the world map and at save points as in the original. | off | `--save-anywhere` |
| Fortress battles fix | Fixes Jette's fortress having no battles and a dead Door of Light after escaping the floating castle with under a minute left. | on | off = `--no-fortress-encounter-fix` |
| Tetsu spar order fix | Sparring with Tetsu before Mei measures you still counts, so the hunters come home. In the original the game cannot go on. | on | off = `--no-tetsu-spar-fix` |
| Enemy items aim at enemies | The Point Card and Lippian Flute aim only at monsters. In the original one press can turn them on your party. | on | off = `--no-enemy-item-cursor-fix` |
| Boss casts respect jewels | Elemental jewels and guards protect against the bosses' signature attacks too, which the original lets through. | off | `--jewel-fix` |
| Battle freeze guard | Stops a rare original bug where a battle freezes with the camera circling forever after a party member's HP gauge stops counting. | on | off = `--no-hp-readout-guard` |
| Stoned foes keep their size | After Iota's attack, a monster turned to stone stands back at full size. The original leaves it shrunk to a sliver. | on | off = `--no-stone-scale-fix` |
| Bio Castle from any side | Walking into the Bio Castle from any side takes you in. The original opens its door from the west only. | on | off = `--no-bio-castle-approach` |

#### Battle tuning

| Option | What it does | Choices | Default | Flag |
|---|---|---|---|---|
| EXP rate | Multiplies the experience every monster gives. | 1x, 1.5x, 2x, 3x, 5x, 0.5x | 1x (the original) | `--exp-rate` |
| Gold rate | Multiplies the gold every monster gives. | 1x, 1.5x, 2x, 3x, 5x, 0.5x | 1x (the original) | `--gold-rate` |
| Enemy strength | Multiplies every monster's health and combat stats. Experience, gold and drops stay as they are. | 1x to 5x (1.25x and 1.5x among them), 0.75x, 0.5x | 1x | `--enemy-stat-scale` |
| Enemy attack count | Multiplies how many hits monsters land with their normal attacks; a monster always keeps at least one. | 1x to 3x, 0.5x | 1x | `--enemy-attack-count` |
| Spirit AP | How much AP the Spirit command charges. Negative values make Spirit drain the gauge. | a number | 32 (the original) | `--spirit-ap` |
| AP from damage | AP gained when a monster hurts you, per whole health bar lost. Negative values make hits drain AP. | a number | 100 (the original) | `--damage-ap` |
| Seru catch rate | One catch chance for every Seru you can capture. Original keeps each Seru's own chance. | Original, or 10% to 100% | Original | `--seru-catch-rate` |

The gameplay tweaks and battle tuning are features of the disc patcher that
the engine can run without a patched disc. Each matches an option of
`legaia-patcher`, except the battle freeze guard, which is the engine's own
fix. [Gameplay tweaks](../subsystems/gameplay-tweaks.md) describes each one
and lists the patcher features that the engine does not have.

On the play page you can also set the two rates for one visit in the address:
`?exp-rate=2` or `?gold-rate=1.5x`. They are not stored.



#### Sound

| Option | What it does | Default | Key in `legaia-options.toml` |
|---|---|---|---|
| Master volume | Overall output level, 0 to 100%; 100% is the full mix. | 25%, a quarter of the full mix | `master_volume` |
| Mute | Silence music, effects, voices and movies; the levels are kept for when it is off. In game: `F2`. | off | `muted` |
| Music volume | Music level, 0 to 100%; 80% is the original mix. | 80% | `bgm_volume` |
| Sound effects volume | Sound effect level, 0 to 100%; 80% is the original mix. | 80% | `sfx_volume` |
| Mono output | Mix everything, voices and movies included, down to one channel for a single speaker. | off | `downmix_mono` |

*Mono output* is separate from the in-game Monaural setting, which is the
original's own and keeps voices and movies in stereo. `--no-audio` starts the
game without any sound.

#### Original game

| Option | What it does | Default | Stored as |
|---|---|---|---|
| Original ground culling | Draw only the ground the PlayStation's camera would see, as the original does. Off draws the whole map. | on | `retail_view_window` in `legaia-options.toml` |
| Original prop culling | Hide props outside the camera's area, as the original does. Off draws every prop in the map. | on | `retail_static_window` in `legaia-options.toml` |
| PAL speed (50 Hz) | Play at the European PlayStation's 50 Hz pace: a sixth slower, music in time. Off plays at the USA speed. Listed only while a French, German, Italian or Spanish disc is in use. | off | `pal_clock` in `legaia-options.toml`; `--pal-50hz` |
| No enhancements | Play as the original does: every enhancement off, your settings kept for later. The picture stays sharp; *PlayStation pixel look* is its own row. | off | `launcher.toml`; `--retail` |

### What *No enhancements* changes

Two settings bring back the original, and *Look and feel: Original* turns on
both. You can also use them separately:

- *No enhancements* changes how the game plays. The port's lighting, camera,
  widescreen, smooth motion, shortcuts and tweaks are off, and the picture
  stays sharp at your window's size.
- *PlayStation pixel look* changes only how the game is drawn: 240 lines
  (320x240 at 4:3, wider in widescreen), enlarged, with wobbling corners and
  dithered colours.

Your own settings are kept for when you turn *No enhancements* off. Until then
the options it controls show *Original*. The New Game rules screen and quick
saves are off too. The terminal option is `--retail`.

It also brings back the original's pacing:

| Situation | No enhancements | Default |
|---|---|---|
| Opening the pause menu or a shop, and going back to the map | About a second on the last picture, then on black, while it loads | Opens and closes at once |
| A door | Holds black for three to four seconds while the next scene loads, longer when the music changes | Enters the next scene at once |
| The way into a battle | Holds black for two to three seconds after the screen breaks up, with the battle music playing | At once |
| The way back from a battle | Holds black for five to seven seconds | At once |
| The L1 overworld map | Runs at twelve frames a second, panning a tile at a time | Moves every frame at the same speed and reads every button tap |
| Reading the controller on the field and the world map | Once a game frame, acting on a press two screen refreshes late, so a very short tap can be missed | Reads a press at the next refresh |
| Walking | A whole step once a game frame: every two refreshes in a town, every three on the world map | Each step spread over the refreshes, at the same walking speed |
| A cutscene's camera pans and zooms | Move in the original's steps, fifteen to thirty a second | Every frame, along the same path |
| A battle's camera and fighters | Move once a battle frame, two to four refreshes apart | Drawn every refresh, one battle frame behind, with the fighters moving in step with the camera |

The photosensitivity guard, the ledge-hop landing guard, smarter monsters,
overworld markers and the saved-chain Arts list are off as well, and battles
use the original's rules.

### Widescreen

*Aspect* starts on *Match window*, which uses the shape of your window. `4:3`
is the original picture, and `16:9`, `16:10` and `21:9` are fixed shapes
(`--aspect`; `--no-widescreen` for 4:3). A wider picture shows the same height
of the world and more at the sides, in the field, in battle, on the world map,
in cutscenes and in the 3D minigames.

![Rim Elm, the world map and a Gimard summon, the picture widening from the original 4:3 to 16:9 and back: the same frames with more of the world at the sides](../../site/img/widescreen-wipe.webp)

The picture widens from 4:3 to 16:9 and back.

#### UI layout

*UI layout* places the HUD, dialogue boxes and menus in the wider picture. The
launcher, the `F12` panel and the play page show a picture of each choice. On
a 4:3 picture they are all the same.

- *Wide Large*, the default, moves the battle panels to the sides, the command
  trail to the top left and the target name to the top right. It spreads the
  party readout across the top, puts dialogue boxes at the top or bottom edge,
  and moves the columns of the pause menu and shops apart. It also draws them
  an eighth larger (menus and shops only where the screen is tall enough) and
  keeps them a little away from the screen's edges.
- *Wide* does the same at the original size.
- *Original* keeps everything in the middle 4:3 area.
- *Auto*, on touch screens, uses the original layout while the on-screen
  controls show and Wide Large otherwise.

The save screen stays in the middle in every layout, and Wide Large enlarges
it where the screen is tall enough. `--ui-layout original|wide|wide-large`
sets a layout for one session. You can write your own in a `ui_layout.toml`
file for an [expansion pack](making-expansion-packs.md#ui-layout), or use one
without a pack: the *UI layout file* row under it (launcher and `F12`) keeps
the file you choose for every start, and `--ui-layout-file <FILE>` tries one
for a single session.

#### Related settings

- *Resolution* (`--render-scale`) sets how many pixels the picture is drawn
  with: *Window*, *Native 240p* (426x240 at 16:9), 2x, 3x or 4x. The
  PlayStation pixel look always uses 240 lines.
- *Pillarbox cutscenes* (`--pillarbox-cutscenes`) plays scripted scenes at
  4:3. It is off by default.
- The play page takes these from its address for one visit: `?aspect=16:9`
  (`4:3`, `16:10`, `21:9`, `window`), `?render-scale=native` (`window`, `2x`,
  `3x`, `4x`) and `?ui-layout=wide` (`original`, `wide-large`).

#### Where 4:3 still shows

- The logos, the title, the New Game rules and the movies are 4:3 pictures, so
  they have black at the sides.
- A few rooms end just past the old screen edge, so the sides show darkness
  beyond them.
- The special openings of a few battles (a curtain, a swirl and two particle
  bursts) play in the middle with black beside them. The usual shatter covers
  the whole picture, and so do fades, tints and fog.
- If the window is narrower than a fixed shape, the desktop version cuts the
  picture at the window's edges, and the browser shows it smaller with bars.

### Window size and scaling

*Window size* is a multiple of the PlayStation's 240 lines (`--window-scale
2..6`). The default is 3, which is 720 lines; the launcher's first start on a
1440p or 4K screen that the desktop leaves at 100% picks 4 or 6, so the game
does not open as a small window there. The width follows *Aspect*:
960x720 at 4:3, 1280x720 at 16:9, and with *Match window* the shape of your
screen, between 4:3 and 21:9.

The picture reaches the edges of the window or the screen at every size. The
only black bars are the ones the shape needs: 4:3 on a wide screen has black
at the sides, and *Match window* has none on a screen between 4:3 and 32:9.

*Pixel-exact scaling* holds the picture to a whole multiple of 320x240
instead, with black around it, so that every pixel of the original is exactly
the same size. On a 1080p screen that is 960 lines, with 60 black lines above
and below. 1200, 1440 and 2160 lines are whole multiples already, so the
option changes nothing there.

### The saved-chain Arts list

This is an addition of the port. In the original, **Arts** in battle makes you
enter each command with the D-pad until the AP runs out. With this option on,
it opens a list of the combos you have saved for that character. You create
and name them in the chain editor (press Triangle on the pause menu's *Status*
screen).

A saved combo works like the same inputs entered by hand, so you can learn
arts with it and use Miracle Arts and Super Arts. The manual entry still opens
in the sparring tutorial and for a character with no saved combos.

### Menu colours

*Menu colours* sets light or dark colours for the launcher, the `F12` panel,
the Multiplayer screen, the game-mode picker and Legaia Explorer. *System*
follows your desktop (GNOME's colour scheme or `GTK_THEME` on Linux). The
launcher and Explorer share the setting. The custom game modes keep their own
colours.

### Colours and marks in the list

- A key after the name, such as *Bloom F10*, changes the option during the
  game.
- A small gold dot marks an option you changed. The help box shows its default
  (*Default: On (Delete). Original: Off.*).
- A green value is something the original does not have. The help box gives
  the original's value (*Not as in the original game (Off).*).
- A dim value is the same as in the original.
- A gold value belongs to an option that the original has no equivalent of,
  such as the window size, menu colours and time of day.
- A faint row has no effect with the current settings, and its help says why.
  You can still change its value.

### Where options are stored

The game's own options are in `legaia-options.toml`, which the launcher and
the game both change. Others are in `launcher.toml`, and the launcher passes
each one to the game as a flag when it starts:

- `legaia-options.toml`: all of Window (the size is `window_scale` and
  Pixel-exact scaling is `integer_scale`), Lighting and Sound; Graphics except
  *PlayStation pixel look*; *Camera distance*, *See-through walls*,
  *Free-angle movement*, *Cast speed controls*, *Reduce flashing*, *Pause when
  not focused*, *Stick dead zone*, the two culling options and *PAL speed (50
  Hz)*.
- `launcher.toml`: *PlayStation pixel look*, *Smooth motion*, *Living ground
  pulse*, the other six Play options, every gameplay tweak and battle tuning
  option, and *No enhancements*.

*Look and feel* covers options in both files. `--retail` in a terminal does
not change either file, and a `--screenshot` run ignores the stored window
size and fullscreen setting.

## The F12 panel

Press `F12`, `?`, or Select + Start on a controller to open the panel. The
game pauses while it is open. It has five pages: **Settings**, **Cheats**,
**Scenes**, **Tools** and **Keys**.

- `Tab` or `R1` goes to the next page, and `Shift`+`Tab` or `L1` to the
  previous one.
- Up and Down choose a row. `Enter` or Cross uses it.
- `Esc`, `F12`, Circle or Start closes the panel.
- With the mouse, scroll to move through the list. A click changes a setting,
  and a right-click, or a click on the `<` beside the value, changes it back.
  For a cheat, a scene or a tool, the first click selects it and the second
  uses it. A click on the right side of the heading turns the page.

The last line of each page names its keys, or the buttons of your controller
if you used that last. In an online room the panel shows only the Keys page
and does not pause the game.

### Settings

This page has every launcher option except *Window size*, in the same order.
Changes apply at once and are stored for the next time.

- Left and Right change the value. `Delete` (Square) resets it, and
  `Shift`+`Delete` resets its section.
- `Page Up` and `Page Down` (L2 and R2) go to the previous and next section.
  The heading names the section (*Settings: Battle tuning*).
- The page opens on *Look and feel*. Press Right once for the original game,
  and again for your own settings.
- *All options back to default*, the last row, resets every option when you
  press it twice. Keys, saves and the disc are not changed.

### Cheats

Choose a [cheat](#cheats), set its level, amount or item with Left and Right,
and press Cross or `Enter`. The result appears below the list.

### Scenes

This page lists every town, field and world map, starting at the scene you are
in (*(here)*). The maps of an expansion pack come first, as *Pack maps*. Left
and Right move by a page. Cross or `Enter` goes to the scene with your party
and items ([what happens there](#starting-in-a-scene-or-a-battle)). You cannot
change scene from the title, the pause menu, a fight, a movie or a minigame.

### Tools

- *Memory card 2* inserts a card from the launcher's recent cards or the saves
  folder into slot 2 ([memory cards](#memory-cards-from-other-emulators)).
  *Memory card 1* does the same for slot 1, and *Own card* returns the game's
  own card.
- *Export session* writes the game to `session_<scene>_NNN.lgsf` in the saves
  folder, for the play page or `--resume-save` ([session
  files](#session-files)).
- *Copy report* copies the version, system, scene, settings and the end of the
  log for a bug report. Without a clipboard it writes `legaia-report.txt` to
  the saves folder.
- *Back to title* returns to the title screen when you press it twice. It does
  not work during a fight, a movie, an open menu or an online room. *Back to
  launcher* leaves the game for the launcher, also on the second press.
  Progress since your last save is lost either way.
- *Expansion pack* switches to another installed pack. It does not work during
  a fight, a movie, an open menu or an online room, while a scene is loading,
  or on a pack map that the new pack does not have.
- *Start a battle here* starts a battle with the scene's first encounter
  formation (`--battle first`).
- *Fishing*, *Slot machine*, *Baka Fighter*, *Muscle Dome*, *Dance* and *Dance
  how-to* start the minigames. *Game modes* and *Trading cards* open the
  port's own.
- *Party*, *Battle music*, *Teach a spell* (to the member on *Teach to*),
  *Story flag* and *Effect outlines* are for testing
  ([debug options](#debug-options)).
- *GameShark file* loads the codes in the file given with `--cheat-file`, or
  in `legaia-codes.txt` in the settings folder.

The first rows of the page are switches for testing. They last until you quit
and are not stored:

| Switch | What it does | Also set by |
|---|---|---|
| Developer menu | Opens the original game's developer menu | `LEGAIA_DEV_MENU` |
| Diagnostics | The engine's diagnostic text rows | `F1` |
| Debug camera | A wide orbit view of the field instead of the follow camera | `F3` |
| Auto-battle | From the next round on, each party turn attacks the first living monster by itself | `--no-player-battle` |
| Battle cadence | On: battles advance once a battle frame, as the original does. Off: once a display frame. | `LEGAIA_BATTLE_FRAME_CADENCE` |
| Field voice pacing | On: voiced cutscenes keep PCSX-Redux's CD pace, as the retail captures do. Off: a console's. | - |
| Battle voice pacing | On: voiced battle lines keep PCSX-Redux's CD pace, as the retail captures do. Off: a console's. | - |
| Overworld markers | A marker over each place on the world map. Not in the original game. | - |

### Keys

This page lists the port's keys with their current state, the key for each
PlayStation button, and the mouse controls. To reset every key and controller
button, press `Delete`, `Enter` or Cross twice. This works even if you cannot
open the menu because of a changed key. The reset is written to
`legaia-input.toml`.

`End` is listed only while an expansion pack is loaded, and `PrtSc` takes its
place otherwise.

### The play page's settings

On the play page, the display settings are in the **Visual enhancements**
panel below the picture. Each row has its key and a short description, and
says whether it is an addition of the port or part of the original's drawing.
The panel starts with *Look and feel* and *No enhancements*, and **Reset to
defaults** resets it.

<a id="the-new-game-rules"></a>

## New Game rules

NEW GAME first opens a rules screen, where you can make the run easier, harder
or random. Every rule starts at the original game's value and the cursor
starts on *Begin*, so press confirm to play the original rules.

![The New Game rules screen on its Party tab, between the Run, Difficulty, Start, NG+ and Random tabs: Seru catch Each Seru's, Catch scale x1 with arrows either side, Magic growth x1, Accessories 3, Spirit AP 32, AP when hit 100, Arts power x1; under them the help line Multiplies each Seru's own catch chance. Original: x1, and Original rules over the key line](../../site/img/guides/newgame-rules.jpg)

The *Party* tab. The gold line reads *Original rules* until you change a rule.

- L1 / R1 switch tabs.
- Up / Down choose a rule and Left / Right change it. Hold to go faster.
- Square resets the tab to the original game.
- Start begins the game. If you changed any rule, the game lists the changes
  and asks first.
- Circle returns to the title.

The screen shows these on your own keys or controller, and describes the
selected rule. On the play page you can also tap or click.

The rules apply to the whole run and are stored in its saves, so you cannot
change them later. EXP, gold, enemy strength and attacks, Spirit AP, AP from
damage and the Seru catch rate also have settings under [*Battle
tuning*](#every-option-by-group) that you can change at any time. With *No
enhancements* on, NEW GAME skips this screen.

### Run and Difficulty

- Mode: *Story*, or *Boss Rush*, which plays the story bosses one after
  another.
- Ironman: *Off* by default. *On* keeps one save for the run, saves at each
  new area, and erases the save if the party falls. *Hardcore* also bans items
  in battle.
- Preset: *Normal* is the original balance. *Easy*, *Hard* and *Nightmare*
  change enemy strength, EXP, gold, random fights, shop prices, healing items
  and AP. *Custom* lets you set each one.

### Party

| Row | What it changes | Range | Original |
|---|---|---|---|
| Seru catch | One flat chance that a killing blow absorbs a Seru | 0 to 100% | each Seru's own, 1 to 80% |
| Catch scale | Multiplies each Seru's own chance; unused with a flat one | x0 to x5 | x1 |
| Magic growth | How fast Seru magic levels up from casting it | x0.1 to x10 | x1 |
| Accessories | How many accessories each character can wear | 0 to 5 | 3 |
| Spirit AP | AP a Spirit turn gives; below 0 it drains | -100 to 100 | 32 |
| AP when hit | AP gained for losing a full HP bar; below 0 it drains | -200 to 200 | 100 |
| Arts power | The damage of the party's Tactical Arts | x0.1 to x5 | x1 |

- A spell still gains at most one level per cast, whatever *Magic growth* is.
- Two of the same accessory have the effect of one, as in the original.
- The original game has no fourth or fifth accessory slot. The save stores
  those accessories in the bag, so the original game and the save editor show
  them there, and the port puts them back on when it loads the save.

### Start

| Row | What it changes | Range | Original |
|---|---|---|---|
| Starting level | The level Vahn starts at, and Noa and Gala join at | 1 to 14 | 1 |
| Door of Wind, Incense | How many are in the bag | 0 to 95 | none |
| All warps open | Door of Wind reaches every town from the start | yes or no | no |
| Speed Chain, Chicken Heart, Good Luck Bell | How many of each accessory are in the bag | 0 to 15 | none |

### NG+ and Random

*NG+* starts a new game from a save on either memory card, with its levels,
equipment, items, Seru magic, Arts, gold and cards. You can leave any of these
behind. Enemies get stronger to match.

*Random* uses a seed to change random fights, drops, steals, shops, chests and
gifts, monster stats and starting equipment. You can also turn on the starting
bag, casino prizes, special attacks, elements, spell costs, equipment stats,
who can wear each piece, and each hero's weapon types. Key items never move,
so you can always finish the game. The same seed and choices always give the
same game. For the eight optional parts, the result also matches the [ROM
patcher](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/rom-patcher.html)
with the same seed.

The ROM patcher offers many of these rules for the original game on an
emulator. [Run rules](../subsystems/run-rules.md) describes how each one
works.

<a id="2-pick-a-scene"></a>

## Starting in a scene or a battle

You can go straight to any scene with the play page's scene picker, the
[Scenes page](#scenes) of the `F12` panel, or a terminal:

```bash
./legaia-engine list-scenes --disc "/path/to/disc.bin"
./legaia-engine play-window --disc "/path/to/disc.bin" --scene town01
```

`list-scenes` prints every scene name, with the range of PROT entries that
contain it. An entry number is also the start of the file names in
`extracted/PROT/`.

### Party and story in a chosen scene

If no save is loaded, you start with Vahn, Noa and Gala at level 1, each with
the weakest equipment they can wear. A real New Game, and `--seed-party`,
start with Vahn alone.

If the story opens the scene with a cutscene, the cutscene plays. Examples are
the welcome in Garmel, the Rogue's Tower entrance, the arrival in Noaru,
thawed or frozen Buma, the Bio Castle's last room, one of the Uru Mais dreams,
Noa's dream and the second Ra-Seru scene. If your game is already past that
point, it does not play, as in the original. The story flags that the choice
sets are cleared when you choose another scene. Noa's dream makes Noa the
leader.

Choosing any scene after Rim Elm also sets the story flags for leaving the
village, so in Rim Elm the Genesis Tree is revived and the south gate is open.
This does not apply to the opening, Rim Elm before the Mist, and the village
under attack.

Some scenes exist only for a cutscene. Zora's Floating Castle in its second
form (`taiku2`) plays the throne-room scene with Songi and Zora and then goes
to the world map. Its other rooms are only bare floors on the disc. To explore
the castle, choose `taiku`
([details](../subsystems/engine/picker-arrivals.md#pass-through-scenes)).

<a id="getting-into-a-battle-on-purpose"></a>

### Starting a battle

*Start a battle here*, on the `F12` Tools page and the play page, starts a
battle from the current scene. From a terminal, `--battle` chooses the fight:

```
# DISC is the path to your disc image: DISC="/path/to/disc.bin"
# The scene's lowest formation row that carries monsters.
./legaia-engine play-window --disc "$DISC" --scene map03 --battle first

# A specific MAN encounter-table row (rikuroa row 17 = the lone Caruban boss).
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17
```

The number is a row of the scene's encounter table, the same number that
walking in that area would choose. If the row does not exist, the command is
refused and the log lists the rows that do. The battle starts through the
normal transition, about 40 ticks after the game starts. `--battle` turns
encounters on even with `--no-live-loop`.

#### Screenshots from a script

```
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17 \
    --seed-party --screenshot /tmp/battle.png --screenshot-tick 200
```

A `--screenshot` picture leaves out the key hints, setting notices and quit
message. `--screenshot-chrome` keeps them, but they depend on real time, so
the picture can differ between runs. The `F12` panel does not pause the game
during such a run.

### Choosing the party

`--party` names the members in battle order (`vahn`, `noa`, `gala`, `terra`,
or roster indices), up to three. A member who is not in the party yet starts
with their own level-1 stats. A member from a loaded save keeps their stats.

```
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17 \
    --seed-party --party vahn,noa,gala
```

### Cheats

In the desktop version, use the [Cheats page](#cheats) of the `F12` panel. On
the play page, open the **Cheats** panel below the picture. From a terminal,
use the options below, which apply when the scene loads:

| Cheat | Flag, key | Effect |
|---|---|---|
| Level | `--cheat-level N` | Sets each present member's level to `N`, through the game's own growth (details below). |
| Restore | `--cheat-restore` | Refills HP / MP and revives, mid-battle included. |
| Max AP | `--cheat-max-ap`, `F6` | Fills the AP (Spirit) gauge to 100; in battle the Spirit / Super Art command opens at once. |
| Grant Seru | `--cheat-seru N` | Teaches the 21 Seru and the member's own Ra-Seru, every spell at level `N` (1-9). Vahn also gets the Sim-Seru and Evil Seru summons, as retail carries them. |
| Learn all arts | `--cheat-arts` | Every art in the member's list, Hyper and Miracle Arts included. |
| Max items | `--cheat-max-items` | Every held item and every usable consumable to 99. Key items and equipment are left alone, so no story gate opens early. |
| No encounters | `--no-live-loop`, `F7` | Random encounters off; story and boss fights still happen. |
| Walk through walls | `--cheat-noclip` | The field and world-map walk ignores walls, people and props; a door you walk into still opens. |
| Unlock all Travel maps | `--cheat-travel` | With an expansion pack, the Journal's *Travel* page lists every map of the pack, not only the ones you have been to. |
| Gold | `--cheat-gold N` | Sets the party's gold, capped at 9,999,999. |
| Coins | `--cheat-coins N` | Sets the casino coin bank, capped at 9,999,999. |
| Item | `--cheat-item ITEM[:QTY]` | Adds an item, up to 99 of each. Does nothing if the bag is full. `ITEM` is an id or a name (`healing-leaf:5`). Repeatable. |
| Codes | `--cheat-file PATH` | GameShark lines or a Mednafen `.cht` file (details below). On the page, paste them into **Codes**. |

```
./legaia-engine play-window --disc "/path/to/disc.bin" --scene vell \
    --cheat-level 20 --cheat-gold 50000 --cheat-item "healing leaf:20"
```

- Raising the level gives each member the experience for it, so their stats
  grow as in the original. Current HP and MP do not change; add
  `--cheat-restore` to fill them. Lowering it rebuilds the character from
  their New Game stats and the growth for the remaining levels, so the effect
  of stat-up items is lost.
- Codes work on the parts of the original game's memory that the engine has an
  equivalent for. Others are reported as unmapped.

<a id="debug-affordances---learn-spell-and---set-flag"></a>

### Debug options

These options set up a state that a save would otherwise have to contain. They
are for testing, not for normal play.

#### `--learn-spell <ID>`

Adds a spell at level 1 to the start of the lead character's list. The id is
decimal or `0x` hexadecimal, and the player's Seru magic is `0x81..=0x8B`
([spell table](../formats/spell-table.md)). You can repeat the option. In
battle, Magic does not accept a spell that the character has not learned, so a
new party needs this before it can cast. Use it with `--seed-party`:

```
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17 \
    --seed-party --learn-spell 0x85 --learn-spell 0x88
```

The environment variable `LEGAIA_LEARN_SPELLS=0x81,0x9e` does the same, after
any `--learn-spell`.

#### `--set-flag <N>`

Sets a system or story flag before the scene loads. The number has the same
formats, and you can repeat the option. The flags are the original's at
`DAT_80085758`, which the script operation `0x07` writes and `FUN_8003CE64`
reads. During the game, use the *Story flag* row on the `F12` Tools page (Left
/ Right choose the flag, Square steps by `0x40`, Cross sets or clears it) or
the play page's *Flag* box.

For example, the Muscle Dome's courses are unlocked by the flags `0x536`,
`0x537` and `0x538`, and the last one that is set applies. `0x538` selects
`0x321`, which is course 2 without the Ra-Seru command ([Muscle
Dome](../subsystems/minigame-muscle-dome.md)):

```
# `M` opens the dome from any field scene; the round is an ordinary battle,
# and its command ring has the Ra-Seru chip crossed out because flag 0x538
# seeded the word to 0x321 (Item is crossed out on every unlocked course).
# Cross skips the announcer cards; the last one opens the ring.
./legaia-engine play-window --disc "$DISC" --scene town01 --seed-party \
    --set-flag 0x538 --key-script "60:Ctrl+M" \
    --pad-script "300:Cross,400:Cross,500:Cross,600:Cross,1000:Cross" \
    --screenshot /tmp/dome-ban.png --screenshot-tick 1060
```

<a id="4-start-a-minigame-from-a-live-scene"></a>

## Minigames

In the desktop version you can start a minigame from any scene, with the keys
below or from the `F12` Tools page. The same keys leave it, and you return to
where you were:

| Keys | Minigame |
|---|---|
| `Ctrl`+`L` | Fishing |
| `Ctrl`+`P`, while fishing | The point-exchange prize list: Up / Down move, Left / Right switch venue, `Enter` buys one |
| `Ctrl`+`K` | Dance |
| `Ctrl`+`U` | The how-to dance (the Disco King tutorial) |
| `Ctrl`+`O` | The casino slot machine |
| `Ctrl`+`B` | Baka Fighter |
| `Ctrl`+`M` | Muscle Dome |

On the play page, use the Minigame list in the Battle tools panel, or play
them on their own on the [Minigames
page](https://andrewaltimit.github.io/legend-of-legaia-re/minigames.html). The
rules, tables and scoring come from your disc. The port shows its own status
text and key hints outside the picture: in the title bar on the desktop, and
below the picture on the play page.

### Fishing

In the game, fishing starts at a fishing spot, as in the original.

| Button | Does |
|---|---|
| Cross or Square | Cast |
| Cross, held | Reel |
| Square, held | Reel harder |
| Circle or L2 | Back to the shore |

Your points stay with the game when you leave. Prizes become available under
the same conditions as in the original. The score plates, gauges, banners and
captions are drawn from the data on your disc.

## Playing online

Several players can walk around the same town, chat, and play poker, Grid
Duel, golf, a race or prop hunt together. One player hosts with the desktop
version, and the others join from the desktop or the browser. [Playing
online](https://andrewaltimit.github.io/legend-of-legaia-re/guides/playing-online.html)
is the step-by-step guide.

### Hosting and joining

In the desktop version, press `Tab` in the game or **Play online** in the
launcher. The Multiplayer screen hosts a room, or joins one with the host's
address and room code. It remembers the last address and your name. Every room
has a new code. The last line shows the release you are running, so that you
can check that everyone has the same one.

![The Multiplayer screen: a menu with Host on port 7462 focused, then Host a room, Address, Room code, Name, Join and Close, a help box saying that others join at this machine's address and that Cross on a field types into it, and a controls line](../../site/img/desktop/port-multiplayer.jpg)

The Multiplayer screen.

On the play page, open **Online**, enter the address as a WebSocket URL
(`ws://192.168.1.4:7462/`), the room code and a name, and press Join. A page
served over `https://`, such as the published site, can only connect to
`wss://`, so the host then needs a relay behind a TLS proxy. A page served
locally over `http://` can use `ws://`.

From a terminal:

```
# Host: runs the room server inside the window, on port 7462 by default.
legaia-engine play-window --disc "$LEGAIA_DISC_BIN" --host --name Vahn
# Join from another machine on the network (address and code from the
# host's room screen).
legaia-engine play-window --disc "$LEGAIA_DISC_BIN" --join 192.168.1.4:7462 --room K7QX2M --name Noa
```

`legaia-relay --bind 0.0.0.0:7462` hosts rooms without a game window. It comes
with a source build, not with the release.

### In a room

`Tab` opens the room screen, with the room code, the address, the players,
emotes, quick chat and Leave. Guests mark themselves Ready. When every seated
guest is ready, the host chooses a game and presses Start.

- `T` on the room screen starts a chat line, and `Enter` sends it.
- The number keys `1` to `5` send a reaction (wave, cheer, bow, dance, laugh),
  also during a round. A number that is assigned to a button keeps that
  function. With the default keys, `1` and `2` are L2 and R2, so only `3`, `4`
  and `5` send reactions.
- Start during a game asks to leave, which ends the game for everyone.
- In a town, the host can start **Prop hunt here**. Hiders turn into one of
  the scene's props, and the hunter tags props with Cross. A wrong guess costs
  health.
- If an expansion pack has trading cards, players can trade them one for one.
- Online games give no coins, gold or cards.

### Party night

A party night is a series of short rounds with one scoreboard: a golf hole, a
few poker hands, one lap, a Grid Duel ladder or a prop hunt round. The host
chooses it from the Game row: **Practice Night** without a pack, or **Tower
Game Night** with the sample pack.

- Between rounds, a card shows the standings and the next round.
- The last round counts double, a wager round puts part of everyone's points
  in a pot, and on some nights the player in last place chooses the next game.
- At the end, each player gets a prize in their own game (gold, boosters).
- A player who disconnects keeps their score. If a round goes out of sync, it
  does not count and the night continues.
- Alone, you can play Tower Game Night against three computer players at the
  games-room table on the sample pack's 5F.

### What players share

Everyone in a room needs the same release and the same expansion pack, or
none. The room refuses a player who does not match and names both releases. A
desktop release and the play page of the same release can play together.

Each player has their own world, and only the characters are shared. Battles,
doors and story progress are not.
[Netplay](../subsystems/netplay.md#in-the-hosts) has the details.

<a id="11-playing-an-expansion-pack"></a>

## Expansion packs

An expansion pack adds maps, quests, fights, challenges, trading cards and
game modes made for the port. It plays with your own disc and contains no data
from it. [Playing an expansion
pack](https://andrewaltimit.github.io/legend-of-legaia-re/guides/playing-expansion-packs.html)
has the steps with screenshots, and [the sample
pack](https://andrewaltimit.github.io/legend-of-legaia-re/guides/sample-pack.html)
comes with every release.

### On the desktop

In the launcher, open *Mods...*, select a pack and press `Enter` to turn it
on. You can turn on several. To add one, use *Add a pack...* or drop the
`.lxpack`, the pack folder or its `pack.toml` on the window. The launcher
checks the pack and refuses it if it has errors. The button then shows the
pack's short name (*Pack: Sample*, or *Pack: Sample +1* with a second pack).
`Delete` or a right-click on it turns all packs off. [The Mods
page](installing-mods.md#the-mods-page) has more.

The launcher lists the packs in the release's `packs/` folder, which contains
`packs/sample.lxpack`
([releases](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/releases.html#bundled-pack)),
and in `packs/` in your saves folder. From a terminal, pass `--expansion` with
a path or the id of a pack, once for each pack. `legaia-engine packs` lists
them.

```
legaia-engine play-window --disc "Legend of Legaia (USA).bin" --boot-ui \
    --expansion sample                 # New Game and Continue play with it
legaia-engine play-window --disc "Legend of Legaia (USA).bin" \
    --expansion sample --map genesis_1f          # straight onto a map
```

### In the browser

Load your disc, open the *Mods* panel above the picture, and press *Enable* on
the sample pack. *Back to title* then opens the title screen with it. The
panel also installs other `.lxpack` files and keeps them in the browser, and
it says when a pack needs or conflicts with another. *Disable* returns to the
original game.

While a pack is on, its maps are at the top of the Scenes list. *Play pack* in
the expansion workbench installs the pack you are editing and opens the play
page with it.

### Starting the sample pack

The sample pack is for a late-game party. Its entrance is in Rim Elm, behind
the woodpile by the south gate, and opens at party level 30. *Continue* a late
save, or play a New Game up to it. From level 30, *Travel* in the Journal
(Select on the pause menu) also goes to the tower's Atrium.

To look around earlier, start on a map from a terminal with `--map`, or add
`--cheat-travel`, which lists every map under Travel.

### Playing with a pack

- New Game starts the pack from the beginning. Continue loads a save with the
  pack's progress.
- If you load a save without its pack, the game says so ("Saved with expansion
  'sample' - not loaded") and keeps the pack's progress for the next save.
- Entrances lead from the original's scenes to the pack's maps. Some open only
  at a story point, with a quest or at a party level.
- A line at the top of the screen says when a quest starts, when an objective
  changes ("The Warden's Trial: 2/3") and when a quest is complete.

Select on the pause menu opens the Journal:

- *Quests* lists the quests you have started, with progress and rewards.
- *Challenges* lists the challenges and your best scores. Cross selects one
  for the next battle.
- *Cards* shows your trading cards and opens the card menu.
- *Travel* goes to a pack map you have visited, or one whose entrance is open
  to you. The *Unlock all Travel maps* cheat lists every map.

### Editing a pack while you play

`End` reloads the pack. If you are on one of its maps, the map is rebuilt
around you. On the play page it reloads the installed copy. On the desktop,
`--expansion-watch` reloads the pack whenever one of its files changes. This
example runs from the root of a source checkout, where the sample pack is the
folder `packs/sample`:

```
legaia-engine play-window --disc "Legend of Legaia (USA).bin" \
    --expansion packs/sample --map genesis_1f --expansion-watch
```

- If the new version has an error, the game keeps the old one and shows the
  reason (*Reload pack refused: ...*). The log has the full message.
- During a fight, a menu or one of the pack's cutscenes, the reload waits
  until you are back on the map.

The play page reads the sample pack from `packs/sample.json`, which each site
build makes from `packs/sample/`, so it is always the site's current version.
The launcher stores the packs that are on as `expansion = "..."` and
`expansion_stack` in `launcher.toml`, and shows the manifest's `short_name`.
The [pack format](../formats/expansion-pack.md) describes the files.



<a id="5-what-you-hear"></a>

## Sound

All music, sound effects and voices come from your disc. Music is played from
the game's SEQ files through an emulation of the PlayStation sound chip (SPU),
with each scene's own sound bank. Sound effects use the same chip and share
its voices with the music, as on the console. Walking makes no sound in the
original either.

The port adds two sounds, both in Baka Fighter on the Minigames page, where
the original plays none: the start of a round and losing the match. The page
marks them `site`. The volume settings are under [Sound](#sound).

## Troubleshooting

### The launcher refuses my disc

The launcher says what is wrong with the file. The common cases are a
2048-byte `.iso`, a compressed `.chd`, a disc from another region, and a
download that stopped early. [Accepted discs](#accepted-discs) lists them all.

### No battles start

Rim Elm and most scenes with a shop have no random encounters, as in the
original. The desktop version shows `no random encounters in this scene`
there. Go to the world map, or start with `--scene map03`. If battles do not
start anywhere, check the `F7` cheat and the `--no-live-loop` option. You can
also [start a battle](#starting-a-battle) directly.

### There is no sound

In the browser, click or press a key on the page first. In the desktop
version, check *Mute* (`F2`, which the game remembers) and *Master volume*,
which starts at 25%.

### A key does nothing

- `F3`, `T`, `R` and `End` work only while you walk around.
- `Page Up` and `Page Down` do not work in some situations ([quick
  save](#quick-save-and-quick-load)).
- `Print Screen` may be taken by your desktop's own screenshot tool.
- A setting that shows *Original* is controlled by *No enhancements* and does
  not change while that is on.
- If you changed a key and cannot open the menu, reset the keys on the `F12`
  panel's [Keys page](#keys).
- The browser version uses [different keys](#keyboard).

### The controller's buttons are wrong in the browser

Browsers do not recognise every controller, especially Firefox on Linux. The
game then says that the buttons are guessed. Set the wrong ones in *Key
Config*; they are stored for that controller. If the page does not see the
controller at all, press one of its buttons. (A recognised controller has the
browser's `standard` mapping. For others the page assumes the driver's button
order and reads the D-pad from the hat.)

### The game stopped with an error, or crashed

The launcher comes back and says how the game ended. If the disc is missing,
it asks for the disc.

- While you could save (in the field or on the world map, outside a fight, a
  cutscene, a movie or an online room), the game keeps a copy of itself,
  renewed every 20 seconds, as `interrupted.lgsf` in the saves folder. After a
  crash the launcher says *The game crashed.* and *Play continues from just
  before it stopped.* Press *Play* to continue there, or `Delete` on *Play* to
  forget the copy. The copy is removed when you quit normally.
- The full log is `legaia-engine-game.log` in the saves folder. The launcher
  shows the reason from the log, if there is one.
- A crash also leaves `legaia-engine-last-crash.txt` there. It says what went
  wrong and where in the program, the thread, the version, and your graphics
  card and driver. On Windows this includes crashes inside a graphics driver.
  On Linux and macOS a crash in a driver leaves no such file, and neither does
  a crash that Windows itself ends at once. The launcher then shows only how
  the game ended.
- For a bug report, press `Ctrl`+`C` or click the help box. This copies how
  the game ended, the reason, the crash file and the end of the log, without
  the path of your home folder. `Ctrl`+`L` opens the crash file, or the log if
  there is none. During a game, use *Copy report* on the `F12` Tools page.
- If the launcher itself crashed, or a game started without it, the launcher
  shows this the next time it opens.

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

### Linux: file windows and dropping files

The file window uses the desktop's file-chooser portal. Without a portal, drop
the file on the window or type its path.

On Wayland, the launcher and Legaia Explorer use XWayland, because the window
library does not support dropping files on Wayland. Without XWayland
(`DISPLAY` is not set), or with `LEGAIA_LAUNCHER_WAYLAND=1` or
`LEGAIA_EXPLORER_WAYLAND=1`, they use Wayland directly, and you cannot drop
files. The game itself uses the desktop's default.

### Windows: a console window flashes

Start `Legend of Legaia.exe`, which opens
`command-line-tools\legaia-engine.exe` without a console window.
`legaia-engine.exe` is a console program, so a double-click on it shows a
console for a moment. Set `LEGAIA_KEEP_CONSOLE` to keep it open.

<a id="3-play-the-fmvs"></a>

## Playing the movies

To play one of the game's movies on its own:

```bash
./legaia-engine play-str MOV/MV1.STR --disc "/path/to/disc.bin"
```

With `--disc`, the path is the movie's path inside the disc image, and it
plays with its sound. Without it, the command plays an extracted `.STR` file,
without sound. To save frames as PNGs, use `mdec` ([extracting
assets](extracting-assets.md)).

<a id="7-record-and-replay-a-session"></a>

## Recording and replaying

```bash
./legaia-engine record --disc "/path/to/disc.bin" --out session.toml
./legaia-engine replay --input session.toml
```

`record` opens the game like `play-window` and writes your input to a
`j-replay-v1` TOML file, about once a second and when you close the window. If
the session is interrupted, the file is valid up to the last write.

`replay` runs the file without a window and needs no disc. The same file
always gives the same engine trace, bit for bit.

`legaia-engine --help` lists the other subcommands. Its `COMMAND GROUPS`
section separates the ones for players from the development diagnostics.

<a id="8-browse-assets-interactively"></a>

## Browsing assets with `asset-viewer`

`asset-viewer` shows one texture, mesh or sound bank at a time. It reads the
`extracted/` folder, so run `legaia-extract` first. It has no `--disc` option.

### Views

| Command | Shows |
|---|---|
| `./asset-viewer` | The archive browser on `./extracted` |
| `./asset-viewer prot extracted/PROT.DAT` | The same, named explicitly |
| `./asset-viewer tim extracted/tim_scan/<entry>/<tim-file>` | One texture |
| `./asset-viewer tmd extracted/tmd_scan` | Every 3D mesh in a directory, one at a time |
| `./asset-viewer vab extracted/PROT/<entry>.BIN --sample 0` | One sample from a sound bank, played |
| `./asset-viewer field town01` | The playable field demo |

`field`, `world` and `dialog` take the scene name directly, without `--scene`.
The `tim` view also takes `extracted/PROT.DAT` with `--offset` and `--clut`,
for the system textures that are outside any entry.

### Extra files for some views

The `field`, `world` and `tmd` views also need `extracted/tmd_scan/` and
`extracted/tim_scan/`, which a default extraction does not write. Without
`tmd_scan/` the field view opens with no characters and shows no error. Make
both once (extracting with `--all-textures` writes the second):

```bash
./asset tmd-scan extracted/PROT --out extracted/tmd_scan
./asset tim-scan extracted/PROT --out extracted/tim_scan
```

The `field` and `dialog` views need the dialog font in `extracted/font/`. The
extraction writes it, and `font-extract --disc` makes it again.

### Keys in the archive browser

| Key | Does |
|---|---|
| `N` / `P`, or the arrows | Next / previous entry |
| `PgDn` / `PgUp` | Jump 10 |
| `Home` / `End` | First / last |
| A number, then `Enter` | Jump to that PROT index. The window title shows what is typed; `Esc` cancels it. |
| `Esc` | Quit |

Each entry's format is detected and its first viewable part is shown. Entry
names come from the `CDNAME.TXT` beside `PROT.DAT`, or from `--cdname`. `tmd`
and `stage` use the same keys when you give them a folder, and a typed number
is the position shown in the title.

On a graphics driver that builds its shaders slowly, the first `field`, `world`
or `battle-scene` demo shows *Preparing graphics* and a percentage. The viewer shares the game's shader
cache, so a machine that has played the game skips most of the wait.

### Starting it with a double-click

Without arguments, `asset-viewer` opens `extracted/PROT.DAT` in the current
folder or beside the program. If there is none, it explains how to make one
and suggests `legaia-explorer`. After a double-click this is a dialog, where
*Choose folder...* selects the extracted folder and *Legaia Explorer* starts
Explorer.

In `cmd.exe` on Windows the prompt returns while the viewer is open. Use
`start /wait asset-viewer ...` to wait for it.

<a id="9-read-the-games-scripts"></a>

## Reading the game's scripts

Scripts decide who says what, where each door leads and what a chest contains.
They are bytecode for the [field script VM](../subsystems/script-vm.md). To
print one scene's scripts from your disc:

```bash
./legaia-engine man-scripts --scene town01 --disc "/path/to/disc.bin"
```

The `asset` tool works on extracted files. `field-op-census` counts each
operation in every scene, or with `--only` shows one operation in place.
`field-disasm file` reads one raw script from start to end:

```
./asset field-op-census extracted/PROT --cdname extracted/CDNAME.TXT     # every opcode, per scene
./asset field-op-census extracted/PROT --only '4C E2' --context          # one op (here: FMV triggers), in place
./asset field-disasm file <extracted-script-body>                        # walk one raw script linearly
```

The scripts are LZS-compressed inside the scene's MAN sub-asset, which is why
a raw script has to be extracted first.

<a id="10-run-the-browser-version-locally"></a>

## Running the browser version locally

From the root of a clone of the repository, build the WebAssembly files, serve
the site, and open `/play.html`. The first build takes about nine minutes and
needs `wasm-pack`:

```bash
scripts/ci/build-wasm.sh
python3 -m http.server -d site
```

The output, `site/wasm/`, is not in the repository. Build it again after you
change anything the page uses, which is most of the workspace and not only the
`crates/web-*` crates. The play page's bundle is `web-play-bundle`, which
contains `web-play` and `web-minigames`; the tool pages use `web-viewer`. To
check that the bundles match your sources:

```bash
python3 scripts/ci/check-wasm-freshness.py
```

Run this check before you decide whether a change worked in the browser,
because an old bundle still runs the old code.
[`tooling/shipped-bundle-freshness.md`](https://github.com/AndrewAltimit/legend-of-legaia-re/blob/main/docs/tooling/shipped-bundle-freshness.md)
has the background.

## Technical notes

- *Play* runs `play-window --disc <bin> --boot-ui` in a child process, with
  `--card` for a second memory card, `--expansion` for each pack, and an
  option such as `--psx-render`, `--retail`, `--no-entry-pulse`,
  `--no-smooth-motion` or `--smart-monsters` for each setting that needs one.
  The launcher hides when the game's window shows its first frame, or after 20
  seconds.
- File types are recognised by `psx_iso::sniff`.
- A chosen scene's party wears the Ra-Seru the story has reached there
  (`World::fit_picker_ra_seru`). It comes from `World::seed_picker_party`, which reads
  the starting-party template in the executable. The cheats are in
  `legaia_engine_cheats::cheats`.
- A panic on any of the game's threads, such as the audio mixer or the
  controller reader, ends the process, so that the launcher can report it.
- Settings files are written to a temporary file that then replaces the old
  one, so a crash during a write does not damage them.
- The port's own keys are read before the controller keys. That is why they
  cannot be assigned to a button.
- Sound effects use the cue ids of the original, at the point where the
  original writes them to its sound ring, from the executable's descriptor
  table and the resident program bank.

## Related docs

- [Player FAQ](https://andrewaltimit.github.io/legend-of-legaia-re/guides/faq.html) (site) - short answers on the disc image, saves, the original mode, controllers, the scene selector and bug reports.
- [engine.md](../subsystems/engine.md) - the engine's architecture and port boundaries.
- [shipped-bundle-freshness.md](../tooling/shipped-bundle-freshness.md) - why `site/wasm/` is generated, not committed.
- [renderer.md](../subsystems/renderer.md) - what "retail-faithful rendering" means here.
- [determinism-replay.md](../tooling/determinism-replay.md) - the replay format.
- [modding-and-translation.md](modding-and-translation.md) - randomize or translate the disc you just booted.
- [expansion-pack-maps.md](../formats/expansion-pack-maps.md) - pack maps and their entrances.

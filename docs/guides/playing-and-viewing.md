# Playing and viewing

`legaia-engine` is the port: point it at your disc and you are playing Legend
of Legaia - title screen, New Game or a save, towns, the world map, battles,
menus, minigames, cutscenes. `asset-viewer` is its museum-mode sibling for
browsing individual assets. Both ship in the release archive's
`command-line-tools` folder; commands use the bare `./tool` form, run from a
terminal in that folder (source builds live at `target/release/`).

The disc is your own: the USA release (`SCUS-94254`), which the port is built
against, or the French, German, Italian or Spanish one, which play as an
experiment in their own language ([PAL builds](../reference/pal-builds.md#what-works)).
A randomized or translated copy of the USA disc works too.

There are two ways to play, and they run the same engine:

| Host | Start it | Input | Notes |
|---|---|---|---|
| Native window | `./legaia-engine` ([the launcher](#0-the-launcher)), or `play-window` | Keyboard or gamepad | wgpu renderer; every flag on this page |
| Browser play page | The project site's play page, or [a local build](#10-run-the-browser-version-locally) | Keyboard or gamepad | Nothing to install; also runs in VR over WebXR |

On this page:

- Play: [the launcher](#0-the-launcher), [booting a scene](#1-boot-the-engine),
  [picking a scene, and cheats](#2-pick-a-scene), [FMVs](#3-play-the-fmvs),
  [minigames](#4-start-a-minigame-from-a-live-scene), [audio](#5-what-you-hear),
  [saves and config](#6-saves-and-config-live-next-to-you),
  [expansion packs](#11-playing-an-expansion-pack).
- Tools: [record and replay](#7-record-and-replay-a-session),
  [the asset viewer](#8-browse-assets-interactively),
  [script disassembly](#9-read-the-games-scripts),
  [the browser build](#10-run-the-browser-version-locally).

Every subcommand that reads game data accepts the disc directly via `--disc` -
no extraction step required to play. Without `--disc`, tools read an `extracted/` tree
(`--extracted-root`, default `extracted`, resolved against the current
directory) produced by `legaia-extract`
([getting-started.md](getting-started.md)).

## 0. The launcher

The project site's [desktop apps guide](https://andrewaltimit.github.io/legend-of-legaia-re/guides/desktop-apps.html) covers the download, the
first start past SmartScreen or Gatekeeper, the controls and the toggles with
screenshots; this page is the full reference.

Started with **no subcommand** - the archive's `Legend of Legaia` program
(`.exe` on Windows, `.app` on macOS), a desktop shortcut, a double-click -
`legaia-engine` opens its launcher instead of printing help:

```bash
./legaia-engine
```

When a newer release is out, a gold-ringed *Update to x.y.z* button shares
*Play online*'s row (Down from *Play online* reaches it with the keyboard or a
controller), shortened to *Update x.y.z* where the half row is too narrow;
with no update the button is not there and *Play online* takes the whole row.
The help box keeps its full height either way. One click downloads it, checks it, installs it over the release
folder and opens the launcher again, keeping settings and saves
([releases](../tooling/releases.md#updating-in-place)).

On Linux and Windows a disc image, expansion pack or memory card opened with
`Legend of Legaia` ("Open with", or a file dropped on the program's icon)
arrives in the launcher as if it were dropped on its window.

The launcher is one screen: a disc card at the top, the actions on the left
(*Play*, *Play online*, *Choose disc...* / *Change disc...*, *Mods...*,
*Controls*, *Recent* - which reads *Continue...* once a memory card holds a
save - *Saves folder*, *Quit*) with a help box under them that explains whatever is
focused, and the options on the right. The button with the keyboard or
controller focus wears a blue ring, the focus ring Legaia Explorer draws, so it
never reads as the gold of the primary button or of the *Update* button. The header's right side carries the
version (with *up to date* after it once the update check finds nothing
newer; an offline check says nothing) and, under it, the keys that work the
screen (*Arrows, Enter, Tab, Esc*), on a line no help text can push out. Once a disc validates, the screen is
lettered in the game's own dialog font, read from that disc. It is drawn in
whole steps (2x in its 960x720 window); a window a little short of a step, as
a 960x720 window on a 768-pixel-tall screen comes back once the title bar and
panel are paid for, keeps the step with a slimmer header band rather than
falling to 1x. A window under two steps, such as 640x480, takes a fractional
step (3/2, 4/3 or 5/4) so the launcher fills it rather than drawing at 1x in
its middle. A window taller than a step keeps the step and lengthens the
two columns instead, so the option list shows more rows at once (up to the
whole list) rather than sitting in empty margins; a wider one widens both
columns, up to a 16:9 layout, so the help text wraps less. With that room the
help box also lists the option sections (*Window*, *Graphics*, ... *Sound*),
the focused row's marked and each with how many of its rows you changed; a
click on one goes to it. The gold-filled
button is the one under the cursor; *Play* letters itself in gold when it is
not.

| Key / mouse | Does |
|---|---|
| Up / Down | move between every control |
| Tab, Right on a button | jump between the buttons and the option list, back to where you were in the other column |
| Left / Right on an option | change it (a switch flips, a list steps, a volume moves a step) |
| Enter, Space, click | press the focused button, or step an option forward |
| Shift+Enter, right-click, a click on the `<` beside a value | the second action: step an option back, or switch to the next remembered disc / pack / card |
| Page Up / Page Down, Home / End | move through the option list a page at a time, or to its ends |
| Shift+Up / Shift+Down | the first row of the section before or after |
| typing a word | find a setting by its name, or by a word of its help (*volume*, *flash*); the header shows what was typed, Esc clears it |
| Delete (Backspace with nothing typed), middle-click an option | put it back on its default |
| Shift+Delete on an option | put its whole section back on the defaults |
| Enter twice on *All options back to default* (the list's last row) | put every option back on its default; keys, the disc and saves stay |
| Enter, click on a *Controls* row | wait for the key that button goes on (Esc or a click calls it off) |
| Ctrl+O | open the file dialog |
| Ctrl+V; typing a path (`/...`, `C:\...`), or anything before a disc is chosen | enter a disc path (Enter uses it, Esc clears it) |
| Ctrl+C, a click on the help box | copy the report of a game that stopped with an error, for a bug report |
| Esc | leave the Controls or Recent page, or quit |

While a file is dragged over the window, the help box says what dropping it
will do: use it as the disc, play with it as an expansion pack, load the
saves on it as a memory card, or continue a session save. A dropped `.lgsf`
(the *Export session* file of the game's Tools page or the play page's
export) is checked and held for the next *Play*, which starts the game on it
past the title screen; `Delete` on *Play* forgets it.

If the launcher's window cannot open at all (usually a graphics driver with
nothing the game can draw through, or a remote desktop session), a message box
says so and names the fix, and the program exits with a failure rather than
ending with nothing on screen. On Linux the box is the desktop's own dialog
(`zenity`, through the file-chooser library); without one the text goes to the
terminal.

### Choosing the disc

![The launcher on its first start: the disc card reads Found your disc: Legend of Legaia (USA), Legend of Legaia (USA).bin in .../Downloads/Legend of Legaia (USA), Play focused and the third button reading Use this disc](../../site/img/guides/launcher-first-run.png)

*The first start with a disc image in Downloads: the launcher found it and
offers it; `Enter` (or Play) takes it.*

*Choose disc...* opens the system file dialog (`Ctrl+O` does too); dragging
the `.bin` (or `.cue`) onto the window, or typing or pasting (`Ctrl+V`) its
path and pressing `Enter`, works as well. On Linux the dialog goes through the desktop's
file-chooser portal; where no portal runs, the drag-and-drop and typed-path
routes still work.

A controller cannot work the desktop's file dialog, so Cross on *Choose
disc...* opens the launcher's own disc finder instead, in place of the
options: the folder of the disc last used (else Downloads, else the home
folder), its subfolders and its `.bin` / `.cue` files, then the usual places
(home, Downloads, Desktop, Documents, the program's folder, and the top of each
drive). Each disc image is checked as it is listed: the one in use (and the
`.cue` beside its `.bin`, the same disc) reads *In use*, another release of the game *Wrong disc*, a file that is no PlayStation
image *Unreadable*, and the row's help says why. Cross opens a folder or tries
a disc image, and a disc that passes the check is adopted at once; *Up one folder* (or `Backspace`) climbs, Circle or
`Esc` closes the finder. The keyboard reaches it too, as *Find a disc on this
computer...* on the *Recent* page. With a controller in hand, choosing a
memory card or an expansion pack past the remembered ones opens the same
finder on those files (`.mcr` / `.mcd` / `.srm` / `.gme` / `.mcs`, or
`.lxpack` / `pack.toml`) rather than the file dialog; the card finder's
places start with the emulators' card folders that exist (DuckStation's
`memcards`, Mednafen's `sav`, RetroArch's `saves`, ePSXe's `memcards`). While a controller was the last thing
pressed, the header's key reminder and the "press to play" lines name its
buttons, by the labels its maker prints on them.

On a Wayland desktop the launcher window opens through XWayland, because the
windowing library has no Wayland drag-and-drop; the compositor carries a drag
from a Wayland file manager across, so dropping works there too. Without
XWayland (`DISPLAY` unset), or with `LEGAIA_LAUNCHER_WAYLAND=1`, the window is
native Wayland and only the file dialog and the typed path take a disc. The
game itself always opens on the desktop's default backend. Legaia Explorer
opens through XWayland for the same reason; `LEGAIA_EXPLORER_WAYLAND=1` keeps
it native.

The chosen image is checked before it is accepted, through the same reader the
game boots from: a `.cue` resolves to its `.bin`, the image must be raw
Mode 2/2352, its `SYSTEM.CNF` must boot `SCUS_942.54` or a build the engine
maps onto it (the French, German, Italian and Spanish discs, experimental; the disc card
reads *Legend of Legaia (France) - ready, experimental*), and `PROT.DAT` must
be present. Another release of the game (the English European or
Japanese disc) is named on the disc card as itself (*Legend of Legaia (Europe)
does not play here*), with its serial and the releases that do play; a disc
that boots an executable no release uses is refused with that executable, and
the help box names the releases that play. A randomized or translated USA disc
is accepted, since it still boots the USA executable. A first-run disc found in your folders is
offered with its release on the card (*Found your disc: Legend of Legaia
(USA)*). A disc that is not a PlayStation game at all
(no `SYSTEM.CNF`) is named as such, and an image whose `PROT.DAT` is missing or
whose `SCUS_942.54` is damaged is called a damaged or partial dump, with the
advice to dump the disc again. The check reads the file table and a few sectors, not the whole
image - it is not the SHA-256 fingerprint `disc-extract verify` computes. An
image shorter than its own file table says is called incomplete, with how much
of the disc it holds: a copy or a download that stopped early. A disc refused
while another is in use leaves that one in place: the help box heads the
reason with *Disc not changed*. The disc card says what is
wrong in one line (the file moved, is not a disc image, is another region's
disc) and the help box gives the reason and the fix. A file that is not a raw
dump is named for what it is (`psx_iso::sniff`): a 2048-byte `.iso` (it
leaves out the streamed movie and voice sectors), a compressed `.chd`, an
EBOOT `.pbp`, an ECM image, an archive, a patch file, or a `.cue` whose `.bin`
was renamed - in which case the one `.bin` beside it is named.

A remembered disc that is no longer where it was is looked for before the
launcher asks: under its own file name in the folders the first run searches
and their direct subfolders, then as the first run looks. A dump moved from
Downloads into Documents reads *Found your disc in another folder*, with
*Play* on it. A remembered disc that is still there but no longer opens as
the game (overwritten, cut short, another region's release) or a settings
file that would not read gets the first run's search too: a good dump it
finds is offered on the disc card, and the help box names what was wrong
with the old one over *Play uses ..., found in your folders, instead.*

On a first run the launcher looks for a dump before asking for one: first the
discs Legaia Explorer opened (its `settings.json`, whatever the files are
called), then in its own
folder, Downloads, the Desktop, Documents and the home folder, and each of
those folders' direct subfolders, for a `.bin` or `.cue` named for the game (or
sitting in a folder named for it) that passes the check below. One that does is
offered on the disc card (*Found your disc: Legend of Legaia (USA)*), with *Choose disc...*
reading *Use this disc*. The focus starts on *Play*, which (or Start) adopts
the found disc and starts the game in one press; on *Use this disc*, `Enter`
adopts it without starting, and `Ctrl+O` or `Shift+Enter` picks another file. Nothing else on the machine is read and nothing is written unless
it is adopted.

A disc that passes is remembered in `launcher.toml` in the platform config
directory (`~/.config/legaia-engine` on Linux, `%APPDATA%\legaia-engine` on
Windows, `~/Library/Application Support/legaia-engine` on macOS); the next
start shows it ready, with *Play* focused, so `Enter` starts the game.
*Change disc...* picks another one.

The launcher and the game window each reopen where they last closed
(`window-placement.toml` beside `launcher.toml`), as Explorer does, unless
that spot is no longer on a connected monitor; then the desktop places them.
A fullscreen game reopens fullscreen on the monitor it was last shown on:
it keeps the spot it had before it went fullscreen while that spot is on
the same monitor, and takes a spot on its monitor when it went fullscreen
somewhere else (dragged across first, or moved with the desktop's own
shortcut). A desktop that does not report window positions (Wayland) leaves
placement to the desktop.

The game window also comes back at the size it was dragged to (`game_size` in
the same file), or maximized when it closed that way; a size that no longer
fits the monitor it reopens on is held to that monitor, and moving the
launcher's *Window size* row (or `--window-scale`) asks for that size instead.
A saved size that is exactly one of the step's own shapes counts as never
dragged, so a new *Aspect* reshapes it. The same holds while the game runs:
changing *Aspect* on the `F12` panel (or *Look and feel*, which pins 4:3)
reshapes a window still at its step's shape at once; a dragged, maximized or
fullscreen window keeps its size.

A `launcher.toml` that does not parse (a hand edit gone wrong, a write cut off
by a crash) is never overwritten with the defaults: the launcher renames it to
`launcher.toml.broken` (`.broken-2`, ... when an older one is still there),
says so on the disc card and in the help box, and starts as on a first run.
Its discs, switches and card are in the renamed file, to copy back by hand.
Every write of the file goes to a temporary file first and replaces the old
one in one step, so a crash mid-save leaves the previous file whole. Legaia
Explorer treats its `settings.json` the same way and says so on its error
banner.

The launcher and the game's own chrome draw in the same two palettes as Legaia
Explorer. *Menu colours* in the Window group follows the desktop's light or dark
preference (GNOME's colour scheme or `GTK_THEME` on Linux, the system setting
elsewhere), or stays light or dark; the `F12` page changes it live. It is one
choice with Explorer's *View* > *Menu colours*: either program's change is the other's
next time it opens (Explorer also picks it up when a game it started closes). The Multiplayer screen and the game-mode
picker follow it too. A mode in play keeps its own colours: its text sits on
the field and on its table, not on a plate.

The launcher keeps the last few discs that passed (`recent_discs` in the same
file, newest first), so a retail disc and a randomized or translated copy are
both one key away. Right-click or `Shift+Enter` on *Choose disc...* steps to
the next remembered disc that still passes, skipping any that are gone; the
help box names it. When the disc used last time is gone, the help box offers
the newest one that still passes in place of the advice to choose again.
*Play* moves the disc it starts to the head of the list, and so does a game
started from Legaia Explorer (`legaia-engine launch --disc`).

*Recent* (*Continue...* with a save on a card) opens a page in place of the
options, in three groups:

| Group | Row | `Enter` | `Delete`, `Shift+Enter`, right-click |
|---|---|---|---|
| Discs | every remembered disc: *In use*, *Ready* or *Not found* | switch to it | forget it |
| Continue your game / Continue from card 2 | the quick-save slot first (*Quick save*, its place and age), then every save on that card, longest played first, by leader, level, place and play time | start the game on it, without the title screen (`play-window --resume-save`) | - |
| Memory cards | every remembered card, and *Mount a memory card...* | mount it as card 2, or take it out | forget it |

The Discs group ends with *Find a disc on this computer...*, the disc finder
described under [Choosing the disc](#choosing-the-disc).

`Esc`, Circle or the page's *Options* button goes back to the options.

### Options

The option list holds the engine's enhancement knobs, so none of them needs a
terminal flag. It is grouped, and scrolls when it is longer than the panel:
the selected row stays in view, a bar on the panel's right edge shows where the
view is, the mouse wheel scrolls it, and `Page Up` / `Page Down` / `Home` /
`End` move through it.

A controller works the launcher the way it works the game's menus: the D-pad
or left stick moves the focus and steps an option, Cross presses, Triangle is
the right-click (an option a value back, the previous disc on *Choose
disc...*), Square is `Delete` (an option back on its default, a remembered
disc or card forgotten), Circle leaves the *Controls* or *Recent* page, Start
plays a ready disc, L1 / R1 page the option list, and L2 / R2 jump to the
section before or after in it, or move an enabled pack up or down the order
on the *Mods* page. While the controller was
pressed last, the help box names its buttons where the help says `Enter`,
`Shift+Enter`, `Shift+Up`, `Shift+Down`, `Delete` or `Esc`. A held direction repeats, as a held arrow key
does. A controller also rebinds: on the *Controls* page Cross starts a row's
wait and the next controller button takes it (see [Changing the keys](#changing-the-keys)).

The first row, *Look and feel*, speaks for every row below it except the
window and the sound levels. *Enhanced* is the first-start set, *Original* is
*No enhancements* with the PlayStation pixel look on, and *Custom* is what
it reads once a row has moved. Stepping it to *Original* and back leaves a mix
where it was; `Delete` on the row puts all of them back on *Enhanced*.

The second row, *Picture*, is one switch over the *Graphics* filters: *Crisp*
(every filter off, the first-start picture), *Smooth* (temporal AA, xBR
textures and 20% sharpening), *Scanlines*, *CRT* (the CRT display filter with
CRT gamma) or *LCD*, and *Custom* once a filter row has moved by hand. It
leaves the PlayStation pixel look, the lighting and the upscale quality alone.
The play page's *Picture* selector is the same preset
(`legaia_engine_session::picture_preset`).

A row another row switches off reads faint and its help says why: *Upscale
quality* while temporal AA is off, *Time of day* and *Lamp shadows* under plain
lighting, and temporal AA, anti-aliasing, the texture filter and the resolution
under the PlayStation pixel look. Its value still steps, ready for when it
applies.

| Group | Row | Stored in | In game | Default |
|---|---|---|---|---|
| Start here | Look and feel (Enhanced, Original, Custom) | both | - | Enhanced |
| Start here | Picture (Crisp, Smooth, Scanlines, CRT, LCD, Custom) | `legaia-options.toml` | - | Crisp |
| Window | Fullscreen (borderless) | `legaia-options.toml` | `F11`, `Alt+Enter` | off |
| Window | Window size (480 .. 1440 lines in steps of 240, as wide as *Aspect*) | `legaia-options.toml` | - | 720 lines (1280x720 on a 16:9 screen) |
| Window | Pixel-exact scaling: whole steps of 320x240 only | `legaia-options.toml` | - | off |
| Window | Aspect: 4:3, 16:9, 16:10, 21:9, Match window (`--aspect`) | `legaia-options.toml` | - | Match window |
| Window | Resolution: Window, Native 240p, 2x, 3x, 4x (`--render-scale`) | `legaia-options.toml` | - | Window |
| Window | UI layout: Original, Wide, Wide Large (`--ui-layout`) | `legaia-options.toml` | - | Wide Large |
| Window | Pillarbox cutscenes (`--pillarbox-cutscenes`) | `legaia-options.toml` | - | off |
| Window | Menu colours (System, Light, Dark) | `legaia-options.toml` | - | System |
| Graphics | PlayStation pixel look: the native 240-line picture (320x240 at 4:3, widened in widescreen), magnified (`--psx-render`) | `launcher.toml` | - | off |
| Graphics | Texture filter: Nearest, Bilinear, xBR (`--texture-filter`) | `legaia-options.toml` | - | Nearest |
| Graphics | Temporal AA: off, TAA or DLSS (`--temporal-aa`) | `legaia-options.toml` | `Insert` | off |
| Graphics | Upscale quality: Native (read Native (DLAA) on a DLSS build), Quality, Balanced, Performance, Ultra Performance (`--temporal-aa-quality`) | `legaia-options.toml` | - | Native |
| Graphics | Anti-aliasing (off, FXAA, SMAA; `--spatial-aa`) | `legaia-options.toml` | - | off |
| Graphics | Sharpening (0-100%; `--sharpen`) | `legaia-options.toml` | - | off |
| Graphics | Colour grade (off, vivid, warm, cool, CRT gamma; `--color-grade`) | `legaia-options.toml` | - | off |
| Graphics | Display filter: Off, Sharp bilinear, Scanlines, CRT, LCD (`--display-filter`) | `legaia-options.toml` | - | off |
| Lighting | Enhanced lighting | `legaia-options.toml` | `I` | on |
| Lighting | Time of day (auto, day, dusk, night) | `legaia-options.toml` | `F8` | auto |
| Lighting | Lamp shadows | `legaia-options.toml` | `Y` | on |
| Lighting | Bloom | `legaia-options.toml` | `F10` | off |
| Lighting | Ambient occlusion | `legaia-options.toml` | `Home` | on (off on Android) |
| Lighting | Ground fog | `legaia-options.toml` | `F9` | off |
| Camera and motion | Camera distance (retail, far, farther) | `legaia-options.toml` | `T` | far |
| Camera and motion | See-through walls | `legaia-options.toml` | `F4` | on |
| Camera and motion | Smooth motion: cameras, walking, townsfolk and their animations, and the map screen move every frame (off = `--no-smooth-motion`) | `launcher.toml` | - | on |
| Camera and motion | Living ground pulse (off = `--no-entry-pulse`) | `launcher.toml` | - | on |
| Play | Free-angle movement | `legaia-options.toml` | `R` | on |
| Play | Action movement: Square jumps (twice in the air), R2 dashes (`--action-movement`) | `launcher.toml` | - | off |
| Play | Instant controls: a press acts on the frame it lands (off = `--no-instant-controls`) | `launcher.toml` | - | on |
| Play | Skip loading pauses around menus, shops, doors and battles (off = `--load-pauses`) | `launcher.toml` | - | on |
| Play | [Cast speed controls](#casts): during a magic cast, Cross doubles its speed and Triangle skips to the hit and then to the next turn | `legaia-options.toml` | Cross / Triangle during a cast | on |
| Play | Smarter monsters (`--smart-monsters`) | `launcher.toml` | - | off |
| Play | Saved-chain Arts list: in battle, Arts picks from your saved combos (`--arts-saved-list`) | `launcher.toml` | - | off |
| Play | Heal numbers (on = `--heal-numerals`) | `launcher.toml` | - | off |
| Play | Reduce flashing | `legaia-options.toml` | - | on |
| Play | Pause when not focused: the game and its music hold still while you are in another window (the play page: another window or tab) | `legaia-options.toml` | - | off |
| Play | Stick dead zone: how far a controller's stick moves before it walks (20% to 80%) | `legaia-options.toml` | - | 50% |
| Gameplay tweaks | Shiny Seru (off = `--no-shiny-seru`) | `launcher.toml` | - | on |
| Gameplay tweaks | Run-away EXP (`--flee-exp`) | `launcher.toml` | - | off |
| Gameplay tweaks | Fortress battles fix (off = `--no-fortress-encounter-fix`) | `launcher.toml` | - | on |
| Gameplay tweaks | Tetsu spar order fix (off = `--no-tetsu-spar-fix`) | `launcher.toml` | - | on |
| Gameplay tweaks | Enemy items aim at enemies (off = `--no-enemy-item-cursor-fix`) | `launcher.toml` | - | on |
| Gameplay tweaks | Boss casts respect jewels (`--jewel-fix`) | `launcher.toml` | - | off |
| Gameplay tweaks | Battle freeze guard (off = `--no-hp-readout-guard`) | `launcher.toml` | - | on |
| Gameplay tweaks | Stoned foes keep their size (off = `--no-stone-scale-fix`) | `launcher.toml` | - | on |
| Gameplay tweaks | Bio Castle from any side (off = `--no-bio-castle-approach`) | `launcher.toml` | - | on |
| Gameplay tweaks | Bonus equipment drops (`--equipment-drops`) | `launcher.toml` | - | off |
| Gameplay tweaks | Save anywhere (`--save-anywhere`) | `launcher.toml` | - | off |
| Battle tuning | EXP rate (`--exp-rate`: 1x, 1.5x, 2x, 3x, 5x, 0.5x) | `launcher.toml` | - | 1x |
| Battle tuning | Gold rate (`--gold-rate`: 1x, 1.5x, 2x, 3x, 5x, 0.5x) | `launcher.toml` | - | 1x |
| Battle tuning | Enemy strength (`--enemy-stat-scale`: 1x to 5x, 0.75x, 0.5x) | `launcher.toml` | - | 1x |
| Battle tuning | Enemy attack count (`--enemy-attack-count`: 1x to 3x, 0.5x) | `launcher.toml` | - | 1x |
| Battle tuning | Spirit AP (`--spirit-ap`: 32 is the original, negative drains) | `launcher.toml` | - | 32 |
| Battle tuning | AP from damage (`--damage-ap`: 100 is the original, negative drains) | `launcher.toml` | - | 100 |
| Battle tuning | Seru catch rate (`--seru-catch-rate`: Original or 10..100%) | `launcher.toml` | - | Original |
| Sound | Master volume (overall output level, 0..100%) | `legaia-options.toml` | - | 25% |
| Sound | Mute (every sound off, the levels kept; `F2` in game) | `legaia-options.toml` | - | off |
| Sound | Music / sound effects volume (0..100%, 80% = the original mix) | `legaia-options.toml` | - | 80% |
| Sound | Mono output | `legaia-options.toml` | - | off |
| Original game | Original ground culling (`retail_view_window`) | `legaia-options.toml` | - | on |
| Original game | Original prop culling (`retail_static_window`) | `legaia-options.toml` | - | on |
| Original game | PAL speed (50 Hz) (`pal_clock`, `--pal-50hz`; listed with a PAL disc only) | `legaia-options.toml` | - | off |
| Original game | No enhancements (`--retail`) | `launcher.toml` | - | off |

A row with a key of its own in the game names that key after its label, in
the key colour the `F12` page uses (*Bloom F10*). A row moved off its
first-start value carries a small gold dot before its
value, and the help box under the buttons names the default (*Default: Off
(Delete)*), so a changed setting is visible without opening a file.

A value is drawn green when the original game does not have it (an
enhancement, a fix or a tweak in effect) and dim when it is the original's,
whatever the value's words: *PlayStation pixel look: Off* reads green,
because the original's picture is the PlayStation's own, and *Smarter
monsters: Off* reads dim. A row the original game has no setting for
(window size, menu colours, time of day) draws a choice of words in gold.
On the first run, with no disc chosen yet, the *Choose disc* help ends
on this legend (*Green values: not in the original game.*).
The help box names the original's value under a
row that departs from it (*Not as in the original game (Off).*), and a
changed row's default note carries it too (*Default: On (Delete). Original:
Off.*). The window,
time-of-day and volume rows have no original counterpart and keep their plain
colours; the original values are the ones *No enhancements* plays with.

The rows stored in `legaia-options.toml` are the game's own options: the
launcher writes the same file the in-game keys change, so a toggle made in
either place is the one the other shows. The `launcher.toml` rows are launch
switches with no option behind them; the browser play page has a box for each
(the three pacing rows sit under its *Gameplay tweaks*). Its address also
takes the two rates for one visit, never stored, in the flags' grammar:
`?exp-rate=2`, `?gold-rate=1.5x`; the selector shows the linked rate, and
picking another drops it.

Two switches bring the original back, both off by default. *No enhancements*
is how the game plays (`play-window --retail`): every enhancement off, the saved
options untouched, the picture still sharp at the window's size; the rows it
overrides read *Original* while it is on. *PlayStation pixel look*
(`--psx-render`) is how it is drawn: the console's 320x240 picture, magnified,
with its vertex wobble and dither. *Look and feel: Original* turns both on.
*No enhancements* also plays the original's
loading pauses: the screen holds on the last field frame and then black for
about a second while the pause menu or a shop loads, and again on the way
back to the map, where the default mode opens and closes them at once. Each
door holds black for three to four seconds while the next scene loads (longer
when the music changes), the way into a battle for two to three and the way back for five to eight;
the default mode enters the next scene at once. The L1 overworld map runs at
the original's twelve frames a second, panning a tile at a time; the default
moves it every frame at the same speed and reads every button tap. On the
field and the world map the original reads the controller once a game frame
and acts on a press two screen refreshes late, so a very short tap can go
unread, and it moves your character a whole step once a game frame (every two
refreshes in a town, every three on the world map); the default reads a press
the refresh it lands and spreads each step over the refreshes, at the same
walking speed.
A
cutscene's camera pans and zooms move in the original's steps, fifteen to
thirty a second; the default draws every frame of them along the same path.
A battle's camera and fighters move once a battle frame in the original, two to
four refreshes apart; the default draws them every refresh, one battle frame
behind, with the fighters moving in step with the camera.

*Saved-chain Arts list* is an addition of the port's; the original has nothing
like it. With it on, the battle command ring's **Arts** opens a list of the
chains saved for the acting character instead of the original's entry, where
each command is one D-pad press until the AP runs out. The chains are the ones
composed and named in the chain editor (Triangle on the pause menu's *Status*
screen). Confirming a row plays that chain's arrows through the same arts queue
the entry builds from typed presses, so learning an art by using it, Miracle Arts
and Super Arts work from a row as they do from the entry. Two cases still open
the press-by-press entry: the sparring tutorial, whose drill checks the presses
themselves, and a character with no saved chain. *No enhancements* holds it
off.

### Changing the keys

![The launcher's Controls page: one row per pad button with its keys and its controller button, Cross Z / A, D-pad up Up arrow / D-Up, Start Enter, Space / Menu, then All keys and buttons back to default](../../site/img/guides/launcher-controls.png)

*Controls* swaps the option list for the key table, so a key can be changed
before the game has started. `Right` or `Tab` moves into it; `Enter` or a click
on a row waits for the key that button goes on. A key another button was on
swaps with it, so no button is left without one. The keys are written straight
to `legaia-input.toml`, the same file the in-game *Key Config* screen and
`config set --binding` edit. Every letter, digit, arrow, punctuation and
keypad key can carry a button, and either `Shift`; the keys the game window
keeps for its own shortcuts are refused, with a line naming them: `I`, `R`,
`T`, `Y`, the function keys, `Tab`, `Backspace`, `Ctrl`, `Alt`, the
`Home` / `End` / `Insert` / `Delete` / `Page Up` / `Page Down` block, `/`, `\` and `` ` ``.
*All keys and buttons back to default* at the bottom of the table restores the
first-start layout of both.

Each row shows its keys and, after the bar, its controller button, in the
labels printed on the controller pressed last (*A* / *B* on an Xbox-style pad,
*Cross* / *Circle* on a PlayStation one, *B* / *A* on a Nintendo one). A row
waiting for its key takes a controller button just as well: the controller's
table changes and the keys stay. Every button is a candidate there, Circle
included, so a controller press never cancels the wait; pressing the button the
row already has keeps it, and `Esc` cancels. A button another PSX button was on
swaps with it, as keys do. The controller table is saved in the same
`legaia-input.toml`, under `[gamepad]`.

The *Gameplay tweaks* and *Battle tuning* rows are disc-patcher features the engine runs itself,
so they need no patched disc: each matches one `legaia-patcher` flag, except
the freeze guard, which is the engine's own fix for a battle softlock the
original can reach. [Gameplay tweaks](../subsystems/gameplay-tweaks.md) says
what each does and which patcher features stay with the patcher.

### Playing

*Play* starts the game on the title screen (`play-window --disc <bin>
--boot-ui`, plus `--psx-render`, `--retail`, `--no-entry-pulse`, `--no-smooth-motion`,
`--smart-monsters` or a gameplay-tweak flag when those rows ask for them) in a child
process. The launcher window says *Starting the game...* until the game's own
window shows its first frame (the game prints `legaia-engine: game window up`
on its output, which the launcher watches; past 20 seconds without it the
launcher hides anyway), so the screen never stands empty between the two. The
game's window opens on a loading bar in the launcher's colours (*Menu
colours*) while it prepares its graphics: up to half a minute for the first
game on a computer, or after a graphics driver update, and a line under the
bar says so; later starts take a second or two. Both windows open no larger than 90%
of the monitor they open on, keeping their shape, so a 960x720 window on a
laptop at 200% scaling fits its screen. When the game exits normally the
launcher ends with it. When it stops with an error, the launcher comes back
and says how it ended (an exit code, *The game crashed.* for a panic, or a
crash by signal or Windows exception), then checks the disc again: a disc that has gone (unplugged,
moved) turns the disc card back into the picker with that reason. Otherwise
the help box names the log, `legaia-engine-game.log` in the saves folder, and
the reason the log gives - a panic's message, or the root of the error chain
the engine exits with. A crash leaves no reason in the log, and none is
invented from the lines before it. `Ctrl+C`, or a click on the help box
(its last line says so), then copies a report for a bug
report: how the game ended, the reason and the end of the log, with your home
folder cut out of it. A panic on any of the game's threads (the
audio mixer inside the sound callback, the controller reader) ends the
process, so it is reported instead of the game playing on silent or deaf to
the pad. Run from a terminal, the game's output still prints there too.

A crash keeps your place. While a game the launcher started could be saved (in
the field or on the world map, outside a fight, a scripted scene, a movie or
an online room), it keeps a copy of itself, renewed every 20 seconds and
written to `interrupted.lgsf` in the saves folder whenever it changes (through
a temporary file, so a crash mid-write keeps the last one); a panic on any of
its threads writes it once more before the process ends. The launcher's
account of the crash (*The game crashed.*) then goes on *Play continues from
just before it stopped.*, and *Play*
starts the game there, past the title screen, as a dropped session file does.
A fight or a scene that was running starts again from before it. `Delete` on
*Play* forgets the copy; leaving the game by choice removes it. A crash that
kills the process outright (a graphics driver taking it down) keeps the copy
on disk too.

`legaia-engine launch --disc <bin>` starts what *Play* starts on that disc,
with the launcher's remembered switches and expansion pack and no screen. Legaia
Explorer's *Play* runs it, so a game started from Explorer plays with everything
set here. Explorer's *Game options* (`Shift+F5`) opens this screen on the disc
Explorer has open (`legaia-engine --open <bin>`, as a dropped disc), so a player
who starts from Explorer reaches these rows without finding the other program.

`LEGAIA_LAUNCHER_DIRECT=1` skips the screen: a remembered disc that still
validates boots straight into the game, in the launcher's own process.

On Windows, double-click `Legend of Legaia.exe`: it starts
`command-line-tools\legaia-engine.exe` with no console window. `legaia-engine.exe` is a console program so its
subcommands behave normally in a terminal; double-clicked directly, it closes
the console it was given (a brief flash) unless `LEGAIA_KEEP_CONSOLE` is set,
and run from a command prompt it keeps printing its log there.

When `Legend of Legaia` itself cannot start the engine (the
`command-line-tools` folder was left behind when the program was moved, or a
file in it is missing), it says so in a message box, on Linux too when it was
double-clicked rather than run from a terminal. When the engine ends with an
error it did not already report, the box gives how it ended in the launcher's
own words, the reason from the engine's output, and `Ctrl+C` copies the text.

A launcher start runs the game from the per-user data directory
(`~/.local/share/legaia-engine` on Linux; the same folder as the settings on
Windows and macOS), so key bindings (`legaia-input.toml`), options
(`legaia-options.toml`) and `saves/` stay in one place however the binary was
started; the *Saves folder* button opens it. Right-click or `Shift+Enter` on that
button (Triangle on a controller), or dropping the file on the window, picks
a memory card from another emulator (`.mcr`, `.mcd`, `.srm`, DexDrive `.gme`,
VGS `.vgs`, a single save in `.mcs`, Action Replay `.psx` or raw form) as the
save screen's **card 2**: the launcher mounts it
through the game's own reader, says how many Legend of Legaia saves it holds
(the disc card's first line keeps naming the card and its save count while it
is mounted), remembers it (`card` in `launcher.toml`) and starts the game with `--card`, so
those saves load and save in place - what the browser play page's card import
does. `Delete` on the button removes it. The last few cards are remembered
too (`recent_cards`): the same right-click steps through those that still
read, newest first, then offers the file dialog, so moving between two
emulators' cards takes no browsing. To check or change a value on a card
first (coins, gold, stats, items), open it in the site's
[save editor](installing-mods.md#the-save-editor), which also converts a
signed PSP / Vita `.vmp` or PS3 `.psv` into a card the launcher reads. While the game runs, dropping a card
file on the game window swaps it into card 2 for the rest of the session
(the notice line names it, or says the file is not a card); the launcher's
remembered card is left as it was. A `.lgsf` save file dropped there (the
*Export session* file of the Tools page or the play page's export) loads in
place, from the title screen or the field, as the play page's *Import save*
does; a fight, a movie, an open menu or a multiplayer room refuses it and the
notice line says why. An expansion pack dropped there (an `.lxpack`, a
pack folder or its `pack.toml`) replaces the pack the game plays with, in
place: the same rule refuses it, and so does a scene still settling or a
pack map you stand on that the new pack does not carry; its maps then head
the `F12` Scenes page, and `End` reloads it. The `F12` panel's Tools page does the same
from a controller: its *Memory card 2* row steps through the cards the
launcher remembers and the card files in the saves folder, Cross inserts the
picked one, and *No card* takes the card out. Its *Memory card 1* row does the
same for port 1, the page's port-1 swap: the picked card stands in for the
window's own `memcard1.mcr` for the session, and *Own card* puts that back.
`LEGAIA_ENGINE_CONFIG_DIR` and
`LEGAIA_ENGINE_DATA_DIR` override the two directories. Every subcommand below
behaves the same with or without the launcher, which only answers the no-argument case.

## 1. Boot the engine

```bash
./legaia-engine play-window --disc "/path/to/Legend of Legaia (USA).bin"
```

This boots the scene `town01` (Rim Elm) straight off the disc: field
rendering, BGM, NPC scripts, dialog, and the full gameplay loop - walking
rolls the scene's own random encounters, a battle opens the command menu, and
victory returns you to the field with XP, gold and drops.

Keyboard defaults are arrows = D-pad, then:

| Key | Pad button |
|---|---|
| `Z` | Cross |
| `S` | Circle |
| `A` | Triangle |
| `X` | Square |
| `Q` / `W` | L1 / R1 |
| `1` / `2` | L2 / R2 |
| `Enter`, `Space` | Start |
| `RShift` | Select |

Start opens the pause menu, and so does Triangle, the original game's menu
button. Holding Select skips the New Game opening, as on the PlayStation (a
press of Cross or Start does not); while it would work, the window names the
key at the foot of the picture, as does the play page.

`Esc` twice quits: the first press only shows *Press Esc again to quit* at
the bottom left of the window, and a second press within three seconds closes it,
so a stray press does not lose an unsaved game. In a game the launcher started,
`Backspace` after the first `Esc` goes back to the launcher instead (*Back to
launcher* on the `F12` Tools page does the same from a controller). The window's close button
(or `Alt+F4`) asks the same way during a game: the first shows *Close the
window again to quit*, a second within three seconds closes. The browser play page ships a *different* default layout (`X` is
Circle there, `C` / `V` carry Triangle / Square, and WASD doubles the arrows),
so a key that works in the tab is not necessarily the same button in the
window. `config show` prints the desktop table, including any rebinding.

Both the native window and the browser pages read a gamepad. Out of the box it
plays by position: bottom / right / left / top face buttons are Cross / Circle /
Square / Triangle, bumpers L1 / R1, triggers L2 / R2, back / start Select /
Start, and both the d-pad and the left stick drive the d-pad (the stick past
the *Stick dead zone* option, 50% by default). The native window takes any
controller its platform's gamepad backend sees, and works with the keyboard
alone when none is connected.

Every button can be moved: *Key Config* (Select on the pause menu's Options
screen, on both hosts), the launcher's *Controls* page and the play page's
*Rebind keys and buttons* list (in its Controls card, with or without a game
running; a row's *Change* waits for a key or a controller button) take a controller
button on a row waiting for its key, as above, and the change is saved with
the keys (the browser keeps it in the same browser storage as its keys). The
reset (*All keys and buttons back to default*, the play page's *Reset keys and
buttons*) puts both back.

Plug a controller in at any time: the window and the page say *Controller
connected* (and *disconnected* when it goes) on the notice line, and it works
at once. Every connected controller drives the one player; the game has one
player, so a second pad is a second pair of hands on the same character, not
a second character. In a multiplayer session each player plays on their own
machine's controllers. A browser reports a controller only after its first
button press.

A browser reports most controllers with the `standard` mapping. One it does
not (common for less-known pads in Firefox on Linux) still plays: its buttons
are read in the driver's own order, guessed to match the standard one, and its
d-pad is read off its hat; the notice line says the buttons are guessed, and
*Key Config* with that pad fixes whichever are wrong, in a table of their own.
The play page's *Controls* card names what is connected, and so does the last
line of the launcher's *Controls* page (*No controller yet: plug one in.*
until one is).

Once a controller was pressed last, the hints that name a key name its button
instead - the window's start-up line (*A: confirm  B: back  Back+Menu:
settings*), the fishing captions and the minigames page's hints - until a key
is pressed again.

A controller reaches everything inside the game: the title, every menu and
screen, the launcher, and the window's `F12` panel (`Select` + `Start`). It does
not reach what sits outside the game on the play page: its own boxes and
sliders beside the picture, and its disc and save file pickers (a browser
opens a file dialog only for a click or a key). Legaia Explorer takes a
controller as it takes the keyboard, its file pickers included.

On a touch screen the browser play page draws an on-screen pad: a D-pad you can roll a thumb around (diagonals included), the four
face buttons, L1 / L2 / R1 / R2 and Select / Start. It shows by default on a
phone or tablet, and anywhere else once you touch the picture. The **Controls**
panel's *On-screen controls* row picks when, as the Android app's does: *Auto*
(the default) puts it away when a controller button or a key is pressed and
brings it back on the next touch, and *Always* and *Never* fix it. The
**Touch pad** button under the picture shows or hides it for now under *Auto*,
and switches between *Always* and *Never* otherwise; the choice is remembered. Its presses reach the game as a
controller's do, so every screen that takes a pad takes it; a drag on the
picture outside the buttons still turns the camera. On a phone held upright
the pad sits under the picture rather than over it, so the HUD and the scene
stay clear; a phone turned sideways has it beside the picture, and a tablet or
fullscreen over it. The title and the screens it opens (the New Game rules, Continue, Options)
keep it clear of the picture where the screen has room, so their tabs, help line
and key hint stay readable. The **Controls** panel sets how see-through and how
big the pad is, and a short vibration under each press where the browser offers
one; the choices are remembered.

**Camera.** Left-mouse drag orbits the camera around your character
(horizontal) and tilts it (vertical), the wheel zooms in and out, and a
double-click puts the framing back to retail, centred on the party (the
browser play page's **Reset camera** button does the same, and also leaves the
`F3` debug vantage). All three, and the distance preset, sit out while a cutscene or a conversation has staged its own shot (the ending credits' vignettes, a character meeting another in a talk), so the scene is framed as authored. When the shot lets you go, the camera stays on it until you walk, then eases back to the follow view, and a far preset pulls back gradually rather than jumping. The field camera holds still while the pause menu is open.

**Window toggles.** These are the port's enhancements and conveniences; each
enhancement has a retail-faithful off position
([what each one does](../subsystems/engine.md#fidelity-and-enhancements)).

| Key | Toggle | Default | Start-up flag |
|---|---|---|---|
| `I` | Enhanced lighting: a time-of-day mood, real lights at lamps and glowing props; off is the game's own baked shading | on, remembered | `--no-dynamic-lighting` |
| `F8` | Lighting time of day: auto, day, dusk, night | auto, remembered | - |
| `Y` | Shadows cast by the enhanced point lights | on, remembered | `--no-dyn-shadows` |
| `F4` | Camera-occlusion fade: walls between the camera and your character dissolve to a dither; story scenes that move the camera show them whole | on, remembered | `--no-occlusion-fade` |
| `F9` | Volumetric ground fog | off, remembered | `--no-volumetric-fog` |
| `F10` | Bloom: lamps, glowing props, lit windows and bright sky glow softly, stronger at night | off, remembered | - |
| `Home` | Ambient occlusion: soft contact shadows where walls meet floors and at characters' feet | on, remembered | `--no-ssao` |
| `Insert` | Temporal anti-aliasing: off, TAA, DLSS (DLSS needs a DLSS build and an NVIDIA RTX card, and runs TAA otherwise; the page offers off and TAA) | off, remembered | `--temporal-aa off\|taa\|dlss` |
| `R` | Free-angle movement | on (off is retail 4/8-way movement), remembered | - |
| `T` | Camera distance preset: retail, far, farther | far, remembered | - |
| `F3` | Wide debug orbit camera | off | - |
| `F2` | Mute audio | off, remembered | `--no-audio` |
| `F1` | The engine's diagnostic rows: scene, mode, frame, position, sound, music, lighting, camera and any enhancement off its default (top left; bottom left while the party readout has that corner; on the play page, the bar under the picture) | off | - |
| `F11`, `Alt+Enter` | Borderless fullscreen (on the play page `F11` alone puts the picture full screen, as its Fullscreen button) | off, remembered | `--fullscreen` / `--windowed` |
| `End` | Reload the expansion pack in place (see [section 11](#11-playing-an-expansion-pack)) | - | `--expansion-watch` |
| `Page Up` / `Page Down` | Quick save / quick load: one slot, the running game kept as `quicksave.lgsf` in the saves folder (the play page keeps it in its browser save list as *Quick save*) | - | - |

**Screenshots.** `Print Screen` saves the picture on screen as a PNG, menus
and text included. The native window writes it into your pictures folder,
under `Legend of Legaia` (`~/Pictures/Legend of Legaia` on most Linux
desktops, `Pictures\Legend of Legaia` on Windows), named for the scene and
the time (`legaia-town01-1762750000.png`), and says where on the notice line;
the browser play page downloads the same picture under the same name. A
desktop that keeps `Print Screen` for its own screenshot tool may not pass the
key on; the game's shot then needs that shortcut freed.

<a id="casts"></a>

**Long casts.** While a Seru spell, a summon or a long enemy special plays,
`Cross` (`Z`) doubles its speed (press it again for normal speed) and `Triangle`
(`A`, or `C` on the play page) skips to just before the hit. You still see the blow, the numbers and a fall;
about a second after the total is up, the rest goes by too, stopping only for
a message such as a magic level gained. Press `Triangle` again once the
numbers are up to move on at once. A small line at the foot of the picture names your two keys or
controller buttons as the cast starts; on a touch screen the on-screen pad's
own two buttons read *2x* and *SKIP*. They are the game's `Cross` and
`Triangle`, so a rebind moves them. Every cast starts at normal speed.
Damage, drops, MP and spell experience come out exactly as if you had watched.
Fatal Decision and Death Game, which you answer with the pad, always run at
their own speed. *Cast speed controls* in the settings turns all of it off, as
do *No enhancements* / `--retail` and a multiplayer room.

**Quick save.** `Page Up` writes the game to one quick-save slot and says
where (*Quick save: Rim Elm*); `Page Down` puts you back there, from the field,
the overworld or the title screen (*Quick load: Rim Elm (saved 3 min ago)*).
The slot is an ordinary `.lgsf` session file, so either host loads the
other's. Like a dropped save, the keys refuse during a fight, a movie, an open
menu or a multiplayer room, and say why. `Page Up` also refuses while a
scripted scene holds the game (the opening narration, a cutscene, a script
moving Vahn): the slot keeps the game and your spot, not the script's place,
so it would load back at the scene's start. The keys are off in an ironman
run (its one save is the card's autosave) and under *No enhancements* /
`--retail`.
A quick save is not a memory-card save: the in-game Save still writes the card.
The launcher lists the slot at the head of *Continue your game* on its Recent
page (*Quick save  Rim Elm 5 min ago*), and `Enter` there starts the game on
it, past the title screen.

In the native window each press shows the toggle's new state at the bottom
left for a moment (*Ground fog: off*); holding a key toggles once, not
repeatedly. A key that only acts while you walk
around (`F3`, `T`, `R`, `End`) says so when pressed on the title screen or in a menu.
`F12` (or `?`, wherever your keyboard layout puts it) opens the panel; a controller opens it with `Select` + `Start`,
which with `L1` and `R1` also held stays the original game's soft reset. The
game holds still under it, and the field party readout, which the panel's
plate covers, is not drawn until it closes. Its first page, **Settings**, lists what the game
reads live: every launcher row but the window size, in the launcher's order
and words - *Look and feel* and *Picture* first, then the window, graphics,
lighting, camera and motion and play rows, the gameplay tweaks, the battle
tuning, the volumes and *No enhancements*. The panel opens on *Look and feel*, so one Right press plays the
original game (*No enhancements* with the PlayStation pixel look) and the
next gives the mix back; `Delete` on it puts every row it speaks for back on
*Enhanced*. `Page Up` / `Page Down` (L2 / R2) jump to the section before or
after, so the sound rows near the end are one press from the top, and on the
panel's list pages they never quick-save or quick-load. `Shift+Delete` puts the
focused row's whole section back on its defaults, and the list's last row,
*All options back to default*, puts every row back on its first-start value
on a second `Enter` (Cross), as the launcher's row of that name does; keys,
saves and the disc stay. The mouse works the panel
too: the wheel walks the list, a click on a setting steps it (the right
button, or the `<` beside its value, steps it back), a click on a cheat, a
scene or a tool picks it and a second one presses it, and a click on the
heading's right side turns the page. A row with a window key letters the key after its label (*Ground
fog F9*, *Enhanced lighting I*), dimmed while the original game holds the row.
The heading names the launcher group the focused row is in (*Settings: Battle
tuning*); the focused row is marked as on the launcher, a lighter band with a
gold bar down its left edge, on every page of the panel. The band is a shade
every value colour holds the WCAG AA 4.5:1 on, so the row being read is never
the one that reads worst. Up / Down pick a row and Left / Right (Cross, or `Enter`) change it,
`Delete` (Square on a controller) puts it back on its default as on the launcher, with the row's help
underneath; a change takes effect behind the panel at once, and the list
scrolls under the plate. Options go to `legaia-options.toml`; the launcher's
own rows (the PlayStation pixel look, the living ground pulse, action
movement, smarter monsters, the saved-chain Arts list, the tweaks and tuning,
*No enhancements*) go to `launcher.toml`, the one field a change moved and
nothing else, so the next Play starts the way this game ended, as the play
page remembers its boxes. While *No enhancements* is on, the rows it holds
read *Original* and do not change, as on the launcher. A faint row (one
*No enhancements* holds, or one another row switches off) is faint label
and value alike, and its help ends with the launcher's reason (*No effect
while Temporal AA is Off.*, *Off while No enhancements is on.*). `R1` (`Tab`)
turns to the **Cheats** page ([below](#cheats)), then to the **Scenes** page,
then to the **Tools** page, then to the **Keys** page, and `L1` (`Shift+Tab`)
turns back; each page names its
flip key at its heading's right in the words of the device used last (*Tab:
cheats*, or the pad's own `R1` label). **Scenes** is the play page's scene list: every
town, field area and overworld, grouped as on the page, opened on the scene you
stand in (*(here)*), with the loaded expansion pack's maps at its head as
*Pack maps* (Cross enters one at its first spawn, as `--expansion --map`
does). Up / Down pick one, Left / Right move a page, Cross or
`Enter` goes there with your party and bag, seated and staged as a
`--scene` launch or the play page's list seats and stages it (the scene's
free-roam visit, entered through one of its doors). Where walking in through
the story entrance opens on a cutscene - Garmel's welcome, the Rogue's Tower
entrance, Noaru's arrival, thawed and frozen Buma, the Bio Castle's last room,
Noa's dream and the second Ra-Seru scene among them - the party lands on that
entrance, with the story flags the scene's door would have raised, and the
cutscene plays, unless your game is already past it. It refuses on the
title and in the pause menu, in a fight, a movie or a minigame, and says so
under the rows. **Tools** holds what otherwise takes a launch switch or a
keyboard key: the developer menu (`LEGAIA_DEV_MENU`), the diagnostic rows
(`F1`), the debug camera (`F3`), auto-battle (`--no-player-battle`), the battle
cadence (`LEGAIA_BATTLE_FRAME_CADENCE`), the field and battle voice pacing
(PCSX-Redux's CD pace or a console's) and the overworld markers, as switches
that last this session only and are written nowhere, then the play page's other debug controls:
effect outlines, the party, the fight music, teaching the lead a spell, and a
GameShark file (`--cheat-file`'s path, or `legaia-codes.txt` in the settings
folder; the page's box is a text field, a window has none), *Memory card 2*
(the card in the save screen's second port, picked from the launcher's
remembered cards and the saves folder - the play page's card insert),
*Expansion pack* (the launcher's remembered pack and every installed or
shipped one; Cross loads the picked one in place, as a dropped pack does -
the play page's pack library), *Export
session* (the game as it stands, written as `session_<scene>_NNN.lgsf` in the
saves folder; the play page's button, and a file the page imports and
`--resume-save` lands), *Copy report* (what a bug report needs - version,
system, scene, settings and the end of the log, no game data - on the
clipboard, or in `legaia-report.txt` in the saves folder where there is no
clipboard), *Start a
battle here*, the scene's first encounter formation through the normal
transition (`--battle first`, the page's button of the same name), *Back to
title* (two presses, as `Esc` takes two to quit; refused in a fight, a movie, a
menu or a room, as a dropped save is - the page's button of the same name), and
last one press for each minigame (fishing, slots, Baka Fighter, Muscle Dome,
dance, the dance tutorial), the game-mode picker and the trading-card menu. The list scrolls
under the cursor, with a bar on the plate's edge showing where the view is, as
the settings page has. The play page has the debug camera and the diagnostics bar as
boxes as well as `F3` and `F1`. **Keys** lists every toggle key with its current state (`F11`
fullscreen among them; `End` only while an expansion pack is loaded, and
`PrtSc` for a screenshot in that row's seat otherwise, and `PgUp/Dn` for the
quick save beside `Esc` on its first row), the key
each pad button is on (Cross, Circle, Start, ...), read from the live Key
Config table, and the mouse's camera controls. Its last line is a reset:
`Delete`, `Enter` or Cross, pressed twice, puts every key and controller
button back on its default and writes `legaia-input.toml`, the way out of a
rebind that left no way into the menu.
`Esc`, `F12`, Circle or Start close the panel. Each page's last line names its
keys, or, while a controller was the last thing pressed, that controller's
buttons by the labels its maker prints (*RT section  X reset  B close*). The row helps and the value column's press labels follow the same
device: on the keyboard they say *Enter* and *Esc* for the panel's Cross and
Circle and name the key bound to any other button (*X on its list*), on a
controller its own labels (*A insert*, *X: back to Enhanced*). The Settings
page shows twelve rows so a four-line help (the longest help with a faint
row's reason after it) and the controls line both fit,
and the Keys page stands on the same plate as the list pages, its text scaled
to fit inside it. A state the original game does
not have is drawn green (*Enhanced lighting: on*), the same marking and the
same original values as the launcher's option list; a toggle's notice line
stays hidden while the panel is up. In a multiplayer session, whose other
players would stall on a held game, `F12` shows the Keys page alone and takes
no pad input.

The window's first twelve seconds say so at the bottom, with the keys Cross and
Circle are on (*Z: confirm  S: back  F12: settings  Esc: quit*; with a
controller pressed last, its own buttons and the Select+Start chord), until
the panel is opened. Over the title, which asks for a button by name, the line
names the key Start is on first (*Enter: Start  Z: confirm  F12: settings  Esc:
quit*). The first twelve seconds of walking free name the walking keys
(*Arrow keys: walk  Z: talk, confirm  Enter: menu*), as the browser play page
does. A `--screenshot` capture leaves
that line, the toggle notices and the quit prompt out, so it shows only what the
game draws; `--screenshot-chrome` keeps them (for a documentation shot - they
are timed by the wall clock, so such a capture is not frame-exact). A scripted
capture's panel does not hold the game, whose frame it is counting ticks to.

**Window size.** The windowed size is a whole number of the PlayStation's
240 lines tall, `--window-scale 2..6` (3 = 720 lines, the default), and as
wide as *Aspect* draws the picture: 960x720 at 4:3, 1280x720 at 16:9, and
under the default *Match window* the shape of the screen it opens on (held
between 4:3 and 21:9), so the widescreen default shows in a window too. It is
stored as `window_scale` with the fullscreen state in `legaia-options.toml`;
the launcher's *Window size* row edits it and names the size it opens at. Both are window chrome: the frame is
drawn the same at any surface, and a `--screenshot` run ignores the stored
pair so a capture never depends on what a player last chose. The picture
keeps whole steps of 320x240 so text and sprites stay sharp; a window a
little short of a step (a 960x720 window a 768-pixel-tall screen hands back
about 960x699) draws the frame at that step and shows it shrunk by a few
percent to fit, rather than dropping to the step below with black around it.
The *Pixel-exact scaling* row (`integer_scale`, also on the `F12` panel)
turns that shrink off, for a player who wants every stage pixel the same size
at the cost of the black border; PSX mode always scales in whole steps. So
does the browser play page under PSX rasterisation, and under its own
*Pixel-exact scaling* box (the same stored option) in the clean mode: its
picture takes the largest whole multiple of 320x240 device pixels the page
offers, and the rest of the column, or of the screen in fullscreen, stays
black.

### The New Game rules

NEW GAME opens a rules screen before the opening. Everything on it starts at
the original game's value and the cursor starts on *Begin*, so one press of
the confirm button is the original New Game. L1 / R1 (`Q` / `W`) switch its
tabs, Up / Down pick a row, Left / Right change it (hold to go faster), Square
(`X`) puts the tab back to the original game and Start begins. The line under
the rows says what the row does. The keys here are the desktop's; the play page
has its own (`Q` / `E` and `V`), and the foot of the screen names yours.

![The New Game rules on the Party tab: Seru catch Each Seru's, Catch scale x1, Magic growth x1, Accessories 3, Spirit AP 32, AP when hit 100, Arts power x1, the help line under them and Original rules over the key line](../../site/img/guides/newgame-rules.jpg)

*The rules screen on its Party tab, every row at the original game's value.*

| Tab | Row | Range | Original |
|---|---|---|---|
| Run | Mode | Story, Boss Rush | Story |
| Run | Ironman: one save per run, erased if the party falls | Off, On, Hardcore (no items in battle) | Off |
| Difficulty | Preset | Easy, Normal, Hard, Nightmare, Custom (your own scales) | Normal |
| Party | Seru catch: one flat chance | 0 to 100% | each Seru's own, 1 to 80% |
| Party | Catch scale: multiplies each Seru's own chance | x0 to x5 | x1 |
| Party | Magic growth: how fast Seru magic levels from casting it | x0.1 to x10 | x1 |
| Party | Accessories: slots for each character | 0 to 5 | 3 |
| Party | Spirit AP: what a Spirit turn gives | -100 to 100 | 32 |
| Party | AP when hit: for losing a full HP bar | -200 to 200 | 100 |
| Party | Arts power | x0.1 to x5 | x1 |
| Start | Starting level | 1 to 14 | 1 |
| Start | Door of Wind, Incense in the bag | 0 to 95 | none |
| Start | All warps open | yes or no | no |
| Start | Speed Chain, Chicken Heart, Good Luck Bell in the bag | 0 to 15 | none |
| NG+ | A save to carry over, and what to keep from it | any save on a card | off |
| Random | A seed, and what it shuffles | fifteen parts; the starting bag, casino, special attacks, elements, spell costs, gear stats, gear owners and weapon skill start off | off |

The rules hold for the whole run and ride its saves
([run rules](../subsystems/run-rules.md)). Seven have a setting that can move
during a run as well, under *Battle tuning*: EXP, gold, enemy strength and
attacks, Spirit AP, AP from damage and the Seru catch rate. With more than
three accessory slots, a save opened in the original game shows the extra
accessories in the bag. The Random parts that start off deal what the
[ROM patcher](modding-and-translation.md) deals with the same seed in its
shuffle mode, so a seed is one game on a patched disc and in the port. *No enhancements* set on the launcher or the play page
skips this screen.

### Widescreen

The view is widescreen by default: *Aspect* starts on *Match window*, so the
picture fills the window's (or the browser window's) own shape, and a 4:3
window shows the original 4:3 picture. The desktop window opens at the
screen's shape for that reason (*Window size*). `4:3` is the original picture; `16:9`,
`16:10` and `21:9` fix the shape (`--aspect`; `--no-widescreen` plays 4:3 for
one session). The widening is horizontal-plus - the same
height of the world, more of it at the sides - in the field, in battle, on
the world map and in the 3D minigames, cutscenes included. Fades, flashes
and tints cover the whole picture. The frame has the chosen shape from the
first logo on; the logos, the title, the New Game rules and the movies exist
only as 4:3 pictures and sit in the middle with black at the sides, while the
Continue screen follows *UI layout*.

*UI layout* decides where the HUD, the dialogue boxes, the menus and the
shops go in the wider picture. **Wide Large**, the default, moves the outer
battle party panels to the screen's sides, the command trail to the top left
and the target name to the top right, spreads the field party readout across
the top, takes dialogue boxes to the top or bottom edge, parts the pause
menu's and the shops' two columns, and draws all of it an eighth larger
(the menus and shops only on a screen tall enough for them), always a little
in from the screen's edges. The save screen is one picture whose parts point
at each other, so it stays whole in the middle (Wide Large scales it, again
only where the screen is tall enough), and the pause menu's windows slide in
and out at their parted places. **Wide** does the same at the original size. **Original**
keeps everything in the middle 4:3 picture, as on a PlayStation. The
launcher's help box, the `F12` panel and the play page show a small picture
of each choice. On a 4:3 picture all three look the same. On a touch screen
the row also has **Auto**, where it starts: Wide Large, and the original
layout while the on-screen controls are up, so the HUD stays clear of the
thumbs. `--ui-layout
original|wide|wide-large` picks one for a session without storing it. A modder
can rewrite the presets with a `ui_layout.toml` file
([expansion packs](making-expansion-packs.md#ui-layout)), and `--ui-layout-file
<FILE>`, or *Layout file* under the play page's UI layout row, tries one for a
session without a pack.

The play page takes the same three choices from its address for one visit,
never stored: `?aspect=16:9` (`4:3`, `16:10`, `21:9`, `window`),
`?render-scale=native` (`window`, `2x`, `3x`, `4x`) and `?ui-layout=wide`
(`original`, `wide-large`).

*Resolution* is separate: *Window* draws at the window's size, *Native 240p*
at the PlayStation's 240 lines at the chosen shape (426x240 at 16:9), and
2x, 3x and 4x at whole steps of it, magnified to the window. The
PlayStation pixel look always draws its native 240 lines, widened too.
*Pillarbox cutscenes* (off by default) plays scripted field scenes at 4:3,
the black bars easing in as a scene starts and out after.

![Rim Elm, the world map and a Gimard summon, the picture easing from the original 4:3 out to 16:9 and back: the same frames, with more of the world at the sides](../../site/img/widescreen-wipe.webp)

The battle-entry shatter breaks up the whole widened picture, fog sheets
drift on past the old screen edge, and darkness and tint overlays cover the
sides. Some scenes still show their 4:3 roots: a few interiors end just past
the old edge, so the sides show the darkness beyond the room, and the battle
entries a few fights take instead of the shatter (the curtain, the swirl
and the two particle bursts, chosen by the battle and its first monster)
play in the middle with black beside them.
On a window narrower than a fixed shape the desktop window stops the view at
its edges where the browser page letterboxes it. *No enhancements*
(`--retail`) draws 4:3 with the Original layout.

The browser play page answers the same keys from the same table, with the
canvas focused: each moves the matching control under the canvas, and `F1`
shows or hides the diagnostics bar, the window's `F1` rows with the page's
frame rate in place of the mesh count. Every presentation toggle sits in one
**Visual enhancements** panel there, each row naming its key, a one-line
description and whether it is a port enhancement or a piece of retail's own
drawing; the panel opens with the same *Look and feel* choice as the
desktop's first row (Enhanced, Original, Custom), and also carries the
No enhancements switch and a **Reset to defaults** button for the panel's
settings.

A handful of keys are development hand-triggers rather than player controls:
`Ctrl+N` opens the name-entry screen for the lead character, and `F5`,
`Ctrl+F`, `Ctrl+G`, `Ctrl+H` and `Ctrl+J` spawn a debug effect, effect model,
summon, battle move effect or field effect at an actor so those render paths
can be exercised without the script that normally fires them.

No window key sits on a key the pad table can bind, and that is not
cosmetic: a window key arm runs **before** the pad lookup, so one parked on a
bindable key deletes that button from the keyboard entirely. The window's
keys are the function keys, the `Home` / `End` / `Insert` / `Delete` / `Page Up` /
`Page Down` block, `Tab`, `Backspace`, `/`, `\`, `` ` `` and four letters for
the toggles above (`I`, `R`, `T`, `Y`); the development triggers and the
minigame entries below are `Ctrl` chords, so their letters stay free. Every
other key can carry a pad button, and no rebinding can collide with a window
key. With an expansion pack that has cards, `\` opens its card menu; `` ` `` opens the
game-mode picker over the field, the pack's modes or the built-in practice set without a pack (a line under its list says what the focused
mode is played as); `Tab` opens the [multiplayer screen](#playing-online).

`--boot-ui` starts at the title screen → save-select flow instead of jumping
into the scene.

Two flags turn parts of that back off:

- `--no-live-loop` stops random encounters from rolling, leaving field VM +
  locomotion only - the mode to use when you are inspecting a scene rather
  than playing it. A battle the engine is already in still resolves.
- `--no-player-battle` auto-attacks each party turn instead of opening the
  command menu.

**Towns have no random encounters, by design.** Rim Elm is one of them, and so
are most scenes with a shop in them: their encounter regions carry a zero
trigger rate, exactly as on the retail disc. The window says so in the corner
(`no random encounters in this scene`) so a quiet walk does not look like a
broken engine - step onto the overworld, or `--scene map03`, to fight.

### Getting into a battle on purpose

Waiting for a step roll is fine for playing and useless for *checking*
something on the battle screen: the retail counter takes several hundred steps
to drain, and blind pad-scripted walking rarely reaches one at all.
`--battle` names the fight instead:

```bash
# DISC is the path to your disc image: DISC="/path/to/disc.bin"
# The scene's lowest formation row that carries monsters.
./legaia-engine play-window --disc "$DISC" --scene map03 --battle first

# A specific MAN encounter-table row (rikuroa row 17 = the lone Caruban boss).
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17
```

The row is an index into the scene's own MAN encounter table - the same id
space the region roll produces, so `--battle 12` fights what walking into that
region would have. Unregistered rows are refused with the scene's row list
logged, and the flag changes nothing at all when it is absent.

The fight is **armed, not injected**: the row goes into the encounter session's
transition state machine exactly as a roll does, so the intro transition, the
BGM swap and the battle load are the ordinary ones and what you see is what an
organic encounter shows. It also means the fight opens a beat after boot rather
than on frame 0 - allow ~40 ticks when pairing it with a capture:

```bash
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17 \
    --seed-party --screenshot /tmp/battle.png --screenshot-tick 200
```

`--battle` turns the live loop on even under `--no-live-loop`, because the
loop is what drains the transition.

A `--scene` entry already brings the full party (see
[Pick a scene](#2-pick-a-scene)). `--seed-party` instead reseeds retail's New
Game roster, which is **Vahn alone**. Name the members you want and each one
missing from the roster is seeded from its own row of the executable's
starting-party template, so it arrives with real level-1 stats and its own
name:

```bash
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17 \
    --seed-party --party vahn,noa,gala
```

The list is in battle order (`vahn`/`noa`/`gala`/`terra`, or roster indices)
and caps at the three on-screen positions. A member whose record already
carries stats - a loaded save - is never overwritten.

### Debug affordances: `--learn-spell` and `--set-flag`

Two screens a parity sweep needs are gated on state no other flag reaches, so
there are two flags that write that state directly. Both are **debug
affordances, not player surfaces**: they put the world into a configuration a
save would otherwise have to carry, and neither changes anything when absent.

`--learn-spell <ID>` (repeatable, decimal or `0x` hex) prepends a spell id at
level 1 to the lead party member's learned list. The battle Magic arm
validates a queued action against that list and parks on an unlearned id, so
without this the cast band cannot be reached at all on a fresh roster. The
player Seru-magic block is `0x81..=0x8B`
([`spell-table.md`](../formats/spell-table.md)). It needs a roster to write
to, so pair it with `--seed-party`:

```bash
./legaia-engine play-window --disc "$DISC" --scene rikuroa --battle 17 \
    --seed-party --learn-spell 0x85 --learn-spell 0x88
```

`--set-flag <N>` (repeatable, same number formats) raises a bit in the shared
system/story-flag bank - retail's `DAT_80085758`, the one the field VM's op
`0x07` writes and `FUN_8003CE64` reads - before the scene is entered, and
again after `--seed-party` resets the bank. A raised bit is indistinguishable
from one a script raised. In a running game the `F12` Tools page's *Story
flag* row does the same (Left / Right pick the index, Square steps `0x40`,
Cross raises or clears it), as the play page's *Flag* box does. The Muscle
Dome's course unlocks are the worked
example: the arena seeds its special-battle word from flags `0x536` / `0x537`
/ `0x538`, last one set winning, and `0x538` seeds `0x321` - course 2 plus the
bit that crosses the Ra-Seru chip out of the command ring
([`minigame-muscle-dome.md`](../subsystems/minigame-muscle-dome.md)).

```bash
# `Ctrl+M` opens the dome from any field scene; the round is an ordinary battle,
# and its command ring has the Ra-Seru chip crossed out because flag 0x538
# seeded the word to 0x321 (Item is crossed out on every unlocked course).
# Cross skips the announcer cards; the last one opens the ring.
./legaia-engine play-window --disc "$DISC" --scene town01 --seed-party \
    --set-flag 0x538 --key-script "60:Ctrl+M" \
    --pad-script "300:Cross,400:Cross,500:Cross,600:Cross,1000:Cross" \
    --screenshot /tmp/dome-ban.png --screenshot-tick 1060
```

The `LEGAIA_LEARN_SPELLS=0x81,0x9e` environment variable does the same and
is applied after any `--learn-spell`.

## 2. Pick a scene

```bash
./legaia-engine list-scenes --disc "/path/to/disc.bin"
./legaia-engine play-window --disc "/path/to/disc.bin" --scene town01
```

`list-scenes` prints every scene name the game's file map exposes with the
PROT entry range each covers - the same names feed `--scene`, and a range
start is where that scene's files land in `extracted/PROT/`.

A scene entered this way - `--scene` with no save, or a scene picked on the
browser play page - starts with the **full party**: Vahn, Noa and Gala, each
from their own row of the executable's starting-party template (level 1) and
wearing a starter loadout, the weakest gear the disc's equipment table lets
them wear in each slot, their own weapon family first. That is an engine
choice, not retail's: a true New Game starts with Vahn alone and still does
(the title screen's NEW GAME, and `--seed-party`, reseed retail's roster).
Both hosts reach the same seed, `World::seed_picker_party`.

Where the story opens a scene on a cutscene - a town's welcome, a dungeon's
first line, thawed or frozen Buma, the Bio Castle's last room, one of the Uru
Mais dreams, Noa's dream - a picked scene seats the party where it plays and
raises the story flags the door in would have raised, so it plays as on
arrival. A game already past that point sees nothing fire, as in the original,
and the next pick clears the flags this one raised. Noa's dream is the one beat
that changes the leader: its own script hands Noa the lead.

Any pick past the village (every scene but the opening, Rim Elm before the Mist
and the village under attack, overworld picks included) also raises the flags
the story sets when Vahn leaves Rim Elm, so walking back into the village finds
the Genesis Tree revived and the south gate open, as it is in the story by then.

A picked scene that the game itself only ever passes through plays that
passage. Zora's Floating Castle's second form (`taiku2`) is one: arriving from
Sol Tower plays the throne-room scene with Songi and Zora, which ends on the
overworld. The disc has no walkable version of it - its rooms other than the
throne room are drawn as bare floors - so the castle to explore is `taiku`
([why](../subsystems/engine/picker-arrivals.md#pass-through-scenes)).

### Cheats

Both hosts carry the same cheats, all written by `legaia_engine_cheats::cheats`
so the state they leave is one a playthrough could reach:

| Cheat | Native | Effect |
|---|---|---|
| Level | `--cheat-level N` | Raising grants each present member the XP that reaches level `N`, so the stat gains are their own retail growth. As in retail, a level-up raises the maxima but not current HP / MP (add `--cheat-restore` to fill them) and changes no equipment. Lowering rebuilds the character from its New Game stats plus the growth for the levels it keeps; stat-up items used along the way are lost. |
| Restore | `--cheat-restore` | Refills HP / MP and revives, mid-battle included. |
| Max AP | `--cheat-max-ap`, `F6` | Fills the AP (Spirit) gauge to 100; in battle the Spirit / Super Art command opens at once. |
| Grant Seru | `--cheat-seru N` | Teaches the 21 Seru and the member's own Ra-Seru (Vahn also the Sim-Seru and Evil Seru summons, as retail carries them), every spell at level `N` (1-9). |
| Learn all arts | `--cheat-arts` | Every art in the member's list, Hyper and Miracle Arts included. |
| Max items | `--cheat-max-items` | Every held item and every usable consumable to 99. Key items and equipment are left alone, so no story gate opens early. |
| No encounters | `--no-live-loop`, `F7` | Random encounters off; story and boss fights still happen. |
| Walk through walls | `--cheat-noclip` | The field and world-map walk ignores walls, people and props; a door you walk into still opens. |
| Unlock all Travel maps | `--cheat-travel` | With an expansion pack, the Journal's *Travel* page lists every map of the pack, not only the ones you have been to. |
| Gold | `--cheat-gold N` | Sets the purse, capped at 9,999,999. |
| Coins | `--cheat-coins N` | Sets the casino coin bank, capped at 9,999,999. |
| Item | `--cheat-item ITEM[:QTY]` | Adds through the bag's own add helper: stacks cap at 99, a full bag refuses. `ITEM` is an id or a name (`healing-leaf:5`). Repeatable. |

On the browser play page they sit in the collapsed **Cheats** panel under the
canvas, beside **Battle tools**; the panel's **No encounters** box is the same
switch as the one in Battle tools. In the native window they are the `F12`
panel's **Cheats** page, any time in play: Up / Down pick a cheat, Left / Right
choose its level, amount or item (the item row adds one per press, starting on
the Healing Leaf), and Cross or `Enter` applies it; the three switches flip on
Left / Right too. The outcome line the page shows on its status line appears
under the rows. The flags work at launch and apply once the scene is
entered; `F6` and `F7` work any time.

```bash
./legaia-engine play-window --disc "/path/to/disc.bin" --scene vell \
    --cheat-level 20 --cheat-gold 50000 --cheat-item "healing leaf:20"
```

## 3. Play the FMVs

```bash
./legaia-engine play-str MOV/MV1.STR --disc "/path/to/disc.bin"
```

With `--disc`, the argument is the movie's path *inside* the disc image and
the interleaved XA audio track plays in sync (the video clock is driven off
the audio cursor). Without `--disc` it plays a raw extracted `.STR` file
(video only). To dump frames as PNGs instead, use `mdec`
([extracting-assets.md](extracting-assets.md)). Background:
[cutscene.md](../subsystems/cutscene.md).

## 4. Start a minigame from a live scene

Every ported minigame is a **mode suspend** on the running world, not a
separate program: the field scene stays loaded underneath and comes back when
you leave, so you start one from wherever you happen to be standing.

In `play-window` each is one `Ctrl` chord, and the same chord leaves again:
`Ctrl+L` fishing, `Ctrl+K` dance, `Ctrl+U` the how-to dance (the Disco King
tutorial), `Ctrl+O` the casino slot machine, `Ctrl+B` Baka Fighter, `Ctrl+M`
Muscle Dome. While fishing, `Ctrl+P` opens the
point-exchange prize list (Up / Down move, Left / Right switch venue, Enter
buys one). Each
loads that minigame's overlay off the disc and installs a session, so the rules,
tables and scoring all come from the disc rather than from hardcoded numbers.

While a minigame is up, the port's own status readout and key hints (which
button attacks, how to quit) sit **outside** the game picture, so the game's
own chrome never covers them: in the window's title bar in `play-window`, and
in the strip under the canvas on the browser play page, fullscreen included.

On the browser play page fishing starts where the game starts it: a fishing
spot's own script hands over through the field VM's minigame warp, as on the
console; the Battle tools panel's Minigame list warps straight in, as the window's `Ctrl+L` does. Cross or Square casts, holding Cross reels and holding Square reels
harder, and Circle or L2 goes back to the shore - the same pad the field controller reads, because the driver is
the shared per-frame fishing tick rather than a per-host input handler. Points
bank into the world's persistent pool, so they survive leaving and re-entering,
and the prize-exchange rows come off the same overlay with retail availability
gating. Background: [minigame-fishing.md](../subsystems/minigame-fishing.md).

The site's separate **Minigames** page runs the slot machine, the dance, Baka
Fighter, fishing and the Muscle Dome on their own, without a field scene
underneath - the same engine sessions, read off the same disc.

The fishing HUD is the overlay's own sprite table, read off the disc: the HI SCORE
and POINT plates, the gauges, banners and score digits. Its captions are the disc's
too, and those and the lure count draw through the dialog font.

### Playing online

Several players can share a world: walk the same town and see each other,
chat, and sit down together at poker, Grid Duel, golf, a race or prop hunt.
One player hosts with a native play window; the others join from a play
window or the browser play page.

```bash
# Host: runs the room server inside the window, on port 7462 by default.
legaia-engine play-window --disc "$LEGAIA_DISC_BIN" --host --name Vahn
# Join from another machine on the network (address and code from the
# host's room screen).
legaia-engine play-window --disc "$LEGAIA_DISC_BIN" --join 192.168.1.4:7462 --room K7QX2M --name Noa
```

Without the flags, `Tab` (or the launcher's **Play online** button)
opens the Multiplayer screen, which hosts a room or joins one by address
and code from inside the game. It opens with the address you last joined
and the name you last played under (`--name` wins over the remembered
name); a room code is new for every room and is typed each time. Its last
line names the release the window is, so two players can check they run
the same one before a join. The browser play page's Online panel remembers
the same two.

In a room, `Tab` opens the room screen: the room code and the address to join at,
the players, Ready (guests), the game pick and Start (the host), emotes,
quick chat, Leave. `T` on it types a chat line, Enter sends. Start needs
every seated guest ready. A game draws on the usual mode screen; Start
inside it asks to leave, which ends the game for the table. Online games
grant no coins, gold or cards. Standing in a town, the host can start
**Prop hunt here**: hiders pick one of the scene's own props and hide as
it, the hunter tags props with Cross, and a wrong guess costs health.
With an expansion pack's card collection, the room screen also trades
cards one for one with another player.

On the browser play page, open **Online** in the tools, enter the relay
address as a WebSocket URL (`ws://192.168.1.4:7462/`), the room code and a
name, and press Join. A browser cannot host. A page served over
`https://` can only reach `wss://`, so playing from the published site
needs the relay behind a TLS proxy; a page served locally over `http://`
reaches `ws://` directly. A standalone `legaia-relay --bind 0.0.0.0:7462`
hosts rooms without a game window (a source build's binary, not in the release
archive).

**Party night.** The host's Game row lists party nights first
(**Practice Night** with no pack, **Tower Game Night** with the sample pack): a
playlist of short rounds - a golf hole, a few poker hands, one lap, a Grid
Duel ladder, a prop hunt round - scored by placement on one scoreboard.
Between rounds a card shows the next round, the standings and the last
round's points; the last round scores double, a wager round puts a share
of everyone's points in a pot, and with some nights last place picks the
next game. The podium hands out each player's prize in their own game
(gold, boosters). A player who drops keeps their score; a round that
desyncs is void and the night goes on. The number keys `1` to `5` send a
quick reaction (wave, cheer, bow, dance, laugh) even mid-round; a number key
bound to a pad button stays that button, so with the default keys (`1` / `2`
are L2 / R2) the reactions are on `3`, `4` and `5`. Played
alone, the sample pack's 5F games-room table runs Tower Game Night against the
keeper and two regulars.

Everyone in a room runs the same release and the same expansion pack (or
none); the relay turns a mismatch away and names both releases. A desktop
release and the site's play page of that release share a room. Each player's world is their
own: only avatars are shared, so battles, doors and story progress are
not. Details and limits: [netplay.md](../subsystems/netplay.md#in-the-hosts).

## 5. What you hear

Both hosts decode their audio from the disc you supply - no samples ship with
the engine or the site. Music is a SEQ played through the from-scratch SPU against
the scene's own sound bank; sound effects come from the executable's descriptor
table plus the resident program bank, and both hosts key them into the **same**
SPU the music uses, so a cue shares the voice pool exactly as it does on
hardware.

A cue id is retail's own, at the place retail writes it into its sound ring, and
the browser page reports that per event. The port adds two sounds of its own, both
on the standalone Minigames page's Baka Fighter, where retail plays nothing: the
round start and the match loss; the page marks them `site`. Walking is silent,
because retail's is: the game plays no footstep sound at all.

## 6. Saves and config live next to you

The engine resolves its files against the **current directory**: key bindings
in `legaia-input.toml`, options (camera preset, movement mode, the
`bgm_volume` / `sfx_volume` music and sound-effect levels, `0..=10` with `8`
the retail mix, `master_volume`, the overall output level in percent - `25`
by default, a quarter of the full mix - and `downmix_mono`, the full mono downmix for a single
speaker - separate from the in-game Monaural setting, which is the original's
own mono mode and leaves voices and movies in stereo) in
`legaia-options.toml`, and the save screen's port-1 memory
card at `saves/memcard1.mcr` - the same raw card image the browser play page
keeps, which any PSX emulator reads, created with its folder on the first
save. The first launch that finds no card
there imports any `slot_NN` save files it finds in the folder into it. Run from the same
directory each time - or pass explicit paths where supported
(`--save-dir`, `config set --config-file`). A game started from the
[launcher](#0-the-launcher) always runs from the per-user data directory, so
these files sit there however it was started.

Rebind keys with `config`:

```bash
./legaia-engine config show
./legaia-engine config set --binding Space=Cross
./legaia-engine config set --binding Enter=Start
```

`KEY=BUTTON` uses friendly key names (`Z`, `Up`, `Enter`, `RShift`) and PSX
pad button names (`Cross`, `Circle`, `Start`, `L1`). A key name is read in any
case, or as its browser code (`KeyZ`, `NumpadEnter`); a key the game cannot
bind (`Tab`, `T`) is refused with the list of names that work.

## 7. Record and replay a session

```bash
./legaia-engine record --disc "/path/to/disc.bin" --out session.toml
./legaia-engine replay --input session.toml
```

`record` is `play-window` plus input capture into a small `j-replay-v1` TOML
file. The file is checkpointed to disk about once a second and finalized on
window close (`Esc` twice, or the window's close button), so an interrupted session still yields a valid file up
to the last checkpoint. `replay` runs it back headless and deterministic - the
same file always produces a bit-identical engine trace, and it needs no disc
at all. Details: [determinism-replay.md](../tooling/determinism-replay.md).

`legaia-engine --help` lists many more subcommands; the `COMMAND GROUPS`
footer separates the player-facing ones above from the development
diagnostics (parity oracles, synthetic state drivers) you can ignore.

## 8. Browse assets interactively

`asset-viewer` reads the `extracted/` tree (there is no `--disc` here - run
`legaia-extract` first). The `field` and `dialog` demos additionally need the
dialog font at `extracted/font/`, which the pipeline writes by default (or
`font-extract --disc` rebuilds). The `field` and `world` demos, and the `tmd`
row below, also read the mesh and texture sweeps `extracted/tmd_scan/` and
`extracted/tim_scan/`, which a default extraction does not write: make them
with `./asset tmd-scan extracted/PROT --out extracted/tmd_scan` and
`./asset tim-scan extracted/PROT --out extracted/tim_scan` (or extract with
`--all-textures` for the second). Without `tmd_scan/` the field demo opens with
no actors and says nothing about why.

```bash
./asset-viewer                                                         # archive browser on ./extracted
./asset-viewer prot extracted/PROT.DAT                                 # the same, named explicitly
./asset-viewer tim  extracted/tim_scan/<entry>/<tim-file>              # one texture
./asset-viewer tmd  extracted/tmd_scan                                 # cycle 3D meshes
./asset-viewer vab  extracted/PROT/<entry>.BIN --sample 0              # play a sample
./asset-viewer field town01                                            # playable field demo
```

The scene name is a positional argument here, not a `--scene` flag (`field`,
`world` and `dialog` all take their subject that way). Started with no view
named (a double-click), `asset-viewer` opens the archive browser on the
`extracted/PROT.DAT` in the current folder or beside the program; with none
there it says how to make one and points at `legaia-explorer` - in the
terminal, or, double-clicked, in a dialog whose *Choose folder...* picks the
extracted folder to browse and whose *Legaia Explorer* starts Explorer. On
Windows a double-click opens no console window; started from `cmd.exe` the
viewer prints there but the prompt comes back while its window is open
(`start /wait asset-viewer ...` waits for it). The browser takes
entry names from the `CDNAME.TXT` beside `PROT.DAT` unless `--cdname` names
another.

In the PROT browser: `N` / `P` (or the arrows) = next/prev entry, `PgDn` /
`PgUp` = jump 10, `Home` / `End` = first/last, typing a number and pressing
`Enter` jumps to that PROT index (the window title shows what is typed;
`Esc` cancels it), `Esc` = quit; each entry's format is auto-detected and the
first viewable sub-asset is shown. `tmd` and `stage` pointed at a directory
walk every file with the same keys, a typed number naming the 1-based
position their titles show. The `tim` subcommand also takes `extracted/PROT.DAT` itself with
`--offset`/`--clut` for the system-UI textures that live outside any TOC
entry.

## 9. Read the game's scripts

The field/event VM ([script-vm.md](../subsystems/script-vm.md)) drives every
scene. Its disassembler is a release binary too:

```bash
./asset field-op-census extracted/PROT --cdname extracted/CDNAME.TXT     # every opcode, per scene
./asset field-op-census extracted/PROT --only '4C E2' --context          # one op (here: FMV triggers), in place
./asset field-disasm file <extracted-script-body>                        # walk one raw script linearly
```

For a specific scene's per-scene scripts (LZS-compressed inside the scene's
MAN sub-asset), the engine has the direct path:

```bash
./legaia-engine man-scripts --scene town01 --disc "/path/to/disc.bin"
```

## 10. Run the browser version locally

The same engine runs in a browser as the static site's play page, sharing the
simulation kernels with the native window. That build is **not in the clone** -
`site/wasm/` is generated output. Build it once:

```bash
scripts/ci/build-wasm.sh            # ~9 min cold; needs wasm-pack
python3 -m http.server -d site      # then open /play.html
```

Nothing is uploaded: the disc image you pick stays in the tab.

Rebuild after changing anything the page compiles - which is most of the
workspace, not just the `crates/web-*` crates (the play page's bundle is `web-play-bundle` over `web-play` and `web-minigames`, the tool pages' is `web-viewer`). To check whether the bundles you built
still match your sources:

```bash
python3 scripts/ci/check-wasm-freshness.py
```

Worth running before concluding a change did or didn't work in the browser: a
stale bundle looks exactly like a fix that had no effect. See
[shipped-bundle-freshness.md](../tooling/shipped-bundle-freshness.md).

### What a browser cannot do

The page runs the window's engine, and the two are compared frame by frame. These
are the differences a browser imposes, not ones that are waiting on work:

- **The disc is a `.bin` you pick**, kept in browser storage between visits. The
  window also reads an extracted folder.
- **Sound waits for a click or a key.** A browser opens no audio before a gesture.
- **Voices are read on request.** The page holds the disc on its JavaScript side,
  so a CD-XA clip the engine has not heard yet is read and decoded when asked for
  and can start a few frames late the first time it plays.
- **Everything runs on one thread.** The engine, the drawing and the audio pump
  share the page's main thread, so a slow machine steps its quality down to
  hold the frame rate and a long stall can be heard. The window's audio has its
  own thread.
- **Saves live in this browser.** The card rack is browser storage; export a save
  to keep it or to carry it to the window, which loads the same file.
- **It cannot host a room or watch a folder.** It joins rooms a window or a relay
  hosts, and reloads a pack from its library rather than from a folder as it changes.
- **No DLSS, and temporal AA does not upscale.** A browser has no NVIDIA NGX, and
  the page draws every 3D pass at its canvas size, so the window's *Upscale
  quality* row has no twin; the *Resolution* row and the quality step-down cover
  a slow GPU instead.

## 11. Playing an expansion pack

An expansion pack adds content made for the port - maps, quests, fights,
challenges - and plays beside your own disc; it carries no game data of its
own ([`expansion-pack.md`](../formats/expansion-pack.md)). The example pack is
[`packs/sample/`](../../packs/sample/README.md).

**On the desktop**, the sample pack comes with the game: the release archive carries it
as `packs/sample.lxpack` beside the launcher
([`releases.md`](../tooling/releases.md#the-bundled-expansion-pack)). The
launcher's *Mods...* button opens its Mods page, which lists the packs it
finds - the archive's `packs/` folder and the `packs/` folder in your saves
folder, where you can drop more - with *Add a pack...* for any other
`.lxpack` file, or the `pack.toml` inside a pack folder (dropping either on
the window works too). `Enter` on a pack turns it on, after any already on, so
several packs can play as one set ([installing-mods.md](installing-mods.md#the-mods-page)).
The pack is checked the way the game checks it; one with errors is refused,
and the help box lists the first few. The packs on are remembered in
`launcher.toml` (`expansion = "..."`, then `expansion_stack`) and the button
names the first by its short name (*Pack: Sample*, *Pack: Sample +1* with
another on; the manifest's `short_name`, else its name cut at the end); its
full name, version and authors are in the help box. *Delete* or a right-click
on the button turns every pack off. The launcher passes each pack to the game
as `--expansion`, which also works by hand, repeated for several packs, with a
path or the id of a pack in
either folder (`legaia-engine packs` lists them):

```bash
legaia-engine play-window --disc "Legend of Legaia (USA).bin" --boot-ui \
    --expansion sample                 # New Game and Continue play with it
legaia-engine play-window --disc "Legend of Legaia (USA).bin" \
    --expansion sample --map genesis_1f          # straight onto a map
```

**Where the sample pack starts.** The sample pack is made for a late-game party: its way in is
an entrance in Rim Elm that opens at party level 30, so *Continue* a late save
(or play a New Game up to it). From level 30 the Journal's *Travel* page
(Select on the pause menu) lists the tower's Atrium, so you can go straight
there from wherever your save stands, from the launcher as from a terminal;
once you have been on one of its maps, Travel takes you back there from
anywhere. To look around before that, start the game from a terminal straight
onto a map (`--map`, above) or add `--cheat-travel`, which lists every map on
the Travel page.

**Editing a pack while you play it.** `End` reloads the pack from its folder
or `.lxpack` and, when you stand on one of its maps, rebuilds that map with you
where you stood; the camera keeps its framing, the screen does not fade
through black and no name banner plays. With
`--expansion-watch` the window does that by itself whenever a file of the pack
changes, so a map edited in a text editor shows a moment after it is saved.
The example runs from the root of a source checkout, where the sample pack is
the folder `packs/sample`; give the path of your own pack folder in its place:

```bash
legaia-engine play-window --disc "Legend of Legaia (USA).bin" \
    --expansion packs/sample --map genesis_1f --expansion-watch
```

A pack with an error is refused and the running one stays; the notice line
says why (*Reload pack refused: ...*, the whole line in the log). In a fight, a
menu or one of the pack's own cutscenes (an arrival scene such as the sample
tower's entrance) the reload waits, saying so once, and goes in by itself when
you are back on the map, so a cutscene always plays to its end.

**In the browser**, the sample pack is built in: once the disc is up, the play page's
*Mods* panel (its button is in the row above the picture) lists it
first, and its *Enable* button loads it; *Back to title* then opens the title
screen with it. The page fetches
the pack tree the site serves (`packs/sample.json`, regenerated from
`packs/sample/` on every site build) and the engine bundles it, so it is
always the site's current version and is never copied into the browser's
library. The same panel loads any other `.lxpack` (dropping one anywhere on
the page works too, [installing-mods.md](installing-mods.md)). While a pack is active, the
Scenes list opens with a section under the pack's name listing its maps; a
click walks straight onto one, as a retail scene's row does. The
packs you install stay in the browser's pack library, listed with their cover,
version and authors; a pack that needs another pack you have not installed, or
conflicts with one you have, says so under its row. The expansion workbench's
*Play pack* installs the working pack in that library (replacing the
version there) and opens the play page on it, and `End` on the play page
reloads the library's copy in place. *Disable* goes back to the game as it
shipped.

With a pack loaded:

- **New Game** starts the pack fresh with the new game; **Continue** loads a
  save with the pack's progress. A save made with a pack carries that pack's
  progress and reloads it; a save naming a pack that is not loaded still
  loads, says so ("Saved with expansion 'sample' - not loaded"), and keeps
  the pack's progress to write back on the next save.
- **Entrances** lead from the retail game into the pack's maps: a tile in a
  retail scene that enters a map when stepped on, often only once a story
  point, quest or party level is reached. The sample pack's opens in Rim Elm, behind the
  woodpile by the south gate, for a party of level 30 or more.
- **Journal**: Select on the pause menu opens it (the hint under the menu
  says so). *Quests* lists the started quests, active first, with each
  objective's progress and the reward; *Challenges* lists the challenges with
  their best scores, and Cross arms one for the next battle; *Cards* shows the
  trading-card collection and opens the card menu; *Travel* lists the pack
  maps you have been to on this save, and any whose entrance is open to the
  party, and takes you straight to one (the *Unlock all Travel maps* cheat
  lists every map, for testing). The pack's
  name and version head the screen, with the count of new cards.
- **Toasts**: a line at the top of the screen says when a quest starts, an
  objective moves ("The Warden's Trial: 2/3") and a quest completes.

## Related docs

- [Player FAQ](https://andrewaltimit.github.io/legend-of-legaia-re/guides/faq.html) (site) - short answers on the disc image, saves, the original mode, controllers, the scene selector and bug reports.
- [engine.md](../subsystems/engine.md) - the engine's architecture and port boundaries.
- [shipped-bundle-freshness.md](../tooling/shipped-bundle-freshness.md) - why `site/wasm/` is generated, not committed.
- [renderer.md](../subsystems/renderer.md) - what "retail-faithful rendering" means here.
- [determinism-replay.md](../tooling/determinism-replay.md) - the replay format.
- [modding-and-translation.md](modding-and-translation.md) - randomize or translate the disc you just booted.
- [expansion-pack-maps.md](../formats/expansion-pack-maps.md) - pack maps and their entrances.

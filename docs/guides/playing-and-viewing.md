# Playing the game

How to start Legend of Legaia on a computer or in a browser, which buttons to
press, how to save, and how to change the rules of a run. You need a disc
image made from your own copy of the game.

## Starting the game

The port runs as a program on Windows, macOS and Linux, and in a web browser.
Both read the game from your own disc image, a `.bin` file, with or without
its `.cue`. The USA release and randomized or translated copies of it work.
The French, German, Italian and Spanish discs also play
([accepted discs](launcher.md#accepted-discs)).

### On a computer

1. **Get the program.** Download the release and unpack it ([desktop
   apps](https://andrewaltimit.github.io/legend-of-legaia-re/guides/desktop-apps.html)).
   There is nothing to install.
2. **Double-click Legend of Legaia.** The launcher opens and looks for your
   disc image in Downloads and a few other folders.
3. **Choose the disc if it was not found.** Press *Choose disc...*, or drag
   the `.bin` onto the window.
4. **Press Play.** Then choose *NEW GAME*, or *Continue* to load a save.
5. **Press Enter (Start) on the New Game rules screen.** This begins the game
   with the original rules. You can [change the rules](#new-game-rules) first.

![The launcher on its first start: the disc card reads Found your disc: Legend of Legaia (USA); Play is selected at the top of the buttons on the left, with Play online, Use this disc, Options, Mods, Controls, Recent, Saves folder and Quit under it; the options are listed on the right](../../site/img/guides/launcher-first-run.png)

### In a browser

1. **Open the [play
   page](https://andrewaltimit.github.io/legend-of-legaia-re/play.html).**
2. **Choose your disc's .bin file.** The page reads it on your computer and
   never uploads it.
3. **Choose NEW GAME, or load a save.** Click the picture first, so that it
   receives your key presses.

![The play page with a disc loaded: the Scene picker, Saves, Mods and Controls buttons over the game's picture of Vahn beside the windmill in Rim Elm, with a line naming the keys, and under it the page's buttons: Reset camera, Back to title, Fullscreen, Touch pad, the master volume, Sound on and Dev menu](../../site/img/guides/play-page.jpg)

<a id="what-a-browser-cannot-do"></a>
<a id="browser-limits"></a>

#### Differences from the desktop version

- The disc must be a `.bin` file.
- There is no sound until you click or press a key.
- Saves stay in the browser's storage. Export a save to keep a copy, or to
  load it in the desktop version.
- On a slow computer the page lowers its picture quality to keep the frame
  rate, and a long pause can interrupt the sound. On a slow graphics chip,
  lower *Resolution*, or *Upscale quality* with *Temporal AA* on.
- The first time a voice clip is needed, it can start a few frames late.
- It can join an online room but not host one, and it cannot reload an
  expansion pack from a folder while you edit it.
- It has no DLSS. *Temporal AA* offers off and TAA.
- It works with VR headsets ([VR mode](../subsystems/vr-mode.md)).

## Controls

The game is played with the buttons of a PlayStation controller. Each one has a
keyboard key and a button on your own controller.

### Keyboard

| Button | Desktop key | Browser key | In the game |
|---|---|---|---|
| D-pad | Arrow keys | Arrow keys, or `W` `A` `S` `D` | Walk, move the cursor |
| Cross | `Z` | `Z` | Talk, open, confirm; hold it while walking to run |
| Circle | `S` | `X` | Go back |
| Triangle | `A` | `C` | Open the pause menu |
| Square | `X` | `V` | Hold it to run |
| L1 / R1 | `Q` / `W` | `Q` / `E` | Previous / next page or character in a menu. L1 opens the map on the world map; hold R1 to run |
| L2 / R2 | `1` / `2` | `1` / `2` | Used by some screens, minigames and expansion packs |
| Start | `Enter`, `Space` | `Enter`, `Space` | Open the pause menu |
| Select | Right `Shift` | Right `Shift` | Hold it to skip the New Game opening. On the pause menu, open an expansion pack's Journal |

- To run without holding a button, set *Field Move* to *Run* on the pause
  menu's Options screen. Holding the button then walks.
- Select + Start opens the [settings
  panel](playing-and-viewing-options.md#the-f12-panel), as `F12` does. With L1
  and R1 also held, it is the original game's soft reset.

A line at the bottom of the picture names the useful keys: on the title, while
you can skip the opening, for eight seconds when you first walk in a game, and
when a long cast begins. It shows the keys you have set, or the buttons of
your controller if you used that last.

### Controller

Plug in a controller at any time. The desktop game shows *Controller
connected*. A browser notices the controller only after you press a button on
it. The buttons work by position and not by their label:

| On your controller | PlayStation button |
|---|---|
| Bottom, right, left and top face buttons | Cross, Circle, Square, Triangle |
| Bumpers; triggers | L1 / R1; L2 / R2 |
| Back; start | Select; Start |
| D-pad and left stick | D-pad |

- The *Stick dead zone* option sets how far you push the stick before it
  counts, 50% by default.
- The game is for one player, so every connected controller moves the same character.
  Online, each player uses their own computer.
- On the desktop, a controller also works in the launcher, the settings panel
  and Legaia Explorer. On the play page it works in the game, but not for the
  page's file buttons. Select + Start opens the settings there too.
- The *Controls* card on the play page and the last row of the launcher's
  *Controls* page name the connected controller. The launcher's row also shows
  the button you press, and opens a page that lists every controller found.

If a controller does nothing or its buttons are wrong, see [A controller does
not work](troubleshooting.md#a-controller-does-not-work), or for the play page
[the browser's
section](troubleshooting.md#the-controllers-buttons-are-wrong-in-the-browser).

### Touch screen

On a phone or tablet the play page shows a pad on the screen, with a D-pad,
the four face buttons, L1, L2, R1, R2, Select and Start. If you do not see it,
touch the picture once. Drag the picture outside the buttons to turn the
camera.

- The **Touch pad** button below the picture shows or hides the pad.
- *On-screen controls* in the **Controls** panel decides when it shows.
  *Auto*, the default, hides it when you press a key or a controller button
  and shows it again when you touch the picture. *Always* and *Never* keep it
  on or off.
- The same panel sets the pad's opacity and size, and a vibration on each
  press. The page remembers these settings.
- The pad is below the picture on an upright phone, beside it on a phone held
  sideways, and over the picture on a tablet. In fullscreen it uses the black
  bars beside or under the picture where they are wide enough. On the title
  and menu screens it stays clear of the picture where there is room.

<a id="changing-the-keys"></a>

### Change the keys and buttons

1. In the launcher, open *Controls*. On the play page, open the Controls card
   and use *Rebind keys and buttons*.
2. Click a row. With the keyboard, press `Right` or `Tab` to reach the table,
   choose a row and press `Enter`.
3. Press the new key, or a button on the controller. `Esc` or a click cancels.

![The launcher with its Controls page on the right: a table with the headings Button, Keyboard and Controller and one row for each PlayStation button (Cross: Z, Cross. Circle: S, Circle. Start: Enter, Space, Start), then All keys and buttons back to default, and a last row for the connected controller.](../../site/img/guides/launcher-controls.png)

- If the key or button already belongs to another row, the two swap.
- You can use letters, digits, arrows, punctuation, the keypad and either
  `Shift`. The [keys that the port uses itself](#keys-of-the-port) are
  refused, and so are `Backspace`, `Ctrl`, `Alt`, `Delete` and `/`.
- *All keys and buttons back to default* at the bottom of the table resets
  everything. On the play page it is *Reset keys and buttons*.
- During the game, press Select on the pause menu's Options screen to open
  *Key Config*, which changes the same settings.

<a id="other-keys"></a>

### Keys of the port

These keys are additions of the port. They work on the desktop and, while the
picture has the focus, on the play page. [Settings and
enhancements](../subsystems/engine.md#fidelity-and-enhancements) explains each
one.

| Key | Does |
|---|---|
| `F12`, `?` | Open the [settings panel](playing-and-viewing-options.md#the-f12-panel). On the play page, `?` only |
| `Page Up` / `Page Down` | [Quick save / quick load](#quick-save-and-quick-load) |
| `F11`, `Alt`+`Enter` | Fullscreen. On the play page, `F11` only |
| `Print Screen` | [Save a screenshot](#take-a-screenshot) |
| `F2` | Mute the sound (default: off) |
| `Tab` | Open the [multiplayer screen](playing-online.md); in a room, the room screen |
| `Esc` | Go back; twice to [quit](#quit) the desktop version |

These change the picture and the movement. The game remembers them for the
next time:

| Key | Setting | Default |
|---|---|---|
| `I` | Enhanced lighting: a time-of-day mood, light at lamps and glowing props. Off uses the game's own shading | on |
| `F8` | Time of day for that lighting: auto, day, dusk, night | auto |
| `Y` | Shadows from the enhanced lights | on |
| `F4` | See-through walls between the camera and your character, except in story scenes that move the camera | on |
| `Home` | Ambient occlusion: soft shadows where walls meet floors and at characters’ feet | on |
| `R` | Free-angle movement. Off uses the original's four or eight directions | on |
| `T` | Camera distance: retail (the original), far (up to 1.35x), farther (up to 1.8x); shorter where scenery stands behind the camera | far |
| `F9` | Ground fog | off |
| `F10` | Bloom: lamps, lit windows and bright sky glow softly, stronger at night | off |
| `Insert` | Temporal anti-aliasing: off, TAA, DLSS. DLSS needs a DLSS build and an NVIDIA RTX card, and runs TAA otherwise | off |

Keys for testing and for expansion packs, not remembered:

| Key | Does |
|---|---|
| `F1` | Show diagnostic text: scene, position, frame, music and so on. On the play page it is in the bar under the picture |
| `F3` | Wide debug camera instead of the game's camera |
| `F6` / `F7` | Two [cheats](#cheats): fill the AP gauge / random battles off |
| `End` | Reload the [expansion pack](#playing-with-an-expansion-pack) in place |
| `` ` `` | The game-mode picker: the expansion pack's modes, or the built-in practice set |
| `\` | The card menu, with an expansion pack that has cards |

In the desktop version, each press shows the new state at the bottom left
(*Ground fog: off*). `F3`, `T`, `R` and `End` work only while you walk around.
Many of these settings also have a [start-up
option](playing-from-a-terminal.md#options-for-the-ports-keys).

### Camera

Drag with the left mouse button to turn the camera around your character
(sideways) or tilt it (up and down). The wheel zooms, and a double-click
resets the camera. On the play page, **Reset camera** does the same and also
turns the `F3` debug camera off. In the desktop game the mouse pointer hides
after three seconds and comes back when you move the mouse.

The camera stays where you put it until you walk, then returns to your
character. You cannot move it while the pause menu is open, or in a cutscene
or conversation that has its own camera.

<a id="casts"></a>
<a id="long-casts"></a>

### Speed up or skip a long spell

During a Seru spell, a summon or a long enemy special:

- Cross (`Z`) doubles the speed. Press it again for normal speed. Every cast
  starts at normal speed.
- Triangle (`A` on the desktop, `C` in the browser) skips to just before the
  hit. You still see the hit and the damage. The rest is skipped about a
  second later, or at once if you press Triangle again. It stops only for a
  message, such as a magic level gained.

Damage, drops, MP and spell experience are the same as if you had watched. The
on-screen pad labels the two buttons *2x* and *SKIP*. Fatal Decision and Death
Game, which you answer with the buttons, always run at their own speed.

The *Cast speed controls* setting turns this off. It is also off with *No
enhancements* and in an online room.

### Take a screenshot

`Print Screen` saves the picture as a PNG, with menus and text. The desktop
version writes it to a `Legend of Legaia` folder in your pictures folder
(`~/Pictures/Legend of Legaia` on most Linux desktops,
`Pictures\Legend of Legaia` on Windows). The play page downloads it, and has a
*Screenshot* button under the picture for the same. The name
contains the scene and the time, such as `legaia-town01-1762750000.png`.

### Quit

On the field, in a battle or on the title, press `Esc` twice within three
seconds. The first press shows *Press Esc again to quit*, and whether the game
is [kept for the next time](launcher.md#continuing-where-you-quit). The window's
close button and `Alt`+`F4` also ask first.

To return to the launcher instead, press `Esc` and then `Backspace`, or use
*Back to launcher* on the `F12` Tools page. Inside a menu, `Esc` goes back, as
Circle does.

<a id="6-saves-and-config-live-next-to-you"></a>

## Saving and loading

You save as in the original, at save points and on the world map, to a memory
card. Choose *Continue* on the title screen to load, or pick a save on the
launcher's *Recent* page to go straight into it.

The card is an ordinary card file that emulators can read. The port also has a
quick save, a second slot for another emulator's card, and session files that
move a running game between the desktop and the browser.

### Quick save and quick load

`Page Up` saves the game to one quick-save slot (*Quick save: Rim Elm*).
`Page Down` loads it from the field, the world map or the title screen (*Quick
load: Rim Elm (saved 3 min ago)*). The next quick save replaces the last one,
so use the game's own Save for anything you want to keep. The play page also has
buttons for both under the picture.

- Neither works during a fight, a movie, an open menu or an online room.
  You also cannot quick-save during a cutscene or a talk, because the slot
  does not record how far the scene has played.
- Quick saves are off in an ironman run and with *No enhancements* /
  `--retail`.
- The slot is `quicksave.lgsf` in the saves folder, or *Quick save* in the
  play page's save list. It is an ordinary session file, so each version can
  load the other's.
- The launcher's Recent page lists it first (*Quick save Rim Elm 5 min ago*).

<a id="memory-cards-from-other-emulators"></a>

### Use a memory card from an emulator

The save screen has two card slots. Slot 1 is the game's own card. Slot 2
takes a card from another emulator, and the game loads from it and saves to
it.

- **In the launcher:** drop the card on the window, or right-click *Saves
  folder* (`Shift`+`Enter`, or Triangle on a controller). The launcher says
  how many Legend of Legaia saves the card has, and remembers it. Right-click
  again to switch to another recent card, or after the last one to choose a
  file. `Delete` on the button removes the card.
- **During the game:** drop the card on the game window, or use the *Memory
  card 2* row on the `F12` Tools page. The row goes through the cards the
  launcher remembers and the card files in the saves folder. Cross inserts
  one, and *No card* removes it. The change lasts until you quit.
- *Memory card 1* on the same page does this for slot 1, and *Own card*
  returns the game's own card.

Accepted files are `.mcr`, `.mcd`, `.srm`, DexDrive `.gme`, VGS `.vgs`, and
single saves as `.mcs`, Action Replay `.psx` or raw. The [save
editor](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/save-editor.html)
can change the values on a card, and can convert a signed PSP / Vita `.vmp` or
PS3 `.psv` into a card the launcher reads.

<a id="session-files"></a>

### Move a game between the desktop and the browser

A session file (`.lgsf`) contains the game as it is at that moment, and both
versions can load it. You cannot load one during a fight, a movie, an open
menu or an online room.

|  | Make one | Load one |
|---|---|---|
| Desktop | *Export session* on the `F12` Tools page writes `session_<scene>_NNN.lgsf` to the saves folder | Drop it on the game window, on the title screen or in the field |
| Play page | The export button | *Import save* |
| Terminal | - | `play-window --resume-save` |

### Where your files are

In the launcher, press *Saves folder* to open the folder with your saves. In
the browser, everything is in the browser's storage. The rest of this section
is for making backups and for changing where the files go.

| Platform | Settings (`launcher.toml`, `window-placement.toml`) | Game data (keys, options, `saves/`) |
|---|---|---|
| Linux | `~/.config/legaia-engine` | `~/.local/share/legaia-engine` |
| Windows | `%APPDATA%\legaia-engine` | same folder |
| macOS | `~/Library/Application Support/legaia-engine` | same folder |

- `saves/memcard1.mcr`: The memory card in slot 1. It is created with your
  first save. If there is no card yet, the game imports any `slot_NN` save
  files it finds in the folder.
- `legaia-options.toml`: Options: the camera, movement mode, enhancements,
  window size and sound levels
  ([options](playing-and-viewing-options.md#options)).
- `legaia-input.toml`: Keys and controller buttons.
- `launcher.toml`: The chosen disc, the recent discs and cards
  (`recent_discs`, `card`, `recent_cards`), and the settings that take effect
  when the game starts.
- `window-placement.toml`: The position and size of the windows (`game_size`).

The game also keeps its compiled shaders in `legaia-engine/pipeline-cache`
under your cache folder (`~/.cache` on Linux, `%LOCALAPPDATA%` on Windows,
`~/Library/Caches` on macOS), so a start after the first loads faster. It takes
about 7 MB for each version of the game on an NVIDIA card; the files of versions
you no longer play are removed. You can delete this folder. The next start builds it
again.

#### Portable mode

To keep everything in the game's own folder, put an empty text file named
`portable.txt` beside *Legend of Legaia*, then start the game again. The
launcher, the game and Legaia Explorer then write only to a `portable-data`
folder there.

| In `portable-data` | Contents |
|---|---|
| `legaia-engine` | Settings, saves, keys, options, installed packs, patched discs, the game's log |
| `legaia-explorer` | Explorer's settings |
| `screenshots`, `exports` | Screenshots, and what Explorer exports with a controller |
| `cache` | Compiled shaders; safe to delete |

- Saves you already have stay where they are, and the launcher says where. To
  keep using them, copy the old `saves` folder into the folder that *Saves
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

A game started from a terminal uses the current folder instead, with or
without `portable.txt`. [Files of a terminal
run](playing-from-a-terminal.md#files-of-a-terminal-run) has the options and
the two environment variables that change the folders.

<a id="options"></a>
<a id="the-f12-panel"></a>
<a id="widescreen"></a>

## Changing the settings

Change the settings in the launcher before you play, or in the panel that
`F12` (Select + Start on a controller) opens during the game. The play page
has the same settings below the picture, and shows them over it with `?` or
Select + Start.

- [Look and feel, and
  Picture](playing-and-viewing-options.md#look-and-feel-and-picture): one
  setting for the original or the enhanced game.
- [Every option, by
  group](playing-and-viewing-options.md#every-option-by-group), with its
  default.
- [What No enhancements
  changes](playing-and-viewing-options.md#what-no-enhancements-changes),
  [widescreen](playing-and-viewing-options.md#widescreen), [window
  size](playing-and-viewing-options.md#window-size-and-scaling) and [the
  saved-chain Arts
  list](playing-and-viewing-options.md#the-saved-chain-arts-list).
- [The F12 panel](playing-and-viewing-options.md#the-f12-panel), with its
  Settings, Cheats, Scenes, Tools and Keys pages.

<a id="the-new-game-rules"></a>

## New Game rules

NEW GAME first opens a rules screen, where you can make the run easier, harder
or random. Every rule starts at the original game's value, unless you set
another in the launcher, and the cursor starts on *Begin*, so press confirm to
play the original rules.

![The New Game rules screen on its Party tab, between the Run, Difficulty, Start, NG+ and Random tabs: Seru catch rate Each Seru's, Catch scale x1 with arrows either side, Magic growth x1, Accessories 3, Spirit AP 32, AP from damage 100, Arts power x1; under them the help Multiplies each Seru's own chance. No effect when a catch rate is set. Original: x1, and Original rules over the key line](../../site/img/guides/newgame-rules.jpg)

- L1 / R1 switch tabs.
- Up / Down choose a rule and Left / Right change it. Hold to go faster.
- Square resets the tab to the original game.
- Start begins the game. If you changed any rule, the game lists the changes
  and asks first. If you were pressing a button quickly on the title, pause
  for a moment first: such presses do not begin the game.
- Circle returns to the title.

The screen shows these on your own keys or controller, and describes the
selected rule. On the play page you can also tap or click.

The rules apply to the whole run and are stored in its saves. EXP, gold, enemy
strength and attacks, smarter monsters, Spirit AP, AP from damage and the Seru
catch rate can be changed while you play, in the rows of the same names on the
`F12` panel's Settings page or under the play page's [*Battle
tuning*](playing-and-viewing-options.md#every-option-by-group). The others stay
as they are for the run. With *No enhancements* on, NEW GAME skips this screen.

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
| Seru catch rate | One flat chance that a killing blow absorbs a Seru | 0 to 100% | each Seru's own, 1 to 80% |
| Catch scale | Multiplies each Seru's own chance; unused with a flat one | x0 to x5 | x1 |
| Magic growth | How fast Seru magic levels up from casting it | x0.1 to x10 | x1 |
| Accessories | How many accessories each character can wear | 0 to 5 | 3 |
| Spirit AP | AP a Spirit turn gives; below 0 it drains | -100 to 100 | 32 |
| AP from damage | AP gained for losing a full HP bar; below 0 it drains | -200 to 200 | 100 |
| Arts power | The damage of the party's Tactical Arts | x0.1 to x5 | x1 |

- A spell still gains at most one level per cast at any *Magic growth* setting.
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
<a id="starting-in-a-scene-or-a-battle"></a>

## Going straight to a place, a battle or a cheat

Press `F12` during the game. The panel's [Scenes
page](playing-and-viewing-options.md#scenes) takes you to any place in the
game, its [Cheats page](playing-and-viewing-options.md#cheats) changes the
party, and its Tools page starts battles and minigames. The play page has a
scene picker above the picture and **Cheats** and Battle tools panels below
it.

### Party and story in a chosen scene

If no save is loaded, you start with Vahn, Noa and Gala at level 1, each with
the weakest equipment they can wear. A real New Game starts with Vahn alone.

- If the story opens the scene with a cutscene, the cutscene plays, unless
  your game is already past that point. The story flags that the choice sets
  are cleared when you choose another scene.
- Choosing any scene after Rim Elm also sets the story flags for leaving the
  village, so in Rim Elm the Genesis Tree is revived and the south gate is
  open. This does not apply to the opening, Rim Elm before the Mist, and the
  village under attack.
- Some scenes exist only for a cutscene. Zora's Floating Castle in its second
  form (`taiku2`) plays the throne-room scene with Songi and Zora and then
  goes to the world map. Its other rooms are only bare floors on the disc. To
  explore the castle, choose `taiku` ([details](../subsystems/engine.md)).

Scenes that open with a cutscene include the welcome in Garmel, the Rogue's
Tower entrance, the arrival in Noaru, thawed or frozen Buma, the Bio Castle's
last room, one of the Uru Mais dreams, Noa's dream (which makes Noa the
leader) and the second Ra-Seru scene.

<a id="getting-into-a-battle-on-purpose"></a>
<a id="starting-a-battle"></a>

### Start a battle

*Start a battle here*, on the `F12` Tools page and the play page, starts a
battle from the current scene. To choose a particular fight or party, [start
it from a terminal](playing-from-a-terminal.md#starting-a-battle).

### Cheats

| Cheat | What it does |
|---|---|
| Level | Sets each present member's level, with the stats that level brings |
| Restore | Refills HP and MP and revives, also during a battle |
| Max AP (`F6`) | Fills the AP (Spirit) gauge to 100; in battle the Spirit / Super Art command opens at once |
| Grant Seru | Teaches the 21 Seru and the member's own Ra-Seru, at the spell level you choose (1-9). Vahn also gets the Sim-Seru and Evil Seru summons, as in the original |
| Learn all arts | Teaches every art in the member's list, Hyper and Miracle Arts included |
| Max items | Sets every item you hold and every usable consumable to 99. Key items and equipment do not change, so the story is not affected |
| No encounters (`F7`) | Turns random battles off; story and boss fights still happen |
| Walk through walls | Walls, people and props no longer stop you; a door you walk into still opens |
| Unlock all Travel maps | With an expansion pack, the Journal's *Travel* page lists every map of the pack |
| Gold, Coins | Sets the party's gold or casino coins, up to 9,999,999 |
| Fishing points | Sets the points you spend at the fishing prize counters. It starts on 999,999, the most the game holds |
| Item | Adds an item, up to 99 of each. Does nothing if the bag is full |
| Codes | Takes GameShark lines or a Mednafen `.cht` file. On the play page, paste them into **Codes** |

- Raising the level gives each member the experience for it, so their stats
  grow as in the original. Current HP and MP do not change, so use *Restore*
  to fill them. Lowering the level rebuilds the character from their New Game
  stats, and the effect of stat-up items is lost.
- Codes work on the parts of the original game's memory that the engine has an
  equivalent for. Others are reported as unmapped.
- Each cheat also has a [start-up
  option](playing-from-a-terminal.md#cheat-options).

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

Coins, points, records and prizes from a game started this way are yours, as
if you had walked in, and the next save holds them. The story does not notice
the visit.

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
| Circle or L2 | Back to the shore, also from the screen after a catch |

Your points stay with the game when you leave. Prizes become available under
the same conditions as in the original. The score plates, gauges, banners and
captions are drawn from the data on your disc.

## Playing online

Several players can walk around the same town, chat, and play poker, Grid
Duel, golf, a race or prop hunt together. One player hosts with the desktop
version, and the others join from the desktop or the browser. To begin, press
`Tab` in the game, or **Play online** in the launcher. On the play page, open
**Online**.

[Playing online](playing-online.md) has the steps, and describes [hosting and
joining](playing-online.md#hosting-and-joining), [the room
screen](playing-online.md#the-room-screen), [party
nights](playing-online.md#party-night) and [what players need and
share](playing-online.md#requirements-and-limits).

<a id="11-playing-an-expansion-pack"></a>
<a id="expansion-packs"></a>

## Playing with an expansion pack

An expansion pack adds maps, quests, fights, challenges, trading cards and
game modes made for the port. It plays with your own disc and contains no data
from it. One pack comes with every release.

1. On the desktop, press *Mods* in the launcher, select the pack and press
   `Enter` to turn it on. In the browser, load your disc, open the *Mods*
   panel above the picture and press *Enable*.
2. Press *Play*, or *Back to title* on the play page, and start or continue a
   game.

[Playing an expansion
pack](https://andrewaltimit.github.io/legend-of-legaia-re/guides/playing-expansion-packs.html)
has the steps with pictures, and [the sample
pack](https://andrewaltimit.github.io/legend-of-legaia-re/guides/sample-pack.html)
says where its entrance is. To change a pack while it runs, see [packs from a
terminal](playing-from-a-terminal.md#expansion-packs-and-online-rooms).

<a id="5-what-you-hear"></a>

## Sound

The volume settings are under [Sound](playing-and-viewing-options.md#sound) in
the options, and `F2` mutes everything. *Master volume* starts at 25%.

All music, sound effects and voices come from your disc. The music is played
through an emulation of the PlayStation's sound chip, with each scene's own
instruments, and sound effects share the chip's voices with it, as on the
console. Walking makes no sound in the original either. The port adds two
sounds, both in Baka Fighter on the Minigames page: the start of a round and
losing the match. The page marks them `site`.

<a id="0-the-launcher"></a>
<a id="the-launcher"></a>
<a id="playing"></a>
<a id="accepted-discs"></a>
<a id="troubleshooting"></a>
<a id="1-boot-the-engine"></a>
<a id="starting-from-a-terminal"></a>
<a id="debug-options"></a>
<a id="3-play-the-fmvs"></a>
<a id="playing-the-movies"></a>
<a id="7-record-and-replay-a-session"></a>
<a id="8-browse-assets-interactively"></a>
<a id="9-read-the-games-scripts"></a>
<a id="10-run-the-browser-version-locally"></a>

## More about playing

| Page | What it covers |
|---|---|
| [The launcher](launcher.md) | [Choosing the disc](launcher.md#choosing-the-disc), [accepted discs](launcher.md#accepted-discs), [its keys](launcher.md#keys-and-buttons-in-the-launcher), [the file finder](launcher.md#the-file-finder), [recent discs and saves](launcher.md#recent-discs-saves-and-cards), [what Play does](launcher.md#starting-the-game), [window size](launcher.md#window-position-and-size) |
| [Options and the F12 panel](playing-and-viewing-options.md) | Every setting with its default |
| [Troubleshooting](troubleshooting.md) | [A refused disc](troubleshooting.md#the-launcher-refuses-my-disc), [no battles](troubleshooting.md#no-battles-start), [no sound](troubleshooting.md#there-is-no-sound), [keys](troubleshooting.md#a-key-does-nothing) and [controllers](troubleshooting.md#the-controllers-buttons-are-wrong-in-the-browser), [crashes](troubleshooting.md#the-game-stopped-with-an-error-or-crashed), [a launcher that does not open](troubleshooting.md#the-launcher-does-not-open) |
| [Playing from a terminal](playing-from-a-terminal.md) | [The programs](playing-from-a-terminal.md#where-the-programs-are), [debug options](playing-from-a-terminal.md#debug-options), [recording](playing-from-a-terminal.md#recording-and-replaying), [movies](playing-from-a-terminal.md#playing-the-movies), [the asset viewer](playing-from-a-terminal.md#browsing-assets-with-asset-viewer), [the game's scripts](playing-from-a-terminal.md#reading-the-games-scripts), [a local browser build](playing-from-a-terminal.md#running-the-browser-version-locally) |
| [Player FAQ](https://andrewaltimit.github.io/legend-of-legaia-re/guides/faq.html) | Short answers to common questions |
| [Desktop apps](https://andrewaltimit.github.io/legend-of-legaia-re/guides/desktop-apps.html) | Downloading, and the first start on each system |

# Options and the F12 panel

Every setting of the port, with what it changes and its default, and the panel
that `F12` opens during the game. [Playing the game](playing-and-viewing.md)
covers starting the game, the controls and saving.

## Options

You can change the options in the launcher, on the [`F12`
panel](#the-f12-panel) during the game, and below the picture on the play
page. The two settings at the top of the list change many others at once, so
start with those.

### Look and feel, and Picture

*Look and feel* covers how the game looks and plays: the aspect and UI layout,
the graphics, lighting and camera, and the gameplay options. It does not
change the window size, the resolution, the menu colours or the sound levels.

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
| Pixel-exact scaling | Keep the picture at a whole multiple of 320x240, with black around it: 960 lines on a 1080p screen. Off: the picture reaches the edges. | off | - |
| Aspect | Widescreen: more of the world at the sides. Match window fills the window; a fixed shape may leave side bars. | Match window | - |
| Resolution | Pixels the picture is drawn with: the window's size, or the PlayStation's 240 lines (Native) and whole steps of it. | Window | - |
| Automatic quality | Where the picture runs slow for a while, turn the heaviest effects off until you close the game. Your settings stay as they are. | on | - |
| Low latency | Show a button press one screen refresh sooner. Auto does so while the computer has time to spare and stops before the picture stutters; On always does; Off never does. | Auto; Off on Android | - |
| Frame rate limit | The most frames drawn each second: the display's own rate, 120 or 60. A lower limit saves power and fan noise. The game's speed does not change. | Display | - |
| UI layout | The HUD, menus and boxes in widescreen: kept 4:3, moved out to the edges, or moved and drawn larger. | Wide Large | - |
| UI layout file | Your own layout (a `.toml` file) in place of Wide and Wide Large. `Enter` chooses the file and Left goes back to the built-in layouts. | none | - |
| Pillarbox cutscenes | Play scripted scenes at 4:3 with black bars while the rest of the game stays widened. The bars ease in as a scene starts and out after. | off | - |
| Menu colours | The colours of the launcher, the game's settings and Legaia Explorer: System (follow your desktop), Light or Dark. | System | - |

*Low latency* and *Frame rate limit* change when a frame is drawn, not how it
looks, so they also apply with *No enhancements*. For one session,
`--low-latency` takes `auto`, `on` or `off`, and `--frame-limit` takes
`display`, `120` or `60`. A limit above the display's rate has no effect.

[Window size and scaling](#window-size-and-scaling), [widescreen](#widescreen)
and [menu colours](#menu-colours) have more detail below. On Android a *Touch
controls* section also appears, described in the [Android guide](android.md).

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

*Upscale quality* is grey and has no effect while temporal AA is off. Temporal AA,
anti-aliasing and the texture filter have no effect with the PlayStation pixel
look. The choices for *Upscale quality*, with the share of each side the 3D
is drawn at, are Native (Native (DLAA) in a DLSS build; 100%), Quality (67%),
Balanced (58%), Performance (50%) and Ultra Performance (33%). Each step asks
less of the graphics card than the one before it. Temporal AA itself has a
cost, so Native asks more than temporal AA off.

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
| Walk in scenes | Your character walks when a story scene moves them. Off: they slide along in a standing pose, as in the original. | on | - | off = `--no-script-walk` |

#### Play

| Option | What it does | Default | In game | Flag |
|---|---|---|---|---|
| Free-angle movement | Walk at any angle. Off keeps the original eight directions. | on | `R` | - |
| Action movement | A faster, platformer-style walk in towns and dungeons: Square jumps (twice in the air), R2 dashes. Not in the original. | off | - | `--action-movement` |
| Instant controls | Your character reacts to a button on the frame you press it. Off reacts a frame later, as the original does. | on | - | off = `--no-instant-controls` |
| Skip loading pauses | Skips the black loading screens around menus, shops, doors and battles, where the original waits for the disc. | on | - | off = `--load-pauses` |
| [Cast speed controls](playing-and-viewing.md#speed-up-or-skip-a-long-spell) | During a magic cast, Cross doubles its speed and Triangle skips to the hit and then to the next turn. Damage and results are the same. | on | Cross / Triangle during a cast | - |
| Smarter monsters | Monsters aim single-target attacks at your weakest party member, not at random. Harder than the original. | off | - | `--smart-monsters` |
| Saved-chain Arts list | In battle, Arts opens a list of your saved combos to pick from, instead of entering each press ([below](#the-saved-chain-arts-list)). | off | - | `--arts-saved-list` |
| Heal numbers | Show the amount, in green, over a character healed in battle. The original only counts the HP figure up. | off | - | on = `--heal-numerals` |
| Reduce flashing | Softens fast-flashing light effects (a photosensitivity guard). Off shows them exactly as the original does. | on | - | - |
| Pause when not focused | Pause the game and its music while you are in another window (on the play page: another window or tab). Off keeps it running, for streaming. | off | - | - |
| Controller buttons | Whose buttons the hints show. *Automatic* shows your controller's own when the game is sure which one it is, and PlayStation buttons when it is not. | Automatic | - | - |
| Stick dead zone | How far a controller's stick moves before it walks or moves a cursor, 20% to 80%. Raise it if a worn stick drifts. Lower it to react to a lighter push. | 50% | - | - |

[Smooth
actors](../subsystems/field-locomotion.md#smooth-field-actors-enhancement)
describes how *Smooth motion* works. On the play page, *Smooth motion*,
*Instant controls* and *Skip loading pauses* are under *Gameplay tweaks*, and
*Controller buttons* and the stick dead zone are in the *Controls* card.

#### Gameplay tweaks

| Option | What it does | Default | Flag |
|---|---|---|---|
| Shiny Seru | Now and then a Seru appears shiny: stronger, and its magic hits harder once caught. Not in the original. | on | off = `--no-shiny-seru` |
| Run-away EXP | Running away from a battle still earns a little experience. The original gives nothing for fleeing. | off | `--flee-exp` |
| Bonus equipment drops | Now and then a won battle also gives a random piece of equipment, on top of the normal drop. | off | `--equipment-drops` |
| Save anywhere | The pause menu's Save works everywhere, not only on the world map and at save points as in the original. | off | `--save-anywhere` |
| Fortress battles fix | Fixes a bug where Jette's Fortress has no battles and its Door of Light does not work, if you escaped the Floating Castle with under a minute left. | on | off = `--no-fortress-encounter-fix` |
| Tetsu spar order fix | Sparring with Tetsu before Mei measures you still counts, so the hunters come home. In the original the game cannot go on. | on | off = `--no-tetsu-spar-fix` |
| Enemy items aim at enemies | The Point Card and Lippian Flute aim only at monsters. In the original one button press can aim them at your own party. | on | off = `--no-enemy-item-cursor-fix` |
| Boss casts respect jewels | Elemental jewels and guards protect against the bosses' signature attacks too, which the original lets through. | off | `--jewel-fix` |
| Battle freeze guard | Stops a rare original bug where a battle freezes with the camera circling forever after a party member's HP gauge stops counting. | on | off = `--no-hp-readout-guard` |
| Stoned foes keep their size | After Iota's attack, a monster turned to stone returns to full size. The original leaves it shrunk very thin. | on | off = `--no-stone-scale-fix` |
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

Smarter monsters and the rows of *Battle tuning* belong to a game once it has
begun. In the launcher and on the title screen they are what a new game starts
with, and the New Game rules screen opens on them. While you play, the same
rows show the values of your game: change one and only this game changes, and
its saves keep the value. If you started on a difficulty such as Hard, the
change makes it *Custom*. The flags are starting values too, so they do not
change a game you load.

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
| Backing out of the Save or Load screen | Black for almost two seconds; a button press cuts it short | At once |
| A door | Black for three to four seconds while the next scene loads, longer when the music changes | Enters the next scene at once |
| The way into a battle | Black for two to three seconds after the screen breaks up, with the battle music playing | At once |
| The way back from a battle | Black for five to seven seconds | At once |
| The start of a Muscle Dome round | Black for two to three seconds after the round card | At once |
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

![](../../site/img/widescreen-wipe.jpg)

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
  PlayStation pixel look always uses 240 lines. In the browser, *Window* is the
  number of lines the picture covers on your screen, from 720 to 2160; a phone
  or tablet stays at 720.
- *Pillarbox cutscenes* (`--pillarbox-cutscenes`) plays scripted scenes at
  4:3. It is off by default.
- The play page takes these from its address for one visit: `?aspect=16:9`
  (`4:3`, `16:10`, `21:9`, `window`), `?render-scale=native` (`window`, `2x`,
  `3x`, `4x`) and `?ui-layout=wide` (`original`, `wide-large`).

#### Screens that stay 4:3

- The logos, the title, the New Game rules and the movies are 4:3 pictures, so
  they have black at the sides.
- A few rooms end just past the edge of the original picture, so the sides show darkness
  beyond them.
- The special openings of a few battles (a curtain, a swirl and two particle
  bursts) play in the middle with black beside them. The usual shatter covers
  the whole picture, and so do fades, tints and fog.
- If the window is narrower than a fixed shape, the desktop version cuts the
  picture at the window's edges, and the browser shows it smaller with bars.

### Window size and scaling

*Window size* is a multiple of the PlayStation's 240 lines
(`--window-scale 2..6`). The default is 3, which is 720 lines; the launcher's
first start on a 1440p or 4K screen that the desktop leaves at 100% picks 4 or
6, so the game does not open as a small window there. The width follows
*Aspect*: 960x720 at 4:3, 1280x720 at 16:9, and with *Match window* the shape
of your screen, between 4:3 and 21:9.

The picture reaches the edges of the window or the screen at every size. The
only black bars are the ones the shape needs: 4:3 on a wide screen has black
at the sides, and *Match window* has none on a screen between 4:3 and 32:9.

*Pixel-exact scaling* keeps the picture at a whole multiple of 320x240 instead, with black
around it, so that every pixel of the original is the same size. On a 1080p
screen that is 960 lines, with 60 black lines above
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
- A small blue dot marks an option you changed. The help box shows its default
  (*Default: On (Delete). Original: Off.*).
- A green value is something the original does not have. The help box gives
  the original's value (*Not as in the original game (Off).*).
- A dim value is the same as in the original.
- A blue value belongs to an option that has no equivalent in the original, such
  as the window size, menu colours and time of day.
- A faint row has no effect with the current settings, and its help says why.
  You can still change its value.

### Where options are stored

The game's own options are in `legaia-options.toml`, which the launcher and
the game both change. Others are in `launcher.toml`, and the launcher passes
each one to the game as a flag when it starts:

- `legaia-options.toml`: all of Window (the size is `window_scale` and
  Pixel-exact scaling is `integer_scale`), Lighting and Sound; Graphics except
  *PlayStation pixel look*; *Camera distance*, *See-through walls*, *Walk in scenes*,
  *Free-angle movement*, *Cast speed controls*, *Reduce flashing*, *Pause when
  not focused*, *Controller buttons*, *Stick dead zone*, the two culling options and *PAL speed (50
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

![The F12 panel over a dimmed town on its Settings page: the Start here section, 1 of 5, with Look and feel focused on Enhanced, then picture, fullscreen with its key F11, pixel-exact scaling, aspect, resolution, automatic quality, UI layout, UI layout file, pillarbox cutscenes, menu colours and the PlayStation pixel look, and the focused row's help and the controls line below](../../site/img/desktop/port-settings.jpg)

This page has every launcher option except *Window size*, in the same order.
Changes apply at once and are stored for the next time.

- Left and Right change the value. `Delete` (Square) resets it, and
  `Shift`+`Delete` resets its section.
- `Page Up` and `Page Down` (L2 and R2) go to the previous and next section.
  The heading names the section (*Settings 1/5: Battle tuning*).
- The page opens on *Look and feel*. Press Right once for the original game,
  and again for your own settings.
- *All options back to default*, the last row, resets every option when you
  press it twice. Keys, saves and the disc are not changed.

![The same F12 Settings page in the light palette: dark lettering on a near-white plate over the town, the key names in blue, the values that depart from the original game in green and the controls line in blue](../../site/img/desktop/port-settings-light.jpg)

### Cheats

Choose a [cheat](playing-and-viewing.md#cheats), set its level, amount or item
with Left and Right, and press Cross or `Enter`. The result appears below the
list.

### Scenes

This page lists every town, field and world map, starting at the scene you are
in (*(here)*). The maps of an expansion pack come first, as *Pack maps*. Left
and Right move by a page. Cross or `Enter` goes to the scene with your party
and items ([what happens
there](playing-and-viewing.md#going-straight-to-a-place-a-battle-or-a-cheat)).
You cannot change scene from the title, the pause menu, a fight, a movie or a
minigame.

### Tools

![The F12 panel over a dimmed town on its Tools page: the developer menu focused, then the diagnostics, debug camera, auto-battle, original battle speed, the emulator timing of cutscene and battle voices, overworld markers and effect outlines switches, the party, battle music, teach-a-spell and teach-to pickers and the story flag, with the focused row's help and the controls line below](../../site/img/desktop/port-tools.jpg)

- *Memory card 2* inserts a card from the launcher's recent cards or the saves
  folder into slot 2 ([memory
  cards](playing-and-viewing.md#use-a-memory-card-from-an-emulator)). *Memory
  card 1* does the same for slot 1, and *Own card* returns the game's own
  card.
- *Export session* writes the game to `session_<scene>_NNN.lgsf` in the saves
  folder, for the play page or `--resume-save` ([session
  files](playing-and-viewing.md#move-a-game-between-the-desktop-and-the-browser)).
- *Copy report* copies the version, system, scene, settings and the end of the
  log for a bug report. Without a clipboard it writes `legaia-report.txt` to
  the saves folder.
- *Back to title* returns to the title screen when you press it twice. It does
  not work during a fight, a movie, an open menu or an online room. *Back to
  launcher* leaves the game for the launcher, also on the second press. The
  first press says whether the game is [kept for the
  launcher](launcher.md#continuing-where-you-quit); if it is not, progress since
  your last save is lost.
- *Expansion pack* switches to another installed pack, or turns the pack off
  (*None*). It does not work before you start or continue a game, during a
  fight, a movie, an open menu or an online room, or while a scene is loading.
  To turn a pack off, or to switch to one that does not have the map you are
  on, leave the pack's maps first.
- *Start a battle here* starts a battle with the scene's first encounter
  formation (`--battle first`).
- *Fishing*, *Slot machine*, *Baka Fighter*, *Muscle Dome*, *Dance* and *Dance
  how-to* start the minigames. *Game modes* and *Trading cards* open the
  port's own.
- *Party*, *Battle music*, *Teach a spell* (to the member on *Teach to*),
  *Story flag* and *Effect outlines* are for testing ([debug
  options](playing-from-a-terminal.md#debug-options)).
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
| Original battle speed | On: battles advance once a battle frame, as the original does. Off: once a display frame. | `LEGAIA_BATTLE_FRAME_CADENCE` |
| Cutscene voices: emulator timing | On: voiced cutscenes use the CD timing of the PCSX-Redux emulator, which was used to record the original. Off: a console's timing. | - |
| Battle voices: emulator timing | On: voiced battle lines use the CD timing of the PCSX-Redux emulator, which was used to record the original. Off: a console's timing. | - |
| Overworld markers | A marker over each place on the world map. Not in the original game. | - |

### Keys

![The F12 panel over a dimmed town on its Keys page: every toggle key with its current state and PrtSc for a screenshot, with the states the original game does not have in green, then the pad key bindings, the mouse controls and a last line reading Rebind pad keys: Options, Key Config](../../site/img/desktop/port-help.jpg)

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

## See also

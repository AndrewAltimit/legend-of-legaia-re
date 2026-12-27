# Menu, movie and minigame states

Part of the [retail comparison corpus](../retail-compare.md): how captures of menus, movies and
minigames are seeded and scored.

## Menu states

A menu-class capture (mode `0x17`) has its screen's id in the menu overlay's sub-screen
word `DAT_801E46A4`
([save-screen](../../subsystems/save-screen.md#sub-screen-function-pointer-table)).
The pause menu's screens are the targets of the root rows: Items `0x05`, Magic `0x0E`, Equip
`0x12` (its character picker), Status `0x15`, Options `0x17`, Load `0x18`, Save `0x19`, plus
Equip's slot browse `0x13` and candidate list `0x14`.

The field seed runs (card-load resume, seat, settle), and the pause menu is then driven through
its own pad path: `Start`, `Down` onto the row, `Cross`. One more `Cross` goes past the character
picker to `0x13`, and `0x14` needs a `Down` past Best Equipment and a `Cross` into the first
slot's candidates. There is one press every `MENU_PRESS_GAP` ticks (fourteen, because a
screen change ignores the pad for thirteen,
[`field-menu/submenus.md`](../../subsystems/field-menu/submenus.md#the-window-slide-input-lock)).
The headless side presses them into `BootSession`'s menu, and the image side passes the
same presses to `play-window` as a `--pad-script` after the card-load resume.

### Channels

The `menu` channel is 1 when the engine's menu is on the same sub-screen (`0x01` on the
root list,
the open row's id otherwise; the engine's Equip screen counts as `0x12` in its character
picker,
`0x13` on its slot list and `0x14` on its candidates). `mode` requires the engine in `Menu`. The
field channels keep their meaning, because the menu opens over the seeded field.

### Title and boot screens

A capture with the sub-screen word clear belongs to the title or boot. Its screen is the title
overlay's sub-mode word `0x801F0204`
([`engine-title::title_overlay`](../../../crates/engine-title/src/title_overlay.rs)). The child
boots its own front end (`--boot-ui`), the first presses of `TITLE_CONTINUE_PRESSES` bring
it there (`title_screen_drive`), and only the image channel is scored.

| Sub-mode | Screen | Captured at |
|---|---|---|
| `0x10` | the live title menu, row counter `_DAT_8007B820` | tick `750` on NEW GAME, `810` on CONTINUE |
| `0x14` | the `SLOT 1` / `SLOT 2` pill row that CONTINUE opens | tick `890` |
| `0x15` | a committed pill (the card read) | commits at tick `940`, captured the card screen's own frame count since the commit (`_DAT_801EF124`) later |
| `0x0B` | the Continue grid | [card screens](#card-screens) |
| any other | for example the launch fade `0x16` of a card-boot capture | not seeded: kept with a `menu not seedable:` reason and counted as a classified limit |

- If a scenario has a `memory_card`, the card is mounted even on screens that show no card
  contents. The port's title greys CONTINUE when no card has a save (a port guard that
  retail does not have), so selecting CONTINUE needs one.
- For `0x15` the drive takes the committed port from `_DAT_8007B834`, with the scenario's
  card in
  port 2 (`--card`) when the capture committed `SLOT 2`. The engine runs retail's card check
  ([save-screen](../../subsystems/save-screen.md#the-card-check-under-now-checking)), so a capture
  taken during the check (`load_slot2_grid`, the check's 235th frame) shows the grid of `USED`
  cells and the empty panel under the dialog.

### Screens opened by a script

The casino prize exchange (`0x20`) has no root row. The seed arms it as the counter's op
`49 07 00` does (`LEGAIA_SEAT_PRIZE`, `World::try_arm_prize_exchange`) instead of driving the pad.

A gold shop's screens (`0x1A..=0x1F`) are armed the same way, from the op `49 00` record at
the state's entry-context pointer `_DAT_8007B450` (`LEGAIA_SEAT_SHOP`,
`World::try_arm_field_shop`), and the press path past the root
window follows the sub-screen id: a state saved on a buy list's first row replays.

### Past a row's confirm

The press path reads the rest from the state:

| Screens | What the path does |
|---|---|
| `0x06`, `0x07` | presses through the Items command window |
| `0x0F` | presses past the Magic caster picker |
| the apply screens `0x09..=0x0D`, a quantity `0x1D` | walks the list to the row that the state confirmed (`_DAT_8007BB88`: a bag slot, a spell id, a stock item id) |
| `0x10`, `0x11` | finds the spell in the caster's learned list |
| `0x15` | the party cursor `DAT_801E46C4` gives the number of Downs, the page cursor `DAT_801E46C0` the Rights, and the step word `DAT_801E46AC` whether the page's list is open |

### Camera of a pause menu

A pause-menu capture still has the field's camera words (`0x8007B790`, `0x800840B8..`, the
focus pair) but not the follow ease's staging descriptor `0x801F3580`. The menu overlay
loads over the field
overlay's window (`0x801CE000` up to `0x801F3xxx` differ between a walk state and a menu opened
from it), and the descriptor is zero. The ease runs only on a frame in which the player
moved,
so a menu opened mid-ease stays at that ease's pose, and its own RAM has only the live pose
to score against.

The target pose is the descriptor of the capture that the menu was opened from. A scenario
gives that capture as its `staging_source`. The corpus takes the source's descriptor as the
menu state's
staging pose when the source has the same live pose and player position
(`RetailObs::seat_source_staging`; the report's `staging_source` detail says which).

Example: the six `menu_*_kor_retail` captures open the menu over `kor_field_route_walk`'s frozen
ease. Retail's live yaw is `1702` and eye Y `681` on both; the walk state's descriptor has yaw
`1605` and eye Y `768`, and the engine computes the same values
([below](divergence-arrival.md#the-staging-descriptor)). They score `camera` `1.000`
against it, and `.949` against the live pose alone.

### Map display

The map display (game mode `0x0D`) is classed as a menu: a settled overworld field, then `L1`. It
scores no `camera`, because the survey camera is set up on the frame and not on the follow
camera's globals that the channel reads.

### Card screens

A Load or Save screen on its grid shows a memory card, so it is seeded only if its scenario
gives the card that it was captured with (`memory_card`, a file under
`saves/library/cards/`). The
sub-mode word `0x801F0204` shows whether the grid is up (`0x0B`; on the pill row it is
`0x14`,
[save-screen](../../subsystems/save-screen.md#loadsave-dispatch-fun_801dd35c)). Both sides mount a
copy of the card in port 1, the `SLOT 1` pill: the headless session's save rack is built from it,
and the image child gets it as `memcard1.mcr` in a scratch `--save-dir`.

- **Pause-menu grid** (sub-screen `0x18` / `0x19`). The pause-menu drive presses `Cross`
  once more on the pill row and waits for the card read to finish
  (`CARD_READ_SETTLE_TICKS`). Retail's save-allow word
  `_DAT_8007B6A8` is copied to the engine's scene bit (`LEGAIA_SEAT_SAVE_ALLOWED` for the child),
  so a state captured with it set (an overworld, or a probe's named `ram_poked`) opens the
  Save row as retail did.
- **Title Continue grid** (sub-screen clear). There is no field to seed. The child boots its own
  front end (`--boot-ui`) and is driven to the grid by a fixed pad script
  (`TITLE_CONTINUE_PRESSES`, captured at `TITLE_CONTINUE_CAPTURE_TICK`). The state scores the
  image channels only.

Both add `card_panel`: the fraction of pixels of the info panel (`CARD_INFO_PANEL`, `x 8..312`,
`y 128..224`) within `24` of retail's on every channel. It is a pixel test because the panel is 2D
and drawn 1:1: a numeral in the wrong colour or a glyph one row off changes it, and the `8
x 8` block test detects neither. Like `image`, it is not measured in a run without a
display. The
states are `load_grid_endgame_card` and `save_grid_endgame_card_conc`, both on the library card
`playthrough-endgame-7saves.mcr`.

Character lists show the present party (`DAT_80084594` over `0x80084598`,
`field_menu_dispatch::status_snapshots` and `EquipScreenModel::party_row`), not every roster
record. The New Game template seeds all four records, so a list of every record showed Noa,
Gala and Terra beside a Vahn still travelling alone. Each row's name is the record's own
`+0x2A7` display name
(`PartyState::roster_names`), so a save with a renamed hero shows that name, as retail does.

## Movie states

An STR movie (modes `0x1A` / `0x1B`) has nothing to seed, because the frame on screen comes
from the file and does not depend on the story. Only the image channel is scored, in
[`movie_run.rs`](../../../crates/parity/src/retail_compare/movie_run.rs).

- **Retail's frame** is read as 24-bit if the dispatch slot's `+0x04` colour flag is set to
  it.
- **The engine's frame** is the one given by the stream word `DAT_801CAD90`, decoded
  through
  `psx_mdec` and centred in the 240-line display. The word runs ahead of the displayed buffer by
  `3` frames at most; the best match is taken and listed in the detail. A tie on `within`
  goes to
  the smaller `mae`: on a low-detail fade every candidate scores `1.000`, and the earliest
  is one step of the fade brighter than retail's (`movie_mv2_t900_retail`).
- **The decoder.** A PCSX-Redux capture is decoded with that emulator's MDEC arithmetic
  (`psx_mdec::set_pcsx_arithmetic`: a fixed-point AAN transform, the pixel rounded once). Both
  movie stills then match it on every 24-bit byte.

[`autorun_movie_state.lua`](../../../scripts/pcsx-redux/autorun_movie_state.lua) makes these
states with op `4C E2`'s two stores.

## Minigame states

A minigame-class capture (mode `0x19`) identifies its minigame by the door warp's sub-id
`_DAT_8007BA34` (field-VM op `0x3E`, stored at `0x801E07B8`), and the scene label stays the
departure scene's. The seed loads the save there and takes the same warp
(`World::request_minigame_warp`). The image child does it through `play-window --key-script` (the
slot machine's `Ctrl+O`). The channels are `mode`, `scene`, `minigame` and `image`
(`retail_compare::minigame_run`).

The seed takes the warp at tick `20`, before the talk that `koin1`'s sign-up counter opens at tick
`31` on a player whom the save puts there. Retail's warp is the last op of the record that
put him there.

Only a phase that the warp itself reaches, or that a fixed pad script reaches without `rand()`, is
seeded. Animation clocks are taken back by the display lag (two passes), as for a field state.

### Slot machine

- **At rest** (reel state word `DAT_801D3C84 = 1`) on a door entry: the battle-return flag
  `_DAT_8007B8B8` is set, and the balance `DAT_801D4114` still equals the coin bank, from
  which the
  init `FUN_801CEC94` assigns it. A launch with the flag clear has the init's 70-coin dev
  balance. Any other balance means a machine that has been played. The generator starts
  from a constant, so the reels show retail's symbols without copying anything: the frame
  scores `1.000` (from
  `.922`) once the machine discards the init's four draws.
- **The cash-out picker and rules pages** (`0x32`, `0x35`, `0x36`) on a machine never played
  (balance still the bank's). Triangle opens the picker, Down goes to its cursor `DAT_801D4110`,
  row 2's Cross fades into the rules, and a Cross once faded in turns to the payout chart. The
  `minigame` channel adds the picker's row.

The slot machine runs in the 640-wide video mode (its init sets `0x280`). The PSX-mode child draws
the same display, `640 x 240`
([`renderer-port/native-target.md`](../../subsystems/renderer-port/native-target.md)), and
`exact`, `step` and `moved` compare the two displays pixel for pixel in their 15-bit words
(`Frame::from_vram_display_hires`, `Frame::from_engine_capture`,
`retail_compare_image::pixel_view`). A still's pixel count is `640 x 224` (`ImageScore::pixels`)
and its side-by-side PNG is three 640-wide panels. The block scores `within` and `mae` read the
pairs' means on the 320-wide frame and never feed the pixel channels or the register.

### Boot logos

The boot logo pass (`READ`, mode `0x11`: `publisher_logos`) runs the 640x480 interlaced display
(`FUN_8001DAF8(0x400)`). There is no world to seed. The child starts its own front end
(`--boot-ui`, `corpus_run::logos_run`) and is taken at `LOGOS_CAPTURE_TICK`, inside the SCEA
logo's hold, where every frame is the same picture. In PSX mode the child draws the pass on its
own `640 x 480` target ([`boot.md`](../../subsystems/boot.md#the-logo-sequencer)). The pixel
channels compare the whole display, `640 x 480` pixels, and the block channels read its top 448
rows halved to the 320x224 frame.

### Fishing

- **The venue's idle shore** (state word `DAT_801D926C = 0xC`). The venue loads its own block over
  the scene word, so the seed uses the departure scene that the mode-24 init backed up
  (`_DAT_8007BAC4`). State `0xB`, the fade in front of it, still shows what was there before:
  `minigame_fishing_retail_ready` shows the rod and water of an earlier cast and is not
  seeded. Two clocks are copied:
  - the pond's swell angle (`LEGAIA_DIAG_FISHING_SWELL`): `0x801D9118` less three passes' steps,
    the display lag's two and the one that `FUN_801D03B0` adds after it stores;
  - the shore party's idle clip cursors (`LEGAIA_DIAG_FISHING_PARTY`): each actor's `+0x68`, found
    by its clip, rate and facing, taken back by the lag at the step that its bound clip `+0x4C`
    gates.
- **The hub's screens**, identified by the hub menu's cursor `0x801D912C`. The seed replays
  the pad
  from the idle shore, on the headless session and as the image child's `--pad-script`; no
  `rand()` is involved. The `minigame` channel adds the screen and the cursor words.

| Screen | Hub row | Presses after Triangle, Down to the row and Cross |
|---|---|---|
| help pages `0x65` / `0x66` | 1 | a Cross to page 1 |
| tackle list `0x6E` | 2 | Down from the equipped lure `_DAT_80084450` to the cursor `0x801D90DC` |
| prize list, quantity picker, confirm `0x78..=0x7A` | 3 | Up from the entry row (`5`) to the cursor `0x801D90A8`; Cross and Right to the quantity `0x801D90B0`; Cross and Up to the confirm row `0x801D90B4` |

### Baka Fighter

- **The title card** (cabinet state `DAT_801DBF44 = 1`), sampled at the capture's card clock
  `DAT_801DBE94`, because the card's whole picture depends on that clock. On the state word alone
  the engine would show the fade-in.
- **The player select** (cabinet state `0x0B`): Start on the attract card, then Right to the
  capture's cursor `DAT_801DBF70` once the lineup takes the pad. The lineup's one `rand()`
  goes into a focus id that no fighter has, so the screen does not depend on it. The
  `minigame`
  channel adds the state and the cursor. Nothing counts the lineup's age except its idle clips, so
  the seed reads each fighter's clip cursor `+0x68` (found by its seat and idle clip,
  `baka_lineup`), and the replay takes its frame where its own lineup
  (`BakaFight::lineup_cursors_after`) is two passes short of them (four vsyncs, two idle frames).
  The whole cursor is compared, sixteenths included: half a frame off, the outlines and
  shading change without a shift of the whole figure and the stills score `.95`. With the
  whole cursor compared, they score `.9999` and up.

### Dance

- **The count-in** (`DAT_801D5334` in `3..=5`), sampled at the capture's banner counter
  `DAT_801D5158` or `GO!` accumulator `DAT_801D515C`, taken back two game frames. The accumulator
  moves `dt * 2` a frame (`0x801CFC08` / `0x801CFC5C`), twice the counter's step, and the
  drawing code doubles it again as the brightness `acc * 2`. When it was taken back by the
  counter's lag it was one frame short, and `GO!` was one step too dim on
  `minigame_dance_retail_go_out` and one step too bright on `_go_in`.
- **The play loop when the pad was never used** (`DAT_801D5334 = 0xA` with the human's
  score
  `DAT_801D53CC`, latch `DAT_801D548C` and miss counter `DAT_801D568C` all zero), run hands-off
  from the count-in to the capture's song timer `DAT_801D5820` less the display lag's game frames
  (`30` a frame). The [minigame film](../minigame-film.md) matches every rival and camera
  word of a hands-off song, so the seed reaches the capture's state. If the pad was used,
  the state is not seeded.

### Contest hub

The hub's first visit (arm byte `DAT_801D1A78` in `0..=5` or `0x15`) is sampled at the capture's
level `0x801D1A84` or hold `0x801D1A70`.

### Dance hall light show

The hall's light show animates palettes on a clock of game frames. The capture has the
lengths of those frames, and the engine's fixed tick does not reproduce them. Its base
palettes are the last paint of the field
the player walked in from
([dance](../../subsystems/minigame-dance.md#the-halls-palettes-are-the-fields-last-paint)). 
The image child of a dance state takes these copied values, and none of them changes the
game:

- `LEGAIA_SEAT_CELL_SOURCES`: the palettes the cyclers captured (`retail_cell_sources`, `+0xAC` inline under `0x11` texels wide, else the heap buffer `+0xA8`), written into the hall's VRAM ahead of the tree's first pass.
- `LEGAIA_SEAT_CLUT_FX`: each cycler's adds as the displayed frame painted them. The leader is
  walked back through its strobe loop, and each follower takes the leader's adds at the
  pass of its last copy (`dance_cell_displayed`). The floor's rows copy every other pass,
  so they are a run behind the walls' on some frames.
- `LEGAIA_SEAT_VRAM_RECTS`: the strip scroller's texels.

- `LEGAIA_SEAT_DANCE_PROPS`: the `+0x68` cursor of each animated prop's clip (the hall's beams,
  fixtures and curtain), taken back by the lag's passes (`HallProps::seat_passes_back`).

A still of the contest hub behind a leg takes `LEGAIA_SEAT_DOME_LEG=<turns>,<outcome>`: the child
decides the first leg as the capture's was once the hub is up, as the headless seed does. The
heading ramps `4` a vsync, so a level of `16` or less in RAM was not up yet two passes back, and the
frame is the hub's unlit first one (`minigame_muscle_dome_retail_interval`).

### Not seeded

- **A decided spin** (`minigame_slot_machine_retail_spin_decided`, state `4`): the reel stops and
  feature rolls depend on `rand()` after entry. The spin itself replays. From the at-rest state's
  generator and `rand` words and the recording's press train, the engine produces every one
  of the capture's words on its vsync ([slot
  machine](../../subsystems/minigame-slot-machine.md#engine-port)). Seeding the image would need
  those two words and the train in the image child, or the reel positions `DAT_801D3CC0..` and the
  stopped-reel count written over the engine machine's.
- **A phase that was played**: a Baka Fighter round (pad input and the AI's `rand()` picks), a
  cast's flight and bite rolls, the human's chart presses, the hub's legs.

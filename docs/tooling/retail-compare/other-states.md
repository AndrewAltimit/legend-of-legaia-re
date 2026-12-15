# Menu, movie and minigame states

Part of the [retail comparison corpus](../retail-compare.md): menu-class, STR movie and minigame captures.

## Menu states

A menu-class capture (mode `0x17`) names its screen in the menu overlay's
sub-screen word `DAT_801E46A4` ([save-screen](../../subsystems/save-screen.md#sub-screen-function-pointer-table)).
The pause menu's screens are the root rows' routes - Items `0x05`, Magic
`0x0E`, Equip `0x12`, Status `0x15`, Options `0x17`, Load `0x18`, Save
`0x19` - plus the Equip row's two later steps, the slot browse `0x13` and the
candidate list `0x14` (`0x12` itself is Equip's character picker). Those are
seeded: the field seed runs (card-load resume, seat, settle), then the pause
menu is driven through its own pad path - `Start`, `Down` onto the row,
`Cross`; one more `Cross` past the character picker for `0x13`, and for
`0x14` a `Down` past Best Equipment and a `Cross` into the first slot's
candidates, one edge every `MENU_PRESS_GAP` ticks (fourteen: a screen change holds the pad
for thirteen, [`field-menu/submenus.md`](../../subsystems/field-menu/submenus.md#the-window-slide-input-lock)). The headless side
presses them into `BootSession`'s menu; the image side hands the same edges to
`play-window` as a `--pad-script` after the card-load resume.

The `menu` channel is 1 when the engine's menu holds the same sub-screen
(`0x01` on the root list, the open row's id; the engine's Equip screen reads
as `0x12` in its character picker, `0x13` on its slot list and `0x14` on its
candidates). `mode` wants the engine in `Menu`; the field channels keep their
meaning, since the menu opens over the seated field.

A capture with the word clear is the title / boot family. Its screen is the
title overlay's sub-mode word `0x801F0204`
([`engine-title::title_overlay`](../../../crates/engine-title/src/title_overlay.rs)):
`0x10` the live title menu with its row counter `_DAT_8007B820`, `0x14` the
`SLOT 1` / `SLOT 2` pill row CONTINUE opens, `0x0B` the Continue grid
([below](#card-screens)). Those three are seeded the way the grid is - the
child boots its own front end (`--boot-ui`) and the first edges of
`TITLE_CONTINUE_PRESSES` drive it there (`title_screen_drive`: the menu on
NEW GAME at tick `750`, on CONTINUE at `810`, the pill row at `890`) - and
score the image channel only. A scenario that names a `memory_card` mounts it
even short of the grid: no card contents show there, but the port's title
greys CONTINUE on a rack with no save (a port guard retail does not have), so
the drive onto CONTINUE needs one. `0x15` is a committed pill (the card read):
the drive picks the committed port off `_DAT_8007B834`, commits at tick `940`
and captures the card screen's own frame count since the commit
(`_DAT_801EF124`) later, with the scenario's card in port 2 (`--card`) when
the capture committed `SLOT 2`. The engine runs retail's card check
([save-screen](../../subsystems/save-screen.md#the-card-check-under-now-checking)),
so a capture caught mid-check (`load_slot2_grid`, the check's 235th frame)
shows the grid of `USED` cells and the empty panel under the dialog. Any other title sub-mode (the launch fade
`0x16` a card-boot capture is caught in) is kept with a `menu not seedable:`
reason and counted as a classified limit.

The casino prize exchange (`0x20`) is entered by script and no root row routes to
it, so the seed arms it the way the counter's op `49 07 00` does
(`LEGAIA_SEAT_PRIZE`, `World::try_arm_prize_exchange`) in place of a pad drive.

A gold shop's screens (`0x1A..=0x1F`) are armed the same way, from the op `49 00`
record the state's entry-context pointer `_DAT_8007B450` names
(`LEGAIA_SEAT_SHOP`, `World::try_arm_field_shop`), and the press path past the root
window follows the sub-screen id: a state saved on a buy list's first row replays.

Past a row's confirm, the path reads the state: `0x06` and `0x07` press through the
Items command window, `0x0F` past the Magic caster picker, the apply screens
`0x09..=0x0D` and a quantity `0x1D` walk the list to the row the state confirmed
(`_DAT_8007BB88`: a bag slot, a spell id, a stock item id), `0x10` and `0x11` find the
spell in the caster's learned list, and on `0x15` the party
cursor `DAT_801E46C4`, the page cursor `DAT_801E46C0` and the step word
`DAT_801E46AC` say how far Down, how far Right, and whether the page's list is open.

A pause-menu capture keeps the field's camera words (`0x8007B790`, `0x800840B8..`,
the focus pair) where the field left them, but not the follow ease's staging
descriptor `0x801F3580`: the menu overlay loads over the field overlay's window
(`0x801CE000` up to `0x801F3xxx` differ between a walk state and a menu opened
from it, and the descriptor reads zero), so a menu state's own RAM has only the live
pose to score against. The ease runs only on a frame the player moved, so a menu
opened over a player standing mid-ease holds that ease's pose, and the pose it was
heading for is the descriptor of the capture the menu was opened from. A scenario
names that capture as its `staging_source`; the corpus reads the source's
descriptor and takes it as the menu state's staging pose when the source stands on
the menu state's live pose and player position (`RetailObs::seat_source_staging`;
the report's `staging_source` detail says which). The six `menu_*_kor_retail`
captures open the menu over `kor_field_route_walk`'s frozen ease: retail's live yaw
`1702` and eye Y `681` on both, the walk state's descriptor yaw `1605` and eye Y
`768`, which is the engine's compose to the unit ([below](divergence-arrival.md#the-staging-descriptor)).
They read `camera` `1.000` on it, against `.949` on the live pose alone.

The map display (game mode `0x0D`) classes as a menu: a settled overworld field,
then `L1`. It scores no `camera`: the survey camera is staged on the frame, not on
the follow camera's globals that channel reads.

### Card screens

A Load / Save screen on its grid shows a memory card, so it is seeded only
when its scenario names the card it was captured with (`memory_card`, a file
under `saves/library/cards/`). The card screen's sub-mode word `0x801F0204`
says the grid is up (`0x0B`; the pill row reads `0x14`,
[save-screen](../../subsystems/save-screen.md#loadsave-dispatch-fun_801dd35c)).
Both sides mount a copy of the card in port 1, the `SLOT 1` pill: the headless
session's save rack is built from it, and the image child gets it as
`memcard1.mcr` in a scratch `--save-dir`.

- **Pause-menu grid** (sub-screen `0x18` / `0x19`). The pause-menu drive
  takes one more `Cross` on the pill row and waits out the card read
  (`CARD_READ_SETTLE_TICKS`). Retail's save-allow word `_DAT_8007B6A8` is
  landed on the engine's scene bit (`LEGAIA_SEAT_SAVE_ALLOWED` for the
  child), so a state captured with it raised - an overworld, or a probe's
  named `ram_poked` - opens the Save row as retail did.
- **Title Continue grid** (sub-screen clear). There is no field to seed: the
  child boots its own front end (`--boot-ui`) and is driven to the grid by a
  fixed pad script (`TITLE_CONTINUE_PRESSES`, captured at
  `TITLE_CONTINUE_CAPTURE_TICK`). The state scores the image channels only.

Both add `card_panel`: the fraction of pixels of the info panel
(`CARD_INFO_PANEL`, `x 8..312`, `y 128..224`) within `24` of retail's on
every channel. It is a pixel test because the panel is 2D and drawn 1:1, so
a numeral in the wrong ink or a glyph a row off moves it where the `8 x 8`
block test does not. Like `image`, a run without a display leaves it
unmeasured. The states are `load_grid_endgame_card` and
`save_grid_endgame_card_conc`, both on the library card
`playthrough-endgame-7saves.mcr`.

What a like-for-like menu frame shows is the engine's. The Status and Equip character lists are the present
party (`DAT_80084594` over `0x80084598`,
`field_menu_dispatch::status_snapshots` and `EquipScreenModel::party_row`), not
every roster record - the New Game template seeds all four records, so a
roster walk listed Noa, Gala and Terra beside a Vahn still travelling alone.
Each row's name is the record's own `+0x2A7` display name
(`PartyState::roster_names`), so a save with a renamed hero shows
that name, as retail does.

## Movie states

An STR movie (modes `0x1A` / `0x1B`) has nothing to seed: the frame on screen is
the file's, whatever the story. A movie-class state scores the image channel
alone, in [`movie_run.rs`](../../../crates/parity/src/retail_compare/movie_run.rs).
Retail's frame reads 24-bit when the dispatch slot's `+0x04` colour flag says so.
The engine's is the frame the stream word `DAT_801CAD90` names, through
`psx_mdec`, centred in the 240-line display; the word runs ahead of the buffer
on screen (`3` frames at most, the best taken and named in the detail). A tie
on `within` goes to the smaller `mae`: on a low-detail fade every candidate
scores `1.000`, and the earliest of them is a step of the fade brighter than
the frame retail showed (`movie_mv2_t900_retail`). A PCSX-Redux capture is decoded
with that emulator's MDEC arithmetic (`psx_mdec::set_pcsx_arithmetic`: a fixed-point
AAN transform, the pixel rounded once), and both movie stills then match it on
every 24-bit byte.
[`autorun_movie_state.lua`](../../../scripts/pcsx-redux/autorun_movie_state.lua) makes
these states with op `4C E2`'s two stores.

## Minigame states

A minigame-class capture (mode `0x19`) names its minigame by the door warp's
sub-id `_DAT_8007BA34` (field-VM op `0x3E`, stored at `0x801E07B8`); the
scene label stays the departure scene's. The seed lands the save there and
takes the same warp (`World::request_minigame_warp`), and the image child
does it through `play-window --key-script` (the slot machine's `Ctrl+O`). Scored:
`mode`, `scene`, `minigame` and `image` (`retail_compare::minigame_run`).

Only a phase the warp itself reaches is seeded:

- **Slot machine at rest** (reel state word `DAT_801D3C84 = 1`) on a door
  entry: the battle-return flag `_DAT_8007B8B8` is up and the balance
  `DAT_801D4114` still equals the coin bank, which the init `FUN_801CEC94`
  assigns it from. A flag-clear launch carries the init's 70-coin dev
  balance; a balance off the bank is a played machine.
- The slot machine runs in the 640-wide video mode (its init sets `0x280`).
  The PSX-mode child draws the same display, `640 x 240`
  ([`renderer-port/native-target.md`](../../subsystems/renderer-port/native-target.md)),
  and `exact`, `step` and `moved` compare the two displays pixel for pixel in
  their 15-bit words (`Frame::from_vram_display_hires`,
  `Frame::from_engine_capture`, `retail_compare_image::pixel_view`): a
  still's pixel count is `640 x 224` (`ImageScore::pixels`) and its
  side-by-side PNG is three 640-wide panels. The block `within` and `mae`
  read the pairs' means on the 320-wide frame, a separate number that never
  feeds the pixel channels or the register.
- The boot logo pass (`READ`, mode `0x11`: `publisher_logos`) runs the
  640x480 interlaced display (`FUN_8001DAF8(0x400)`). There is no world to
  seed: the child boots its own front end (`--boot-ui`,
  `corpus_run::logos_run`) and is taken at `LOGOS_CAPTURE_TICK`, inside the
  SCEA logo's hold, every frame of which is one picture. In PSX mode the child
  draws the pass on its own `640 x 480` target
  ([`boot.md`](../../subsystems/boot.md#the-logo-sequencer)), and the pixel channels
  compare the whole display, `640 x 480` pixels; the block channels read its
  top 448 rows halved to the 320x224 frame.

The strips are not history: the LCG starts on a literal, so the machine the warp
builds stands on retail's symbols, and the frame needs no seat. It reads `1.000`
(from `.922`) once the machine discards the init's four draws.

- **The fishing venue's idle shore** (state word `DAT_801D926C = 0xC`). The
  venue loads its own block over the scene word, so the seed lands on the
  departure scene the mode-24 init backed up (`_DAT_8007BAC4`). State `0xB`, the
  fade in front of it, still shows what stood before: `minigame_fishing_retail_ready`
  is parked there on the rod and water of an earlier cast, and stays unseeded.
  The pond's swell is a clock of the frames since the venue opened, so the child
  takes its angle (`LEGAIA_DIAG_FISHING_SWELL`): `0x801D9118` less three passes'
  steps, the display lag's two and the one `FUN_801D03B0` adds after it stores.
  The shore party's idle clips are the same kind of clock, so the child also
  takes their cursors (`LEGAIA_DIAG_FISHING_PARTY`): each actor's `+0x68`,
  found by its clip, rate and facing, walked back the display lag's vsyncs at
  the step its bound clip `+0x4C` gates.
- **The fishing hub's screens**: the help pages (`0x65` / `0x66`, hub row 1),
  the tackle list (`0x6E`, row 2) and the prize exchange's list, quantity
  picker and confirm (`0x78..=0x7A`, row 3), read off the hub menu's cursor
  `0x801D912C`. They are pad history with no `rand()` in it. The seed replays
  the pad from the idle shore, on the headless session and as the image
  child's `--pad-script`: Triangle opens the hub, Down to the row, Cross; a
  Cross to help page 1; Down from the equipped lure `_DAT_80084450` to the
  tackle cursor `0x801D90DC`; on the prize list, Up from its entry row (`5`) to
  the capture's cursor `0x801D90A8`, Cross and Right to its quantity
  `0x801D90B0`, Cross and Up to its confirm row `0x801D90B4`. The `minigame`
  channel adds the screen and those words.
- **The Baka Fighter's player select** (cabinet state `0x0B`): Start on the
  attract card, then Right to the capture's cursor `DAT_801DBF70` once the
  lineup takes the pad. The lineup's one `rand()` lands in a focus id no
  fighter carries, so the screen does not depend on it. The `minigame` channel
  adds the state and the cursor. The lineup's idle clips are the frame's
  clock - nothing else counts the lineup's age - so the seed reads each
  fighter's clip cursor `+0x68` and step `+0x6A` (found by its seat and idle
  clip, `baka_lineup`) and the replay takes its frame where its own lineup
  (`baka_fighter::lineup_idle_frame`) stands the display lag's two passes
  (four vsyncs, two idle frames) short of them. A lag of one pass posed each
  fighter a frame ahead of the screen: the outlines and shading moved with no
  shift of the whole figure. The two select states read `.9945` and `.9946`
  exact.
- **The slot machine's cash-out picker and rules pages** (`0x32`, `0x35`,
  `0x36`) on a machine never played (balance still the bank's): Triangle opens
  the picker, Down to its cursor `DAT_801D4110`; row 2's Cross fades into the
  rules, and a Cross once faded in turns to the payout chart. The `minigame`
  channel adds the picker's row.
- **The dance's count-in** (`DAT_801D5334` in `3..=5`), sampled at the capture's
  own banner counter `DAT_801D5158` or `GO!` accumulator `DAT_801D515C`.
- **The dance's play loop on a floor the pad never reached** (`DAT_801D5334 = 0xA`
  with the human's score `DAT_801D53CC`, latch `DAT_801D548C` and miss counter
  `DAT_801D568C` all zero), run hands-off from the count-in to the capture's song
  timer `DAT_801D5820` less the display lag's game frames (`30` a frame). The
  [minigame film](../minigame-film.md) pairs every rival and camera word of a
  hands-off song, so the floor the seed reaches is the capture's; a floor the pad
  reached stays unseeded.
- **The contest hub's first visit** (arm byte `DAT_801D1A78` in `0..=5` or
  `0x15`), sampled at the capture's level `0x801D1A84` or hold `0x801D1A70`.
- **The Baka Fighter's title card** (cabinet state `DAT_801DBF44 = 1`), sampled at the capture's card clock `DAT_801DBE94`: the card's whole picture is a function of that clock, and a state word alone stands the engine on the fade-in.

A dance frame stands the display lag behind the RAM, so the gate takes the banner counter and the `GO!` accumulator back two game frames. The accumulator moves `dt * 2` a frame (`0x801CFC08` / `0x801CFC5C`), twice the counter's step, and the emit draws it doubled again as the brightness `acc * 2`: a gate that took the brightness back by the counter's lag stood one frame short, and `GO!` read one step dim on `minigame_dance_retail_go_out` and one step bright on `_go_in`.

The hall's light show is palette work on a clock of game frames, whose lengths the capture measured and the engine's fixed tick does not, and its base palettes are the walked-in field's last paint ([dance](../../subsystems/minigame-dance.md#the-halls-palettes-are-the-fields-last-paint)). So a dance state's image child takes three seats, none of which changes the game:

- `LEGAIA_SEAT_CELL_SOURCES`: the palettes the cyclers captured (`retail_cell_sources`, `+0xAC` inline under `0x11` texels wide, else the heap buffer `+0xA8`), written into the hall's VRAM ahead of the tree's first pass.
- `LEGAIA_SEAT_CLUT_FX`: each cycler's adds as the displayed frame painted them. The leader is walked back through its strobe loop and each follower stands on the leader's adds at the pass of its last copy (`dance_cell_displayed`), so the floor's every-other-pass rows land a run behind the walls' on some frames.
- `LEGAIA_SEAT_VRAM_RECTS`: the strip scroller's texels.

The hall's animated props (its beams, fixtures and curtain) are clip actors on the same clock of game frames, so the child also takes `LEGAIA_SEAT_DANCE_PROPS`: each clip's `+0x68` cursor off the state, walked back the display lag's passes (`HallProps::seat_passes_back`). The engine animates them whatever the seat; the seat only stands them on the capture's phase, as the marker seat does the tiles'.

The seed takes the warp at tick `20`, ahead of the talk `koin1`'s sign-up counter
opens at tick `31` on a player the save leaves standing there; retail's warp is
the last op of the record that seated him.

What stays unseeded, and what each needs:

- **A decided spin** (`minigame_slot_machine_retail_spin_decided`, state
  `4`): the reel stops and feature rolls are `rand()` history after entry.
  The spin itself replays: from the at-rest state's LCG and `rand` words and
  the recording's press train the engine lands every one of the capture's
  words on its vsync ([slot machine](../../subsystems/minigame-slot-machine.md#engine-port)).
  Seeding the image means carrying those two words and the train into the
  image child, or writing the reel positions `DAT_801D3CC0..` and the
  stopped-reel count over the engine machine's.
- **A played phase**: a Baka Fighter round (pad input and the AI's `rand()`
  picks), a cast's flight and bite rolls, the human's chart presses, the hub's legs.

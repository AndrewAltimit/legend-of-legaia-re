# Field menu: sub-screen state machines and the list kernel

Part of [the field menu](../field-menu.md): the sub-screen state machines, the slide input lock, confirm cues, the kind-4 list kernel and the Use-list build.

Every screen's input handling is a per-sub-screen tick function, dispatched
from the master menu tick (inside `FUN_801DC6B4`) through the pointer table at
`0x801E4F40`, indexed by `DAT_801E46A4`. The table runs `0x00..=0x20` and ends
on a `0` word. A handler *requests* a switch by writing `DAT_801E46A4`; the
master tick compares it with the settled copy `DAT_801E46A8` and, on a change,
zeroes the shared phase word `DAT_801E46AC` - every sub-screen starts at
phase 0.

| id | handler | screen |
|---|---|---|
| `0x01` | `FUN_801D6B20` | root command picker |
| `0x03` / `0x04` | `FUN_801D6D38` / `FUN_801DD1B8` | ready check / briefing notice (entry kind `0x0D`) |
| `0x05` | `FUN_801D7C00` | Items command window |
| `0x06` | `FUN_801D7E50` | Use list |
| `0x07` | `FUN_801D8734` | Throw Out list + confirm |
| `0x09` | `FUN_801D7FF8` | all-party apply (cursor count 0: confirm / cancel only) |
| `0x0A` | `FUN_801D8308` | single-target apply |
| `0x0B` / `0x0C` / `0x0D` | `FUN_801D8A58` / `FUN_801D8B90` / `FUN_801D8D94` | Door of Light / Door of Wind / Incense |
| `0x0E` | `FUN_801D8F10` | Magic caster picker; confirm buzzes `0x23` on a caster with no spells or an empty Ra-Seru byte (`record[0x196 + 0x8007B424[char]]`, `0x801D9060..0x801D90B8`); no HP gate, so a KO'd member casts |
| `0x0F` | `FUN_801D9110` | spell list (cancel -> `0x0E`; confirm -> `0x10` / `0x11`, `li` at `0x801d920c` / `0x801d924c` / `0x801d9258`) |
| `0x10` | `FUN_801D9280` | group cast (cursor count 0) |
| `0x11` | `FUN_801D9594` | single-target cast |
| `0x12` / `0x13` / `0x14` | `FUN_801D98F0` / `FUN_801D99F0` / `FUN_801D9C14` | Equip character picker / slot browse (list kernel over 8 rows with wrap; row 0 Best Equipment cues `0x24` or buzzes `0x23`) / candidate list |
| `0x15` | `FUN_801DA2A0` | Status (the [per-character list screen](../save-screen.md#sub-screen-0x15---the-per-character-list-screen-fun_801da2a0)) |
| `0x17` | `FUN_801DD330` | Options |
| `0x20` | `FUN_801DC1CC` | casino prize counter |

The remaining ids (save, shop, debug editor) are tabulated on
[`save-screen.md`](../save-screen.md#sub-screen-function-pointer-table). Both
apply pairs (`0x09` / `0x0A`, `0x10` / `0x11`) call the effect applier
`FUN_800402F4` and differ only in the row count they hand the cursor
primitive: `0` for the whole-party form, the live party count otherwise.

**Cursor navigate `FUN_801D688C(cursor_ptr, rows, wrap)`** - the shared
picker. Held-pad confirm / cancel masks (`DAT_801EF0F0` / `F4`) return 1 (SFX
`0x36`) / 2 (SFX `0x37`); pad-edge Up / Down (`_DAT_8007BB84` bits `0x1000` /
`0x4000`) move the cursor word's low 12 bits (SFX `0x21`), wrapping when
`wrap` is set, and return 3. The high cursor bits pass through: `0x4000` hide,
`0x2000` dim / all-row variant, `0x1000` editing / static.

**List protocol.** List windows (class 4) are paged by the SCUS kind-4 kernel
below; the overlay talks to it through globals:

| global | meaning |
|---|---|
| `_DAT_8007BB94` | list mode: 0 idle, 1 browsing, 2 row confirmed, 3 cancelled, 4 parked behind another window |
| `_DAT_8007BB88` | selected row's payload (entry low 12 bits; the bag slot on item lists) |
| `_DAT_8007BB9C` | selected row's class nibble (`entry & 0xF000`; the key `FUN_80034250` dispatches descriptions on) |
| `_DAT_8007BB90` / `_DAT_8007BB98` / `_DAT_8007BBA0` | scroll top / selected row / row count |
| `_DAT_8007BB80` | window-slide latch; every phase step waits for `== 0` ([below](#the-window-slide-input-lock)) |

<a id="the-window-slide-input-lock"></a>

## Input lock while windows slide

No menu screen reads the pad while a window is moving. The latch is
`_DAT_8007BB80` (`gp+0x868`), and one routine writes it: the window walker's
motion pass `FUN_80031AE4`, the first call of the per-frame window walker
`FUN_80031D00` (`0x80031DC0`). It zeroes the latch (`0x80031AE8`), then for
every window whose motion word `+0x20` is `1` (sliding) or `-1` (closing) adds
the frame delta `DAT_1F800393` to the progress `+0x1E`; at the duration (`0xC`,
the motion sub-object's `+0`) the progress resets, the motion word steps down and the window is at its target. A window still moving after that is placed at `source + (target - source) * progress / 12` (closing: `(park - source)`) and added to the latch count (`0x80031CCC..0x80031CD8`). A window that is not moving copies its live position into the slide source. A window that has finished closing (`-2`) is at its park, and the draw walker destroys it in the same frame
(`0x80031E04..0x80031E20`).

All sub-screens follow the same sequence (`FUN_801D6B20`, the root picker, is
the simplest example):

- The master tick `FUN_801DC6B4` dispatches a requested screen on the frame
  **after** the request: it compares the request word `DAT_801E46A4` with the
  settled copy at `0x801DC950..0x801DC970`, zeroes the phase word, and calls
  the handler through the table at `0x801E4F40`.
- Phase 0 passes the screen's window program to `FUN_801D6628` and steps to phase 1. It does not read the pad.
- Phase 1 loads the latch and skips its input while it is non-zero
  (`0x801D6B90..0x801D6B98` in the root picker; `0x801DC334` and `0x801DC438`
  in the prize counter; the same load heads every handler's input phase).
- Every handler ends in `FUN_80031D00`, so the next frame reads the latch as this frame's motion pass left it.

Every phase-0 program closes the open set (`[05]`) or creates a window, so
every one starts a twelve-frame motion. After a press that changes the
screen, the pad is next read thirteen frames on: the request frame, the
phase-0 frame, eleven frames reading a raised latch. A step inside a screen
that runs its program on the press itself (the prize counter's Yes / No
window `[01 46]` and its close `[0A 44][04 46]`; the Throw Out confirm's
`[04 13][01 9]`) is read again twelve frames on. Its press
frame already draws the window one pass on its way, because the walker runs
after the handler (`MenuSlideLock::step_inside`). The card drivers `0x18` /
`0x19` close every window in phase 0 and start the card screen only once the
latch drops (`0x801DAE94..0x801DAEA8`).

The Door of Wind screen `0x0C` waits twice. Phase 0 closes the tab and the
item list (`0x801E4CC4`, `[05][06 13][06 17]`); phase 1 opens window 11
(`0x801E4CD4`) once the latch reads zero (`0x801D8C04`). A cancel closes
window 11 on the press (`0x801E4CDC`), and phase 5 requests the Use list once
that motion is over (`0x801D8D44..0x801D8D58`).

The phase-0 program of each sub-screen, read off the `a0` each handler
materialises ahead of its `jal 0x801D6628`:

| id | program | id | program |
|---|---|---|---|
| `0x01` | `0x801E4BC0` | `0x0E` | `0x801E4D10`, `0x801E4CF4` |
| `0x03` | `0x801E4BD4` | `0x0F` | `0x801E4D18` |
| `0x04` | `0x801E4BE0` | `0x10` | `0x801E4D38` |
| `0x05` | `0x801E4BEC` | `0x11` | `0x801E4D60` |
| `0x06` | `0x801E4C14` | `0x12` | `0x801E4D88` |
| `0x07` | `0x801E4C70` | `0x13` | `0x801E4DA0` |
| `0x09` | `0x801E4C30` | `0x14` | `0x801E4DC8` |
| `0x0A` | `0x801E4C48` | `0x15` | `0x801E4DEC` |
| `0x0B` | `0x801E4CBC` | `0x17` | `0x801E4E08` |
| `0x0C` | `0x801E4CC4` | `0x18` / `0x19` | `0x801E4E28` / `0x801E4E30` |
| `0x0D` | `0x801E4CE4` | `0x20` | `0x801E4F18` |

The exit is a sub-screen too. The root's cancel requests screen `0x00` (`FUN_801DD12C`): its phase `0`
closes every window, and phase `1` waits the latch out (`0x801DD17C..0x801DD184`) before it writes
the exit code. The windows slide off for twelve frames and the menu ends behind them.

### In the port

A host keeps the root session until `pause_menu_finished` reports the exit's slide is over.

`MenuWidgetState::step_motion` is the motion pass and keeps the
latch; the [kernel differential](../../tooling/retail-kernel-differential.md)
runs it against `FUN_80031AE4` pass by pass. `engine-menus::menu_slide_lock` contains the program table, and its `MenuSlideLock` runs a screen's programs
against the window list when the menu changes screen and reports whether the
pad may be read. The pause menu calls
`field_menu_dispatch::pause_slide_gate` once per menu frame, before any other
input handling or cue, on all three of its paths (`BootSession`, the play window's
boot-UI arm, the play page's `play_menu_input`); the prize counter calls it
inside `MenuRuntime::step_field_session`. The walker's delta is the menu
family's frame floor, `1`. A session installs the overlay's programs at boot
(`BootSession::from_host`), so headless drivers run the lock the hosts run;
without the overlay there is no window list and the lock is open. A driver
that presses into the menu waits on `BootSession::field_menu_settled` (the
page's `play_menu_press`) rather than on a frame count. Not keyed: the shop's
sub-screens (their own slide model, [shop.md](../shop.md)) and the save
screen's inner card steps.

### The buttons a screen confirms and cancels with

Every picker and list tests the edge word `0x8007B874` against two mask words:
confirm `0x800846D0` and cancel `0x800846D4`. The new-game init `FUN_80034A6C`
seeds them to `0x44` and `0x21` (`0x80034A9C`, `0x80034AA4`) and nothing else
writes them, so **L1 confirms like Cross and L2 cancels like Circle**. The
auto-repeat word is a different word (`0x8007BB84`), so a held L1 confirms once.
The port folds both shoulder buttons in one place, `World::screen_edge_with`.
Two screens of the port keep L1 for themselves: the Journal's pages, and the
Status member step outside the retail-faithful mode.

The picker `FUN_801D688C` takes a wrap flag in `a2`. All of the menu's pickers
pass `1` except the one in Status at `0x801DA6CC`, which stops at its ends. The
list kernel `FUN_80032A44` has its own rule: Up and Down wrap inside the page.

Retail draws each window at its current position in the list, so every screen
change slides its windows in over twelve frames. Both hosts pass the composition the list's live origins
(`field_menu_dispatch::pause_window_origins` into
`MenuRects::with_live_origins`), and every rect, pen and painter rect follows
them, as does what a renderer paints outside its window (window 17's widget
box at `WY + 0x38`). A window the list closes, or one no lock program creates
(a list window the list kernel opens), keeps its descriptor rect.

The old screen is still drawn on the press frame. The master tick dispatches a requested
screen the frame after the press, so retail draws the old screen whole on the
press frame; the new screen's phase 0 then closes the old set and the walker
carries each closing window to its park while the draw walker keeps painting
its content there. Each host keeps one `pause_menu::PauseScreenCarry` per draw
list: on a settled frame it snapshots what was drawn and where every window
stood; on the press frame (`field_menu_dispatch::pause_screen_carry` reports
the lock has not seen the screen) it draws the snapshot in place of the new
screen; while windows close it draws the snapshot's draws inside each closing
window's frame, moved as far as that window has travelled, under the new
screen. The carry also applies the overlap order: the hosts draw every text quad
after every sprite, so each draw keeps only what no lower-id window's frame
covers, a carried draw counting as its closing window's and a new draw as the
lowest open window its corner stands in. Filmed against retail
(`autorun_film.lua`, one shot a vsync), the slide frames of the Items screen's
open and close agree at about `0.99` of pixels. This affects drawing only, not input. Both hosts
clip the menu's quads to the 320x240 stage (`pause_menu::clip_to_stage`), so
a parked or sliding window never shows in a wide surface's margins. Under a
widescreen UI layout the clip and the overlap order follow the placed windows
instead ([renderer-port.md](../renderer-port.md)). The
menu-overlay loads either side of the menu, about `50` and `65` black vsyncs
on retail, are not modelled
([save-screen.md](../save-screen.md#outer-dispatcher-fun_801dc6b4)).

<a id="which-cue-a-confirm-sounds"></a>

## Confirm cues

Two pickers page the menu's rows, with different cues. The command windows run the
overlay's `FUN_801D688C` (21 callers): Cross pushes `0x36`, Circle `0x37`, a step
`0x21`, and a screen that accepts the row overwrites the ring's last slot through
`FUN_80035BD0`, `0x20` for most and `0x23` for a refusal. The root picker overwrites
only for Load and Save, so its first five rows sound the bare `0x36`. The content
lists run the kernel below, whose confirm is `0x20`.

### Cue timing

The delay from each press to its cue, in vsyncs, filmed on both sides (retail: the walk film's cue-ring column; engine: a
`play-window` child of the comparison corpus with `LEGAIA_DIAG_SFX_LOG`, its drive's presses taken
at once up to the state, `LEGAIA_DIAG_IMMEDIATE_PAD_UNTIL`, and the film's on the retail pipeline
after):

| Press | Retail | Engine, retail-faithful mode | Engine, default |
|---|---|---|---|
| Up / Down on the pause root, a shop's root (`0x21`) | `3` | `3` | `0` |
| Cross into a screen (`0x36`), Circle out (`0x37`) | `2` | `2` | `0` |
| Up / Down / Left / Right on the Save grid (`0x21`), its Circle (`0x37`) | `2` | `2` | `0` |
| Triangle on the field (the open, `0x20`), frames under a vblank | `4` (`3` from an odd vsync) | `4` (`3`) | `0` |

Retail's screens run a frame a vsync and read the word the frame before latched (`FUN_8001822C`
at the body's end), so a press reaches them two vsyncs on. The picker `FUN_801D688C` tests the
confirm and cancel on that frame's edge word `_DAT_8007B874` (`0x801D68B0`) and the step on the
cursor word `_DAT_8007BB84` (`0x801D6914`), which the window kernel `FUN_80031D00` rebuilds from
`_DAT_8007B874` and the auto-repeat at its top (`0x80031D48..0x80031DA8`). Every screen handler
calls the picker before the kernel (`0x801D6BA8`, then `0x801D6D1C`, in `0x801D6B20`), so a step
reads the frame before's word, a vsync later than a confirm. The Save grid steps on the frame's
own word. Port: `World::screen_edge` (`InputState::retail_screen_edge`) in the retail-faithful
mode, for the pause menu, its sub-screens and the menu-overlay screens on both hosts
(`BootSession::pause_menu_edge`, `MenuRuntime::step_field_session`); by default a press takes effect on its own tick.

The open is the field's accept (`0x801D0250`), which pushes `0x20` on the frame that tests the edge
word, so its delay is the field's pad pipeline and moves with the frame's cost
([field-locomotion.md](../field-locomotion/frame-law.md#when-the-game-sees-a-press)): a frame that ends before
its vblank samples the buffer as of the vblank it opened on, so a press waits a whole frame more
than under one that runs past it. The table's films (`town01_field_card_boot`,
`conc_field_card_boot`) run frames of about `130` and `210` hblanks, under a vblank; on
`kor_field_route_walk` (about `350`) the open lands two vsyncs after a press. The engine follows
both through the field frame-cost model (`World::retail_frame_pad`). With no frame cost to read
(the comparison corpus's image child runs `LEGAIA_FIELD_FRAME_COST=0`) it assumes a body past one
vblank, so the open lands two vsyncs after the press. This applies to the harness only.

The four apply screens sound their own cue. As an item lands or a spell is cast,
each overwrites the pick with `0` and pushes `0x25`: the single-target apply at
`0x801D84B8`, the all-party apply at `0x801D8120`, the group cast at `0x801D9368`
and the target cast at `0x801D9680`. A member the validator turns down
overwrites it with `0x23` instead (`0x801D8480`, `0x801D96E0`). The two item applies
split the pair across two calls: the confirm overwrites the pick and raises the
sub-state (`0x801D8458`, `0x801D80D8`), and the next call pushes the `0x25`, so an
item's cue keys a vsync after the confirm's (`PauseItemsSession::use_cue_pending`). Engine:
`field_menu_dispatch::pause_frame_blip` on both hosts, which asks the open screen
(`FieldMenuSubsession::confirm_blip`, a step on a copy of the session) before
`field_menu::pause_edge_blip`.

The other Items and Equip confirms go through the same call:

| Screen | Confirm | Site |
|---|---|---|
| Items command window | `0x23` on an empty bag; `0x20` for Use and Throw Out; Arrange silences the pick and pushes `0x37` | `FUN_801D7C00`, `0x801D7D44`, `0x801D7D64` / `0x801D7D88`, `0x801D7DAC` / `0x801D7DCC` |
| Use and Throw Out lists | the kernel's `0x23` on a disabled row (the confirm opens nothing), else `0x20` | `FUN_80032A44`, `0x80032D04..0x80032D24` |
| Throw-out Yes / No | Yes overwrites the pick with `0x37` as the stack goes; No keeps `0x36` | `FUN_801D8734`, `0x801D88E0` |
| Incense / Door of Light Yes / No | Incense's Yes silences the pick and pushes `0x25`; the rest keep `0x36` | `FUN_801D8D94`, `0x801D8E4C` / `0x801D8E54`; `FUN_801D8A58` |
| Equip character picker | `0x20` | `FUN_801D98F0`, `0x801D99BC` |
| Equip slot browse | Best Equipment `0x24`, or `0x23` when nothing changes; a slot row keeps `0x36` | `FUN_801D99F0`, `0x801D9B7C` / `0x801D9B9C` |
| Equip candidate list | a candidate or an occupied Remove `0x24`; an empty Remove pushes `0x37`; a worn row is silent | `FUN_801D9C14`, `0x801DA154` / `0x801DA110`, `0x801DA12C`, `0x801DA274` |
| Status pager | `0x20` on a page with a list and on Condition; `0x23` on Skills and on an empty list | `FUN_801DA2A0` step 1 |
| Status lists | the Magic list's exchange `0x20`; the read-only lists are silent | `FUN_801DA2A0` steps 6, 5 / 7 |
| Options | a row opens its popup with the picker's `0x36`; the popup commits with `0x20` | `FUN_801DA9F8` |

A direction cues only on a screen that reads it
(`FieldMenuSubsession::sounds_direction`). The row picker `FUN_801D688C` tests Up
and Down alone, so Left and Right are silent on the root list, Options, the
Items command window, every Yes / No and the character and target pickers. The
list kernel cues Left and Right only while there is a page to turn to
(`0x80032B98`, `0x80032C34`), and nothing on an empty list. The status pager cues
all four. Its lists run the picker in the clamping mode, so Up on the first row
and Down on the last are silent there.

The Throw Out list's disabled rows are its own build's (content id `0x22`: a
key item, a no-discard piece), so a key item buzzes there rather than opening
the Yes / No.

## The kind-4 list kernel (SCUS `FUN_80032A44`)

Runs per frame for each live list window whose content id (live `+0x1C`) is in
the allowlist at `0x80073E1C` (`02 03 22 07 08 09 0A 0E 0F 10 0B 05 19`,
`0x23`-terminated).

**List node** (live `+0x18`; allocator `FUN_80030104`, `count*2 + 0x2A`
bytes): `+0x0` scroll top, `+0x2` visible rows (`(content_h - 4) / 0xE`),
`+0x4` row count, `+0x6` selected row, u16 row entries from `+0x28`. A row
entry is `[class: high nibble][0x800 = disabled][0x400 = alt-ink][payload:
low 12 bits]`. The SCUS content builder `FUN_80030628` (per-content-id switch,
jump table `0x80010D38`, index `id - 2`) writes the entries at create /
refresh; the kernel only reads them. The dim bits are decided per row at build
time and never rewritten with focus (the row words are bit-identical between
command focus, list focus and 60 vsyncs of browsing -
`autorun_use_list_rows_dump.lua`).

**Navigation** (held pad `_DAT_8007BB84`, mode 1 only):

| input | behaviour | instr |
|---|---|---|
| Up `0x1000` | step up; at the page top wrap to the page's last row | `80032ae8..80032c74`, `80032b28` |
| Down `0x4000` | step down; past the page bottom or last row wrap to the page top | `80032b44..80032b84` |
| Left `0x8000` | page up while `top > 0` | `80032b90` |
| Right `0x2000` | page down while `top + visible < count`, clamping the selection to `count - 1` | `80032c1c` |
| Confirm (`0x800846D0 & _DAT_8007B874`) | disabled row (`entry & 0x800`, `80032d04`) buzzes (cue `0x23`); else mode = 2 + cue `0x20` (`80032d34`) | `80032ccc..` |
| Cancel (`0x800846D4`) | cue `0x37`, mode = 3 | `80032dcc` |

Up / Down never scroll, which is why the lists read as fixed 12-row pages.
Move cues (`0x21`) enqueue into the 4-slot UI ring at `0x8007B6D8`.

**PAGE header** (`80032e18..80032f20`, drawn while the count is non-zero).
The current page is recovered by walking `visible`-sized steps up to the
scroll top. All glyphs are UI-icon sprites:

| glyph | ICO | UV / size | at |
|---|---|---|---|
| "PAGE" tag (teal `(16,181,156)`, CLUT byte 1) | `0x76` | `(80,136)` 24x8 | `(WX + W - 0x38, WY - 2)` |
| current page digits (gold) | `0x7A + digit` | `(64 + 6*digit, 144)` 6x8 | `WX + W - 0x20` (tens), `+6` (ones) |
| slash | `0x79` | `(120,136)` | `+0xD` |
| page total | `0x7A + digit` | | `+0x14` / `+0x1A` |

The tens cell is leading-zero-suppressed. The total is `ceil(rows / visible)`
over **occupied** rows (the builder skips an empty slot, `beq s0,zero` at
`0x8003089C`): one held item reads `PAGE 1 / 1`, an empty list draws no
header. On the 132-px pause lists (Items, Magic, Equip candidates, all at
`(174, 22)`) a `sol_to_karisto_worldmap` capture puts the tag's ink at
x `251..269`, rows `21..25`, the page digit at `282` and the slash at `288`.
Port: `engine-ui::shop_screen::page_header_draws` over the font's menu sprite
cells (`save_menu_atlas::menu_font_cells`), shared by the shop lists and the
pause lists; a font without the cells falls back to dialog-font stand-ins.

**Rows** (`80033050..`): the block is vertically centred -
`row0_y = WY + (content_h - visible*0xE)/2 + 5`, pitch `0xE` (12 rows from
`WY + 0xC` for the item-list rect). The draw switches on the class nibble:

| class | row |
|---|---|
| `0x1000` | bag row: name via the resolver `FUN_8002FF8C` at `WX+0xC`; count from `0x80085959 + slot*2` as three 8-px cells from `WX+0x6C` (a count capped at 99 inks `WX+0x74` / `WX+0x7C`) |
| `0x6000` | bag row with an equip-slot pictogram (icon via equip record `+7` bits `0x60` through the halfword table `0x80073A90`, name at `WX+0x1C`); a non-equipment item draws its count from `WX+0x78` instead |
| `0x9000` | passive row: ICO `0x46` + name at `WX+0x1C` |
| `0x7000` | ICO `0x21` + name, payload is the id itself |
| `0x3000` / `0xA000` | shop rows: name (item record `+4`) at `WX+0x18`, 5-digit price (record `+2`) at `WX+0x80`; `0xA000` stages ink 5 |
| `0x8000` | fixed-advance name (monospace override byte `0x80073F20`) |
| `0x2000` / `0x5000` / `0x4000` | plain name rows |

**Row ink** (`8003312c..80033154` and per-class clones): ink 7, dropping to 0
when the row's `0x800` bit is set and to 1 when `0x400` is set - **unless the
list is parked** (mode 4), which keeps every row white. So a list goes from
all-white to its per-row inks the moment the hand enters it; a page that reads
all-grey is a page whose rows are each individually disabled.
The `0x4000` verb and `0x8000` landmark arms stage no ink at all: they draw in
whatever the row above left (or the ink the caller staged, on a page's first
row), so a verb row under a disabled row draws grey. `0x2000` / `0x5000`,
`0x6000`, `0x7000`, `0x9000` and the shop arms stage 7, 0 when dim; `0xA000`
then 5; and the kernel leaves 7 on its way out. A count draws in the row's ink
through the CLUT `ink + 0x7F86`, the same digit walk as `FUN_80034B78`.

**Hand + page arrows** (`80032f5c..8003304c`): hand
`FUN_8002B994(0, browsing, WX - 6, row_y)`, suppressed when parked and, in
mode 0, for window 11. Blink-gated page triangles (`0x80084570 & 0x18`): ICO
`0x27` at `(WX - 0xC, WY + h/2 - 3)` while scrolled, ICO `0x28` at
`(WX + w + 4, WY + h/2 - 3)` while rows remain. The kernel's node is the
list's live window, whose rect is its descriptor's `(174, 22, 132, 182)` (the
window at `0x800DC910` on the `menu_use_list_conc_retail`,
`menu_spell_list_conc_retail` and `menu_equip_candidates_conc_retail`
captures), which puts the right arrow at `(310, 110)` and the left at
`(162, 110)` (`pause_lists::pause_list_node`).

Port: `engine-menus::pause_screens::list_kernel_navigate` (navigation, page
wrap, page flip) and `engine-menus::menu_list_rows` - the allocator
(`list_alloc`), row-entry bit constants, row-name resolver (`row_name_source`,
`FUN_8002FF8C`), content-builder cases (below) and the live-window upsert
(`LiveWindowSet`, `FUN_80032434`). The description dispatcher is
`engine-ui::menu::window_painters::description_source`. Row and header draws
are in `engine-ui::menu::screens::pause_lists` (the triangles off the node rect:
`list_page_arrow_draws_at`); the per-row class arms are
`menu_list_rows::list_row_draws`.

## Use-list row build (content id 3, `FUN_80030628`)

The Items Use list (window 15) is the builder's id-3 case
(`0x80030828..0x80030A88`, dump `80030628.txt`). Per bag slot
(`0x80085958 + i*2` over the window `gp[+0x2D2]..gp[+0x2D4]`) the item record
(`0x80074368 + id*0xC`) kind byte `+0x0` routes the row:

| item | entry | placement |
|---|---|---|
| kind 2 with item-effect flag `0x8` (`0x800752C0[eff*4+2]`, `0x800308B8..0x800308F8`) | `slot \| 0x1C00` (dim + alt-ink) | third buffer, appended **last** |
| kind 1 (equipment / key items, `beq` at `0x80030918`) | `slot \| 0x1800` (dim) | second buffer, appended after the in-place rows |
| anything else | by the context chain below | in place |

In the **field** context (`gp[+0x85C] == 0`) an in-place row dims when any of
these holds:

1. it is Door of Light / Door of Wind (ids `0x88` / `0x89`,
   `0x80030930..0x80030974`) and scratchpad word `0x1F800394` bit
   `0x100000` / `0x200000` is **set** (`bne` at `0x8003094C` / `0x8003096C`);
2. the effect's field-usable bit `0x2` is clear (`0x80030990`);
3. the applicability probe `FUN_8003043C` (`0x800309A4`) returns 0 - a party
   scan through the action validator `FUN_8003FB10`, which fails when the item
   would affect nobody (`0x800309BC`). A Healing Leaf greys at full party HP
   this way (captured entry `0x1800`, item `0x77`).

In the **battle** context (`gp[+0x85C] == 1`) the gate is the effect's
battle-usable bit `0x4` (`0x800309E0`), and an unusable row joins the kind-1
tail buffer (`0x800309FC`) instead of dimming in place. Any other context
value emits no row (`0x800309C0`).

Sibling cases:

- **Throw Out** (window 16, content id `0x22`, case `0x80030AF8`): kind-1 rows
  go to the tail buffer white unless equip-record `+0x7` bit `0x1`
  (no-discard) dims them (`0x80030C08..0x80030C18`); in-place rows dim on
  item-effect flag `0x1` (key items, `0x80030C40`).
- **Price-gated bag list** (window 38, content id `2`): rows whose item price
  `+0x2` is zero dim and sort last (`0x8003071C` / `0x80030734`).

Port: `engine-menus::menu_list_rows::{build_use_list_rows,
build_throw_out_rows, build_price_gated_rows}` (row words + buffer order).

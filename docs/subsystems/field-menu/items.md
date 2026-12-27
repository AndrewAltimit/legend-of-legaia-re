# Field menu: the Items screen

Part of [the field menu](../field-menu.md): the Items screen, its Use / Throw Out / Arrange flows and the apply screens.

Windows: tab 0, command 13, list 15, info 17. Sub-screen `5` while the command
window has focus, `6` in the Use list, `7` in the Throw Out list. Dumps
`overlay_menu_801d0d18.txt`, `_801dcb60.txt`, `_801d0f1c.txt`, `_801d7c00.txt`,
`_801d7e50.txt`, `_801d8734.txt`, `_801d1b20.txt`, `_801d0520.txt`.

**Command window (id 13, `FUN_801D0D18`)** - "Use" / "Throw Out" / "Arrange"
(`@` strings at `0x801CEA10..`) at `(WX+0x14, WY + row*0xE)`, CLUT 7, dropping
to CLUT 0 when the bag scan (slot pairs `[id, count]` at `0x80085958 + i*2`
over `_DAT_8007B5EA.._DAT_8007B5EC`) finds no held item. Hand at
`(WX, row_y)`, cursor word `DAT_801E46C0`.

**Item list (id 15, content id 3)** - renderer-less; the
[kernel](submenus.md#the-kind-4-list-kernel-scus-fun_80032a44) draws class-`0x1000` rows
built by the [id-3 case](submenus.md#use-list-row-build-content-id-3-fun_80030628). All
white while the command window has focus (parked), per-row ink once the hand
enters. The hand is the only selection highlight.

**Info window (id 17, `FUN_801DCB60`)** - draws only while an item id is
staged in `DAT_801E46B0`: the 2-digit bag count (CLUT 6) at `(WX+0x7C, WY)`
(re-resolved through the bag scan `FUN_80042EE0`), then the shared item-info
panel `FUN_801D0F1C`:

- name (CLUT 6, item-table `+4`) at `(WX, WY)`; description (CLUT 7,
  item-table `+8`) at `(WX, WY+0x10)` through the detail printer
  `FUN_800337B0`, so equipment gets its slot template and stat line here as on
  the Equip screen's window 24;
- for an item that grants a passive (index below `0x40`), the passive lines
  from `0x8007625C` at `(WX, WY+0x38)` (CLUT 4) and `(WX, WY+0x48)` (CLUT 7);
  a kind-`2` item adds a scope icon at `(WX+0x84, WY+0x38)`, icon `0x85` when
  its effect descriptor's `+2` flags carry `0x08` with a non-zero `+0` class,
  or `0x20` without `0x08`, else `0x84` (`0x801D111C..0x801D11B8`). Every
  shipped passive sits on a kind-`2` item, so every passive line carries one;
- for a Point Card (id `0xFE`), instead: "Points Left" at
  `(WX+0x18, WY+0x41)` and the 8-digit bank `_DAT_800845B4` at
  `(WX+0x38, WY+0x4E)`. This is a branch (id test at `0x801d0fd0` jumps to the
  tail), so the passive block never runs on that row.

The renderer always emits a second framed box
`FUN_8002C69C(WX, WY+0x38, 0x90, 0x28)` under its window; the passive / points
lines land inside it. Port: the Point Card arm is a separate builder
(`engine-ui::item_points_panel_draws`) over `items_screen_draws_for`, fed from
`World::minigames.point_card`; the scope icon is the font sprite cell
`ITEM_SCOPE_ONE` / `ITEM_SCOPE_ALL` picked by
`engine-menus::pause_screens::item_scope_icon`.
`crates/retail-exec/tests/menu_screens.rs` runs the command window, window 17
and the panel against these builders.

## Command sub-flows (Use / Throw Out / Arrange)

**Command SM `FUN_801D7C00`** (sub-screen 5). Phase 0 zeroes the staged item
id / count (`DAT_801E46B0` / `B4`), parks the list (`_DAT_8007BB94 = 4`) and
re-runs the window script; phase 1 navigates with
`FUN_801D688C(&DAT_801E46C0, 3, 1)`. Every confirm re-runs the bag scan (a
slot counts only when both id and count bytes are non-zero) and buzzes (SFX
`0x23`) on an empty bag. Then: **Use** -> sub-screen 6 (SFX `0x20`); **Throw
Out** -> 7 (SFX `0x20`); **Arrange** -> phase 2, which calls the sort kernel,
zeroes the list scroll, re-opens the list and returns to phase 1 (SFX `0x36`).
Cancel -> sub-screen 1.

**Arrange kernel `FUN_801D64A8`** (`overlay_menu_801d64a8.txt`) - inverts the
display-order table at `0x801E4A88` (`table[rank] = item_id`, PROT 0899 file
`0x16270`) into an id -> rank map in a 256-byte scratch (a duplicated id keeps
its last rank), then selection-sorts the occupied bag pairs by rank; emptied
slots sink behind the occupied run. The disc's table is a permutation, so every
id has a rank. The sort runs over the bag's active window
(`_DAT_8007B5EA.._DAT_8007B5EC`) and swaps the physical `0x80085958` pairs, so
the order outlives the screen: the re-opened list, the battle Item window, the
shop's sell list and the save all read the sorted bag. Port:
`engine-menus::menu_arrange`, applied to the bag by `ItemBag::arrange`, after
which the screen is rebuilt over it in the Use list's grouping.

**Use list `FUN_801D7E50`** (sub-screen 6). Phase 0 hides the command hand
(`|= 0x1000`) and runs the script (re-creating list 15 in place, snapping 13 /
17); phase 1 arms the kernel (`_DAT_8007BB94 = 1`); phase 2 stages the hovered
slot's id / count every frame and polls. Cancel -> 5. A pick dispatches on the
item's effect class (item record `+1` indexes `0x800752C0`,
[`item-effect-table.md`](../../formats/item-effect-table.md)) at
`801d7f80..801d7fd8`:

| effect class | route |
|---|---|
| `0x80` | `0x0B` Door of Light |
| `0x81` | `0x0C` Door of Wind |
| `0x82` | `0x0D` Incense |
| other, effect `+2` flag `0x20` set | `0x09` all-party apply |
| other | `0x0A` single-target apply |

Port: `pause_screens::use_route_for_effect`.

**All-party apply `FUN_801D7FF8`** (sub-screen 9). Phase 0 derives the preview
mode (`FUN_801D6A54`, below), sets the target cursor `DAT_801E46C4 |= 0x2000`
(the all-row hand) and runs script `0x801E4C30`: close-all, reopen the tab,
snap 13 / 17, open **window 14**. Phase 1 polls
`FUN_801D688C(&DAT_801E46C4, 0, 0)`; cancel -> 6. Confirm: SFX `0x25`, the
applier `FUN_800402F4(effect_class, effect_arg, roster_id[cursor], 0)`, the
ability-bit rebuild `FUN_80042558`, then `FUN_80043048(slot, 1)` consumes one
copy. When the stack runs out (or the item stops resolving, `FUN_8003043C`) a
~20-frame timer phase runs (`DAT_801E46D0` as the accumulator against the
frame delta `DAT_1F800393`) before returning to the list - or to sub-screen 5
when the bag emptied.

**Single-target apply `FUN_801D8308`** (sub-screen 0xA). Same shape with a
navigable hand: script `0x801E4C48` (identical to `0x801E4C30`), phase 1
`FUN_801D688C(&DAT_801E46C4, party_count, 1)`. A confirm re-checks usability
through `FUN_8003FB10(effect_class, effect_arg, roster_id[cursor])` (failure
buzzes, `801d8480`, cue `0x23`), sets cursor bit `0x1000` and applies through
the same chain (`801d84b0..`). When the applier reports through
`_DAT_8007BB78` (seeded `0xFF` at `801d850c`), script `0x801E4C60` opens
**window 8** and waits for a confirm before closing it (`0x801E4C68`).

The closing press pushes cue `0x36` (`0x801D85AC`) on either mask. The copy
leaves the bag only then: the press falls through into phase 5
(`0x801D85E0`) on the same call, without testing the slide latch. Phase 6 holds the target panel for the same
`0x14` frames as the all-party routine when the stack is gone or the item no
longer resolves; the list slides in after that. Port:
`PauseItemsSession::hold_use` and `field_menu_dispatch::finish_items_use`, for
both routines.

The re-check is the whole target gate: the validator's arm is the item's
effect class, so a heal refuses a member at full HP, an MP restore a fallen
member, and a Hyper-Art book every member but its owner - the book arms
`0x0B..=0x0D` test the slot alone and take a fallen owner. The port's target
confirm asks the same validator for each present member when the session is
built (`menu_validator::item_target_valid`); the effect class's own liveness
rule is only the fallback without the disc table.

The rows are the **present party**, not the roster records. The cursor
kernel is handed the party count (`lbu a1,0x454(s0)` over `0x80084140` at
`0x801D83C0`) and the applier takes the roster id byte the row names
(`lbu a2,0x458(v0)` at `0x801D851C`, `0x80084598 + cursor`); the spell
target cast `FUN_801D9594` reads the same pair (`0x801D964C`, `0x801D96BC`).
The New Game template seeds every record, so the two differ for most of
the game. Port: `field_menu_dispatch`'s session builders list
`World::present_party_list` in order, for the item targets and for the
Magic screen's casters and targets alike.

**Art-learned notice (window 8, `FUN_801DCD58`)**. The template string is in
the overlay's data segment at `0x801E4700` (its only reference is this
renderer's `lui` / `addiu` at `0x801DCD68` / `0x801DCD6C`). Each frame the
renderer finds the first `0xC1` and first `0xC5` markup token (`FUN_8003CBF8`)
and overwrites the byte after each: the `0xC1` operand takes the low byte of
`_DAT_8007BB70`, the `0xC5` operand `_DAT_8007BB78 + _DAT_8007BB70 * 0x40`. It
then draws the message in ink 7 at the content origin with the page mark
(kind 1, mode 1) at `(WX+0xE6, WY+0xD)`. The template sets the art's name in
ink 6 with a `0xCF 6 .. 0xCF 7` pair. The two globals have one writer on this path:
the applier's Hyper-Art-book arm (`0x80042040..0x80042090`) inserts the art
and calls `FUN_80035C00` (`sh a0,0x858(gp)` / `sh a1,0x860(gp)`) with
`a0 = class - 0xB` (roster slot) and `a1` the art id, skipped when the mode
word is `0x15` (battle). So `0xC1` names the learner and `0xC5` is the
arts-name token's `[character, art]` key. Port:
`pause_screens::{notify_window_operands, notify_template_from_menu_overlay}`,
drawn by `engine-ui::pause_menu::art_learned_notice_draws` while
`MenuRuntime::art_learned_notice` holds the beat.

**Preview mode `FUN_801D6A54`** - mode 0 unless the item's kind byte is `2`
and its effect class is `6` (the permanent-stat Waters); then the effect arg
maps `0 -> 1` (Life Water), `5 -> 1` (Magic Water), `1 -> 2` (Power), `2 -> 3`
(Guardian), `3 -> 4` (Swift), `4 -> 5` (Wisdom). Port:
`pause_screens::target_panel_mode`.

**Party target panel (window 14, rect `(174,28,132,176)`, `FUN_801D0520`)** -
replaces the list column during target pick. One block per roster member
(roster byte `< 3`), pitch `0x3E`. Header: name at `WX+0x14`, LV icon at
`(WX+0x58, Yb+2)`, level at `WX+0x68`. The body switches on the preview word
`DAT_801E46CC`:

| mode | body |
|---|---|
| 0, 2, 4, 5 | HP row: ICO `0x3F` at `(WX+0x1C, Yb+0x11)`, current (`+0x106`, tier ink) at `(WX+0x2C, Yb+0xF)`, slash (`FUN_8003C1F8` cell 6) at `WX+0x4C`, max at `WX+0x54` (`801d0764..801d07d4`). MP row (ICO `0x40`, `+0x10A` / `+0x108`) at `Yb+0x1E` / `Yb+0x1C` (`801d07ec..801d0850`) |
| 1 (Life / Magic Water) | both rows as `eff_max ( base_max )`: tags ICO `0x64` / `0x3F` (HP), `0x65` / `0x40` (MP) at `WX+0x14` / `WX+0x28`; effective max (`+0x104` / `+0x108`) white at `WX+0x38`; teal parens (cells 7 / 8, ink 5) at `WX+0x58` / `WX+0x80` around the base max (`+0x11C` / `+0x11E`) at `WX+0x60` (`801d0658..801d0850`) |
| 2..5 (stat Waters) | after `FUN_801CF650(roster_id)` at `801d0854`: `LBL eff ( base )` - label (`0x801CE9A0..B0`) at `WX+0x1C`, aggregator word (`DAT_801EF08C/90/94/98/9C`, clamp 999) at `WX+0x44`, parens at `WX+0x5C` / `WX+0x7C` around the record base stat (`+0x124..+0x12C`) at `WX+0x64`. Modes 2 / 4 / 5 draw one row at `Yb+0x29` (ATK / SPD / INT); mode 3 skips the MP row (`801d07e4`) and draws UDF at `Yb+0x1C` and LDF at `Yb+0x29` (`801d08a4..801d0c38`) |

The modes are the Water previews only; restore items use the plain mode-0
panel. Hand (`801d0c40..801d0c94`): `DAT_801E46C4` bit `0x4000` hides it,
`0x2000` draws it on every row, else the low 12 bits pick the row; bit
`0x1000` selects the static variant; drawn `FUN_8002B994(0, variant, WX, Yb)`.

A second renderer, `FUN_801D56FC`, draws the equip-recipient form of this
panel (window 36): a header plus one row per member, greyed when the item's
equip mask (`0x80074F68 +6`) misses `DAT_801E43F0[member]` - the shop's
buy-recipient test.

Port: `engine-ui::target_panel_draws_for` / `target_panel_sprites_for`, fed by
`pause_screens::target_panel_view_model` and, on the Magic screen,
`spell_target_panel_view_model_of`. The panel takes only the list's place: the
command and info windows stay up behind it on Items, the caster and info windows
on Magic, and the group flow `0x10` puts the hand on every row
(`menu_items_target_kor_retail`, `menu_magic_group_kor_retail`).

<a id="an-apply-screen-outlives-its-use"></a>

## Staying on the apply screen

`FUN_801D7FF8`, `FUN_801D8308`, `FUN_801D9280` and `FUN_801D9594` apply, then step
back to their own cursor step while the stack lasts (or the caster can pay) and
`FUN_8003043C` / `FUN_8003053C` still finds someone the item or spell would affect.
Otherwise the screen returns to the list after a twenty-count hold, or to the
command window once the bag holds nothing. A pad walk from `kor_field_route_walk`
shows it: Healing Berry on Vahn stays on `0x0A` while Gala is short of HP, and the
next use goes back to `0x06`. All-party items have a confirm of their own in both
contexts, `0x09` in the field and `0x66` in battle.

Port: `field_menu_dispatch::resume_after_use` applies the outcome and rebuilds the
session on the world it left, `PauseItemsSession::resume_use` and
`SpellMenuSession::resume_cast` put the hand back, and
`InventoryUseState::AllPartyConfirm` is the confirm. A spell-level or art notice
takes the session's finish path instead, so its screen returns to the root; the
hold before the list is not modelled.

**Door of Light `FUN_801D8A58`** (sub-screen 0xB, class `0x80`). Phase 0
zeroes the confirm cursor `DAT_801E46D0` (**Yes** default) and opens window 10
(script `0x801E4CBC`; renderer `FUN_801D1DAC`, rect `(76,100,168,40)`). Yes
consumes one `0x88` (`FUN_80042310(0x88, 1)`, `801d8b20`) and exits the menu:
`DAT_801E46A0 = 0xF2` (fade) + outer exit code `_DAT_8007B43C = 4`
(`801d8b5c..801d8b6c`), the dungeon-escape handoff. No / cancel -> 6.

**Door of Wind `FUN_801D8B90`** (sub-screen 0xC, class `0x81`). Phase 0 parks
the kernel and saves the Use-list scroll (`_DAT_8007BB98/90 ->
DAT_801EF070/74`, `801d8bd8..801d8bf8`) and closes the tab and the item list;
phase 1 waits for them to leave, zeroes the scroll and opens
**window 11**, the destination list (same rect as list 15, content id
`0x19`); phase 2 re-arms the kernel; phase 3 on a pick reads the 6-byte
quick-travel record `0x80073A98 + slot*6` (`legaia_game_tables::worldmap_menu`) and
stages `+2 -> 0x80084628`, `+4 -> 0x80084624`, `+5 -> 0x8008462C`
(`801d8c88..801d8ccc`), consumes one `0x89` and exits with code
`_DAT_8007B43C = 5`, the world-map warp. Cancel restores the scroll -> 6.

**Leaving the menu.** Both Doors run the exit's program on their own press
(`0x801D8B14..0x801D8B1C`, `0x801D8CD8..0x801D8CE0`): every window starts to
slide off on that frame, one frame earlier than after a cancel on the root list,
and the exit code is written once they are gone. Port:
`FieldMenuSession::close_from_sub`, `MenuSlideLock::exit_on_press`. The list and
the confirm window over it leave together, so the text under the confirm is cut
only after both have their place for the frame (`pause_overlap_cut_late`).

The travel art that follows is spawned ahead of its opener effect on one actor
list, so it reads the opener's busy flag a pass late, and it runs behind the
player's own tick, whose settle pulls the lifted player back by 12 a vsync
(`World::tick_pause_session`).

**Incense `FUN_801D8D94`** (sub-screen 0xD, class `0x82`). Window 12 Yes / No
(script `0x801E4CE4`; renderer `FUN_801D1F10`, rect `(76,88,168,54)`), cursor
seeded Yes. Yes consumes one `0x8A` (`FUN_80042310(0x8A, 1)` at `0x801D8E68`,
before the applier) and calls `FUN_800402F4(class, arg, roster_id[cursor], 0)`
with class / arg read from Incense's own effect record (`lbu` at `801d8e78`),
then returns to the Use list - no menu exit.

The applier's class-`0x82` arm (`0x800421A0`) is `jal 0x80046870`: add `0x40`
to `_DAT_8007B600` (`gp+0x2E8`), cap at `0x100`. That word is the **Incense
window**, counted in walk ticks:

- the field walk tick `FUN_801D0B90` decrements it once per running tick
  (`0x801D0CD4..0x801D0CE8`);
- the region encounter roll `FUN_801D9E1C` skips the whole roll while it is
  non-zero (`0x801DA174`) - after the region's battle-setup half, before the
  rate scale, so the step counter does not drain;
- the Use list greys the row at `>= 0xE0`: validator arm `0x82` is
  `FUN_80046898`, `_DAT_8007B600 < 0xE0`.

So one Incense suppresses encounters outright for `0x40` walk ticks and uses
stack to `0x100`. On the tick the window reaches zero the walk tick installs
the field-overlay record `0x801F2278` (kind `0x0B`) as the entry context,
raises the movement lock and spawns the submode actor, whose table
`0x801F33A4` maps kind `0x0B` to handler `0x32`, `FUN_801F1E48` - a
three-state **wear-off notice**: state 0 shows window record 16 (descriptor
`0x801F3294`, painter `FUN_801F1B64`, string `0x801CF1A4` = the `0xC2 0x8A`
item-name escape plus the "effect is gone" line); state 1 waits for confirm /
cancel, plays cue `0x20` and hides the window (`0x801F32A4`); state 2 zeroes
`_DAT_8007B450` and retires. See
[script-vm.md](../script-vm/overlay-0897.md#which-screen-a-sub-op-opens-the-table-at-0x801f33a4).
The overworld runs the same walk tick (`FUN_801D1344` calls `FUN_801D0B90` at
`0x801D16EC`), so the window drains and the notice fires there too.

**Throw Out list `FUN_801D8734`** (sub-screen 7). Phase 0 re-points the live
list window from descriptor 15 to 16 (live `+0x8` write; same rect, content id
`0x22`) and runs the enter script; phase 1 arms the kernel; phase 2 stages the
hovered slot and polls. Cancel restores descriptor 15 -> 5. A pick closes
command window 13 and opens **window 9** with the confirm cursor
`DAT_801E46D0` seeded to **1 ("No")**. Phase 3 navigates
`FUN_801D688C(&DAT_801E46D0, 2, 1)`; Yes (SFX `0x37`) zeroes both bytes of the
selected bag pair - the whole stack, no compaction - then fixes up the scroll
(deleting the last row steps selection and scroll back one) and closes the
confirm. An empty rescan restores descriptor 15 and drops to sub-screen 5.

**Throw Out confirm (window 9, rect `(14,38,144,54)`, `FUN_801D1B20`)** -
drawn from the staged slot (`_DAT_8007BB88`): the item name (CLUT 7, the
item-table `+4` string) at `(WX, WY)`; the count (min-1-digit `FUN_80034B78`)
at `WX + 8 + name[0]*0xC`; "You are about to" 8 px past the count (16 px for a
2-digit count); "Throw out?" at `(WX+6, WY+0xE)`; then CLUT 5 "Yes" at
`(WX+0x3C, WY+0x1C)` and "No" at `(WX+0x3C, WY+0x2A)` with the hand at
`WX+0x28`.

`name[0]` is the first **byte** of the name (`lbu v1,0x0(a1)` at `0x801D1BB4`,
off the pointer just handed to the string writer), read as a glyph count. The
names on this disc carry no count byte - they open on a letter - so the pen
lands several hundred pixels right of the screen, and neither the count nor
"You are about to" is seen: the window reads as the item name over "Throw
out?" ([the oversight](../../reference/glitches/items-and-equipment.md#the-throw-out-confirm-loses-its-count)).
A `0xF1` second byte re-seats the pen off a party member's name (`+0x2A7`); no
item name carries one.

The port seats them the same way (`throw_confirm_count_x`), held to the routine
by `crates/retail-exec/tests/items_panels.rs`: seated after the name, the line
runs out of the window and across the item list. The
strings are in the rodata pool (`@You are about to` at `0x801CEA60`, then
`@Throw out?` at `0x801CEA74` / `@Yes` / `@No`). Port: the confirm draws them
from `pause_screens::ThrowConfirmLabels` (installed by
`World::install_menu_overlay_tables`), `@` lead kept; disc-gated oracle
`pause_learned_content_ladder::the_throw_out_confirm_draws_the_overlay_labels`.

Port of the Items screen. Session: `pause_screens::PauseItemsSession`
(command / list / throw-out focus, page flip, No-default confirm, whole-stack
discard) and `SpecialUseSession` for the three special routes, entered through
`special_use_route_for_item`. Text comes from the executable via
`pause_screens::MenuTextTables` (`World::install_menu_text`); Arrange ranks
via `World::install_menu_overlay_tables`. Draws:
`engine-ui::items_screen_draws_for` / `items_screen_sprites_for`,
`items_throw_confirm_draws_for`, and `confirm_prompt_draws` for windows 10 /
12 at their descriptor rects. Outcomes land through
`field_menu_dispatch::{apply_inventory_outcome, apply_pause_items_outcome}`.
Specifics:

- **Door of Wind** rows come from `field_menu_dispatch::warp_destinations`,
  the same walk as `FUN_80030628` case `0x19`: skip a record whose `name_idx`
  repeats the last accepted row's, gate on system flag `record[1] + 0x20`,
  keep the record ordinal as the row identity (retail pushes string id
  `0x8000 | index`). A pick writes `World::menu.pending_warp`;
  `World::drain_staged_menu_warp` resolves the scene on the next tick (a miss
  logs retail's `UNFIND MAP NUMBER %d` and drops the use).
- **Incense**: each commit tops `FieldLocomotion::walk_regen_window` up through
  `engine-system::incense_window::top_up_cooldown`; `World::on_field_step` and
  `World::tick_world_map` skip the region roll while it is open; the zero edge
  raises `World::raise_incense_notice` (the ported `FUN_801F1E48`), drawn by
  `engine-ui::incense_notice_sprites_for` / `incense_notice_text_draws_for`
  with the line read off the disc.
  The notice is field-overlay panel window `16`, and every panel window
  past the four pause-menu records names frame style `3` in its config's
  `+0x06` halfword (`0x801F2B98`); `FUN_80032434` copies it to the live
  window's `+0x1D` (`0x80032490` / `0x80032604`) and the walker
  `FUN_80031D00` stages it before the box (`0x800323D8..0x800323E4`). Record
  `3` is the class-0 frame, byte for byte record `0x44`, so the notice is the
  blue marble in the gold border over its content rect, not the reading box's
  gradient (record `0x61`). A retail state holds it
  (`field_kor_incense_notice_retail`). The painter ends on
  `FUN_8002B994(1, 1, x + w - 0x10, y - 2)` (`0x801F1BA4..0x801F1BC4`):
  kind `1` is the dialogue pager's two-frame page mark, animated through the
  primitive's global per-kind frame and timer, so the notice steps the same
  `CursorSprites` the pager does (`World::incense_notice_mark`) and the panel
  draws `ATLAS_RECT_ADVANCE_ICON[frame]` at `(0x10E, 0x1E)`. The retail state
  holds kind `1`'s last position at exactly that pair (`0x80073D30`). The
  art-learned painter `FUN_801E733C` draws the same mark at
  `(x + w - 0x10, y + h - 0x0E)` (`World::art_notice_mark`).

- **Row ink** follows the kernel's [row-ink rule](submenus.md#the-kind-4-list-kernel-scus-fun_80032a44):
  each `PauseItemRow` keeps its slot's dim / alt-ink bits from both builds
  (`World::bag_use_rows`, `World::bag_throw_out_rows`), and
  `items_screen_model` inks the page through `menu_list_rows::list_row_ink` -
  all white in command focus (the list parked), the Use build's bits in the
  Use list and the special routes, the Throw Out build's in the Throw Out
  list and its confirm. The Magic list does the same over the spell build's
  admissibility (`SpellRowView::admissible`). Disc-gated oracle:
  `pause_learned_content_ladder::list_rows_take_their_build_time_ink_once_the_hand_is_in_the_list`.
- The **Door of Wind** rows are class `0x8000`, which the kernel draws as a
  bare name: `ItemsScreenModel::show_counts` is `false` there and the row
  draws no count column.
- The **Door of Light / Incense prompts** are the overlay's own strings:
  `FUN_801D1DAC` draws the pool string at `0x801CEA94` at `(WX, WY)`;
  `FUN_801D1F10` draws `0x801CEAB4` at `(WX, WY)` and `0x801CEAC8` at
  `(WX+0xC, WY+0xE)`; both then draw Yes / No (`0x801CEA84` / `0x801CEA8C`,
  ink 5) at `WX+0x44` with the hand at `WX+0x30`. The Incense line carries a
  `0xC2 0x8A` item-name token. The pool strings open with `@`, a width-0
  blank glyph neither the expander nor the renderer special-cases, so each
  line's first visible glyph sits one pixel past the pen. Port:
  `pause_screens::UseRoutePrompts` (installed by
  `World::install_menu_overlay_tables`), expanded against the disc item
  table in `engine-screens`. Disc-gated oracle:
  `pause_learned_content_ladder::the_incense_confirm_draws_the_overlay_prompt_lines`.

# Kernel differential findings: menus, windows and shops

Part of [the retail kernel differential](../retail-kernel-differential.md): the bag, the Items,
Equip, Status and Magic screens, the window and list kernels, the pause menu's painters and the
shops. Each entry states what retail's routine does and, where a run exposed one, the defect in
the port. The defects are fixed unless the entry says that the port differs on purpose. A name in
parentheses is the test under `crates/retail-exec/tests/`.

## Items and the bag

### Bag accessors

The bag's accessors run as a stream of mixed operations. Normalize, `FUN_800423E0`, is one pass
with two cursors and does not close every gap, so one call can leave an empty slot, and the slot
order after it differed from the port's. The slot add `FUN_80042FE8` (`save_leaves`) refuses a
slot at or past the window's end, which the port did not test.

The window selector `FUN_8004313C` gives a lone character part of the bag. The live game never
called the port's version, so a lone character saw the whole array.

### Take-item fallback and shouts

`FUN_800430AC` walks the present-party list at `0x80084598`. The port walked the whole roster, so
a script could take an accessory off a member who was not in the party. The shout selector
`FUN_8004C140` matches over every roster id and action constant.

### Use list

The probe `FUN_8003043C`, which decides whether an item is lit (selectable), runs with the action
validator live beneath it over every item usable in the field. Retail uses the validator's result.
The port used the effect in its catalog, so three groups of rows were wrong:

- An MP restore was lit for a fallen member, a stat seed for a member already at the stat's cap,
  and an arts book for a party without its reader (classes `0x0B..0x0D` match one roster id).
- The Doors did not read system flags `5` / `6`.
- The Items screen's confirm used the same substitute, so it could use an item whose row was grey.

The probe now runs the ported validator over the roster records. The party heal's walk treats a
present id of `3` as a dead member. Out of battle the validator's pointer arrays have only three
entries, so retail reads old stack contents there. The spell twin `FUN_8003053C`, which greys a
Magic row and refuses its cast, matches with the same set-up.

### Applying an item

The apply screens `FUN_801D8308` and `FUN_801D7FF8` run from the confirm through the applier, the
aggregator, the bag's by-slot consume, the re-probe and the exhaustion timer, against the field
menu's Items session on a `World`. Retail runs the action validator on the picked member. The port
tested only that the member was alive, so it used up a healing item on a member at full HP and an
MP item on one at full MP, accepted any member for a Hyper-Art book, and refused a book's owner
while that owner was down. The records, the bag, the cue and the screen it returns to (the target
rows, the Use list or the command window) match.

### Target panel

`FUN_801D0520` (`target_panel`):

- The Life / Magic Water preview draws a `MAX` tag (icons `0x64` / `0x65`) before the HP / MP
  label, which is twenty pixels further right than it was in the port.
- A stat preview's left value is the menu block's word, equipment included. The port used the bare
  record stat.
- The plain HP row's ink follows the status word.

### Throw Out window

`FUN_801D1B20` (`items_panels`) puts the bag count and the window's first prompt line at `WX + 8 +
name[0] * 12`. It reads the name's first byte as a glyph count, and on this disc the result is
hundreds of pixels right of the screen ([the window](../../subsystems/field-menu.md)). The port
draws both after the item name on purpose. Retail's position is kept in a kernel that only the
differential runs.

### Arrange and item windows

The Arrange kernel `FUN_801D64A8` matches the port's sort over every window. Retail sorts the bag
itself. The port sorted only the screen's rows, so the next Items screen, the battle window and
the save kept the old order. The equip session takes the last of a stack through retail's by-slot
consume, which empties the slot; the port left an `(id, 0)` stack.

## Equip and Status screens

### Menu stat block

The seeder `FUN_801CF5D0` and the summer `FUN_801CF650`, which the Status page, the Equip compare
columns and the shop preview draw from, match `menu_stat_block` over the disc's equipment table.

### Best Equipment

`FUN_801CF88C` / `FUN_801CF760` pick the best piece in slot order: in a tie the first slot wins,
and taking the last copy clears the id and leaves an empty slot. The port walked the bag in id
order and zeroed the count.

### Equip candidate

`FUN_801D9C14` is entered, armed and run one frame per candidate row, with the stat aggregator
live beneath it.

- Retail writes the candidate into the record and runs the aggregator before it sums window 25's
  trial block. The port summed the live window without the candidate, so an accessory's HP, MP or
  stat boost never appeared as a rise on the Goods rows.
- The Remove row stages `-1`. The port staged `0`, so on an accessory row the panel did not fall
  back to the worn piece's stat rows.
- Retail has a fault that the port does not reproduce. The trial's aggregator lowers a current HP
  or MP above the trial maximum, and the restore never raises it back, so moving the cursor over a
  candidate that lowers a maximum also lowers the character's current value for good.

The shop's party column `FUN_801D4C28`, run with its summer and the aggregator, matches the port's
members, notes and arrows. The commit log's launch leaf `FUN_801DB7B0` matches the record that the
glide stepper then walks.

### Equip main window

`FUN_801D21C0` (`equip_main`): when the hand is on a filled slot row, the renderer moves its own
window record by `(+0x94, +0xC)`, runs the shared item panel on the worn id and draws the frames
of two shade boxes. The port had no such panel, so it showed nothing about a worn piece until its
candidate list was open. The Best Equipment change arrow is the command-arrow cell under ink `0`,
where the port drew an ASCII pair. The compare panel's HP / MP rows draw an icon pair, which
neither host drew.

### Status pages

| Page | Retail | Port's defect |
|---|---|---|
| Condition panel `FUN_801D33D8` (`status_page`) | The parenthesised HP and MP read the record-side pair `+0x11C` / `+0x11E` | Printed the live maxima, so an HP or MP percent accessory showed the boosted figure twice |
| Magic list (`status_page`) | While a spell is latched for an exchange, the other rows are grey (`0x801D42B4`) | Drew every row white |
| Both list pages | The empty-list line is placed relative to the window record | Was `0x13` px too low, outside the page body |
| List-order page in `FUN_801DA2A0` | Tests its page keys Right then Left, so both together page forward and back | Took Right alone |
| Pager in `FUN_801DA2A0` | Turns Left and then Right on one frame, so both together change nothing | Took Left alone |
| Status renderer's more-rows arrows | The Magic page's row count is stored only if there is a Ra-Seru, so a page without one draws no down arrow | Counted the spells regardless |

Retail reopens Status on the page it last showed, and the port opens it on the first. The Skills
page matches: the Goods rows that grant a passive under `0x40`, their pictograms, the three
strings a row and their inks, and the "no skills" line. The Moves page matches too.

## Magic screen

### Casting from the menu

The single-target and group commits `FUN_801D9594` / `FUN_801D9280` run against the Magic
sub-session and `apply_spell_outcome`. The applier `FUN_800402F4` caps the heal at its
level-scaled amount. The port healed a catalog placeholder (`MP * 8`, `MP * 6`), so 122 of 125
casts wrote different records. It also charged MP for a cast on a member already at full HP, which
retail's confirm refuses through the validator.

### Caster picker

The picker does not read Start. In the port, Start cancelled it. This was removed.

### Spell level

The Magic info window prints a spell's level through the template `$<digit>`. `$` is the font's
one-glyph "Lv" ligature, which the port spelled out as two letters.

## Window and list kernels

### Window interpreter

`window_vm` runs the interpreter `FUN_801D6628` with its SCUS window-list helpers live over a bump
heap. It chains every program that the overlay scan recovers at random, and generated ones over
every opcode, and compares the whole list node by node after each program. Three rules were
missing from the port's window model:

- The creator copies the descriptor's class word into the window's style. The port used style `0`.
- It calculates the screen edge from which the window slides in.
- Closing a window that is already closing does nothing, and closing a sliding one reverses its
  progress. The port restarted both from frame `0`.

The motion pass `FUN_80031AE4` runs in the same harness, frame by frame, with programs run between
passes, at frame deltas of `1` to `3`. The latch `_DAT_8007BB80` that it leaves is compared with
every node. `MenuWidgetState::step_motion` matches, and the menu's window-slide input lock
([field-menu.md](../../subsystems/field-menu/submenus.md#the-window-slide-input-lock)) relies on
it.

The window emitter `FUN_8002C69C` draws nothing for a centre rect of zero by zero.

### List kernel

`FUN_80032A44` tests its four directions as an else-if chain, so if two are pressed on one frame,
the cursor moves once. The port applied every pressed bit in turn. Its confirm cue overwrites the
cue ring's last slot, where its cancel queues a new one.

The header and page triangles are placed from the live node `(174, 36, 131, 120)`. The port's
battle item and magic lists drew both one pixel low and the next-page triangle one pixel left,
because their positions had been measured in a capture.

### Cursor auto-repeat

`FUN_80035C24` repeats a held direction. At first it had no port, so no list in the game repeated,
and buying ninety-nine of an item took ninety-eight presses, or nine and eight. After it was
ported, its word `_DAT_8007BB84` still did not reach a host correctly. `InputState::set_pad`, the
entry that every host takes, passes the raw pad word, and the routine masked it with the packed
layout's chord (`0xF00F`: the d-pad and the shoulders once byte-swapped). A held direction never
repeated, and a held face button, Start or Select fired again as a direction: a Cross held for a
third of a second moved down a list. The mask entry now runs the repeat on the packed form.

### Hand sprite modes

The top-level command list and the Equip main window draw each hand in the mode given by the
cursor word. `FUN_8002B994` uses mode `0` (static) with bit `0x1000` and mode `1` (the idle bob)
otherwise. With bit `0x2000` a hand is drawn on every row in mode `4`, which bobs with the vsync
counter. The port drew one static hand. `pause_root` and `equip_main` check every hand's row and
mode. The cursor sprite matches over frame and bob (`cursor_sprite`). Mode `0` draws frame zero.

### Decimal writers

`FUN_80034B78` / `FUN_80034E4C` (`menu_numerals`) handle each of nine places separately. If a
value is wider than its field, the non-zero digits that do not fit are printed at the pen
position. Six copies in the port right-aligned a string, which stacked those digits on the first
cell, and the zero-padded writer cut the value to its field. One kernel, `decimal_field_cells`,
replaces them. In the same case, the number records of the window walk `FUN_80031D00` leave out a
figure's interior zeros above its field; the port's right-aligned layout agrees on every figure
that fits. The HP and MP ink tiers `FUN_800349EC` / `FUN_80035EA8` match both hosts' readers.

### Window content lists

The content builder `FUN_80030628`'s shop buy, Goods and landmark lists match, with the dev row
drawer's readouts in `FUN_801EAD98`. Its armament and spell lists match the equip session's
candidate rows and both Magic screens; the armament walk and its stat sort are one kernel, which
the equip session also uses.

## Pause menu painters

The pause menu is the overlay PROT 0899.

### Window inks and cursors

`menu_painters` runs the menu overlay's window painters with every leaf draw logged together with
the ink word `_DAT_8007B454`. The port had ignored this word because it was taken for a draw-order
word.

| Window | Retail | Port's defect |
|---|---|---|
| Yes / No labels, windows 46 and 5 | Ink `5` (teal) | White |
| Window 34 | For a passive of `0x40` and above, the item's own description is used | `description_source` returned none |
| Options popup | Every row but the cursor's is drawn in ink `0`; the cursor is the hand sprite | Scaled each row's own colour, and printed `>` |

The top level's three windows match (`pause_root`): the command list, the money and play-time box
and the party panel. So do the counters, prompts, tabs and shop panels, the command arrow
`FUN_8003C310` and the pictogram emitter `FUN_8002C488`, which are compared with the cells of the
menu atlas. The emitter's block-CLUT bit, run over the plain element badges, agrees with the
atlas.

### Field party HUD

`FUN_801D0D38` (`field_hud`) uses the MP rule for the MP pair, so a fallen member's MP keeps its
own colour tier. The port painted it red.

### Yes / No and notice screens

With the window helpers live, the sub-screens that wait on them run frame by frame
(`save_subscreens`): the terminal screen `FUN_801DD12C`, the Yes/No screens `FUN_801D6D38` /
`FUN_801D8A58`, the notice `FUN_801DD1B8` and the release wait `FUN_801DD26C`, with the list
kernel `FUN_801D688C` beneath them. The save screens' Yes/No questions never set the start of
their cursor. The pause menu's own ready check, compared with the same `FUN_801D6D38`, moved on
Left and Right, stopped at the ends and moved before it confirmed. Retail runs the list kernel
over two rows. The cursor moves on Up and Down and wraps, and confirm and cancel are tested before
any move.

### Menu routines that match

The equip applier `FUN_801E5A08`, the root picker, the notify window, the Options popup, the
list-row resolvers and the cold reset match on their first run.

## Shops

### Quantity steppers

Buy `FUN_801DB7F4` and sell `FUN_801DBD94` match the port's sessions and the runtime's purse and
bag writes over generated pad scripts, bounds and stacks. One arm differs on purpose. With 99
held, retail opens the buy stepper with a bound of `0`, buys the one copy it starts on and takes
the gold, although no copy is added. The port refuses the buy. In a game the list refuses a row
with 99 before the stepper opens ([shop.md](../../subsystems/shop.md#screen-composition)), so the
arm is not reached.

The sub-screen machine `SaveScreenMachine` runs frame by frame against retail's
(`menu_subscreens`). The quantity spinner `FUN_801DBC5C` sets its list result to `1` again on the
frame on which it finishes, so that frame does not change the screen. The port changed the screen
according to whatever was in the word. The mode select's Buy row clears only the staged item,
quantity and list result; the port cleared the staged slot too.

### Sale price

Retail pays the stepper's `(item-table price * qty) >> 1`. In the port, the sale on Confirm
(`ShopSession::try_sell`) used a price per unit from the shop's stock.

### Shop windows

The root window `FUN_801D4868` (`shop_panels`) draws its hand on the pen line. The port's composed
picker drew it two pixels higher. The buy / sell list hand is on its row's pen line, as the list
kernel places it at `0x80032F84`, and the sell panel `FUN_801D5AE8` matches. The buy list's cancel
and waiting verdicts agree with the shop runtime.

### Casino prize counter

`FUN_801DC1CC` (`prize_exchange`), over every block of the disc's table, stores state `3` on the
Yes press and commits on the next frame, which does not read the pad. The jingle therefore plays a
frame after the Yes press, which has no sound. The port committed on the press.

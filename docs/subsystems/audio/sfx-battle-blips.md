# SFX: battle menu sounds

Part of [audio](../audio.md): the sound each button press makes in the battle command menus, and
where retail queues it.

Almost every press in the battle command flow plays a short sound. Two routines queue them. The
flow SM `FUN_801D0748` calls the cue dispatcher `FUN_8004FCC8`, which stores `id - 1` on the ring
for an id below `0x40` (`0x8004FD9C..0x8004FE28`), so its three ids play descriptors one lower
([every site](#every-press-surface-by-surface)):

| Dispatcher id | Ring id | Meaning |
|---|---|---|
| `0x21` | `0x20` | a commit; most arms reach it through the shared tail `0x801D20D4` |
| `0x22` | `0x21` | a cursor step |
| `0x23` | `0x22` | a cancel or a refused arm; most arms reach it through the shared tail `0x801D2968` |

The item and magic windows are list windows run by the SCUS list kernel `FUN_80032A44`, the second
routine, which writes the ring itself ([`field-menu.md`](../field-menu.md)). The flow states read
the kernel's mode word `0x8007BB94` (`3` cancelled, `2` chosen): the item window's at
`0x801D17F8`, the magic window's at `0x801D1B78`.

<a id="every-press-surface-by-surface"></a>

## Sounds by screen

The table is read off `FUN_801D0748` and the list kernel. The retail column is the id on the ring
(the dispatcher's argument less one, or the kernel's own word), and the port plays the same
descriptor on every row.

| Surface | Press | Ring id | Site | Port cue |
|---|---|---|---|---|
| Round prompt `0x1E` | Left or confirm (`Begin`), Right (`Escape`) | `0x20` | tail `0x801D20D4` | `Confirm` |
| Flee confirm `0x32` | Left (run) | `0x20` | `0x801D1158` | `Confirm` |
| Flee confirm `0x32` | cancel or Right | `0x22` | `0x801D1130` | `Back` |
| Ring `0x28` | Up (`Item`), Right (magic), Down (`Spirit`) | `0x20` | tail `0x801D20D4` | `Confirm` |
| Ring `0x28` | Left or confirm (`Attack`) | `0x20` | `0x801D15D0` | `Confirm` |
| Ring `0x28` | a refused arm | `0x22` | tail `0x801D2968` | `Back` |
| Ring `0x28` | cancel (step back a member, or back to the prompt) | `0x22` | tail `0x801D2968` | `Back` |
| Ring, cross-button option | a direction that moves the highlight | `0x21` | `0x801D082C`, `0x801D08D0`, `0x801D0988`, `0x801D0A40` | `Cursor` |
| Attack mode `0x78` | Left or confirm (`Auto`), Right (`Command`) | `0x20` | `0x801D17CC`, `0x801D175C` | `Confirm` |
| Attack mode `0x78` | cancel | `0x22` | tail `0x801D2968` | `Back` |
| Arts entry `0x50` | an arrow the entry takes | `0x20` | `0x801D1F98` into the tail | `Confirm` |
| Arts entry `0x50` | an arrow its limb's Rot refuses | `0x22` | `0x801D1EA0`, `0x801D1EE8`, `0x801D1F30`, `0x801D1F78` | `Back` |
| Arts entry `0x50` | confirm on an entered or preseeded string | `0x20` | tail `0x801D20D4` | `Confirm` |
| Arts entry `0x50` | the advance off an exhausted gauge | none | `bne` at `0x801D20CC` | none |
| Arts entry `0x50` | cancel (drop an arrow, or leave) | `0x22` | `0x801D2104` | `Back` |
| Arts entry `0x50` | Triangle (the arts list window) | none | `FUN_801D3748` calls no cue routine | none |
| Target cursor `0x5A` | a step onto another seat | `0x21` | `0x801D263C` | `Cursor` |
| Target cursor `0x5A` | confirm | `0x20` | `0x801D22B0` | `Confirm` |
| Target cursor `0x5A` | cancel | `0x22` | `0x801D2320` | `Back` |
| Item `0x3C`, magic `0x46` lists | Up, Down | `0x21` | kernel `0x80032C74` | `Cursor` |
| Item, magic lists | Left, Right when the page flips | `0x21` | kernel `0x80032B9C`, `0x80032C68` | `Cursor` |
| Item, magic lists | confirm on an enabled row | `0x20` | kernel `0x80032D24` | `Confirm` |
| Item, magic lists | confirm on a greyed row | `0x23` | kernel `0x80032D0C` | `Buzz` |
| Item, magic lists | cancel | `0x37` | kernel `0x80032D74` | `ListCancel` |
| One-enemy sub-cursors `0x5B` / `0x5C` | a step onto another seat | `0x21` | `0x801D263C` | `Cursor` |
| One-ally sub-cursors `0x64` / `0x65` | Left, Right (a party of two or more) | `0x21` | `0x801D2BE8`, `0x801D2C78` | `Cursor` |
| The eight sub-cursors `0x5B..0x5E`, `0x64..0x67` | confirm | `0x20` | `0x801D24AC`, `0x801D2690`, `0x801D2828`, `0x801D29B8`, `0x801D2AA4`, `0x801D2D6C`, `0x801D2E5C`, `0x801D2FDC` | `Confirm` |
| The eight sub-cursors | cancel | `0x22` | `0x801D2560`, `0x801D26F4`, tail `0x801D2968` (`0x5D`, `0x5E`), `0x801D2A1C`, `0x801D2B58`, `0x801D2DD0`, `0x801D2F10` | `Back` |
| Commit screen `0x6E` | Left or confirm (`Begin`) | `0x20` | `0x801D31A4` | `Confirm` |
| Commit screen `0x6E` | Right or cancel (`Reselect`) | `0x22` | `0x801D3054` | `Back` |
| Spoils window | a level gained | `0x50` | `FUN_8004E568`, `0x8004F6E8` | `dispatch_battle_cue(0x50)` |
| Spoils window | the page presses | none | `FUN_8004E568` calls the dispatcher nowhere else but for the victory voice (`0x8004FAE8`) | none |

## Rules behind the table

### Arts entry

An arrow plays the commit sound, including one the gauge cannot pay for. The arts entry stores the
arrow in `ctx[+0x1A]`, runs HUD step `0xB` and jumps to the commit tail
(`0x801D1F80..0x801D1F98`). Step `0xB` returns ahead of its append when the gauge cannot pay the
arrow, and the tail still runs. Only the advance off an exhausted gauge is silent: the
`bne s0,zero,0x801D3290` at `0x801D20CC` steps over the tail.

### Refusals on the command ring

The ring's Magic arm refuses in three cases, tested in this order:

1. The member has no Ra-Seru: the marker `ctx[+0x25F + member]` is zero (`beq v0,zero,0x801D2968`
   at `0x801D1420`). The refusal sounds and the ring stays up; no empty window opens.
2. Curse (`+0x16E & 0x1000`, `0x801D1440`).
3. The special word's `0x200` (`0x801D1454`).

The port treats a member who knows a spell as having a Ra-Seru whatever the equipment byte holds.
The two never differ on a disc save, and a scene-picker party with the Seru cheat keeps its Magic
arm.

The Item arm's one refusal is the special word's `0x100` (`0x801D1370..0x801D137C`), an arena
course rule. `Attack`'s is three rotted limbs (`0x801D1560..0x801D156C`).

### List movement

A list step sounds whether or not the hand moved. The kernel's Up and Down arms both reach the
queue at `0x80032C74` on every path, a one-row list included. A page flip queues only when `top`
moves (`blez` at `0x80032B98`, the `slt` at `0x80032C2C`). The hand wraps inside its eight-row
page, and Left / Right is the only way to another page.

When a step and a confirm fall on one frame, the confirm sounds, because the kernel writes its
confirm word over the slot it last queued (`lh a0,0x15a(gp)` at `0x80032D14` / `0x80032D2C`). A
slot latched on an earlier frame has been aged to `-1` by `FUN_8001698C` before the kernel runs,
so the overwrite then acts as a push. The port's one cue a frame, with the press taking
precedence, gives the same sound.

### Greyed rows

The list builder decides which rows are greyed, and confirming one plays the buzz.

- **Spells:** the battle arm of the spell list builder writes a row disabled unless the spell
  record's `+2` carries the battle bit `0x4` and the caster's MP covers the discounted cost
  (`0x800310A0..0x800310D0`). An unaffordable spell therefore buzzes in the kernel, and the flow
  state's own MP test at `0x801D1C10` never meets one. Every costed record of the disc's spell
  table carries the bit, so MP alone greys a spell.
- **Items:** the descriptor's battle bit alone
  ([`battle-hud.md`](../battle-hud.md#the-battle-item-window-0x3c)).

### Cross-button command option

With the cross-button command entry on (option `0x800846C8 != 0`), a direction moves a highlight
and does not commit. `BattleCommandSession::walk_highlight` moves the lit arm and consumes the
direction (the table's cursor-step row), and the confirm takes the lit arm.

<a id="the-windows-open-on-row-0"></a>

### Opening row

Both battle windows open on row 0, a greyed row included, and cancelling a target returns to row 0
and not to the row picked. The list kernel places a new list's hand from the selection and scroll
words `0x8007BB98` / `0x8007BB90` (`gp+0x880` / `gp+0x878`, `FUN_80030104` at
`0x800301F0..0x80030220`: the selection clamped to the last row, the top to the selection), and
writes them back every frame (`0x80032DEC`, `0x80032DFC`). In battle the window opener
`FUN_801D388C` zeroes both for every sub-draw step whose record's second byte is `3`
(`0x801D4C14..0x801D4C28`), ahead of the step's window build: steps `5` and `7` (the ring's Item
and Magic arms) and `0x13`, `0x17`, `0x1A`, `0x1C`, `0x1E` (each target surface's cancel back to
its window).

The port opens `BattleSpellSession` on row 0 and returns both windows there on a target cancel.
The pause menu's lists, which no such step resets, keep their row.

<a id="an-empty-list-is-a-text-window"></a>

### Empty lists

A Ra-Seru bearer with no spell opens the battle Magic window as a text panel, and a press of
confirm **or** cancel closes it with cue `0x37`, list mode `3`, back to the ring. Cross cannot
confirm a row there, and no string byte is ever read as a count.

With a row count of `0`, `FUN_80030104` builds no list node: it allocates a text buffer, copies
the window's message into it and marks the window's `+0x14` as `0x80` (`0x80030130..0x800301D4`).
The walker `FUN_80031D00` hands a node whose `+0x14` is set to the caption arm `FUN_80035CB8`
(`0x8003239C..0x800323BC`), so no window with a zero count reaches the kernel's count test
(`0x80032AD8..0x80032AE0`), which would jump straight to the confirm read.

The field's caster picker refuses such a caster before any list opens. The port's empty
`BattleSpellSession` backs out on either press with the list-cancel cue; the retail-exec test
`menu_list_rows::an_empty_battle_magic_window_cancels_on_either_press` runs the builder, the
allocator and one walker pass against it.

### Other ids through the dispatcher

- The dispatcher's de-dup word `0x8007B724` is `gp+0x40C`, the sustained cue the drainer last
  keyed ([the repeat rule](../../formats/sfx-table.md#a-held-sustained-cue-drops-its-repeat)).
  None of the menu's cues is sustained, so it never suppresses one of them.
- Any `id >= 0x100` takes the dispatcher's CD-XA arm whoever calls it. The Cort stage modules'
  cues `0x20A` (968, `0x801F6AC4`) and `0x20B` (969, `0x801F6A70`) are therefore voice clips (slot
  `0x21`, channels `2` / `3`) and not SFX rows. Port: `World::dispatch_battle_cue` is the whole
  dispatcher; the action SM's one-shots and the stage modules call it.
- The sparring tutorial adds no cue of its own. Its hook `FUN_801F6B70` runs on the flow state a
  press has already committed, and neither it nor its box emitter `FUN_801F747C` calls a cue
  routine, so a wrong-lesson pick sounds the commit and nothing else.

## Port

`engine-core::world::battle::command_flow::ui_cues` derives one cue per frame from each surface's
state before and after its input (the command session, the spell and item windows, the arts entry)
and pushes its ring id, which both hosts drain through `AudioDirector::route_world_sfx`. The
kernels are `engine-battle-loop::ui_cues`, and the spell list steps through the same
`list_kernel_navigate_rows` the pause lists and the item window use.

The table's rows are pinned disc-free by `engine-core/src/world/tests/battle_ui_cue_routing.rs`.
`engine-shell/tests/battle_ui_sfx_disc.rs` measures on the play window's frame body that `Begin`,
the `Item` arm, the item list's cancel and the ring's cancel each come due on the ring and key a
voice on the tick of the press.

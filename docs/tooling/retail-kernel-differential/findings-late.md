# Kernel differential findings: text, saves and the front end

Part of [the retail kernel differential](../retail-kernel-differential.md): the dialog pager and
text measure, the naming screen, the save screen and memory card, the title's front end, logos and
the developer menu. Each entry states what retail's routine does and, where a run exposed one, the
defect in the port. The defects are fixed unless the entry says that the port differs on purpose.
A name in parentheses is the test under `crates/retail-exec/tests/`.

## Dialog and text

### Dialog pager

`FUN_801D84D0` runs call by call over generated pages at every frame step and window size. The row
window's pacing, its scrolls and its taps match. The differences are around the change from one
box to the next:

- A page turn on `0x48` closes the box before the next one opens. State `9` puts the row count
  back to three, state `0xA` collapses the box over `0x1000`, and `0x801F273C` keeps it closed for
  `0x18` frame-steps, about two thirds of a second at the field's step. The port typed the next
  box on the second call.
- A press on a box's opening call does nothing. The port took it as a skip.
- On the frame of the press that ends a box when another box follows, retail still draws with the
  row count that op `4C E0` set, because state `9` resets it on the next call. The port drew the
  default three rows.
- On the call that clears the rows, retail draws the empty box at full height before the collapse.
  The port drew no box.
- The pad word is zero while the automatic press counts, the picker slide's frame step is at most
  4, and a picker that is not moving reads its first Up or Down.

The drawn rows match.

### Text width

The measurer `FUN_80035F04`, with its expander, matches `Font::measure` over strings with author
escapes, colour codes, accent cells and newlines at both glyph pads. It disagrees with
`Font::layout` on most of them, because the layout draws `0x5E X` and `0xFF X` as glyphs and gives
`0xCE` its sprite's advance or none. The widths of the balloon spawner and the world-map labels
therefore use the measurer.

### Text expander and line renderer

`FUN_80036514` (`text_width`) copies a `0xC8..=0xCD` lead byte by itself and reads its operand as
the next token. The port had combined the two passes into one. A flag of the routine makes it
leave out colour codes for the measurer.

The line renderer `FUN_80036888` and its two wrappers (`text_writer`) match glyph for glyph. A
label's `0x0E` line pitch comes from the renderer's own `0x7C` step, not from the wrapper's
`0x0D`. The renderer's unit cap, its third argument, is the pager's reveal counter; when a row
that is being typed has colour pairs and sprite escapes, it draws the same units as
`OwnedDialogPanel`.

### Text routines that match

| Routine | Test |
|---|---|
| Typewriter count `FUN_80036044`, with its substitution arms | `glyph_count` |
| Field's text balloon: spawner `FUN_8003C764` and handler `FUN_801DA7F0`, tick by tick | `text_balloon` |
| Message-bar raise through `FUN_801D8DE8` | |

## Naming screen

### Cursor and confirm rules

The naming machine `FUN_801F03F0` (PROT 0897, `name_entry`) runs call by call over generated pad
words, with the renderer `FUN_801E6B34` drawn after every call.

| Rule | Port's defect |
|---|---|
| A horizontal step wraps inside its own row | Continued into the next row |
| A vertical step onto the control row keeps its column | Moved to the button's first cell, so the next step up led to another column |
| The arms are exclusive and ordered: cancel, Start alone, confirm, d-pad | No arm for Start, which jumps to Select and confirms there |
| The confirm prompt has no cancel arm | Cancel left the prompt |
| The call after the Select press reads no pad | |
| Select passes a name of blanks, and the name is kept untrimmed | |
| The screen queues four cues | Played none |
| The prompt is the named character's own line, and the caret needs room for a tenth byte | |

Up from columns 5 or 11 of the control row makes retail loop for ever, but the cursor cannot reach
those cells.

## Save screen and memory card

### Save screen

- **Slide.** `FUN_801E1C1C` draws the browsing pill row at the grey `min(0x801EF120 >> 5, 0x80)`
  and its hand only at a pre-roll of `0x1000`, so on the title's Continue screen the pills fade in
  from black. The port drew them at full brightness, with the hand visible at once.
- **Grid.** `FUN_801E06C0` (`save_grid`) forms each cell's slide base from the previous cell's
  slot. This is visible only in the row at rest and in the slide frames.
- **Confirm.** With its centring drawer `FUN_801E3EE0` and the width measure live, the question
  starts with four spaces, the width of the `No.NN` badge, and is appended by `strcat`. The `No`
  row's string has two trailing blanks. Each line is centred together with its blanks. The port
  centred only the words, so the question was two space widths left of retail and `No` one right.
- **Info panel.** `FUN_801E08D8` (`save_info`) matches once its numeral fields use retail's cell
  rule and the `Time ` label keeps the literal's trailing space.
- **Backdrop.** `FUN_801E02A4` (`save_backdrop`) links two sprites of `192 x 192` and `128 x 255`.
  The port drew both at the art's full height.
- **Composer.** `FUN_801E1934` (`save_compose`) stages the block that `legaia-save`'s title,
  identity and summary writers compose from the same live state.

The header tab matches (`save_slide`, mode `1`), and so do the save-flow confirms and the save
screen's box guard and caption.

### Memory card

The card layer (`card_bu`, `card_flow`) runs with the BIOS calls hooked and scripted. The session
reset `FUN_801E0598` leaves the transfer phase and the open descriptor alone, where the port
cleared them. The I/O machine `FUN_801E3294`, the poll fold `FUN_801E16E0`, the write / format
machine `FUN_801E13B8`, the directory classifier `FUN_801E1208` and the frame ticker
`FUN_801E1114` match. The readout of the CARD body uses the scratchpad byte `0x1F800391`. Two
notes wrongly gave `0x1F800393`.

### Front end's card screens

`FUN_801DD35C` runs over every sub-mode with random values in the card driver's words. The port's
model of these screens differed in most handlers:

| Sub-mode | Defect in the port |
|---|---|
| Card check `0x15` | Its two arms were swapped: the any-button return belongs to the timeout prompt, not to the probe |
| Main menu `0x14` | Stepped the title's row counter, where retail steps its own (`state[-0xe9c]`); stored the pick in the wrong word; ignored the two panel fades that block its input |
| Grid `0x0B` | Kept a Load's confirm on the grid, and buzzed only on a valid cell |
| `AttractIdle` | Wrapped the epilogue's cursor against a row count of `-1` |
| Format `0x12` | Had no phases, and left on phase `0x0D`, where retail leaves from `0x0C` |
| Epilogue | Returned early on any second argument. The pause menu's Load and Save call the routine that way (`(1, 2)` / `(1, 1)` from `0x801DAEB4` / `0x801DAF84`), so their changes of screen on a result, their cancels and their cursors never ran |
| Card words | Read-only, so a staged operation never reached the epilogue's poll |

A Continue whose save has story flag `0x1A` set turns on the debug-mode word `0x8007B98C`
(`0x801DFB14`). The engine never does this.

## Logos, game over and the developer menu

### Publisher logos

`FUN_801CEFD4`, run frame by frame from its state `0`, shows 35 black frames before SCEA, 17
between SCEA and Contrail, two before PROKION and 18 after it. The port left out all of these, so
its sequence took 504 frames where retail's takes 575: Contrail appeared while SCEA was fading,
and the title opened early. The logo quads match, and so does the change to the next mode for both
values of the entry word.

### Game over letters

The stager `FUN_801CE844` matches, with its GPU and CD calls stubbed.

### Developer menu

- The adjuster `FUN_801E9F64` (`dev_menu_adjust`) tests the two pad bits of its 12-bit ring arm
  independently, and the row-action dispatcher `FUN_801EA9B0` stores a phase on every one of its
  arms. The port stored it only on the out-of-range one.
- The list picker `FUN_801ECA08` runs the row-action dispatcher on confirm and goes to phase `2`
  on cancel. The port ran the dispatcher on cancel.
- The camera row (`FUN_801E9F64`, `0x801EA1A4`) snaps the camera on every frame on which it keeps
  follow on. The port snapped only when the setting changed.
- The flag-number arm `0x801EA51C` matches.

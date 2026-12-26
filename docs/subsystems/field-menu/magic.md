# Field menu: the Magic screen

Part of [the field menu](../field-menu.md): the Magic screen, its target flows and menu-cast spell leveling.

Windows: tab 1, list 18, caster 19, info 20. Sub-screen `0x0E` = caster focus,
`0x0F` = list focus. Dumps `overlay_menu_801d2c98.txt`, `_801d2e74.txt`.

**Caster window (id 19, `FUN_801D2C98`)** - one block per roster member
(roster byte `< 3`) at `Yb = WY + 1 + i*0x23`: name at `WX+0x14`; LV icon at
`(WX+0x60, Yb+2)` with the level at `WX+0x70`; MP icon (ICO `0x40`) at
`(WX+0x24, Yb+0x10)` with current (`+0x10A`) / slash / max (`+0x108`) at
`WX+0x34 / +0x54 / +0x5C` on row `Yb+0xE`, in the MP tier ink. Hand at
`(WX, Yb)`, cursor word `DAT_801E46C8`.

**Spell list (id 18, content id 5)** - renderer-less, the same page layout as
the item list. Each row is the spell's raw display name: for a `0x5000 | id`
row the list kernel `FUN_80032A44` takes the string from `FUN_8002FF8C`
(the spell record's `name_ptr`) and draws it with `FUN_80036888` at
`(WX+0xC, row)` (`0x80033738`). The name opens `0xCE op 0x20`, so the escape
draws the element plate at the row pen and advances by its table width
([dialog-font.md](../../formats/dialog-font.md#escape-table-0x80074050)), then
the space follows: the name starts `20 + 5 = 25` px right of the pen behind a
plain plate (operands `0x14..=0x1B`) and `28 + 5 = 33` px behind a winged
Ra-Seru plate (`0x1D..=0x24`). A `sol_to_karisto_worldmap` capture of the
screen measures both: name ink at `+25` on every elemental row, at `+33` on
"Meta". The info window's name is the same string, drawn at `(WX, WY)`
through `FUN_8003CD00`.

Row ink is decided in the list build. The out-of-battle arm of `FUN_80030628`
(`0x80031130..0x80031264`) writes each learned spell as `0x5800 | id`
(disabled) and rewrites it as `0x5000 | id` only when all three hold:

1. the spell record's `+2` bit `0x02` (ally-side, field-castable);
2. current MP covers the cost after the per-caster discount (`FUN_80035394`);
3. the broadcast `FUN_8003053C` answers non-zero (`0x80031210`) - it runs the
   validator `FUN_8003FB10` with the record's `+0` / `+1` as arm and sub-case,
   once on slot 0 when `+2` bit `0x20` is set, otherwise once per present
   member. A heal greys while the whole party is at full HP.

Both cast flows ask the broadcast again before committing (`0x801D954C`,
`0x801D98B4`) and debit the discounted cost (`0x801D93C0..0x801D9418`).

**MP-cost kernel `FUN_80035394`**: the caster's `+0xF4` ability word bit
`0x20` halves the cost, bit `0x10` takes a quarter off, Half winning when both
are set.

**Info window (id 20, `FUN_801D2E74`)** - draws only while a spell id is
staged in `DAT_801E46B0`: spell name (CLUT 6, leading element icon) at
`(WX, WY)`; the learned level (from the character's `+0x13C` / `+0x13D` /
`+0x161` list) as "Lv`n`" at `WX+0x78`; the description (`stats[+4]` indexes
the pointer table `0x80075DB0`, CLUT 7, multi-line at pitch `0xE`) from
`(WX, WY+0xE)`; "MP Used" (CLUT 4) at `(WX+0x18, WY+0x2A)` with the 3-digit
discounted cost at `WX+0x74` in the same green.

<a id="the-two-target-flows"></a>

## Target flows

A confirmed spell's stats `+2` byte picks the flow: bit `0x20` set -> the
no-pick **group** flow (`0x10`, `FUN_801D9280`; window 14 with the hand on every row, confirm
or cancel only, the caster and info windows stay drawn); clear -> the per-member
**target picker** (`0x11`, `FUN_801D9594`). Cancel returns to the list.

A confirm debits the caster and applies the spell on the call after it (step `2`), and the step back
(`4`) is the call after that: the target panel shows the new numbers for a frame before any window
moves. When the spell can no longer be cast the group flow leaves one hand, on the first row, on the
panel that slides out (`0x801D9568`) *(disassembly + capture)*.

The spell list runs the list kernel `FUN_80032A44`: Up and Down wrap inside the
twelve-row page, and Left and Right turn it while there is a page to turn to.

The caster picker and the target picker both run the list kernel
`FUN_801D688C` with wrap: confirm and cancel are read before any move, and only
Up / Down move the hand. Confirm and cancel are the edge word against the two
configured masks (`0x801EF0F0` / `0x801EF0F4`, copied from `0x800846D0` /
`0x800846D4` when the menu opens) and nothing else: Start is not read, so it
neither closes the picker nor moves it. The group flow runs it with no rows (confirm first).
Every way back to the spell list - a cancel from either flow, or a cast that
leaves the caster short of MP or the spell with nobody to affect - reopens it on
its first row, because the list's entry step (`FUN_801D9110` at `0x801D9160`)
clears the selected row `0x8007BB98` and the scroll top `0x8007BB90`. Neither
flow nor the list build reads the caster's HP: a KO'd member with MP casts.
`crates/retail-exec/tests/spell_screens.rs` steps all four sub-screens against
`engine-menus::spell_menu` frame by frame.

<a id="menu-cast-spell-leveling--the-window-7-notice"></a>

## Spell levelling from the menu

Casting a heal from the menu trains the spell with the same counter the battle
path uses. Both cast flows run the SCUS effect applier `FUN_800402F4` (dump
`800402f4.txt`), whose HP-heal arms carry an inline accrue-and-test loop:

- **Heal**: the spell record's `(+0, +1)` pair picks the arm (class `0` one
  target, class `1` the party; sub-class `3` / `4` / `5`). The cap is
  `0x100` / `0x200` / `0x400` plus `(level - 1) << 5` / `6` / `7`, the level
  being the caster's byte for Vera (`0x83`), Orb (`0x89`) or Spoon (`0x91`);
  the one-target arm of sub-class `5` reads Orb's level (`li v1,0x89` at
  `0x800406FC`), the party arm Spoon's (`0x80040B70`). A caster without that
  spell scales by `0`. The heal is the member's missing HP, read as a signed
  halfword, clipped to the cap; a fallen member (current HP `0`) is passed by.
  The party arm walks records `0..3` (the applier's out-of-battle pointer
  arrays, `0x800403BC..0x80040440`), not the present-party list, and runs the
  level test after each member, so a level gained on one raises the next
  member's cap.
- **Accumulator**: the u32 at `0x80084140 + char*0x414 + slot*4 + 0x5D0`,
  which is the character record's per-spell XP array at `+0x8` - the array the
  battle finisher `FUN_801ddb30` trains.
- **Grant**, flat per cast. Single-target arm (`0x80040470`): `+0xC` when the
  target's deficit covered the spell's full level-scaled heal cap
  (`(level-1)*{32,64,128} + {0x100,0x200,0x400}` by tier), `+0x4` when
  clipped. Multi-target arm (`0x80040908`): `+0x3` / `+0x1` per member,
  skipping members with no deficit.
- **Level test**, only outside battle (`_DAT_8007B83C != 0x15`): with the
  level byte `+0x729` (= record `+0x161 + slot`) below 9, a u16 entry of the
  threshold table `0x8007656C[level-1]` strictly below the accumulator bumps
  the byte and calls `FUN_80035C00(char, slot)`, the two-store setter for
  `(_DAT_8007BB70, _DAT_8007BB78)`. The raw compare equals the battle check's
  default multiplier (`FUN_801e70bc`, `(entry*2)>>1`); none of that check's
  six x1.5 spell ids is a menu heal.
- **Window 7**: the cast sub-screens seed the pair to `0xFF` before the apply
  and, if it changed, run a one-command script (`0x801E4D50` group /
  `0x801E4D78` single: open window 7) and wait for confirm / cancel. The
  renderer `FUN_801DCCB4` patches byte `+1` of the scratch sentence at
  `0x801E46E4` with `record[0x13D + _DAT_8007BB78]` (the leveled spell's id)
  and draws it with the page mark (kind 1, mode 1) at `(WX+0xE6, WY+0xD)`. Byte `+0` is
  `0xC3`, the expander's spell-name token (its arm reads the spell table's
  `name_ptr`, `0x800754C8 + id*12 + 8`), so the line is the spell's raw name -
  element plate escape first - followed by the sentence's own text.
- The notice is a framed window. Window 7, like window 8 (the Items
  screen's art-learned notice, opened by `0x801E4C60`), opens through the
  widget VM's `[open window N]` script, and an opened descriptor window is
  framed like every other menu window. Both hosts frame it
  (`legaia_engine_ui::pause_menu::menu_notice_chrome`, gated on the same
  painter check as the text, so a frame never stands around a notice whose
  text cannot draw).
- The notice slides in from below the screen and out again, like any
  window-list window, with the pad locked by the slide latch meanwhile. The
  port runs the open and close scripts as a step of the apply sub-screen
  (`menu_slide_lock::STEP_NOTICE`), and the notice is dropped once its slide
  out ends. Closing window 7 pushes no cue; closing window 8 pushes `0x36`.
- The screen that raised the notice stays open under it. The apply sub-screen raises it
  from inside its phase machine (`FUN_801D8308` opens window 8 at
  `0x801D8560` and parks in phase 4; `FUN_801D9594` opens window 7 at
  `0x801D97C8` and parks in phase 3), stalls on the confirm | cancel masks,
  closes it and steps back to its own cursor, so the Items or Magic screen
  stays under the notice and resumes after it. The port's
  `field_menu_dispatch::resume_after_use` keeps the screen up and leaves the
  notice for the host (`take_raised_notices`); the Magic screen parks on the
  cast's own target or group screen under it
  (`SpellMenuSession::hold_cast`) and runs the re-cast check on its
  first tick after the notice closes, as retail's phase 3 runs it on the
  closing press. The notice's body covers the
  text below it; the hosts draw text after every sprite, so
  `pause_menu::occlude_under_menu_notices` cuts the screen's glyphs at the
  notice's frame.

Port of the Magic screen. `engine-menus::spell_menu::SpellMenuSession`
(`CharSelect` = caster focus, `SpellSelect` = list focus, `GroupConfirm` for
the group flow via `spell_targets_group` over
`SpellTarget::retail_target_flag_bits`), projected by
`pause_screens::magic_screen_model` and drawn by
`engine-ui::magic_screen_draws_for` / `magic_screen_sprites_for`. Greying and
confirm refusal use `engine-menu-runtime::menu_validator::spell_affects_anyone` and
the discounted cost; `field_menu_dispatch::apply_spell_outcome` debits the
discounted cost once and applies a retail heal through the applier's arm
(`apply_menu_heal_arm` over `magic_xp::menu_heal_arm`), banking each grant
through the shared kernel `magic_xp::accrue_and_level` with
`magic_xp::menu_heal_xp_gain`. The single-target confirm asks first whether the
picked member would take the cast, as retail's validator call at `0x801D96C0`
does, and a refusal buzzes with nothing charged. The differential
`crates/retail-exec/tests/field_magic.rs` holds both flows to the applier over
seeded parties, records whole. Both
writes land in the `legaia_save::CharacterRecord`, so they round-trip through
saves. `MenuRuntime::arm_spell_level_notice` holds the window-7 beat, drawn by
`char_prompt_draws_for` at the disc-parsed rect. Its line is the overlay's own
sentence (`MenuState::spell_level_template`, read by
`World::install_menu_overlay_tables`) expanded by
`pause_screens::spell_level_notice_line` to font bytes, plate escape included;
disc-gated oracle
`pause_learned_content_ladder::a_menu_heal_level_up_draws_the_overlay_sentence_with_the_plate`.

Known difference: the notice overlays the resumed menu because the engine's
spell session closes on cast. The element plates draw on both hosts: the model carries each
name's escape operand (`pause_screens::spell_icon`, from
`SpellEntry::icon`), and `magic_screen_draws_for` lays the retail
`0xCE op 0x20 name` string out through the host font, whose escape sprites
are attached at boot. Disc-gated oracle:
`pause_learned_content_ladder::the_magic_list_draws_each_spells_element_plate`.

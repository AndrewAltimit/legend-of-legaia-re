# World map: debug menu and panel windows

Part of [the world map subsystem](../world-map.md): the developer menu retail leaves unreachable
in normal play, and the window routines it shares with the panel actors.

<a id="fun_801ead98---world-map-debug-menu-renderer-7280-bytes"></a>

## Debug menu list `FUN_801EAD98`

`FUN_801EAD98` (7280 bytes, entry `(ctx_ptr, x, y, scroll_idx, max_visible)`) draws the vertically
scrolling developer menu. `FUN_801ECA08` calls it when the panel's `ctx[+0x54]` phase resolves to
1 or 3. String table at `0x801CF344..`:

| Index | Label |
|---|---|
| 0 | `MAP CHANGE` (or `CLOSED` when `_DAT_8007B868 != 0`) |
| 1 | `CARD OPTION` (or `CLOSED`) |
| 2 | `PLAYER STATUS` |
| 3 | `CAMERA` - the follow switch `_DAT_8007B606` as `OFF` / `ON`; while on, the region box `0x1F800384` as two averages (`000 000` for the whole-map sentinel). See [CAMERA row](#the-camera-row). |
| 4 | `ENCOUNT` - shows encounter rate from `DAT_8007B5F8` |
| 5 | `OTHER SETTINGS` |
| 6 | `BGM CALL` - shows `_DAT_801F2E90` as `00` |
| 7 | `DEBUG` |
| … | At least 24 entries total (bounds check `local_40 > 0x17`) |

The renderer and its strings are both in the field overlay (extraction 0897, uncompressed, base
`0x801CE818`). The label run is at file offset `0xB2C`, and `$a0 = 0x801CF344` is formed by two
`lui`/`addiu` pairs inside the body (`0x801EAE44`/`0x801EAE48` and `0x801EB320`/`0x801EB324`).
`0x801CF344` is a slot-A address, and in PROT 0981 that VA is code, so read the table against 0897
only. A `map03` overworld state's `0x801CE818..0x801D0000` window is byte-identical to the first
`0x17E8` bytes of `extracted/overlays/overlay_field_0897.bin`, labels included.

<a id="the-camera-row"></a>

### CAMERA row

Row 3 turns the follow camera on and off. It is the switch `_DAT_8007B606`, the byte
`FUN_801DB510` tests before it composes and eases. Its only writers after new-game init are this
row's two arms:

- `FUN_801E9F64`'s row-3 edit arm (`0x801EA1A4`, table `0x801CF294` entry 0)
  flips it on either horizontal edge (`_DAT_8007B874 & 0xA000`, packed
  Right | Left) and, while it is on, snaps the camera (`FUN_801DB8EC` then the
  edge clamp `FUN_801DAA50`).
- The `FUN_801EA9B0` table's row-3 arm (`0x801EAD20`) flips it too.

`FUN_801EAD98`'s row-3 arm draws one of two 8-byte strings at `0x801F318C` (`OFF`, `ON`) indexed
by the switch. With the switch on it also shows the centre tile of the walk-region box. It loads
`0x1F800384` (`lw v1,0x70(a3)`, `a3 = 0x1F800314`), draws `000 000` for the whole-map sentinel
`0x7F7F0000`, and otherwise prints `(box[0] + box[2]) >> 1` and `(box[1] + box[3]) >> 1` three
digits wide. This is not a camera angle: the arm forms neither `_DAT_80089120` nor
`_DAT_80089118`. Port: `DevMenuRow::Camera` (`camera_row_readout`), writing the switch to
`ZoneFollow::follow_enabled`.

### `CLOSED` rows

`MAP CHANGE` and `CARD OPTION` read `CLOSED` when `_DAT_8007B868` is set. The flag only selects
the string. Cases 0 and 1 of `FUN_801EAD98` read it and branch on zero (`0x801EAE40` /
`0x801EB31C`), loading the row's own label on the zero leg and `CLOSED` on the fall-through; no
other arm consults it. `DevMenuSession::row_label` is that selection.
`DevMenuSession::closed_gate` is a host input that defaults to `0` (nothing in the engine
publishes `_DAT_8007B868`), so every row draws its name, as retail does with the gate clear.

<a id="fun_801eca08---world-map-panel-sizer--list-picker-256-bytes"></a>

## List picker `FUN_801ECA08`

`FUN_801ECA08` (256 bytes, entry `(ctx_ptr, row_start, row_end, col_idx)`) sizes the panel, then
runs a vertical list picker over rows `row_start..=row_end`.

Sizing, with `rows = row_end - row_start + 1`, into the 28-byte panel
descriptor at `0x801F2B98 + col_idx * 28`:

| Descriptor field | Value |
|---|---|
| `+0x08` | Panel x (read back, used as `x + 4` for the cursor sprite). |
| `+0x0A` | Panel y = `0xD0 - rows * 8` (bottom-anchors a 208-pixel viewport). |
| `+0x0E` | Panel height = `rows * 8`. |

The picker's cursor row is `ctx[+0x9E]`, and the phase `ctx[+0x54]` runs a 6-way jump table at
`0x801CF4CC`.

The cursor **wraps at both ends**: above `row_end` it jumps back to `row_start`, and below
`row_start` to `row_end`. Input is suppressed entirely while `_DAT_8007BB80 != 0`. The phase in
`ctx[+0x54]` controls it:

| Phase | Behaviour |
|---|---|
| 0 | Seed cursor `= row_start`, open the panel, `phase++` - then **falls through** into phase 1. |
| 1 | Cursor up (`0x1000`) / down (`0x4000`) with SFX `0x21`, wrapping at both ends; confirm → SFX `0x37`, phase 2; cancel → SFX `0x36`, phase 3. |
| 2 | Confirm settle - clears `DAT_801C6EA4[+0x3E]`. |
| 3 | Cancel unwind via `FUN_801EA9B0`. |
| 4 | Teardown - restores the saved selection and resets phase to 0. |

`FUN_801EAD98(ctx, x, y, row_start, row_end)` draws the list, gated on the phase / helper product
being `1` or `3`: phase 1 draws while input is allowed, phase 3 always draws, phases 2 and 4 never
draw. Phase 3 is unconditional because its multiplicand, `FUN_801EA9B0`'s return, is the constant
`1` (`s1` is loaded in the delay slot of the bound check at `0x801EA9D0`, and every arm, including
the out-of-range one at `0x801EAD7C`, exits through `move v0,s1`).

<a id="engine-port"></a>

### Port of the menu

The parts of the dev menu that do not draw are in `legaia_engine_dev_menu::dev_menu_leaves`:

- `panel_geometry`, `dev_menu_cursor_step` (swap-wrap), `list_body_draws` (the
  phase x gate draw gate);
- `DevMenuRow` + `is_closed` (the 24-row model, including the `MAP CHANGE` / `CARD OPTION`
  `CLOSED` strings);
- `format_fixed_decimal` (the zero-padded digit kernel `FUN_801EAD98` inlines
  per numeric readout) and `decode_camera_readout`;
- the battle-records data model (`records_screen`, from `FUN_801ED710`) and
  the equipment stat-comparison kernels (`aggregate_slot_stats` /
  `resolve_equip_slot` / `stat_deltas`, from `FUN_801E5B4C`).

The cursor step is named `dev_menu_cursor_step` because `legaia_engine_minigames::baka_cabinet`
has a free function called `cursor_step`, and the port catalog's reachability pass identifies free
functions by name ([`stale-not-wired-triage.md`](../../tooling/stale-not-wired-triage.md)).

The host is `legaia_engine_menus::dev_menu_host::DevMenuSession`, the engine's opt-in developer
screen. Its row list is the subset whose backing state the engine has, and each row carries
retail's own list index (`DevMenuRow::retail_index`), so the `CLOSED` string, row formatter, panel
geometry, cursor step and draw gate are all retail's kernels. Both hosts drive the screen through
`tick_host(world, camera, edge, held)` (engine-core's `DevMenuWorldExt`, the `World` seam), which
also carries the `CAMERA` row's state in and out.

The drawing half is in `engine-ui`, in place of retail's GPU-packet emitters `FUN_8001AA68` /
`FUN_80034B78` / `FUN_80034E4C` / `FUN_8003C1F8` / `FUN_8003CC98`:

- `records_screen_draws_for` ports the `FUN_801ED710` layout (nine heading rows, six per-character
  categories x three columns, the `H:MM:SS` play clock and the treasure line) from the ported
  model plus caller-supplied labels; `records_screen_fields` is the structured emit-order
  intermediate the unit tests assert.
- `dev_menu_list_draws_for` ports the `FUN_801EAD98` row loop geometry (label column `x + 8`, 8-px
  row pitch, the `0x17` clamp). Retail steps the rows 8 px under its 8 x 8 debug font. The hosts
  draw the list in the dialogue font, whose ink is 11 px tall, so `engine-screens`'
  `dev_menu_list_draws` gives the row loop one row at a time at a 12-px pitch
  (`DEV_MENU_FONT_PITCH`) and keeps the kernel's columns.
- The per-character portrait / separator icons (`FUN_8002C488`) are a UI-icon-atlas sprite the
  host supplies, as with the status page's LV/HP/MP icons.

The escape-timer scheduler `FUN_801D2EBC` is in the same overlay and has its own module,
`legaia_engine_field::escape_timer`: the field VM's `0x4C 0xD3` installer reaches
`World::schedule_timed_flags` and `World::tick_escape_timer` drains the counter once per retail
frame
([`script-vm-menuctrl.md`](../script-vm-menuctrl.md#0x4c-nibble-0xd00xdf---party-state--inverted-y-mirror-cluster)).

<a id="the-panel-window-system---fun_801e9b3c--fun_801e9dc8--fun_801ea9b0"></a>

## Panel windows

The dev menu and the [panel actors](panel-actors.md) share three routines for their windows, all
in PROT 0897:

| Routine | Job | Panel actors that call it |
|---|---|---|
| `FUN_801E9B3C` | runs a panel script | `FUN_801ED590`, `FUN_801EE5D4`, `FUN_801EE90C`, `FUN_801EF014` |
| `FUN_801E9DC8` | reads the pad for a list | `FUN_801ED590`, `FUN_801EE90C`, `FUN_801EF014` |
| `FUN_801EA9B0` | runs a dev-menu row's action | |

`FUN_801ED308` (brightness ramp) and `FUN_801EDF00` (records screen) call neither of the first
two.

<a id="fun_801e9b3c---panel-command-script-interpreter-652-bytes"></a>

### Panel scripts `FUN_801E9B3C`

`FUN_801E9B3C` (652 bytes, entry `(script_ptr)`) walks a table of 8-byte records until one reads
zero. Each record opens, places, resizes or closes a panel:

| Field | Type | Role |
|---|---|---|
| `+0x00` | `u16` | Opcode. `0` terminates the script. |
| `+0x02` | `i16` | Panel index into the descriptor array at `0x801F2B98`. |
| `+0x04` | `u32` | Operand. Position arms read it as packed `(x = lo, y = hi)`. |

The arm index is `(i16)(op - 1)` bounded by `sltiu ..,0xd`, dispatched through
the 13-entry table at `0x801CF25C`. Both cursors advance by 8 on every path,
including the default arm, so a record is always consumed exactly once.

| `op` | Arm |
|---|---|
| 1 | Ensure the panel exists, place it at `desc[+0x08]` / `desc[+0x0A]`. |
| 2 | Ensure the panel exists, place it at the operand position. |
| 3 | Store the operand's low byte into the window object's `+0x1D`. |
| 4 | Close this panel (`FUN_80035978`). |
| 5 | Close every panel (`FUN_80035A4C`). |
| 6 | Zero the window object's `+0x20` halfword. |
| 8 | Retire the panel's actor (`FUN_800319A8`). |
| 9 | Snap (`FUN_800358C0` writes source and target alike and clears `+0x20`) to the operand position, or to the descriptor position when the operand is zero. |
| 10 | Retire and respawn, sliding back to the live object's own `+0x0A` / `+0x0C`. |
| 12 | Resize the party panel, then recurse into the nested script at `0x801F3170`. |
| 7, 11, 13, `> 13` | Shared default - the record is consumed and nothing happens. |

"Ensure the panel exists" is the `FUN_80035334(idx)` lookup followed, on a
miss, by `FUN_80032434(idx, &desc[idx])`.

The `op 12` party arm reads the live party count at `0x80084594` and writes
descriptor 7's height (`+0x0E`) `= members * 56 - 7` and its `y` (`+0x0A`,
mirrored at `+0x12`) `= 202 - height`: the panel is bottom-anchored at 202.

Confidence: the arm-to-opcode mapping is Ghidra's resolution of the jump
table; the arm bodies, the bound, the record stride and the party arithmetic
are read from the instruction stream.

<a id="fun_801e9dc8---shared-vertical-list-cursor-412-bytes"></a>

### List cursor `FUN_801E9DC8`

`FUN_801E9DC8` (412 bytes) moves a list cursor and reports confirm or cancel. Entry
`(cursor_ptr, count, wrap)`, returns `0`/`1`/`2`/`3`. `FUN_801EE90C` invokes it as
`(0x8007BB88, 2, wrap = 1)`; `FUN_801EF014` drives its destination list through it.

It tests the two action buttons first, against the **held** mask `_DAT_8007B874` and the two
configurable button masks at `0x800846D0` / `0x800846D4`. Either returns immediately (SFX `0x36`
-> `1`, SFX `0x37` -> `2`) without touching the cursor. Then it tests Up (`0x1000`) and Down
(`0x4000`) against the cursor word `_DAT_8007BB84` ([new presses, and a held direction again on
its repeat](panel-actors.md#pad-words)), both without an `else`, so a frame
carrying both edges runs both steps.

| | `wrap == 0` | `wrap != 0` |
|---|---|---|
| Up | only when `cursor > 0` | always; `0` jumps to `count - 1` |
| Down | only when `cursor + 1 < count` | always; `count` folds to `0` |
| SFX `0x21` | only when the cursor actually moves | on every press |

<a id="fun_801ea9b0---dev-menu-row-action-dispatcher-1000-bytes"></a>

### Row actions `FUN_801EA9B0`

`FUN_801EA9B0` (1000 bytes, entry `(ctx)`) runs the selected row's debug cheat: restore the
party's HP/MP from their maxima, cycle the encounter rate at `_DAT_8007B5F8`, max every stat on
the three `0x80084140 + n*0x414` records, grant the whole item table through `FUN_800421D4`, play
a track, toggle `_DAT_8007B606`. It bounds `ctx[+0x9E]` against `0x18` and dispatches through the
24-entry table at `0x801CF2E4`; the out-of-range arm sets `ctx[+0x54] = 1`. The return is the
constant `1` on every path.

**`BGM CALL`** writes the BGM request global `_DAT_8007BAC8` (the fourth writer disc-wide). It
plays a track; `FUN_801E9F64` cycles the cursor. The arm (`0x801EACBC..0x801EAD20`) indexes the
sound-test table at `0x801F2E94` by the cursor `_DAT_801F2E90`: a 10-byte stride whose first
halfword is the **global BGM id** (`2000 + k`, extraction `988 + k`;
[`music-tracks.md`](../../reference/music-tracks.md)) and whose remaining eight bytes are the
row's ASCII label. The table runs `2000..=2043` then `2045..=2071`, seventy-one rows for
seventy-two ids, with no row for `2044`, so a cursor position and the id it plays differ above the
gap. Row seventy-one reads `-1` and is the `OFF` row: it raises `_DAT_8007B438` and installs no
id. In ordinary play the field VM installs tracks ([`audio.md`](../audio.md)).

Some dumps list only 25 instructions at this VA: Ghidra stops at the `jr v0`
and resumes at the epilogue because jump-table cases are not reachable by
linear flow. It is the same body.

<a id="engine-port"></a>

### Port of the panel windows

`legaia_engine_field::world_map_panel` carries the first two: `PanelCommand` /
`PanelEffect` / `decode_panel_command` / `run_panel_script` /
`party_panel_geometry` for `FUN_801E9B3C` and `list_cursor_input` for
`FUN_801E9DC8`. `legaia_engine_dev_menu::dev_menu_action` carries
`FUN_801EA9B0`'s bound, park-phase and constant-return contract, one crate
below both the field kernels and the menu front end whose dev-menu screen
calls it. The cheat arms' global pokes are not modelled.

`legaia_engine_field::world_map_panel_host::PanelWindowHost` owns the
`0x801F2B98` descriptor array and one window object per slot; `run_script`
decodes a script through `run_panel_script` and applies every effect.
`dev_menu_action` is hosted by the dev-menu screen's confirm leg, as
`FUN_801ECA08` runs it (phase 3, entered off the confirm button `cfg[+0x590]`);
cancel (`cfg[+0x594]`) parks the list in phase 2 without it.

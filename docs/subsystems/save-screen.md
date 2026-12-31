# Save Screen Subsystem

The save screen is the part of the game that reads and writes the PSX memory
card: the `SLOT 1` / `SLOT 2` pill row, the "Now checking" card read, the 5x3
block grid with its info panel, the Yes / No confirm and the write or read
itself. It has no overlay of its own. It lives in the **menu overlay** (PROT
0899, paged into `0x801C0000..0x801EFFFF`), behind the same 33-entry
sub-screen table that hosts the pause menu, the shop and the casino prize
counter. This page therefore also documents that table and the outer dispatcher
that uses it.

A save is one card block (`0x2000` bytes): a console title frame, a verbatim
`0x1A18`-byte copy of the live game-state window at `0x80084140`, a zero tail
and an additive checksum. The port reads and writes that block byte-for-byte
on both hosts (native window and browser page), so retail cards and
engine-written cards load in either.

Sources: the menu overlay dumps under `ghidra/scripts/funcs/overlay_menu_*.txt`
and `overlay_save_ui*_*.txt` (the same overlay captured at the slot-select and
writing states; function addresses are identical across the captures). Record
format detail is on [`save-record.md`](../formats/save-record.md); the
portrait sheet on [`save-icon.md`](../formats/save-icon.md).

Sections of this page:
[Summary](#summary),
[Outer dispatcher (`FUN_801DC6B4`)](#outer-dispatcher-fun_801dc6b4),
[Globals used](#globals-used),
[Sub-screen function pointer table](#sub-screen-function-pointer-table),
[Card flow](#card-flow),
[The save block](#the-save-block),
[Scene after a load, and Continue](#scene-after-a-load-and-continue),
[Availability of the Save row](#availability-of-the-save-row),
[Screen drawing](#screen-drawing),
[Debug character-parameter editor (`FUN_801D6E18`)](#debug-character-parameter-editor-fun_801d6e18),
[Sub-screen `0x15` - the per-character list screen (`FUN_801DA2A0`)](#sub-screen-0x15---the-per-character-list-screen-fun_801da2a0).

<a id="at-a-glance"></a>

## Summary

| Piece | Retail | Port |
|---|---|---|
| Outer dispatcher | `FUN_801DC6B4`, reached from the SCUS driver `FUN_80024190` | `engine-menus::save_subscreen::SaveScreenMachine` |
| Sub-screen table | 33 pointers at `0x801E4F40` (ids `0x00..=0x20`) | `SaveSubScreen` (every id classified) |
| Card drivers | `FUN_801DAE24` (load, `0x18`) / `FUN_801DAEF4` (save, `0x19`) over `FUN_801DD35C` | `SaveScreenFlow` + `SaveSelectSession` |
| Card I/O | `FUN_801E3294` (card I/O machine), `FUN_801E13B8` (op sequencer), the `bu` wrappers | `CardIoMachine`; block I/O is `legaia_save`'s synchronous card layer |
| Directory walk | `FUN_801E3AF0` / `FUN_801E3BA0` / `FUN_801E1208` | `card_directory_scan` / `card_free_blocks` / `classify_card_directory` |
| Block compose | `FUN_801E1934`: memset, copy `0x1A18` live bytes, checksum at `+0x1FFC` | `engine-menu-runtime::card_write::write_save_into_card` over `legaia_save` |
| Checksum | `FUN_801E38D8` | `save_block_checksum`, `legaia_save::card::sc_block_checksum_valid` |
| Drawing | `FUN_801E1C1C`, `FUN_801E36C4`, `FUN_801E06C0`, `FUN_801E08D8` | `engine-ui::title_save` (`save_select_overlay_draws`) |

The `engine-menus` modules named on this page are
`legaia_engine_menus::save_select`, `save_screen`, `save_subscreen`,
`card_flow`, `card_bu_io`, `list_order` and `pause_screens`.

```mermaid
stateDiagram-v2
    direction LR
    [*] --> PillRow
    PillRow --> NowChecking: pick card port
    NowChecking --> BlockGrid: card read done
    BlockGrid --> PillRow: cancel
    BlockGrid --> Confirm: confirm a legal cell
    Confirm --> BlockGrid: No
    Confirm --> Transfer: Yes
    Transfer --> Result: card op done
    Transfer --> Damaged: load checksum fails
    Damaged --> BlockGrid: face button
    Result --> BlockGrid: failed op
    Result --> [*]: success
```

The same flow in the port's phase names (`SelectPhase`): `Browsing`,
`NowChecking`, `SlotPreview`, `ConfirmOverwrite`, `Committing`, `Done`.

## Outer dispatcher (`FUN_801DC6B4`)

It takes no arguments and returns `true` once the flow has ended. It is called
by `FUN_80024190`, the 11-state save/load screen driver in `SCUS_942.54` that
owns the mode transition (see
[`functions/game-modes.md`](../reference/functions/game-modes.md)). The state
word is `_DAT_8007B43C`:

| State | Behaviour |
|---|---|
| 0 | Init: copy party pointers `_DAT_800846D0/D4` to `DAT_801EF0F0/F4`; decode the entry context into the sub-screen id `DAT_801E46A4`; zero `DAT_801E46BC/C0/C4/C8`; set `_DAT_8007B440 = 0xF2`; go to 1. |
| 1 | Fade-in wait: go to 2 once `_DAT_8007B440 < 0x79`. |
| 2 | Dispatch: `(*(DAT_801E46A4 * 4 + 0x801E4F40))(_DAT_8007B874)`, the pad word as the argument. |
| 3 / 4 / 5 | Fade-out (`_DAT_8007B9D8 = 2`); once `_DAT_8007B440 >= 0xF2` and `_DAT_8007B460 == 0`, advance by `+3` into the terminal range. |
| >= 6 | Terminal: return `true`. |

```mermaid
stateDiagram-v2
    direction LR
    [*] --> Init
    Init --> FadeIn: level set to 0xF2
    FadeIn --> Dispatch: level below 0x79
    Dispatch --> Dispatch: sub-screen writes next id
    Dispatch --> FadeOut: exit code 3, 4 or 5
    FadeOut --> [*]: level back at 0xF2
```

**Fade.** `_DAT_8007B440` is the level: `0xF2` opaque, `0` transparent. The
fade-in ramps `0xF2 -> 0` under a negative delta, the fade-out `0 -> 0xF2`
under a positive one. An exiting sub-screen writes `0xF2` to the *delta*
`DAT_801E46A0`, not to the level. Input is suppressed while the level is
`> 0x79`; state 1 hands over at `< 0x79` (two distinct constants).

**Field wipe around it.** The pause-menu session `FUN_801ED308` (field overlay
handler `0x30`) raises the same level word by `10 * frame_step` a pass from
`0` and spawns the menu only once `level + 0x70 > 0xF2`, so the field darkens
for a few passes before any window exists; on close it draws one more pass at
`0xF2` and lowers the level the same way with the field running. The session
is a node of the field's actor lists, so it runs once per game frame and not
once per vsync. At the field's step of `2` the level climbs `20` every second
vsync.

Both phases draw through the wipe emitter `FUN_8003479C`, which draws two
closing bands and no overall fade. Two `0x80`-line `POLY_G4` bands under
texpage `0x5E` (ABR `2`, `B - F`) subtract white at their outer edges and
nothing at their inner ones, the top band spanning `level - 0x84 .. level - 4`
and the bottom band `0xE0 - level .. 0x160 - level`; from level `0x81` up
opaque black bars fill the screen beyond them, and from `0xF2` up one black
quad covers it all. The visible field is a strip that narrows toward the
screen's middle.

[`autorun_pause_wipe_step.lua`](../../scripts/pcsx-redux/autorun_pause_wipe_step.lua)
logs every emitter call and session pass per vsync on `town01_field_card_boot`
(menu button Triangle, root cancel Circle):

| Step | Retail |
|---|---|
| Press to ramp | the accept's game frame spawns the subsystem actor, whose first pass is its state pick `FUN_801F1F4C` (slot `7`, installs state `0x30`); the session's first raise is the game frame after that. Over `conc` the edge reads at vsync `12` and the level `20` at `16` |
| Opening ramp | levels `20, 40, .., 140` on every second vsync at step `2`; the menu spawns on the seventh pass, game mode `0x16` from the next vsync |
| Spawn to windows | `160` drawn once in mode `0x16`, then the screen is black while the menu overlay loads; the first window slides in about `50` vsyncs after the spawn, the frame step reading `1` (floor `1`) from then on |
| Cancel to field | about `15` vsyncs of the menu's own close, then about `65` black vsyncs while the field overlay loads |
| Closing ramp | `242, 222, .., 2` on every second vsync, then `0` |

Port: `engine-system::pause_wipe::PauseWipe`, owned by `BootSession` (opened by
`press_field_menu`, released by `close_field_menu`), ticked once a vsync and
stepping on the vsync that completes a game frame. Its first game frame is the
one that picks the state (`PauseWipe::Picking`). The curtain is
`render-kernels::wipe_curtain` (differential `retail-exec/tests/wipe_curtain.rs`).
Both play hosts keep the field drawing until `menu_spawned`, route no input to
the menu before it, and draw `curtain_level` through the curtain. The two
overlay loads are CD waits, and the port runs them in its retail-faithful mode
only (`WorldToggles::skip_load_holds` off, as `pin_retail` and `--retail` set
it): the spawned menu waits `LOAD_HOLD_OPEN_VSYNCS` (`60`) on the last field
frame and then black (`PauseWipe::Loading`), and a close holds black for
`LOAD_HOLD_CLOSE_VSYNCS` (`80`) with the world still in `Menu` before the
lifting ramp (`PauseWipe::Reloading`). The default skips both. In a film over
`conc` (Triangle, then Circle), the menu of the retail-faithful engine starts
to slide in within one vsync of the capture, and the field starts to lift on
the same vsync as the capture. On the close, the menu's twelve-frame slide-out
counts towards the black. Over `conc` (`autorun_pause_wipe_step.lua`
with the pad edge logged) the open shows the `160` frame and then black from
the spawn to the menu's own fade at vsync `88` (`58` vsyncs), and the close
stays black from vsync `266` to the field's return in mode `3` at `331`.

As in retail, where the mode stays `3` until the spawn, the field keeps running
under the wipe: `press_field_menu` builds the menu session and raises the
player's engaged bit (`+0x10 |= 0x80000`, as the accept does at
`0x801D02F0..0x801D0308`), which blocks walking, talking and the menu button,
while the NPCs, their clips and the fog keep running under the curtain. The
pass that spawns the menu (`BootSession::step_pause_wipe`) puts the world in
`SceneMode::Menu` and the mode table at `CARD INIT`. The close clears the
engaged bit. A direct open (the title rows, a seeded comparison) enters `Menu`
at once.

<a id="the-entry-context-decode-picks-the-screen-family"></a>

### Entry context

State 0 reads the entry-context pointer `_DAT_8007B450` and picks the starting
sub-screen (`0x801DC85C..0x801DC8EC`), tests in this order:

| Condition | Start screen | Port `SaveEntryContext` |
|---|---|---|
| `== 1` (sentinel, never dereferenced; the pointer is then zeroed) | `0x02` developer parameter editor | `DebugParamEditor` |
| null | `0x01` root command picker | - |
| `ptr[0] == 0x00` | `0x1A` shop mode select | `ShopEntry` |
| `ptr[0] == 0x01` | `0x19` card **save** driver (a field script's save point) | `ScriptSave` |
| `ptr[0] == 0x07` | `0x20` casino prize exchange (`ptr+1` = prize block) | `CasinoPrizeCounter` |
| `ptr[0] == 0x0D` | `0x04` notice panel | `PostSave` |

`ptr[0]` is the record's **kind** byte. It selects a family of screens, and
only kind `0x01` reaches a card driver.

A context-selected start screen never passes through `0x01`, so none of the
root picker's windows open on that path. The port's hosts build the save screen
a couple of ticks after the menu spawns (the menu overlay's load hold). In
between, `engine-screens::pause_screens::field_menu_root_draws` draws nothing
for a menu that is suspended on a row, because the root's windows in their
parked positions would show as a strip at the bottom edge.

The kind byte is the field-VM op-`0x49` **sub-op**. In its idle state the op
reads the operand's first byte and then stores the operand pointer in
`_DAT_8007B450`, where it waits for the menu:

```text
801e0984  lbu   v0,0x0(s6)        ; sub_op = *operand
801e098c  sltiu v0,v0,0xe         ; >= 0x0E never arms at all
801e09a8  sw    s6,-0x4bb0(s0)    ; _DAT_8007B450 = operand
```

The resume clears it (`sw zero,-0x4bb0(s0)` at `0x801e08d8`, on the `== 1` Done
sentinel). Ten `sw rt,0xb450(rs)` sites exist across `SCUS_942.54` and every
extracted PROT entry, in three images (SCUS, the field overlay, the menu
overlay). Only two write a dereferenceable pointer: this op, and
`FUN_801D0B90`'s countdown expiry, which points at the static record
`DAT_801F2278` (kind `0x0B`). Every other writer stores `0` or the `1`
sentinel. A kind byte other than `0x0B` therefore always comes from a field
script's operand, and the scripts on the disc decide which of these screens
retail can reach. `crates/engine-scene/tests/op49_sub_op_census.rs` counts
them. See [field-menu.md](field-menu.md#top-level-pause-menu).

The port stores the byte and no pointer: `SubmodeScreen::park_sub_op`, written
by `World::record_op49_park` and read by `World::menu_entry_context_kind`,
tagged with the field-VM context that set it (the port steps several contexts
inside one `World::tick`).

## Globals used

| Address | Role |
|---|---|
| `_DAT_8007B43C` | Outer state word (0..>=6); sub-screens write exit codes 3 / 4 here. |
| `_DAT_8007B440` | Fade level: `0xF2` opaque, `0` transparent. |
| `_DAT_8007B450` | Entry-context pointer (see above). |
| `_DAT_8007B9D8` | `1` = menu active, `2` = fade-out; also the per-mode floor of the frame-skip factor. |
| `_DAT_8007B44C` | Memory-card handle, set to `DAT_801C6EA0` by both card drivers. |
| `_DAT_8007BB80` | Window-script busy flag; "script-then-wait" steps block while it is non-zero. |
| `_DAT_8007B874` | Newly-pressed pad word. `_DAT_8007BB84` is the packed held/edge word (Up `0x1000`, Right `0x2000`, Down `0x4000`, Left `0x8000`). |
| `_DAT_8007B5EA` / `_DAT_8007B5EC` | Bounds of the item-bag walk in the shop mode select ([inventory](inventory.md)). |
| `_DAT_8007B6A8` | Per-scene save-allow byte (from the scene MAN header). |
| `DAT_80084140` | Base of the **live game-state window**, the `0x1A18` bytes a save is composed from ([layout](#retail-sc-block-layout)). |
| `DAT_801E46A4` | Sub-screen id (index into `0x801E4F40`). |
| `DAT_801E46AC` | Current sub-screen's step counter. |
| `DAT_801E46A0` | Fade delta. |
| `DAT_801E46BC` / `C0` / `C4` / `D0` | List cursor cells: root + list cursor, second cursor, character cursor, Yes/No cursor. |
| `DAT_801E46B0` / `B4` | Staged bag slot `[id, count]` for the shop sell flow. |
| `0x801F0200` | Card op flag: `0` save, `1` load (from `FUN_801DD35C`'s second argument). |
| `_DAT_801F0210` | Save-select list position; becomes the save number in the filename. |

## Sub-screen function pointer table

State 2 dispatches through `0x801E4F40[DAT_801E46A4]` (menu overlay file
offset `0x24F40`). The table is exactly 33 word entries; slot `0x21` reads `0`
and Shift-JIS string data starts right after it. A sub-screen changes screen by
writing the next id into `DAT_801E46A4`, which also resets the step counter.
Most screens open with the same two steps: they run a window script through
`FUN_801D6628` and then wait for `_DAT_8007BB80 == 0`.

| ID | Function | Role |
|---|---|---|
| `0x00` | `FUN_801DD12C` | Final exit: script `&DAT_801E4A78`, wait, then `DAT_801E46A0 = 0xF2` and exit code `_DAT_8007B43C = 3`. |
| `0x01` | `FUN_801D6B20` | **Root command picker** - the menu's top level, 7 rows ([below](#root-command-picker-fun_801d6b20)). Not a slot selector. |
| `0x02` | `FUN_801D6E18` | Developer character-parameter editor ([below](#debug-character-parameter-editor-fun_801d6e18)). |
| `0x03` | `FUN_801D6D38` | Yes / No confirm, default cursor `1`: script `&DAT_801E4BD4`, picker `FUN_801D688C(&DAT_801E46D0, 2, 1)`. Cursor `1` or cancel returns to `0x01`; cursor `0` goes to `0x00`. |
| `0x04` | `FUN_801DD1B8` | Notice panel, "press any button": script `&DAT_801E4BE0`; waits for the script and a button **held** (`_DAT_8007B874 & (_DAT_800846D0 \| _DAT_800846D4)`), plays SFX `0x20`, returns to `0x01`. |
| `0x05` | `FUN_801D7C00` | Pause-menu Items command window (Use / Throw Out / Arrange) - [field-menu.md](field-menu.md#items-screen). |
| `0x06` | `FUN_801D7E50` | Items Use list + effect-class dispatch. |
| `0x07` | `FUN_801D8734` | Items Throw Out list + confirm. |
| `0x08` | `FUN_801DD26C` | Pad-release wait: script `&DAT_801E4CA4`; waits for the script and for the same button mask to read **zero**, then goes to `0x05`. |
| `0x09` | `FUN_801D7FF8` | Use flow, all-party apply (`FUN_801D688C(&DAT_801E46C4, 0, 0)`, confirm / cancel only; preview `FUN_801D6A54`, apply `FUN_800402F4` + `FUN_80042558`, one bag decrement; cancel to `0x06`). |
| `0x0A` | `FUN_801D8308` | Use flow, single-target apply (party-row picker + `FUN_8003FB10` revalidation buzz). |
| `0x0B` | `FUN_801D8A58` | Yes / No with exit: script `&DAT_801E4CBC`; cursor `0` runs script `&DAT_801E4A78` + `func_0x80042310(0x88, 1)`, waits, then `DAT_801E46A0 = 0xF2` and exit code `4`; otherwise back to `0x06`. |
| `0x0C` | `FUN_801D8B90` | Door of Wind destination list. |
| `0x0D` | `FUN_801D8D94` | Incense confirm + class-`0x82` apply. |
| `0x0E` | `FUN_801D8F10` | Magic caster picker: confirm gated on spell count `record[0x13C]` and the Ra-Seru equip slot `record[0x196 + *(i16*)(0x8007B424 + char*2)]`, buzz `0x23` on either; pass plays `0x20` and goes to `0x0F`. |
| `0x0F` | `FUN_801D9110` | Magic spell list (kind-4 list window, content id `5`); cancel to `0x0E`; confirm routes on spell-stat byte `+2` bit `0x20`: set to `0x10`, clear to `0x11`. |
| `0x10` | `FUN_801D9280` | Magic group cast (confirm / cancel only); SFX `0x25` on commit; cancel to `0x0F`. |
| `0x11` | `FUN_801D9594` | Magic single-target pick + apply: revalidates via `FUN_8003FB10`, costs MP through `FUN_80035394`, applies through `FUN_800402F4` + `FUN_80042558`. |
| `0x12` | `FUN_801D98F0` | Equip character picker: sets `_DAT_8007BB94 = 4`, clears `DAT_801E48A8`, masks `DAT_801E46C4 &= 0xFFF`, raises `0x4000` on `DAT_801E46C0`, script `&DAT_801E4D88`; picker `FUN_801D688C(&DAT_801E46C4, DAT_80084594, 1)` over the party count. Confirm plays `0x20` and goes to `0x13`; cancel to `0x01`. |
| `0x13` | `FUN_801D99F0` | Equip slot browse, 8 rows (`FUN_801D688C(&DAT_801E46C0, 8, 1)`): row 0 auto-equips best (`FUN_801CF88C` candidates + `FUN_801CF760` applier, SFX `0x24` / buzz `0x23`); rows 1..7 go to `0x14`; cancel to `0x12`. See [field-menu.md](field-menu.md#equip-screen). |
| `0x14` | `FUN_801D9C14` | Equip candidate list + commit. The `0x414`-stride reads are the live party record and `DAT_801EF0C8` is the trial-equip save / restore buffer (8 bytes of `+0x196`, stat aggregator `FUN_801CF650`) - not a card-write primitive. |
| `0x15` | `FUN_801DA2A0` | Per-character list screen behind the Status row ([below](#sub-screen-0x15---the-per-character-list-screen-fun_801da2a0)). |
| `0x16` | `FUN_801DD310` | No-op tick: a bare `jal 0x80031D00` (frame-end / text-actor flush). |
| `0x17` | `FUN_801DD330` | Options: wrapper over the generic picker `FUN_801DA9F8(start=0, end=9, window=0x30, return_subscreen=1)`. See [field-menu.md](field-menu.md#options-screen). |
| `0x18` | `FUN_801DAE24` | Card **load** driver ([below](#card-drivers-0x18--0x19)). |
| `0x19` | `FUN_801DAEF4` | Card **save** driver. |
| `0x1A` | `FUN_801DAFD4` | Shop Buy / Sell / Quit mode select ([below](#shop-mode-select-fun_801dafd4)). |
| `0x1B` | `FUN_801DB21C` | Shop buy list (kind-4): confirm checks gold `0x8008459C` against the price (buzz `0x23`), then routes on the item kind byte - `1` to `0x1C`, `2` to `0x1D`, else `0x1A`; cancel to `0x1A`. |
| `0x1C` | `FUN_801DB380` | Shop buy recipient picker (equipment buys). |
| `0x1D` | `FUN_801DB7F4` | Shop buy quantity + commit; quantity law `min(gold/price, 99, 99-held)`. |
| `0x1E` | `FUN_801DBC5C` | Shop sell list: raises `0x1000` on `DAT_801E46BC`, script `&DAT_801E4EE4`; after the wait it sets `_DAT_8007BB94 = 1`, stages the bag bytes at `0x80084140 + 0x1818 + _DAT_8007BB88*2` into `DAT_801E46B0/B4`, then branches on `_DAT_8007BB94` (on the settle frame that is the `1` just stored, so it routes from the next frame) - `3` re-runs script `&DAT_801E4EFC`, waits and returns to `0x1A`; `2` goes to `0x1F`. |
| `0x1F` | `FUN_801DBD94` | Shop sell quantity: d-pad `+-1` / `+-10` clamped to `[1, DAT_801E46B8]`; confirm credits `_DAT_8008459C += (price * qty) >> 1` and walks the bag at `0x80084140 + 0x1818` for a non-empty slot; returns to `0x1A` after a brief delay. |
| `0x20` | `FUN_801DC1CC` | Casino prize exchange: build rows from the `0x801E4518` table (stops at the first zero id; a set gate flag hides the one-shot row), browse (confirm gated on coins `0x800845A4 >= price` and held `< 0x63`, buzz `0x23`), Yes / No with **No default** (`DAT_801E46D0 = 1`), commit (SFX `0x25`, grant 1, debit coins, `FUN_8003CE08(gate)`). Nothing here touches the card. |

Only `0x18` and `0x19` are card screens. The Items, Magic, Equip, shop and
casino rows are documented on [field-menu.md](field-menu.md),
[shop.md](shop.md) and, for `0x20`, `engine-minigames::prize_exchange`; they are
listed here because they share the table.

<a id="how-the-port-splits-the-same-33-ids"></a>

### The 33 ids in the port

`engine-menus::save_subscreen::SaveSubScreen` is the id space above, and
`SaveScreenMachine` is the outer dispatcher. It stores the phase (`Init`,
`FadeIn`, `Dispatch`, `FadeOut`, `Done`), the current screen, its step counter
and the fade level, and `tick` runs one frame. Every slot is classified:

| Kind | Ids | Meaning |
|---|---|---|
| named, 14 | `0x00`..`0x04`, `0x08`, `0x0B`, `0x12`, `0x17`..`0x1A`, `0x1E`, `0x20` | The module decodes the screen; ten carry its step machine here. |
| `FrameFlushTick` | `0x16` | The bare flush wrapper. |
| `Routed(id)`, 18 | `0x05`..`0x07`, `0x09`, `0x0A`, `0x0C`..`0x11`, `0x13`..`0x15`, `0x1B`..`0x1D`, `0x1F` | Another module ports the screen (`pause_screens`, `spell_menu`, `equip_session`, `shop`, `list_order`); `SaveSubScreen::routed_port` names it. |

Dispatching a routed id emits `SubScreenEffect::Route`, which names the module
that has the screen. `Unpinned(id)` covers a byte past the end of the table,
and no live slot reaches it. The two card drivers share one implementation with
a `CardOp` parameter (`Load` / `Save`).

This module is control flow only. Screen content is `SaveSelectSession`
([card flow](#card-flow)), and `SaveScreenFlow` joins the two.

### Root command picker (`FUN_801D6B20`)

Sub-screen `0x01`. Phase 0 runs the display script `&DAT_801E4BC0`, raises
`DAT_801E46C0 = 0x1000` and masks `DAT_801E46BC &= 0xFFF`. Phase 1 waits for
the script, then runs `FUN_801D688C(&DAT_801E46BC, 7, 1)` and dispatches the
confirmed row. Every accepted row first clears the shared list globals
`_DAT_8007BB98` / `_DAT_8007BB90` / `_DAT_8007BB88`.

| Row | Target | Gate |
|---|---|---|
| 0 Items | `0x05` | none |
| 1 Magic | `0x0E` (also stages `DAT_801E46C8 = DAT_801E46C4 & 0xFFF`) | none |
| 2 Equip | `0x12` | none |
| 3 Status | `0x15` | none |
| 4 Options | `0x17` | none |
| 5 `@Load` | `0x18` | blocked when the entry context's kind byte is `0x0D` (a null pointer is allowed) |
| 6 `@Save` | `0x19` | blocked when the save-allow byte `_DAT_8007B6A8` is zero |

A blocked row plays the reject cue `0x23` and stays; an allowed row plays
`0x20`. Cancel goes to `0x00`, except under kind `0x0D`, where it goes to the
Yes / No confirm `0x03`. That one context byte therefore blocks Load and also
adds a question before leaving, so that a field script that is waiting for the
menu is neither replaced by a loaded game nor abandoned without a warning.

`_DAT_8007B6A8` is the "Save Anywhere" cheat's target, seeded at scene load
from the MAN header's `[0x01] & 1`
(`legaia_scene_formats::man_section::ManHeader::low_flag`). Across the disc the
bit is set on the three kingdom world maps (`map01` / `map02` / `map03`) and
clear on every town, field and dungeon. In a field scene the player saves at a
save point. Its script issues `49 01`, a scripted menu-button press whose kind
byte `0x01` opens `0x19` directly
([field-menu.md](field-menu/windows.md#which-screen-opens-a-window)).

Port: `engine-menus::pause_screens::{root_menu_confirm_route,
root_menu_cancel_route}`, used by the pause menu. They are called once per row
for the row's colour and once on confirm, as retail's renderer and its confirm
code each read the gate. The gate inputs are sampled when the menu opens:
`World::party.scene_save_allowed` (seeded by
`World::install_scene_save_permission`) and `World::menu_entry_context_kind`.

### `FUN_801D688C` - shared list-cursor navigator

`FUN_801D688C(cursor: *u32, count, mode)` is the one list-cursor helper the
menu, shop and save handlers share
(`ghidra/scripts/funcs/overlay_save_ui_select_801d688c.txt`). It reads the
confirm / cancel masks (`_DAT_8007B874 & DAT_801EF0F0` / `DAT_801EF0F4`) and
the held word `_DAT_8007BB84`, mutates the caller's cursor cell, enqueues a
cue through `FUN_80035B50` and returns:

| Result | Meaning | SFX cue | Condition |
|---|---|---|---|
| `1` | Confirm | `0x36` | confirm mask (tested first, even when `count == 0`) |
| `2` | Cancel | `0x37` | cancel mask |
| `3` | Moved | `0x21` | `count != 0` and a direction moved the cursor |
| `0` | None | - | otherwise |

The cursor cell is packed: the low 12 bits are the index, the high nibble
(`0xF000`) has flags that belong to the caller and that the navigator
preserves. Held `0x1000` decrements and `0x4000` increments. `mode == 0` clamps
at the ends; `mode != 0` wraps (an index reaching `count` snaps to `0`, a
decrement from `0` goes to `count - 1`). Every call site in this overlay passes
`1` except the two all-party apply screens (`0x09`, `0x10`, which pass count
`0`) and sub-screen `0x15`'s row picker.

Port: `engine-system::menu_input::menu_cursor_nav(cursor, count, wrap,
NavButtons)`, returning a `CursorNav` whose `sfx_cue()` hands the host the
retail cue id; `CURSOR_INDEX_MASK` / `CURSOR_FLAGS_MASK` expose the split.
`SaveSelectSession::tick_confirm` consumes it for the Yes / No cursor.

### Card drivers (`0x18` / `0x19`)

`FUN_801DAE24` (load) and `FUN_801DAEF4` (save, 224 bytes) are the same
four-step machine on `DAT_801E46AC`, differing only in the display script and
the op selector. Each step calls `func_0x80031D00()` before returning.

| Step | Action |
|---|---|
| 0 | `_DAT_8007B44C = DAT_801C6EA0` (card handle); run the display script (`&DAT_801E4E28` load, `&DAT_801E4E30` save). |
| 1 | Wait while `_DAT_8007BB80 != 0`. |
| 2 | Call `FUN_801DD35C(1, op)` each frame until it returns non-zero: `op = 2` load (card to RAM), `op = 1` save (RAM to card). |
| 3 | Write `DAT_801E46A4 = 1` (back to the root picker). The save driver then overwrites it with `0` (exit) when `_DAT_8007B450 != 0`: the unconditional write sits in the branch's delay slot, so a save raised from a parked field script hands control back to the script. |

Both display scripts are the bare close-all `[05]`, so step 1 waits out the
pause menu's windows sliding off before the card screen starts: twelve frames
of the [window-slide lock](field-menu/submenus.md#the-window-slide-input-lock), which
the port's Load / Save rows wait out too.

It is easy to read the two the wrong way round. Three independent facts give
the direction:

1. **Row labels.** `FUN_801CFD68` hands the string primitive seven pointers;
   the sixth and seventh are `0x801CEA00` (`@Load`) and `0x801CEA08` (`@Save`).
   Row 5 routes to `0x18`, row 6 to `0x19`.
2. **Op flag.** `FUN_801DD35C` turns its second argument into `0x801F0200`: op
   `1` clears it, op `2` sets it. When it is clear, the routine resolves the
   card filename and calls the BIOS erase `FUN_801E37CC` before writing.
3. **Messages.** With op `2` the routine draws "Unable to load data." /
   "Damaged data."

### Shop mode select (`FUN_801DAFD4`)

Sub-screen `0x1A`, 584 bytes. Step 0 clears `_DAT_8007BB98/90/88`, sets
`_DAT_8007BB94 = 4`, runs script `&DAT_801E4E38` and masks
`DAT_801E46BC &= 0xFFF`. Step 1 runs `FUN_801D688C(&DAT_801E46BC, 3, 1)`: row 0
goes to the buy list `0x1B`, resetting only `DAT_801E46B0/B4` and
`_DAT_8007BB94` (the staged slot `_DAT_8007BB88` survives); row 1 validates, runs script `&DAT_801E4E54` and
advances to step 2, which clears state and sets `DAT_801E46A4 = 0x1E` (sell
list); row 2 or cancel exits to `0x00`.

The row-1 validation walks `0x80084140 + 0x1818 + slot*2` over
`_DAT_8007B5EA.._DAT_8007B5EC` and buzzes `0x23` on an all-empty walk. That
array is the **item bag** at `0x80085958` (`[item id, count]` pairs), so the
test is whether the party owns anything to sell. See [shop.md](shop.md).

## Card flow

<a id="two-stages-three-id-spaces"></a>

### Port, block and save number

| Stage | What the player picks | Count | Retail anchor |
|---|---|---|---|
| Pill row (`SLOT 1` / `SLOT 2`) | a memory-card **port** | 2 | the card channel's port (`chan = port * 16 + sub_op`) |
| 5x3 grid | a **save number** on that card (one cell per number) | 15 | the directory walk `FUN_801E1208`; per-slot buffer `0x801EF1B8 + N * 0x100` |
| (filename) | nothing: it follows from the cell | - | `BASCUS-94254PRO-<nn>` ([by release](#file-names-by-release)), `nn` = list position `_DAT_801F0210` |

The card is read between the first two, while "Now checking. Do not remove
MEMORY CARD" is shown.

The save number is independent of the card block. Retail names a save after the
grid cell the cursor is on and lets the BIOS place the file in whatever block
is free, so a real card can have `-03` in block 1 and `-00` in block 2. The
number is the index into `FUN_801E1208`'s class array and is written in the
block's title digits.

The port's grid uses save numbers too. `MountedCard::block_of_save_number`
finds the block of a cell's save, and
`engine-menu-runtime::card_write::write_save_into_cell` writes the picked cell:
into the block that already has that number, or else into the lowest free
block. Code that addresses a **block** directly has to choose a number for it.
`engine-menu-runtime::card_write::card_save_index` keeps the number a used
block already has (an overwrite does not claim the directory frame again) and
otherwise picks a number that no file on the card uses, read out of
`classify_card_directory`, because the BIOS directory cannot have two files
with one name.

### Load/save dispatch (`FUN_801DD35C`)

`FUN_801DD35C(1, op)` is the whole card screen for both directions: it runs
the pill row, the read, the grid, the confirm and the transfer as internal
sub-modes, and draws the screen each frame. The sub-mode lives in the word
`0x801F0204`: the dispatcher's jump table at `0x801DD7F8` switches on
`FUN_801E38D0` of it (`lw a0,0x204(v0)` at `0x801DD6AC`). The title's Continue
screen runs the same routine and the same word, so the word gives a capture's
stage both when the sub-screen word `DAT_801E46A4` is set (the pause menu's
Load / Save) and when it is clear (the title): `0x10` on the title itself,
`0x14` on the pill row, `0x0B` while the grid browses, `0x16` once a Load's
confirm is taken. The sub-modes this page pins:

| Sub-mode | Role | Site |
|---|---|---|
| `0x0B` | grid confirm test | `0x801DEAB8..0x801DEB00` |
| `0x0E` | stamps the filename into a chosen free block (save) | - |
| `0x03` | the write ("save_time out err" / "err card write retray") | `0x801DF5BC..` |
| `0x04` | the read ("err card read retray") | `0x801DF33C..0x801DF400` |
| `0x05` | the read's checksum verify | `0x801DF82C..` |
| `0x13` | status / failure screen | `0x801DF4EC..0x801DF548` |

**Cells that accept a confirm.** Sub-mode `0x0B` reads the cell's mode from
[`FUN_801E3F74`](#which-mode-a-slot-gets-fun_801e3f74) and accepts mode `1` (a
readable Legaia save) on a Load, mode `1` or `3` (a free block) on a Save. On
any other cell no prompt opens, but the confirm sound still plays, because the
grid writes cue `0x20` into the ring before it reads the mode
(`0x801DEAC0..0x801DEAC8`). The card screen has no error sound: every ring
write in `FUN_801DD35C` is `0x20`, `0x21` or `0x37`. Port:
`SaveScreenFlow::blip_edge`, which every host reads for its menu sounds.
Whether a claimed block is Legaia's is decided by its directory **filename**,
not by whether its bytes parse. Port: `save_select::card_block_snapshots` marks
a claimed block with any other name as foreign, and
`SaveScreenFlow::before_tick` drops the Cross on it and on an empty cell under
Load.

**The question in the confirm box.** The code at `0x801E2540..0x801E2600` asks
"Do you wish to load?" when the op flag is set. On the save path it runs the
slot-mode test inline and asks "Do you wish to save?" for mode `3`, "Do you
wish to overwrite?" for anything else. The box opens on **No**, and the `0x4E`
pointing hand marks the row (`0x801E28A0..0x801E28C4`: `x - 0x1A`, `y + 0x24 +
row * 0x10`, row `0` = Yes). Port: `SaveScreenFlow::confirm_prompt` over
`save_screen::save_confirm_prompt`; the hand is
`engine-ui::confirm_dialog_hand_draw_for`.

**The pills when opened from the pause menu.** The pause menu's Save and Load
rows call `FUN_801DD35C` with `a1 = 1` / `2` (`0x801DAF84` / `0x801DAEB4`). Its
init state then sets sub-mode `0x14` directly (`0x801DDA34..0x801DDA80`) and
skips the title and Load-window states that ramp the pre-roll `0x801EF120`.
Sub-mode `0x14` stores `0x1000` into the pre-roll on every frame (`sw
v0,-0xee0(v1)` at `0x801DDF54`), so from its first frame the pills are drawn at
full brightness with the hand. Only the title's Continue screen fades them in.

The init frame already passes the epilogue's panel tests
(`0x801DFCD4..0x801DFD7C`) with sub-mode `0x14`, so it draws mode 2 with
whatever value the pre-roll has. On a menu that has just loaded its overlay the
value is zero, which gives a single frame of black pills without a hand. (The
field overlay shares slot A, so every pause open loads the menu overlay again.)
Nothing on the pause path clears the pre-roll afterwards, so a second Save or
Load in the same menu opens at full brightness. Port:
`SaveScreenFlow::menu_overlay_loaded`, which both hosts call as a menu opens;
`before_tick` makes the `0x14` store.

**Black screen before and after the pause menu's card screen.** Nothing is
being loaded during either. A Load or Save row's screen fades in from black:
the root list slides off (`13` frames), the init state sets `0x14` with the
countdown word `0x801EF154` at `0x1000`, and sub-mode `0x14` counts it down at
`0x100` a frame (`0x801DDF9C..0x801DDFD4`) under a full-screen subtraction of
the word shifted right by four (`0x801DD774..0x801DD7B8`). The pills read no
pad until the countdown reaches zero.

Circle on the pills goes to sub-mode `0x16` (`0x801DF8D0..0x801DFA8C`), which
normally shows the result line and here has no line to print. It counts to
`0x5B`, ramps the same word to `0x1200` and only then closes, so the screen
stays black for `108` frames before the root list returns. A press of a button
in mask `0xF5` cuts the count short, as it does under a real result line. On
`save_grid_endgame_card_conc` the press is on vsync `82`, the sub-mode ends on
`190` and the root list's id is back on `192`.

The port runs both waits in the retail-faithful mode only
(`SaveSelectSession::open_from_menu`, keyed on
`WorldToggles::skip_load_holds`). By default the pills read the pad at once and
a cancel returns to the list on the next frame. The motion films `save_grid`
and `save_exit` compare both waits with retail.

**The transfer panel.** A "Yes" runs the op under a messagebox - "Saving to
MEMORY CARD" or "Now Loading" over "Do not remove MEMORY CARD"
(`0x801E2B50..0x801E2BA8`). The panel is `FUN_801E1C1C` mode 4 (`0x801E28EC`):
it slides on `_DAT_801F01CC` from x `576` to `160` at a fixed `y = 0x50`, boxes
itself with `FUN_801E36C4(x, 0x50, 0x11C, 0x20)` and draws the message (behind
a two-space lead, `0x801CF54C`) at `x + 0x1A` and the second line at `x` on
`y = 0x60`. It has three sprites from the 12-byte sprite-record table at
`0x801E5048` (PROT 0899 file `0x16830`; records `[clut][u][v][w][h]` on
texture page `0xF`, where the save-menu TIM at file `0x16908` uploads; the
CLUT word is a sub-palette of that TIM's one CLUT row):

| Record | Rect `(u, v, w, h)` | Sub-palette | Drawn at |
|---|---|---|---|
| 3 - `No.` | `(0, 144, 22, 16)` | 8 | `(x - 0x55, 0x54)` |
| 2 - block numeral | `(block * 16, 128, 16, 16)` | 8 | `(x - 0x3F, 0x54)`; `u` rewritten through `DAT_801E5062 = _DAT_801F0210 << 4` |
| 4 - progress tube | `(0, 0, 104, 16)` | 0 | `(x - 0x34, 0x90)` |

Under the tube `FUN_801E2DC4(x - 0x2C, 0x95)` draws the fill: one `0x3C` quad
`t * 0x58 >> 12` wide and 6 tall on the progress timer `_DAT_801F01D0`, every
vertex `(0xBC, t * 0xFF >> 12, 0)` over a grey-112 texel - red to yellow
across the tube's transparent 88-pixel interior. The `No.` + numeral pair also
labels the confirm prompt (numeral at `0xA0 - 0x5A`, or `0xA0 - 0x3A` on the
free-block arm, `y + 4`) and the info panel's title row.

Mode 4 steps the progress timer `+0x20` per frame-step unit. The read arm
leaves the panel only once the card op is done **and** `_DAT_801F01D0` reads
`0x1000` (`0x801DF3D0..0x801DF3FC`), so a load shows its panel for at least
`0x1000 / 0x20 = 128` sixtieths of a second. The write arm waits only for the
card.

How long a write takes is therefore the memory card's own speed. In a
PCSX-Redux film of an overwrite the panel is shown for `155` vsyncs. The port
shows it that long when retail's waits are kept (`CARD_WRITE_FRAMES`), and for
`COMMIT_WORK_FRAMES`, a shorter time of its own choice, when they are skipped.

**The result line.** "Save successful." / "Load successful."
(`0x801DF920..0x801DF9B0`), or "Unable to save." / "Unable to load data." on a
failed op, drawn as `FUN_801E3EE0(msg, 0xA0, 0x60)` in a box
`FUN_801E36C4(0xA0, 0x60, 13 * n, 0xD)` where `n` is the text drawer's
`(strlen + 1) / 2` return. It is shown until the accumulated frame step reaches `0x5A`
(`slti v0,v0,0x5B` at `0x801DF9D8`); a press adds the whole wait at once and
stores cue `0x20` (`0x801DF91C`). A successful Load shows its line in
`LaunchFade` (sub-mode `0x16`). After the wait, the ramp word `0x801EF154`
rises by `0x100` a frame and the load happens at `0x1200`, so the line stays up
for eighteen more frames, and a press only starts the ramp early. The line
fades to black during the ramp. The start of the dispatcher pushes one
full-screen subtract of `min(ramp >> 4, 0xFF)` at the front ordering-table link
(`0x801DD774..0x801DD7B8`), before the code that steps the word, so the line is
shown undimmed for ninety-one frames (`SaveSelectSession::result_fade_t`). When
opened from the title, the sub-mode also fades the title theme out
([audio](audio/state-sweep.md#the-load-fades-the-title-theme)). A successful
write shows its line the same way. The write leaves sub-mode `3` for `0x17` and
then, with no retry pending, `0x16` (the dispatcher's tail, `0x801DFC40..`), so
"Save successful." has the same wait and ramp, and `LaunchGame` (sub-mode `6`)
with the entry word clear closes the screen. The port's result line has this
timing in both directions (`save_select::commit_result_frames`).

A damaged block is refused only after the read. The grid classifies by
filename, so a damaged save still shows its cell and info panel. The verify
step sets `0x801F0140 = 2` (`0x801DF880`) and goes to `0x13`, which for a
checksum failure draws three centred lines at `y = 0x50 / 0x60 / 0x70` -
"Unable to load data." / "Damaged data." / "Delete at the PlayStation MEMORY
CARD Screen." - in `FUN_801E36C4(0xA0, 0x50, 13 * n, 0x30)`, `n` from the last
line. The message has no timer. A face button returns to the grid
(`0x801DF560..0x801DF570`, cue `0x20`).

**Darkening.** Each panel pushes one `FUN_80024EE4(1, 2, grey)` - a full-screen
subtractive quad linked into the panel's own ordering-table bucket after the
panel's primitives, so it is drawn under the panel and over everything linked
afterwards. The grey level follows the panel's slide timer: "Now checking"
(mode `0`) and the confirm (mode `3`) take `min(t >> 5, 0x50)`
(`0x801E1D14..0x801E1D34`); the transfer panel (mode `4`) takes `min(t >> 4,
0xFF)` (`0x801E2D50..0x801E2D88`), which is black by the time the panel stops.
Once the transfer panel has slid in, the dispatcher's tail also stops drawing
the header tab, pill and grid (`0x801DFCDC..0x801DFCE4`, only while
`_DAT_801F01CC != 0x1000`), so the parked panel and the result line are alone
on black. The quad is still pushed once the panel is parked, because mode `4`
pushes it on every frame, with grey `0xFF`. Whatever is drawn beneath the
overlay, such as the field behind a pause-menu save, is therefore black too,
and `save_select_overlay_draws` keeps the quad under the parked panel.
`crates/retail-exec/tests/save_slide.rs` compares the three grey formulas with
the port's `SaveScreenDarken` level.

**Text under a box.** Each panel's strings are linked with the panel, so a
later box hides the earlier screen's text as well as its sprites. This is
visible when the overwrite prompt is open over a filled block: the `Yes` / `No`
box cuts the info panel's location line at its left edge (a PCSX-Redux film of
`save_grid_endgame_card_conc`, `RIGHT`, `CROSS`). Both hosts draw every text
quad after every sprite. The composition therefore clips the glyphs already
emitted to the part each box leaves visible, before the box's own text is added
(`occlude_text_under_frames` over the confirm's two frames, the write / read
panel's and the "Now checking" panel's; the menu root's refusal notice does the
same). Without the clipping, a long location line (`Jette's Fortress`, `West
Voz Forest`) would be printed across the frame of the `Yes` / `No` box.

**Text slots.** Six `0x80`-byte text slots sit at `0x801EED24`, closed by the
region filename prefixes at `0x801EF024`. Slot 0 is the play-time line, whose
digits `FUN_801DD35C` pokes from `0x801EED29`; slot 3 is a two-digit counter
`FUN_801DE234` pokes at `+2` and `+4` of `0x801EEEA4`. The other four (a
load-failure line, a wrong-game line, a not-available line, a not-used line)
are unused strings: no instruction, word, `gp` or base-plus-displacement access
in any image on the disc refers to them (`find-address-word-refs.py --prot`,
`find-gp-relative-refs.py --prot`).

**Port.** `SelectPhase::Committing` covers the transfer and the result
(`COMMIT_WORK_FRAMES`, then `COMMIT_RESULT_FRAMES` = 90; a Load waits
`COMMIT_LOAD_WORK_FRAMES`). A Save stays on the last frame of its transfer
until the host has written the card. `SaveScreenFlow::save_request` gives the
host the grid cell once the panel has stopped, because writing under the
sliding panel would re-read the grid, and the overwrite question behind it
would change its text. `finish_save_request` then reports the real outcome (a
failure returns to the grid) and drops the port's block cache, so the grid
re-reads the card. A Load's block was already read for the grid; if its sum
fails (`SlotSnapshot::damaged`), the transfer ends with
`CommitReport::Damaged`. On the result line any face button counts as one Cross
(cue `0x20`); the transfer panel takes no input. `commit_banner` picks the
lines. engine-ui draws them: `card_banner_draws_for`,
`confirm_dialog_badge_draws_for`, `slot_info_panel_draws_for`, the damaged box
at `CARD_DAMAGED_Y`, and `save_select_overlay_draws` for the composition. The
three sprite records and the fill texel are baked into the shared save-menu
atlas (`legaia_ui_formats::title_pak::SAVE_MENU_ATLAS_*`). The darkening quad
is `SaveScreenDarken`, a white texel tinted `grey / 255`. Both hosts draw text
after sprites, so each text already emitted stores the grey in its tint's alpha
(`ui_tint::subtract_alpha`) and is darkened after its texture modulation, as
retail's quad darkens the glyph it covers. The native text shader subtracts
`grey >> 3` from each 5-bit channel, and the browser page draws those texts
before its subtraction. Subtracting the grey from the tint instead gives the
right colour for a glyph's ink, but its outline texel stays two 5-bit steps
above the black that retail reaches (`load_slot2_grid`'s "Load" title). The
native window blends the quad through its ABR-2 overlay span, the browser page
subtracts it from the 2D canvas on the GPU (`AtlasBlitter::blitDarkened`:
invert, add the grey, invert back, exact in 8 bits on opaque pixels). It never
reads the canvas back, because a full-canvas `getImageData` on every frame
slows the Load screen to a few frames a second on a GPU-backed canvas.
`check-pages.mjs --only darken` fails on any canvas read in that path.

<a id="the-card-check-under-now-checking"></a>

### Card check

The card is still being read while "Now checking" is shown. Card-op staging
(sub-mode `0x07`, `0x801DE134`) sets a minimum wait, the grace, in
`state[+0x228]`: `0x78`, plus `0x96` while the screen's probed flag is clear.
It then raises the flag, so the first card check of a screen lasts at least
`0x10E` frames and a later one `0x78`. The check (`0x15`, `0x801DE260`)
subtracts the frame step from the grace every frame and ends only once the
grace has run out and the card has answered. Scan setup (`0x09`), the block
scan (`0x0A`) and the grid (`0x0B`) follow.

The card normally answers during the grace. The asynchronous reader then clears
the scan request `state[+0x224]` and publishes the save count `state[+0x1E4]`,
and the dispatcher tail starts the card-text fade `0x801EF1A0`, `+ frame step
<< 6` a frame. The fade needs the fade flag `0x801EF198`, a finished slide
timer `0x801EF194`, no block count, no fault and a cleared request
(`0x801DFDD4..0x801DFE64`). That fade is the info panel's y (`FUN_801E08D8`)
and the grid's slide (`FUN_801E06C0` reads it at `0x801E0740`), so the grid
slides in from the right and an empty panel rises under the dialog while the
check still runs. Every cell draws the `USED` frame, because the scan has not
filled the class array yet.

The scan visits the cells from 0, one per frame (`0x801DE958..0x801DEA58`, the
cursor `state[+0x20C]`). A cell without a save is flagged as scanned
(`0x801F2A68 + i`) and the scan moves on in the next frame. For a save, the
scan starts its header read, flags the cell in the same frame, and waits until
the read answers (`state[+0x1D8]` / `[+0x1DC]`, then `scan_done` steps). The
scan ends once every save is read, so it never visits the cells after the last
save; the grid flags them all when it opens (`0x801DE940..0x801DE94C`). On
screen, the free cells turn blank one frame apart, and each save adds the time
of its read.

The dialog has its own slide timer, `0x801EF160` (mode `0` of the slide-in
primitive). It steps by the frame step `<< 8` toward its flag `0x801EF15C`: up
while the check runs and down once it ends, clamped `0..=0x1000`. The dialog is
drawn while the timer is non-zero (`0x801DD6B8..0x801DD76C`). The dialog
therefore slides back out to the right over sixteen frames as the grid opens,
while the pill composite's timer `0x801EF194` stays at its end value.

The info panel stays empty while that timer is non-zero. Its drawer uses the
empty mode while `0x801EF160` is non-zero (`0x801E0978..0x801E0988`), so
the block's text appears on the frame the dialog is gone.

The Yes / No box slides on `0x801EF1A4` (mode `3`, up from below the screen).
The question (sub-mode `0x0E`, `0x801DEC40`) adds the frame step `<< 8` and
reads the pad only from `0x1000`. When the player answers No, the grid's
sub-mode (`0x0B`, `0x801DEA5C`) subtracts the step again and reads the pad only
once the timer is back at zero. The box stays in place under the transfer
panel, whose quad darkens it with the rest, and disappears when that panel
stops. The port's timer is `SaveSelectSession::confirm_t`; a film of an
overwrite refused with No matches on every frame *(disassembly + capture)*.

Circle on the grid plays the opening movement in reverse (sub-mode `0x14`,
`0x801DE030..0x801DE060`). The block cursor goes back to the
[last save number used](#the-last-save-number), the fade
`0x801EF1A0` falls by the frame step `<< 8`, which moves the grid off to the
right and the panel down over sixteen frames. From the frame it reaches zero,
the slide timer `0x801EF194` falls the same way and brings the picked pill back
to the row. No pad is read during the movement. The port's
`SaveSelectSession::backing_out` steps the two timers, and a film of the Save
grid in `conc` matches it on every frame *(disassembly + capture)*.

#### The last save number

The block cursor opens on the save number last loaded or saved. Answering Yes
to the question stores the cell in `_DAT_8007B7CC` (`0x801DED2C`), for a Load
and a Save alike. The init arm (`0x801DD910`) and the pill row's sub-mode `0x14`
(`0x801DDF78`) derive the cursor's row and column from it. The word is part of
the executable's data and starts at `0`, and nothing else on the disc writes it,
so it lasts until the console is reset. A game continued from save No.3 opens its Save
grid on No.3 *(disassembly + capture, on the four European discs)*. The port
keeps the number in `SaveScreenFlow::save_number`, and both hosts pass it from
the title's Continue to the pause menu's Save and back.

The grid draws the block cursor before it applies the d-pad (`jal 0x801E06C0`
at `0x801DFD94`), so a move is visible one frame after its press
(`SaveScreenFlow::drawn_cursor`).

A PCSX-Redux film of the `SLOT 2` commit (`save_select_idle`, `DOWN` at vsync
30, `CROSS` at 90, the seven-save endgame card in port 2, card words logged
every vsync) gives the timing: `0x15` from vsync 93 with grace `270`; the
answer at 171, the check's 78th frame (7 saves); the fade complete at 235; the
grace over at 369; one save stamped every 8 vsyncs (cell 0 at 374, cell 14 at
426); the grid at 434. `load_slot2_now_checking` and `load_slot2_grid` are
frames 37 and 235 of that check. The pause menu's Load has the same timing. A
film of `conc_field_card_boot` (`SELECT`, five `DOWN`s onto Load, `CROSS`,
`CROSS` on the `SLOT 1` pill, the same card in port 1) enters `0x15` with grace
`270`, answers on the check's 77th frame, scans 64 frames and opens the grid
340 frames after the commit, as the title's does. Two of those numbers come
from the speed of the emulated card and not from the game's code: the 78 frames
before the answer and the 8 frames each save's read takes.

**Port.** `SaveSelectSession` runs the check: `begin_card_check` sets the grace
(`DEFAULT_NOW_CHECKING_FRAMES = 0x10E`, `CARD_CHECK_GRACE` once the
session has probed), `SaveScreenFlow::before_tick` gives it the card's save
count (`set_card_scan`), `card_answered` starts the preview and the fade
(`CARD_ANSWER_FRAMES`, `CARD_TEXT_RATE`) and the scan runs under the dialog
(`card_walk_frames`, with `card_walk_stamped` for the flagged cells).
`SaveSelectSession::now_checking_t` is the dialog's own timer.
`SaveScreenFlow::overlay_model` draws the unstamped cells as `USED` with no
info or caption, and `save_select_overlay_draws` links the preview under the
dialog's box and darkening, slid by `slot_preview_grid_draws_at`. A host that
reports card events still ends the wait early, and a test that sets a fixed
wait (`set_now_checking_frames`) skips the scan.

### Card I/O state machine (`FUN_801E3294`)

The memory-card calls live in `FUN_801E3294`, a 5-state driver on
`DAT_801EF188`. The channel argument is `chan = port * 16 + sub_op`.

| State | Action |
|---|---|
| `0` | Init: BIOS `A(0xAB)` thunk `FUN_8006EE14(chan)` (libcard `_card_info`); clear the frame counter `DAT_801EF17C`; go to `1`. |
| `1` | Poll `FUN_801E3900()`; result `4` finalises through `FUN_8006EE34`; `1` goes to `2`. |
| `2` | `FUN_801E39A8` + BIOS `A(0xAC)` thunk `FUN_8006EE24(chan)` (libcard `_card_load`); go to `3`. |
| `3` | Wait; same dispatch shape as state 1. |
| `4` | Cleanup: stash the result in `DAT_801EF184/180`, reset to `0`. |

`FUN_8006EE34` calls BIOS-B(0x50) via `FUN_8006EE7C`, then BIOS-B(0x4E) via
`FUN_8006EE6C` with `(chan, 0x3F, 0)`. The loop prints `"NOT_CARD"`,
`"card_sts:%d old:%d"` and `"not card count:%d"`.

A shared **retry budget** `DAT_801E4FC4` re-runs the two-op cycle with result
`0` on a failing phase until it reaches 5, then commits `-1` (no card), `-2` (a
stray complete event in phase two) or `-3` (abort / timeout). The latch
`DAT_801EED20` records that phase two acknowledged, which lets the next cycle
return success `1` after the first acknowledgement alone.

Port: `save_select::CardIoMachine` (states, retry law, latch, result codes;
BIOS thunk calls surface as `CardIoEffect` values).

#### The per-frame status poll (`FUN_801E3900`)

It calls the `TestEvent` thunk `FUN_80056658` on four card event handles
(`0x8007B9F0`, `..F4`, `..F8`, `..FC`) in turn and overwrites its status with
`1`, `2`, `3`, `4` whenever a handle reports `1`. The overwrites are
unconditional, so when several handles have fired the last one sets the status.
It then applies a timeout on `DAT_801EF17C`:

```
lw   v1, counter        ; v1 = value on ENTRY
addiu v1, v1, 1
slti a0, <entry>, 0x78  ; entry < 120 ?
bne  a0, zero, skip
 sw  v1, counter        ; delay slot - the store happens either way
li   s0, 0x2            ; else force status 2
```

The compare is against the entry value, so the first forced timeout is the
121st poll, and the counter advances on both paths. Status `2` can come from
handle 1 or from the timeout, and both give result `-3`. Status
`3` is "NOT CARD" (`-1`); `4` completes the read.

`FUN_801E39A8` drains the events. It makes the same four `TestEvent` calls and
discards the results, which clears all four flags, because `TestEvent` consumes
a pending event. Ports: `save_select::card_status_poll` (run every frame of
`NowChecking`) and `card_events_drain`.

### Card-operation sequencer (`FUN_801E13B8`)

The per-frame ticker `FUN_801E1114` makes three calls. `FUN_801E380C` is the
in-flight transfer's completion step (polls the array-A events, closes the
descriptor, latches the read / write failure flag). `FUN_801E16E0` picks the
status message from the last card result and runs the retry counters.
`FUN_801E13B8` is the operation sequencer over `_DAT_801F329C`
(`ghidra/scripts/funcs/overlay_menu_801e13b8.txt`):

| `_DAT_801F329C` | Action |
|---|---|
| `1` | Save armed. Waits on the last card result `_DAT_801F3804`; a fatal `-2` raises write-error flag `DAT_801EF13C` and status-string id `_DAT_801F0204 = 0x17`; a positive result arms the delay `DAT_801EF128 = 0x18` and goes to `3`. |
| `2` | Load armed. Same shape; fatal `-2` raises `DAT_801EF140` + string `0x13`; positive goes to `5`. |
| `3` | Write. Counts the `0x18`-frame delay down by the frame-rate byte `DAT_1F800393`, resolves the filename (`FUN_801E3AF0` / `3BA0` / `3BEC`), issues `FUN_801E3D68(handle, 0, name, buf, 0x2000, ...)`. Success prints `"open ok"` and goes to `4`; failure closes the file (`FUN_800566D8`), prints `"write error"`, raises `DAT_801EF13C`, resets to `0`. |
| `5` | Read. `FUN_801E3C90(handle, 0, name, buf, blocks)`; success goes to `6`; failure prints `"write error"` and resets to `0`. |
| `7` | Format. Retries `FUN_801E3E7C` up to five times: `-1` prints `"Format No Card"`, `1` prints `"Format End"` (+ `_DAT_801F0220 = 3`), anything else `"Format Error"`; resets to `0`. |

The message strings sit contiguously at `0x801CF3B4..`.

`FUN_801E1114` also calls `FUN_801E3294(DAT_801EF18C, 0)` every frame while
`_DAT_801F329C < 3`, latching any non-zero result into `0x801F3800/3804`; and
when `_DAT_801F021C == 3` (save commit) with the rebuild request
`_DAT_801F0224` up, it runs `FUN_801E3AF0` -> `FUN_801E3BA0` -> `FUN_801E1208`
and clears the request.

Port status: the sequencer is ported state-for-state as
`engine-menus::card_flow::CardWriteMachine`, and the completion step as
[`card_bu_io::CardIoState::step`](../../crates/engine-menus/src/card_bu_io.rs).
Both are tagged `REPLACED-BY:` `legaia_save`'s synchronous card layer. Neither
host uses them, because both card backends are synchronous and have no
asynchronous BIOS step to sequence: the browser's card rack patches the
container bytes, and the native window mounts a real `.mcr` with `play-window
--card` and writes the image file back. Both writes go through one routine,
[`engine-menu-runtime::card_write::write_save_into_cell`](../../crates/engine-menu-runtime/src/card_write.rs).
`FUN_801E1114` is ported as `save_select::card_frame_tick`, which
`SaveScreenFlow` runs every frame; its rebuild step never runs, because the
port commits a save in one call and has no commit phase.

### The `bu` file-I/O layer under the sequencer

Each wrapper formats its target the same way - two single-digit fields
(controller port, card unit), a colon, the filename - and makes one BIOS call.

| Routine | BIOS call | Notes |
|---|---|---|
| `FUN_801E3C90` | `open` `0x8001` + `read` | Clears `DAT_801EF140`; seeks one `0x200` frame in when `DAT_801F01B8 == 0x80`. |
| `FUN_801E3D68` | `open` `0x8002` + `write` | Clears `DAT_801EF13C`; a new file first opens `0x10200` (create, one block) and closes that handle. |
| `FUN_801E37CC` | `erase` | The only routine here that does not wait for completion. |
| `FUN_801E3E7C` | `format` | Device-only path; drains array B, then blocks in `FUN_801E3A00`. |
| `FUN_801E3BEC` | `strcmp` walk | Searches the caller's count of `0x28`-stride name records at `0x801F32A8`. |
| `FUN_801E0598` | - | Session reset; empties the name cache only when its argument is zero. |

`FUN_801E0598`'s clear loop steps `0x28` down from `0x801F32A8 + 0x4D8`, so it
empties **32** records where the enumerator walks 15; the extra records are
never filled.

Retail keeps **two** four-handle `TestEvent` arrays. Array A
(`0x8007B9F0..0x8007B9FC`) is asynchronous: drained before each read / write,
then polled per frame. Array B (`0x8007BA04..0x8007BA10`) is synchronous and
only `format` uses it, via the drain `FUN_801E3A98` and the blocking spin
`FUN_801E3A00`. Two probes read array A: `FUN_801E3900` (the last handle to
fire sets the result, with a 120-frame timeout) and `FUN_801E435C` (returns on
the **first** handle, with no timeout). The result mappings differ too:
`FUN_801E3E7C` treats handle `1` as success, `3` as "no card" (`-1`), and both
`2` and `4` as the generic error (`-3`). Handle 4 therefore means completion in
the asynchronous poll and failure in the format path.

### Save-block directory enumeration (`FUN_801E1208`)

`FUN_801E1208` walks the 15-entry directory table at `0x801F32A8` (stride
`0x28`), matching each filename against the two regional prefixes with BIOS-A
`strncmp` (`FUN_80056748`), length 16:

| Prefix | Region | Literal |
|---|---|---|
| `BASCUS-94254PRO-` | USA (SCUS-94254) | `0x801EF03C` (PROT 0899 file `0x20824`) |
| `BISCPS-10059PRO-` | JP (SCPS-10059) | `0x801EF054` (file `0x2083C`) |

The sixteenth character is a hyphen (not `PRO_`), and the two save-number
digits follow it. The European discs run the same walk over literals of
[their own](#file-names-by-release). For each match the walk writes a per-slot record at
`slot_idx * 0x40 + 0x801F2A88` and the class byte at `0x801F2A48 + slot_idx`.

<a id="file-names-by-release"></a>

**File names by release.** The menu overlay (PROT 0899) holds three filename
literals: the prefix it writes, twice, and one other prefix it reads. The file
offsets are in each disc's own entry.

| Disc | Writes | Also lists | File offsets |
|---|---|---|---|
| USA | `BASCUS-94254PRO-` | `BISCPS-10059PRO-` | `0x2080C`, `0x20824`, `0x2083C` |
| French | `BESCES-01944PRO-` | the same | `0x20B98`, `0x20BB0`, `0x20BC8` |
| German | `BESCES-01945PRO-` | `BESCES-01944PRO-` | `0x20BE8`, `0x20C00`, `0x20C18` |
| Italian | `BESCES-01946PRO-` | `BESCES-01944PRO-` | `0x20B44`, `0x20B5C`, `0x20B74` |
| Spanish | `BESCES-01947PRO-` | `BESCES-01944PRO-` | `0x20B88`, `0x20BA0`, `0x20BB8` |

A console therefore lists no save of another continent. The "Old Filename"
caption compares with the second literal (USA `0x801E09E0`, Spanish
`0x801E1B5C`, French `0x801E1624`), so the French disc prints it on every save
of its own. Saving over a file with the second prefix erases it and creates one
with the first (USA `0x801DED70`, Spanish `0x801DFE44`).

The rest of the block is the same on every release: the title template is the
same Shift-JIS text and the composer `FUN_801E1934` the same instructions. Only
the [play clock](#the-play-clock) counts at another rate.

The port writes the playing disc's name and clock rate
(`legaia_save::card::SaveNaming`, `save_clock_hz`), and renames a file of another
release when it saves over it. It reads more than a console does: every
release's saves are listed on every disc, so a USA card continues on a European
disc and the reverse. Where two files have the same number, the one the
console would list is taken. `crates/engine-shell/tests/pal_saves_disc.rs`
saves and continues in all three directions.

**Filling the table (`FUN_801E3AF0`).** This enumerates the directory. It
formats `"bu%1d%1d:*"` (the wildcard selects a device, so every file
matches), zeroes all fifteen slots (name bytes `0x13..=0x0` and the size word
at `+0x18`), and walks the BIOS-B `firstfile` / `nextfile` thunks
(`FUN_800566F8` / `FUN_80056708`). It returns the file count. Its count loop increments in the `beq`'s delay slot and subtracts one before returning, so the result is the number of files.

**Counting the free blocks (`FUN_801E3BA0`).** It sums each entry's `size` word
over the first `count` entries, applies the signed-division bias (`if (sum < 0)
sum += 0x1fff`), shifts `>> 13` and returns `0xf - blocks` into
`_DAT_801F01F0`. The result is not clamped, so an over-full card returns a
negative count. The first argument is unused.

**Classification order.** The slots are classified in this order, which
prevents a foreign save from being taken for a free block:

1. Clear both per-slot arrays. Class `0` means "occupied by something
   unreadable".
2. Walk the directory; every filename matching a regional prefix sets class `1` on the slot given by its two digits.
3. The free-block count is then used to mark still-unclassified slots class
   `2`. The count goes down by one for each slot marked, so a slot that the
   walk did not match and the count did not cover keeps class `0`.

Ports: `card_directory_scan`, `card_free_blocks`, `classify_card_directory`
(returning per-slot `SlotContent`); `SaveSelectSession::from_card_directory`
chains them and `card_directory_slots` builds a session's slot list from a
directory. Both of the port's scanners follow the same rule: a slot becomes
`SlotContent::Free` only on positive evidence that it is empty. That evidence
is either a directory frame that belongs to no save and is covered by the
free-block count (the card path, `web-play::cards`), or a `NotFound` on the
slot file (the disk path, `scan_save_dir`). Every other failure
to read builds `SlotSnapshot::foreign`.

#### Save-block checksum (`FUN_801E38D8`)

A save block is one card block: `0x2000` bytes = `0x800` u32 words.
`FUN_801E38D8` sums the first `0x7FF` little-endian words with a wrapping
(`addu`) accumulator. The write path stores the sum in the final word at
`0x1FFC`; the load direction reloads it (`0x801df888`:
`lw v1,0x1ffc(s1); beq v1,v0`) and routes the slot to valid or corrupt. Every
retail-written card satisfies it.

Ports: `save_select::save_block_checksum` / `save_block_checksum_valid`, and
`legaia_save::card::sc_block_checksum_valid`. `legaia-save`'s `write_retail_*`
writers recompute the word, so a save edited in place still loads instead of showing "Damaged data."

<a id="which-buffer-the-sum-runs-over"></a>

##### Checksum buffers

The sum is taken over one of two block buffers. Neither is the live game state:

| Buffer | Role | Installed by |
|---|---|---|
| `0x801E5120` | card **read** destination, `0x2000` bytes | `FUN_801DD35C` writes it to `DAT_801EF174` with the length `DAT_801F01B8 = 0x2000` |
| `0x801E7120` | save **compose** buffer, `0x2000` bytes | `FUN_801E1934` writes it to `DAT_801EF178` on entry |

```mermaid
flowchart LR
    live["live window<br/>0x80084140, 0x1A18 B"]
    comp["compose buffer<br/>0x801E7120"]
    card[("card block<br/>0x2000 B")]
    rd["read buffer<br/>0x801E5120"]
    live -- "memset, copy, sum to +0x1FFC" --> comp
    comp -- "FUN_801E3D68" --> card
    card -- "FUN_801E3C90" --> rd
    rd -- "sum equals +0x1FFC" --> live
```

Compose (`0x801e1bc0..0x801e1bf0`): memset the whole buffer, copy `0x1A18`
bytes from `0x80084140` over the front, sum, store at `+0x1FFC`; all `0x2000`
bytes go to `FUN_801E3D68`. Read: fill `0x801E5120` from byte 0 of the block,
sum that buffer in sub-mode `0x05`, compare, then
`FUN_8001A8B0(0x80084140, 0x801E5120, 0x1A18)` at `0x801dfa98`. So the sum
covers the block as stored on the card, from the `SC` magic.

Both buffers reuse the space of the save-menu atlas TIM, which the overlay has
at `0x801E5120` (header, palette, then 256x256 4bpp pixels to `0x801ED340`),
which `FUN_801DD35C` uploads to VRAM `(960, 0)` with `FUN_800198E0(0x801E5120)`
at `0x801DD4BC` before the first card read. The save-slot icon sheet at
`0x801EE120` is uploaded next, to `(960, 224)`. Only atlas rows 0..160 are
drawn from (rows 162 and up are blank in the file); the card buffers end at
`0x801E9120`, near row 124.

The buffers are also used from the pause menu: the Save and Load rows run the
same drivers and return to the root picker with the overlay resident, so
anything else placed in `0x801E5120..0x801E9120` is save data by the menu's
next screen. The patcher's space ledger lists both spans as off limits
([`space-and-budgets.md`](../tooling/translation/space-and-budgets.md#zero-is-not-room-runtime-buffers)).

### The port's host: `SaveScreenFlow`

`engine-menus::save_screen::SaveScreenFlow` is the code both hosts share. It contains the `SaveScreenMachine`, a `CardIoMachine` and the `SaveSelectSession`, and adds what the session does not have:

- the 5x3 **grid cursor** (`SlotPreview` ignores directions);
- the **card read**, requested once per port and not once per frame;
- the confirm guards above, and the `SaveCommit` that pairs the outcome's
  **port** with the grid's **cell**;
- the **card op**, which connects the two models. `card_frame_tick` polls the
  host's backend: blocks installed for a mounted port poll `Ready` whether or
  not any has a save (a first save can go onto a blank formatted card), an
  empty port polls `NoCard` until the retry budget is used up, and a read that
  has not finished polls `Pending`. The card driver's step 1 waits
  on "nothing published yet" and step 2 on "published success", so the return
  to the root picker is caused by the backend. A confirm in either direction
  is refused until the I/O machine publishes success;
- the outer fade, which blocks input at one point only, the grid confirm that
  starts the write (`fade_gates_write`). The session starts at the pill row as
  soon as the flow is created, so blocking all input would lose the port
  confirm. `SaveScreenFlow::retail_fade` exposes the level.

`SaveSelectSession` is renderer-agnostic and derives the two-stage flag from
the `SaveRack` the host constructs (`SaveSelectSession::for_rack`), so both
hosts derive it the same way:

| Rack | Pill row | Grid | Who builds it |
|---|---|---|---|
| `SaveRack::CardPorts` | the console's two ports | the picked port's fifteen blocks | both shipped hosts |
| `SaveRack::Blocks` | the block list itself | the same list | headless drivers with a plain list of saves |

Under `CardPorts`, `present` on a pill means "something is mounted here".
`scripts/ci/check-ui-host-drift.py` checks the rack kind that each host declares. A host supplies only the card data:

- **Browser play page** (`legaia_web_play::cards` + `play_menu`): port 1 is the
  **browser card**, a formatted card image
  (`legaia_save::card::formatted_card_image`) kept in page storage and written
  back on every in-game save. Either port also takes the player's own card
  images (`.mcr` / `.mcd` / `.gme` / `.mcs`). Grid cell `i` is save number `i`,
  in whichever card block its file is ([above](#port-block-and-save-number)).
  The page's save bar lists the browser card's saves ahead of its stored
  sessions, each resumable and downloadable as the card image, so a save made
  at a save point is visible after a reload without opening the title's
  Continue. Engine-format `.lgsf` sessions live in the page's save bar and are
  loaded through an import, not through a card port.
- **Native shell**: port 1 is the window's own card, `memcard1.mcr` in the
  save directory (`open_port_one_card`), equivalent to the browser card: the
  same raw 128 KiB image, read and written through the same routines. Port 2
  is the card image `--card` mounted, or empty. When the directory holds no
  card yet, the window formats one and writes every LGSF `slot_NN` file an
  older build left there into it, slot `N` into cell `N`, once; the slot
  files stay, and `--resume-save` / `load --save-dir` still read them.
  Every Save writes the image back (`MountedCard::persist`): it creates the
  save directory if it does not exist, writes beside the file and renames over
  it, so an interrupted write keeps the previous card. (The default `saves/`
  resolves against the working directory, which is the launcher's per-user data
  directory in a release, and does not exist before the first save.) A
  `memcard1.mcr` that does not mount is renamed to `memcard1.unreadable.mcr`
  and a new card is created under the original name; a card with no file to
  write back to raises the write-failed notice, because its save would be gone
  on the next launch.

**A card written by two programs.** A write stores the whole card image, so
each host first reads what another program has stored since the card was
mounted: the window re-reads the file before it lists or writes a card
(`MountedCard::refresh`), and the page re-inserts a card another tab stored
(the `storage` event). Without this, the second writer would erase the first
one's save. The open grid can be older than the card, so a Save after such a
change first compares the picked cell with what the grid listed
(`SaveScreenFlow::{note_card_replaced, picked_cell_is_as_listed}`): if another
program has filled or rewritten the cell in the meantime, nothing is written,
the screen shows "Unable to save.", and the grid reads the card again and lists
that save.

**Stored data in the browser.** Only the player removes a stored session or
card. The page deletes nothing to make room, and shows "Unable to save." when
the browser refuses to store something. A damaged session index is rebuilt from
the stored saves, and a browser card that no longer decodes is kept under its
own key when a new one replaces it. In a browser that keeps no site data the
game still runs, and *Memory cards* says that saves are lost when the page is
closed.

Another game's files on an imported card are not listed. A save counts as
Legaia's when its file name has a Legaia prefix (`names_a_legaia_save`).

Both read a card block through `MountedCard::save_at`, which refuses a block that is not the first of a save.

**Tick rate.** Every timer here counts 60 Hz frames (retail scales each
increment by the frame-skip factor `DAT_1f800393` for the same result). A host
must therefore tick the session on a real 60 Hz clock, not once per
rendered frame or once per input. For this reason the browser page runs the menu on its own clock.

## The save block

### Retail SC block layout

From `0x200` on, the block is a linear copy of live RAM starting at
`0x80084340` (`SAVE_GAME_DATA_RAM_BASE`), so `block_offset = 0x200 +
(ram_addr - 0x80084340)`, equivalently `ram_addr - 0x80084140`. Verified by
cross-referencing save-state RAM against real `.mcr` saves.

| Offset | Size | Field |
|---|---|---|
| `0x0000` | 4 | `SC` magic + icon descriptor `0x11` (1 frame, 16 colours) + block count `0x01` (`SAVE_BLOCK_HEADER`) |
| `0x0004` | 92 | save title, Shift-JIS, null-padded; slot digits at `0x23` / `0x25` |
| `0x0060` | 32 | icon palette, 16 x u16 BGR555 |
| `0x0080` | 128 x 3 | 16x16 4bpp icon in three frame slots (`0x80`, `0x100`, `0x180`); retail stores the same tile in all three |
| `0x0200` | `0x3C8` | global header (below) |
| `0x05C8` | `0x414` x 4 | character records Vahn, Noa, Gala, Terra (live RAM `0x80084708`) |
| `0x14C0` | `0x358` | story-flag window (RAM `0x80085600..0x80085958`); the system-flag bank is SC `0x1618..0x1818`. Its first `0x158` bytes are also record 3's tail | | `0x1818` | `0x200` | item bag, 256 x `(item_id, count)` (RAM `0x80085958..0x80085B58`; see [inventory](inventory.md)) |
| `0x1A18` | `0x5E4` | zero on a retail card, never read back (`RETAIL_LIVE_STATE_SIZE`); the [engine-ext blob](#the-engine-ext-blob-in-the-unread-tail) |
| `0x1FFC` | 4 | [additive checksum](#save-block-checksum-fun_801e38d8) |

Global header fields, as absolute block offsets:

| Offset | Size | RAM | Field |
|---|---|---|---|
| `0x200` | `0x24` | `0x80084340` | Location name, ASCII, NUL-terminated - retail's `0x24`-byte copy of the scene MAN's banner name ([place-names](../formats/place-names.md)); bytes after the NUL are whatever followed it in the MAN |
| `0x254` | `0xC` x 3 | `0x80084394` | Party display-name list for the info panel, one slot per active member (`RETAIL_PARTY_NAME_TABLE_OFFSET`) |
| `0x30C`..`0x32C` | - | `0x8008444C`.. | Fishing words and the dance best ([minigame purses](#the-minigame-purses-are-live-state-words-too)) |
| `0x408` | `0x10` | `0x80084548` | CDNAME label of the current scene, NUL-padded - the scene a load resumes into |
| `0x418` | `0x10` | `0x80084558` | Second copy of the scene's CDNAME label (lower-cased) |
| `0x428` | 8 | `0x80084568` / `6C` | Field position snapshot `(x, z)`, two sign-extended words |
| `0x430` | 4 | `0x80084570` | Play clock, 60 Hz ticks |
| `0x43C` | 8 | `0x8008457C` / `80` | Configured audio level, voice / SFX volume |
| `0x454` | 1 | `0x80084594` | Present-party member count |
| `0x457` | 1 | `0x80084597` | Party leader id |
| `0x458` | 4 | `0x80084598` | Present-party member list (roster ids) |
| `0x45C` | 4 | `0x8008459C` | Gold |
| `0x464` | 4 | `0x800845A4` | Casino coins |
| `0x474` | 4 | `0x800845B4` | Point Card bank |

**Character records.** `0x414` bytes each; the display name is at record
`+0x2A7` (`legaia_save::NAME_OFFSET`), so slot 0's name sits at SC `0x86F`. The
tail of slot 3 (Terra), from record `+0x2BC` to its end at SC `0x1618`, is the
first `0x158` bytes of the story-flag window. The window is wider than the
flags: the system-flag bank starts at SC `0x1618`, right after the record, so
the record and the bank do not overlap. Terra's name, live stats (`+0x104`) and
RecordStats (`+0x11C`) are all before the shared range. Empty slots are
all-zero and `read_retail_char_records` stops at the first one. Field detail:
[`save-record.md`](../formats/save-record.md).

`crates/save` exposes the offsets as `RETAIL_*` constants in
`legaia_save::card` (re-exported from the crate root), with
`read_retail_char_records`, `read_retail_story_flags` and
`read_retail_inventory` slicing a raw block.

### The PSX title frame

The first 128 bytes are the only part of a save the console's own card browser
shows. Retail composes them in `FUN_801E1934`: the header `SC 11 01`, and the
title's two slot digits biased by `SAVE_TITLE_DIGIT_BASE` (`0x4F`) so the BIOS
browser renders full-width numerals (slot `0` shows as `01`). The portrait is
the save-number's tile of the [save-icon sheet](../formats/save-icon.md).
Port: `legaia_save::card::write_retail_block_identity` stamps magic, title
digits and icon and restamps the checksum, so a block the engine writes into a
free slot reads correctly in the BIOS browser.

### What a card load restores

The load branch copies the whole window back in one call
(`FUN_8001A8B0(0x80084140, 0x801E5120, 0x1A18)`, `0x801DFA98..0x801DFAAC`), so
everything that was saved is restored. Besides the records, the flags and the
bag, four parts are important:

- **The whole system-flag bank.** The bank at `0x80085758` is `0x200` bytes
  (flags `0x000..=0xFFF`) and ends at the item array. The story-flag window that the port reads from a block (`RETAIL_STORY_FLAGS_SIZE`) runs SC `0x14C0..0x1818`; a
  `0x200`-byte window would stop at `0x80085800` and drop every flag from
  `0x540` up. The engine's save writes the live bank over that span instead of
  OR-ing it in, so a flag cleared after the load stays cleared.
  The bank is in place before the scene initialises (`FUN_8001DCF8`,
  `FUN_8003A1E4`), so a flag written by the scene's entry scripts replaces the
  saved value.
- **The present party.** It is stored as a count (`lbu` by every roster walk),
  leader (which the MAN loader copies to `_DAT_8007B8F8` at
  `0x8003B724..0x8003B72C`) and member list. The New Game template populates
  all four records, so the number of non-empty records is not the party size.
  The port reads the list into `SaveExtV2::active_party`, uses it as the battle
  party and the field party list, and writes it back when saving.
- **The player's position.** `FUN_80016230` snapshots the player actor's
  `+0x14` / `+0x18` into `0x80084568` / `0x8008456C` (`0x80016400..0x8001641C`)
  when the field mode switches to the menu or battle mode. After its copy the
  load branch sets `_DAT_8007B8C0 = 1` (`0x801DFB04`); on that flag the MAN
  loader `FUN_8003AEB0` zeroes `_DAT_80073EFC` and copies the snapshot into the
  destination-entry operand `_DAT_80073EF4` / `_DAT_80073EF8`
  (`0x8003B764..0x8003B798`), from which the field initialiser places the
  player. The flag is cleared at the end of the initialiser. The facing
  direction is not stored. The port sets the same operand before entering the
  saved scene (`SceneHost::arm_resume_seat`), but not when it falls back to
  another scene. A `(0, 0)` snapshot is treated as no position. When resuming a
  save, the browser page does not use its free-roam rule for choosing a start
  position.
- **The audio levels.** These are the configured level (cold reset `0xD7`) and
  voice / SFX volume (cold reset `200`). The next MAN load sets the live level
  to the configured one (`_DAT_8007B910 = _DAT_8008457C` in `FUN_8003AEB0`'s
  non-skip arm), the volume reduction in battle is a percentage of it, and
  every voice-attr key-on halves the volume word into `vol_l` / `vol_r`. The US
  build has no screen that edits either word. The port reads them into
  `SaveExtV2::audio_levels`, keeps them in `AudioState::levels` and writes them
  back when saving. A newly composed block must not leave the two at zero,
  because the game would then be silent.

<a id="the-options-screens-words-travel-with-the-save"></a>

### Options in the save

The window also contains the options screen's nine config words, so a card load
restores them with the rest: a save made with Run on resumes with Run on. Each
is the row's value index, at `SC + (VA - 0x80084140)`:

| Row | RAM | SC |
|---|---|---|
| Battle Camera | `0x800846C0` | `0x580` |
| Battle Select Attack | `0x800846C4` | `0x584` |
| Battle Command | `0x800846C8` | `0x588` |
| Field Move | `0x800846CC` | `0x58C` |
| Field HP Display | `0x800845C4` | `0x484` |
| Sound | `0x800846BC` | `0x57C` |
| Dual Shock Battles / Events / Encounters | `0x800845C8` / `0x800845A8` / `0x800845CC` | `0x488` / `0x468` / `0x48C` |

The port reads them (`legaia_save::card::read_retail_options`) into
`SaveExtV2::options`, but only when the block also has a real pair of audio
levels. A window without one is a free block, whose zero words are not anyone's
settings. An `LGSF` file stores them in the optional `LGXA` trailer, and the
composer writes them back.

Both hosts restore the options on a load. `World::load_full` sets the
simulation's copies of the words at once (Field Move, Select Attack, Battle
Command, Battle Camera, Field HP Display), so a session with no host options,
such as a headless run, uses the save's settings. A play host then takes them
into its own options each tick before it pushes those back onto the world
(`BootSession::adopt_loaded_options`, then `apply_option_knobs`), through
`OptionsPins::adopt_saved`:

- every options-screen row takes the save's value;
- a row that the host has fixed for this session (the retail-compare child's
  `LEGAIA_BATTLE_CAMERA_OPTION` fixes Battle Camera) keeps the fixed value, and
  the save's value is what gets stored for it;
- the engine-only knobs (fog, lighting, camera distance) are not save data and
  do not change;
- the restored options are stored like an options-screen edit
  (`OptionsPins::persistable`), so the next launch starts from them.

A save the engine writes always has the current words: the simulation's rows
from its own copies, the rest as the host last set them.

The `cross_host` test in `web-play/src/cards.rs` checks the resume position
over the library cards, together with byte-identical blocks from both hosts'
Save and each host loading the other's block to the same world.

<a id="the-minigame-purses-are-live-state-words-too"></a>

### Minigame totals

Eleven words inside the window, each at SC offset `VA - 0x80084140`:

| RAM | SC | Word |
|---|---|---|
| `0x8008444C` | `0x30C` | fishing point pool |
| `0x80084450` | `0x310` | lure row |
| `0x80084454` | `0x314` | rod |
| `0x80084458` | `0x318` | best award |
| `0x8008445C` | `0x31C` | best species |
| `0x80084460` | `0x320` | cast counter |
| `0x80084464` | `0x324` | dance hall best score ([dance](minigame-dance.md#the-saved-best)) |
| `0x80084468` | `0x328` | dance free play's song counter |
| `0x8008446C` | `0x32C` | prize bitmask |
| `0x800845A4` | `0x464` | casino coins |
| `0x800845B4` | `0x474` | Point Card bank |

`legaia_save::MinigameSave` stores them: `SaveFile::from_retail_sc_block` reads
them, `write_into_retail_sc_block` writes them, an engine `LGSF` file has them
in the optional `LGX7` block (written only when one is non-zero; a shorter body
without the dance best or the song counter reads each missing word as `0`), and
`World::save_full` / `load_full` map them to `World::minigames`.

### The play clock

`0x80084570` (SC `0x430`) is a u32 counting vsyncs the game ran: the frame
pacer `FUN_80016B6C` adds the frame step `DAT_1F800393` once per game frame
while bit `0x800` of `_DAT_1F800394` is set (`0x80016ED0..0x80016EFC`), which
is 60 a second in every mode a player reaches. The save screen's time line
divides it by `216000` for hours and `3600` for total minutes, clamping the
display at `99:59` (`0x801DD5C8..0x801DD618`). A European console counts fifty
a second, and its save screen divides by `180000` and `3000` (Spanish
`0x801E1C38..0x801E1C78`, against `0x801E0AC0..0x801E0B00` on USA), so a block's
clock is read at the rate its file name stands for. The New Game slate zeroes it
with the rest of the `0x1A18`-byte window (`FUN_8001DCF8`'s byte loop at
`0x8001DE6C..0x8001DE88`); the `sw zero` at `0x8001DD58` in the same routine is
`0x8007BA90` (`lui 0x8008` with offset `-0x4570`), not this counter. The port
counts one per simulation tick
([`host-drift.md`](../tooling/host-drift/decisions-frame-loop.md#the-play-clock-counts-ticks)).
The engine keeps whole seconds (`SaveExtV2::play_time_seconds`): it reads
`counter / 60` from a block and writes `seconds * 60`, or `50` for a European
file. The `LGXE` tail of a
block written by the engine has the same seconds, and that value is used when
it is present.

<a id="the-records-tallies"></a>

### Records counts

`0x800846A4` (SC `0x564`) counts battles and `0x800846A8` (SC `0x568`) counts
escapes; the records screen `FUN_801ED710` prints them as "No. of Battles" /
"No. of Escapes". The battle-scene setup `FUN_80055B6C` adds one to the first
per battle (`lw` / `addiu 1` / `sw` off the `0x80084140` base at
`0x80055BAC..0x80055BDC`). The Run roll `FUN_801E791C` adds one to the second
on a successful flee, after testing bit `0x100` of the special-battle word
`_DAT_8007BAC0` and skips the store when it is set (`0x801E7B40..0x801E7B68`),
so a forced flee is not counted as an escape. New Game zeroes both with the
rest of the window. On the library's cards both words increase with the play
clock.

The port counts them on `PartyState::record_tally`: `World::enter_battle` counts battles and `World::count_battle_escape` counts escapes. For a retail block they are read from the block. An `LGSF` file stores them in the optional `LGXG` block, and for an `LGSF` file without that block they are read from its copy of the save window. The saved block contains the counts if the save has them, and zero for a save with neither, which is a New Game.

<a id="the-engine-ext-blob-in-the-unread-tail"></a>

### Engine extension in the unused tail

Compose copies `0x1A18` bytes and memsets the rest (`_li a2,0x1a18` at
`0x801e1bd8`, `overlay_menu_801e1934.txt`); the read copies the same `0x1A18`
back (`0x801dfaac`, `overlay_menu_801dd35c.txt`). The `0x5E4` bytes from
`0x1A18` to the checksum word are therefore zero on every retail card and
never reach RAM. `card::RETAIL_LIVE_STATE_SIZE` names the boundary.

A card written by this engine uses the space for state that retail has no field
for: the play clock, the present-party composition, the per-character ext and
the chain library. `SaveFile::write_engine_ext_into_retail_sc_block` writes
`"LGXE"`, a `u16` length and the `LGX2` body, then a `u16` length and the
`LGX4` body (both byte-identical to the LGSF file's), and restamps the
checksum. `from_retail_sc_block` checks the magic when it reads it back: a
retail block gives `SaveExtV2::default()`, a damaged blob loses only the ext
and not the save, and a blob too large for the tail is left out and the tail
zeroed. Two more `u16`-length segments can follow, each written only if it fits
whole: an expansion pack's progress block, then the run rules of a ruled run,
whose space is reserved first. A segment that is not written leaves its length
zero, which reads as no block
([`expansion-pack-quests.md`](../formats/expansion-pack-quests.md#saves)).
Pinned by `crates/save/tests/resume_and_engine_ext.rs`.

<a id="the-composer-is-an-in-place-patch"></a>

### In-place writing

`SaveFile::write_into_retail_sc_block` stamps the SC magic and its regions and
restamps the checksum. It always writes the four-slot record array, the
story-flag window, the inventory, the gold slot, the eleven minigame words, the
escape countdown and the play clock. It writes the present party, the field
position, the audio levels, the options, the battle and escape counts and the
previous-scene label when the save has them, then the pad bindings if the block
has none, and the save summary. Every byte outside those regions keeps its
value. That is right for editing an existing save, but a new save in a used
block would keep some of the old one's bytes. The records are written before
the flags, so the story-flag window overwrites the range it shares with slot
3's tail. `crates/engine-save-state/tests/save_block_checksum.rs` checks the
region list.

**Copy of the window.** Retail copies the whole window from RAM, so a block has
words that the port has no field for. The port therefore keeps a copy of the
window when it reads a block (`SaveExtV2::retail_window`, SC `0x200..0x1A18`;
an `LGSF` file has it as the `LGXB` block). It stays with the session
(`PartyState::retail_window`, cleared by a New Game), and the composer writes
it first and every region over it. A retail block that is read and written into
a *free* block of a blank card is identical to retail's own over the whole
window (`crates/save/tests/fresh_block_reproduces_retail.rs`, over
the library cards).

**Derived fields.** For a save with no window (one started in the engine), the
composer derives the same fields as retail's composer, so that the block is
readable on retail's load screen and in the BIOS card browser:

| SC span | RAM | Contents | Source |
|---|---|---|---|
| `0x04..0x44` | `0x80084144` | title `Legend of Legaia NN  Time HH:MM`, from the template at menu-overlay VA `0x801E4FC8` (PROT 0899 file `0x167B0`) when the block has no title | `FUN_8003D26C(0x80084144, 0x801E4FC8, 2)` at `0x801E1A18`; the time digits match the block's clock on every library card |
| `0x224..0x284` | `0x80084364..` | save summary: clock copy `0x224`, party count `0x228`, `1` at `0x229`, save number `0x22A`, per member its id `0x22C+k`, level `0x230+k`, the record's HP / MP halfwords in four rows (`0x234`, `0x23C`, `0x244`, `0x24C`, `+2k`) and its name at `0x254 + 0xC*k` | `0x801E1A34..0x801E1AE8` (`card::write_retail_save_summary`) |
| `0x400` | `0x80084540` | the current scene's raw CDNAME define, a `u32` | rewritten by `FUN_8001D7F8` on a scene change; the library cards hold the define of the `0x408` label |
| `0x418` | `0x80084558` | the scene's own label, lower-cased | the packet `FUN_8001FD44` copies `0x80084548` into it after its resolver has overwritten that buffer with the destination, so every retail block has the active label here; the engine sets it on scene entry (`PartyState::previous_scene`, `LGXC`) |

The composer also seeds the four pad-binding words at `0x590..0x59C` (confirm `0x44`, cancel
`0x21`, menu `0x10`, run `0x48`; `card::seed_retail_pad_bindings`) in any block
that has none. The New Game init `FUN_80034A6C` is the only code on the disc
that writes them, and the card load copies the window over them, so a block
with zeros there resumes on retail with no working buttons. A cold-booted disc
reaches field-run from such a card with all four masks at `0` and Triangle does
not open the menu; with the bindings in the same card it does (`capture`).

Such a block still has zeros in the banner name's bytes after its NUL and in
the play clock's sub-second ticks (the engine keeps whole seconds; a window
still in the same second keeps its ticks). The following words are zero too,
and a resumed game does not need any of them from the card (`disassembly`):

| SC span | RAM | Contents | Why a zero is safe |
|---|---|---|---|
| `0x300` | `0x80084440` | the minigames' and arena's running coin tally, added to the coin bank on a return | a tally of one visit; the arena init clears it (`0x801CEB94`) |
| `0x304` | `0x80084444` | the last battle's round count, copied from `ctx[+0x28A]` (`0x8004EEF4`) | read by the arena's settlement only, after a battle has written it |
| `0x4A4..0x4D3` | `0x800845E4` | the parked `x`, `y`, `z` and heading of the three members of a split party, rewritten every frame by the swap controller's state 0 (`0x801D2848..0x801D28A0`) | the controller's spawner reads it back only with system flag `0x0D` set (`0x801D2DCC..0x801D2E30`), which is a split in progress |
| `0x4E4..0x4EC` | `0x80084624` | the Door of Light's return triple | the pause menu re-reads the region record that holds it when it opens (`0x801F12F8`) |

Retail loads blocks with and without a copied window. A cold-booted retail disc
in PCSX-Redux
([`autorun_boot_continue.lua`](../../scripts/pcsx-redux/autorun_boot_continue.lua),
the card in slot 1) was given two blocks: one that the native window wrote from
a Continued retail save (identical to the source block except for the play
clock), and one that it composed for a session with no window. With both,
Continue reaches field-run in the saved scene with the card's gold, party and
clock in RAM.

The **resume point** has its own writer,
`SaveResume::write_into_retail_sc_block` (`card::write_retail_resume`): the
CDNAME label NUL-padded to `0x10` bytes at `0x408` and the banner name to
`0x24` bytes at `0x200`, the same two copies retail's compose makes. The engine
ext and the block identity have writers of their own.
`engine-menu-runtime::card_write::write_save_into_cell` applies all of them for
both hosts: save number, payload, engine ext, resume fields, block identity,
directory claim.

`engine-session/tests/save_roundtrip_library.rs` tests the round trip of the
whole block. Every save on the library cards is read through the card reader,
resumed with `BootSession::resume_save`, saved through `write_save_into_card`
after the scene has run, and loaded again. The two `save_full` readings must
agree field for field, and the second resume must enter the same scene with the
same BGM.

The engine's own file format is LGSF (`legaia_save::SaveFile` with `SaveExt`).
Its optional trailers are listed on [engine.md](engine.md).

<a id="story-flag-persistence-vs-scratchpad-word"></a>

### Saved and unsaved flags

Two unrelated stores are both called "story flags", and the save code does not
copy between them:

| Store | Address | Size | In the SC block | LGSF field |
|---|---|---|---|---|
| Wide bitmap | `0x80085600..0x80085958` (system-flag bank from `0x80085758`) | `0x358` B | yes, at `0x14C0`, as part of the window copy | `SaveExt::story_flag_bits` (`LGX3` block) |
| Scratchpad word | `0x1F800394` | 4 B | no | `SaveExt::story_flags` (prelude) |

`_DAT_1F800394` is the field-VM transient that ops `0x2E` (set bit), `0x2F`
(clear bit) and `0x30` (test bit) operate on. Its only non-RMW writer is
`FUN_8001DCF8` at `0x8001E17C`, which seeds it from the game-mode descriptor
table (`scan_funcs_for_addr_range.py --lo 0x1F800394 --hi 0x1F800398`):

```c
_DAT_1f800394 = (uint)*(ushort *)(&DAT_800707a0 + _DAT_8007b83c * 0x18);
```

`DAT_800707A0` is `mode_table[0].param` (table at `0x8007078C`, 24-byte stride,
`param` at `+0x14`). So the low 16 bits are re-initialised on every mode
switch, and the word store clears the high 16. MAIN INIT calls it on every
field entry (`0x801D695C`), including the return through a door or from a
battle, so every bit a script raises (the pause-menu lock, the camera hold, the
same-tile re-poll) is lost when its scene ends. Port:
`World::reset_field_init_globals`. No retail path copies between the two
stores.

<a id="where-a-load-lands-and-when-continue-is-live"></a>

## Scene after a load, and Continue

Retail resumes a save in the scene it was written in. In the port,
`engine-scene-host::resume::land_save` chooses the scene for both hosts (native
`BootSession::resume_save`, page `play_resume_save`):

1. the save's own scene, when it names one and the host can enter it - even if
   it is the scene already running, because entering it applies the save over
   fresh per-scene state;
2. otherwise the scene already running, with the save loaded over it;
3. otherwise, with no scene running, the opening town.

A resume never becomes a New Game. Whether the host can enter a scene is found
out by trying to enter it.

The order of the steps is in `resume::resume_card_load`. Retail copies the save
over the live window before the field init runs, so the saved **story flags**
are set before the entry, and the scene's entry scripts read them. The **whole
save** (records, gold, bag, purses) is applied after the entry: the engine's
party load activates a record's actor slot when the world is not in a field
scene, and a slot activated before the entry would stay active. A Load or
import on the page only stores the save until its resume call.

New Game uses a separate entry, `resume::enter_new_game` (the seeded slate,
then `opdeene`, else `town01`; native `BootSession::start_new_game`, page
`play_new_game`), and the only thing the title's New Game row reaches.

Continue belongs to the title screen and not to the pause menu. Retail runs it
inside the title overlay's own card manager (`FUN_801DDCCC`): `AttractIdle`
(sub-mode `0x10`) confirms on `pad & 0x844` at `0x801DDC04`, row 1 stores
`0x18` (`ContinueFadeIn`) at `0x801DDC5C` with cue `0x20`, and the card path
(`0x14` -> `0x07` -> `0x15` -> `0x09` -> `0x0A` -> `0x0B` -> `0x0E`, the load
leg `0x04` / `0x05`) ends in `LaunchFade` (`0x16`), whose load-route master
mode write is at `0x801DFAFC`. No field scene runs under the title, so the
conditions that block the field menu (a dialogue, a lock, an op-`0x49` wait) do
not apply to it. Both hosts run it as one
`engine-session::title_continue::ContinueScreen` over
`SaveSelectSession::title_continue`; a backed-out Continue returns to the title
card.

Behind "Load successful." a play host may show the [loading
window](boot.md#loading-window) until the scene is ready. It opens only when
the entry is expected to be long, after the card screen has closed, so retail's
"Now Loading" panel and result line are shown in full and only once. The title
theme then continues under it (`ContinueScreen::carry_music`) instead of fading
out with the result line.

Continue is available on every title, as in retail. The row can be picked even
with no card, and the save screen it opens shows each port's blocks (an empty
rack shows empty blocks, and Circle backs out). Both hosts open every title
through `TitleSession::for_front_end_at`. A card that the player imports or
inserts while the title is shown is available here too, because the screen
reads the cards when it opens.

<a id="where-the-save-rows-pad-route-is"></a>

## Availability of the Save row

Two conditions that depend on the scene decide whether the player can save from
the menu:

- The Save row works only on the overworld. `_DAT_8007B6A8` is set on the three
  kingdom overworlds only
  ([`field-menu.md`](field-menu.md#top-level-pause-menu)); elsewhere the row
  draws grey and buzzes.
- The menu opens wherever the locomotion controller runs. The menu button is
  read in `FUN_801D01B0`, before the movement code (`0x801D0250..0x801D032C`).
  There is no global menu-button handler.

The overworld has no mode of its own. All three kingdom overworlds are
field-run scenes at `game_mode 0x03`, walked by the same `FUN_801D1344` ->
`FUN_801D01B0` chain as a town (see
[`world-map.md`](world-map/walking.md#overworld-collision--walkability)). The
controller's base-step selector uses `s4 = 5` at `0x801D0354` when
`_DAT_8007B6A8` is set. `FUN_801E76D4` is not a second controller. It is the
top-view debug renderer: its `DAT_801F2B94 == 0` branch at `0x801E779C` jumps
to the epilogue at `0x801E9B14`, and entering top view needs the debug flag
`_DAT_8007B98C`, which retail leaves clear.

| Step | Site | Test |
|---|---|---|
| Engaged bit | `0x801D01F0` | `player+0x10 & 0x80000` set: skip the whole header |
| Menu button | `0x801D0250` | newly-pressed `_DAT_8007B874` vs the mask `_DAT_800846D8` (`0x10`, Triangle), widened by `0x100` (Select) |
| Lock refusal | `0x801D02C0` | `_DAT_1F800394 & 0x08000000`: deny buzz `0x23`, no menu |
| Accept | `0x801D02E8` | cue `0x20`, raise `+0x10 \|= 0x80000`, spawn the menu actor via `FUN_80020DE0(&DAT_8007065C, _DAT_8007C34C)` |

`_DAT_800846D8` decides which button opens the menu and `_DAT_8007B6A8`
whether Save is legal; they are independent.

**Port.** The port splits `game_mode 0x03` into `SceneMode::Field` and
`SceneMode::WorldMap`, so the check names both.
`World::field_menu_open_allowed` is the whole precondition: the mode test
(`scene_mode_takes_menu_open`), the engaged bit (`World::dialogue_owns_input`
and running scripts), an open shop or narration, a warp in progress, the menu
lock, the New Game opening and a battle about to start. A host calls it when
the menu button is pressed (Triangle, or the port's own Start).
`BootSession::open_field_menu` refuses only for the engaged bit, so that
headless drivers can build the session from any mode. Two tests cover it:
`crates/engine-scene-host/tests/world_map_menu_gate.rs` (which modes open the
menu, and that the scene with the Save row is the one whose MAN sets the Save
bit) and `crates/engine-shell/tests/menu_replay.rs` rung 10 (by pad on `map01`
through to a save commit; other tests in the file check that a town greys the
row and that Start does nothing in battle).

## Screen drawing

### Sprite asset sources (Continue → Load screen)

The Continue -> Load screen overlays a `Load` header panel and the SLOT pills
on the dimmed title art.

| Element | Source | Notes |
|---|---|---|
| Title art behind | PROT 0890 title TIM (`0x14228`), VRAM `(512, 256)` 8bpp, CLUT `(0, 491)` | Laid out by the menu overlay's own drawer `FUN_801E0418` ([below](#the-title-strips-behind-the-load-window)). |
| `Load` panel TIM + CLUT | `PROT.DAT[0x018E0]` system-UI sprite sheet, CLUT row 2 | 4bpp 256x192 TIM in the unindexed pre-`init_data` PROT.DAT gap. CLUT block uploads to VRAM `(0, 511)`; row 2 lands at `(32, 511)`. Constants `legaia_ui_formats::title_pak::OVERLAY_SYSTEM_UI_TIM_*`. |
| Panel 9-slice | 14 textured sprites (GP0 `0x64`) composing the 81x29 panel at `(6, 4)` | [Rects below](#pinned-9-slice-tile-rects-system-ui-tim-clut-row-2). |
| Panel interior | 3 gouraud textured quads (GP0 `0x3C`) | Sample the sheet's 32x29 marbled region at `(128, 0)` under a vertical grey gradient `rgb(64,64,64) -> rgb(136,136,136)`: two 32-wide copies + a 17-wide remainder. Constants `OVERLAY_SYSTEM_UI_PANEL_INTERIOR` / `_TOP_RGB` / `_BOT_RGB`. |
| `Load` text | the dialog font | See below. |
| `SLOT 1` pill | PROT 0899 `0x16908`, rect `(33, 97, 45, 15)`, CLUT 7 | |
| `SLOT 2` pill | same TIM, rect `(33, 113, 45, 15)`, CLUT 7 | |
| Hand cursor | system-UI sheet `(152, 64, 16, 16)`, CLUT row 7 (VRAM `(112, 511)`) | One textured sprite at `(114, 100)`. Constants `OVERLAY_SYSTEM_UI_CURSOR` / `_CLUT_ROW` / `OVERLAY_SAVE_CURSOR_RETAIL_DST`. |

The panel TIM is identified by bytes: the 32-byte CLUT at VRAM `(32, 511)` on
the running load screen matches exactly one place in `PROT.DAT`, offset
`0x1934` = CLUT row 2 of the TIM at `0x018E0`. That sheet is the whole in-game
menu atlas (HP / MP panels, money displays, battle chrome, equipment frames).
The capture tools are `scripts/pcsx-redux/autorun_load_screen_dump.lua`,
`extract_vram_from_sstate.py` (finds the `GPU.vram` protobuf field, tag
`0x1A 0x80 0x80 0x40`, in a gunzipped PCSX-Redux state) and `decode_vram.py`.

**`Load` text glyphs.** Four GP0 `0x64` sprites at `(35, 13)`, `(42, 13)`,
`(48, 13)`, `(55, 13)`, each 14x15, sampling tpage 14 (VRAM `(896, 0)`, the
dialog font's upload) with the CLUT at `(208, 510)`. Source UVs `(192,32)`,
`(240,64)`, `(16,64)`, `(64,64)` are `L` / `o` / `a` / `d` under
`x = ((ascii - 0x20) % 16) * 16`, `y = ((ascii - 0x20) / 16) * 16` - retail
uploads the font at a 16x16 cell pitch. CLUT entry 15 is `(206, 206, 206)`.
The per-glyph advances (`+7, +6, +7, +6`) equal `legaia_font::widths[c]` plus the
inter-glyph pad of 1. The glyphs do not come from the menu-glyph atlas at
`PROT.DAT[0x11218]`, which has zero glyph indices at these rects
(`scripts/pcsx-redux/verify_menu_glyph_load_rects.py`).

**Port.** `engine-menus::save_menu_atlas` composes the atlas from the tiles
above (`bake_panel_interior_gradient` bakes the gradient, `band_cursor` the
cursor) and `engine-ui::save_select_chrome_draws_for` /
`save_select_draws_for` draw the panel, pills and title
(`SAVE_SELECT_TITLE_POS`, `SAVE_SELECT_TITLE_COLOR`). The title word is
mode-derived (`Load` / `Save` from `SaveSelectMode`, as retail toggles on
`0x801F0200`).

### Pinned 9-slice tile rects (system-UI TIM CLUT row 2)

Rects are `(u, v, w, h)` in the 256x192 sheet; exported as
`legaia_ui_formats::title_pak::OVERLAY_SYSTEM_UI_PANEL_*`.

| Tile | dst | src |
|---|---|---|
| Top-left corner | (6, 4) | (160, 0, 4, 4) |
| Top-right corner | (83, 4) | (188, 0, 4, 4) |
| Bottom-left corner | (6, 29) | (160, 28, 4, 4) |
| Bottom-right corner | (83, 29) | (188, 28, 4, 4) |
| Top edge x3 | (10, 4) / (34, 4) / (58, 4) | (164, 0, 24, 4) |
| Top edge remainder | (82, 4) | (164, 0, 1, 4) |
| Bottom edge x3 | (10, 29) / (34, 29) / (58, 29) | (164, 28, 24, 4) |
| Bottom edge remainder | (82, 29) | (164, 28, 1, 4) |
| Left edge | (6, 8) | (160, 4, 4, 21) |
| Right edge | (83, 8) | (188, 4, 4, 21) |

The side cell is `4 x 24` (`v 4..28`, between the corners), and a window
stacks it down each side at a 24-row stride with the last tile cut short,
as the top edge strides across. This panel's 21-row interior is that one
short tile; the info panel's 72-row interior is three whole ones
(`load_grid_endgame_card`'s display list: `SPRT 4x24` at `y 140 / 164 /
188`), and so is every pause-menu and shop window side. The port's
`OVERLAY_SYSTEM_UI_PANEL_LEFT` / `_RIGHT` are the whole cell. Stacking 21-row
tiles instead would repeat the side texture every 21 rows and differ from
retail on each side of every tall window.

### Live screen geometry

Read off the GP0 draw list of the running load screen:

- **Slot pills**: 48x16 textured quads at `(136, 96)` / `(136, 112)` sampling
  atlas `(32, 96)` / `(32, 112)`; the tile content starts one texel in, so the
  visible pills sit at `(137, 97)` / `(137, 113)`. While browsing each pill is
  drawn twice semi-transparent over the dimmed art: an additive pass on the
  record's CLUT (tpage `0x2F`), then a subtractive one on CLUT `+2` (`0x4F`).
  Once a port is chosen, only the picked pill is drawn, opaque and at the slide
  position, for either card (`0x801E2284..0x801E24CC`, the tile picked by
  `_DAT_8007B834`). `SLOT 2`'s pill therefore leaves from `SLOT 1`'s row and
  stops at the same quad `(24, 40)` under the Load panel.
- **The 5x3 grid** (`FUN_801E06C0`) is staged off-screen right while browsing
  (cell quads at x = 354..1386, 104 px stagger) and slides left on the
  card-text fade once the card answers
  ([above](#the-card-check-under-now-checking)). In its final position it has
  32x32 cells, row 0 at `(98, 28)`, pitch `(40, 20)`, each row shifted `+4` px
  right. Per cell the renderer interpolates a slide base `0x15A + prev*64 ->
  0x5A` in 12-bit fixed point, adds `col*40 + row*4`, and the cell drawer
  `FUN_801E0FD0` adds a `+8` inset. `prev` is the previous cell's slot (`0` for
  the first): `s5` is reassigned to this cell's slot at `0x801E0768`, after the
  base is formed. The parked cells 0 and 1 are therefore one column apart, and
  the last cell's right edge is at 1386, as captured. The focused cell draws at
  `0x80` modulation, the others at `0x60`; the save-icon faces (tile = cell)
  are 16x16 at cell `+8, +8`; the finger cursor sits at cell quad `+(-10, +4)`.
  Port: `engine-ui::slot_grid_quad_x` / `slot_preview_grid_draws_at`.
- **Dimmed title art** (`FUN_801E02A4`): two `0x64` sprites split at x = 192
  across texture pages 8 / 9, RGB = a brightness byte. The caller computes a
  per-frame ramp clamped to `0..=0xFF` and passes it to both this and
  `FUN_801E0418`, so the dimming is a fade done as RGB modulation. Port
  `backdrop_dim_sprites`.
- **The ramp** (`0x801E01D0..0x801E026C`): drawn only while `_DAT_8007BB00`
  is set and alpha channel B `0x801EF194` is short of `0x1000`, at
  `clamp(countdown, 0, 16) * 8 * (0x1000 - preroll / 2 - B) / 0x1000`,
  rounded toward zero and clamped to a byte, with the countdown
  `0x801EF16C` and the pre-roll `0x801EF120`. It is `0x80` with both at rest
  and falls to black as B ramps up on a confirmed slot. The tick model has it
  as `TitleTickState::backdrop_shade` (`TitleTickEffect::Backdrop`),
  which `title_menu` compares with both drawers' `a0`. Both play hosts draw
  the backdrop at this ramp (`ContinueScreen::title_backdrop_shade`): the
  Load window's mode `0x18` runs the pre-roll up `0x80` a frame, so the art
  dims from `0x80` to its rest level `0x40` over 32 frames (the
  `save_select_idle` state holds pre-roll `0x1000`, B `0`), and a confirmed
  slot runs B up `0x100` a frame, black after 16.
- **Sprite records** (`FUN_801E3FF0`): stamps one record of the table at
  `0x801E5048` as a `0x2C` quad at a pen with an RGB word. Port
  `save_ui_record_quad`.
- **Info panel** footprint `(8, 136, 300, 80)` =
  `FUN_801E36C4(160, 138, 0x11C, 0x40)`. The `LV` / `HP` / `MP` markers are
  16x10 label sprites from the system-UI sheet, not font glyphs.

<a id="the-title-strips-behind-the-load-window"></a>

### Title strips

When the Load window is opened from the title, the menu overlay redraws the
title's text itself. `FUN_801DD35C` calls `FUN_801E0418(b)` at `0x801E0260`
and then `FUN_801E02A4(b)` with the same brightness byte, only while
`_DAT_8007BB00` is set. `FUN_801E0418` makes five
`FUN_801E2EE4(2, 0xA0, y, record, b', 0x1000)` calls, each drawing one record
of the sprite-descriptor table at `0x801E50A8` (PROT 0899 file `0x16890`,
20-byte stride) as a gouraud textured quad (`0x3C`) centred on `(0xA0, y)`:

| Row | Centre y | Record | Texel rect `(u, v, w, h)` | Strip |
|---|---|---|---|---|
| 1 | `0x50` | 0 | `(0, 0, 254, 148)` | wordmark |
| 2 | `0xA0` | 3 | `(0, 224, 64, 16)` | NEW GAME |
| 3 | `0xAE` | 4 | `(64, 224, 64, 16)` | CONTINUE |
| 4 | `0xBE` | 2 | `(0, 192, 254, 16)` | TM line |
| 5 | `0xCC` | 5 | `(0, 208, 254, 16)` | copyright line |

Record 1, `(0, 176, 254, 16)`, is PRESS START BUTTON; this routine does not
draw it. The row the title cursor `_DAT_8007B820` is not on gets `b >> 1`; the
vertex colour is `(0xFF * b') >> 8`. The function also computes a triangle-wave
pulse that nothing uses.

All six records read tpage `0x0098` and CLUT `0x7AC0`: the 8bpp page at VRAM
`(512, 256)` with its palette at `(0, 491)`, the place where the title TIM
(PROT 0890 at `0x14228`, `legaia_ui_formats::title_pak`) uploads. In the
`save_select_idle` state the page and the CLUT row are byte-equal to that TIM,
and both catalogued states on this screen (`title_menu_idle`,
`save_select_idle`) hold `_DAT_8007B820 = 1` and `_DAT_8007BB00 = 1`. The
strips are therefore the title's own, on the title's texture page.

The live title card has the same rows. The `title_attract` and
`title_menu_idle` frames (title sub-mode `0x10`) show the strips at this
routine's centres, the same rows as `save_select_idle` behind the Load window.
(Placing each band at the TIM's own offset from the wordmark's `(33, 6)` would
put NEW GAME / CONTINUE 5 px and the TM and copyright lines 16 px too low.) The
card and the backdrop therefore share one layout and differ only in brightness.
Port: `TitleBandState::backdrop`, drawn by both hosts through
`title_band_sprites`, composed by `engine-ui::title_strip_rows` /
`title_strip_sprites`; CONTINUE is the bright row. For the title card,
`title_band_sprites` places the rows and legal lines from the same
`title_strip_rows`.

<a id="the-card-screens-kanji-page-is-never-sampled"></a>

### Unused kanji page

Mode-22 `CARD INIT` uploads PROT 0892, a JIS X 0208 level-1 kanji font, to
VRAM `(320..447, 256..511)` ([`data-field.md`](../formats/data-field.md)).
Nothing draws from it in the USA build. The page is loaded but not used, and
the screen's text comes from the dialog font.

A primitive that used the page would have one of the eight bit-plane CBAs
`0x76C0 + plane * 0x40` (CLUT rows 475..482). No image on the disc builds any
of them, and a cold-boot capture shows the same at run time: going from the
title into this screen (sub-mode `0x10`'s CONTINUE row fades through `0x18`
into `0x14`) and sweeping main RAM for a textured primitive with each CBA over
about 2000 vsyncs finds no packet for seven planes and none in the primitive
pool. The only constant matches for plane 1 (`0x7700`) are five fixed addresses
at 8-byte spacing with constant coordinates, which is a static table and not a
draw list. Instrument: `scripts/pcsx-redux/autorun_boot_warning_screen.lua`,
which sweeps the publisher-logo CLUTs in the same pass as a positive control.

### Slide-in UI primitive (`FUN_801E1C1C`)

`FUN_801E1C1C(mode, anim_t, start_x, start_y, target_x, target_y)` inlines a
12-bit fixed-point lerp and then draws the mode's content at the result
(`ghidra/scripts/funcs/overlay_save_ui_select_801e1c1c.txt`):

```c
iVar10 = (param_5 - param_3) * param_2;       // (target_x - start_x) * t
if (iVar10 < 0) iVar10 += 0xfff;               // round toward zero
param_3 = param_3 + (iVar10 >> 0xc);           // same for y
```

`anim_t` runs `0..=0x1000`. Each element has its own timer, which the
dispatcher steps by `DAT_1f800393 * 0x100` per tick and clamps (subtracting to
slide out):

| Mode | Timer | Element | Start -> target |
|---|---|---|---|
| `0` | `DAT_801ef160` | "Now checking. Do not remove MEMORY CARD" | `(416, 112) -> (160, 112)` |
| `1` | constant `0` | Static header tab (Load / Save) | held at `(48, 6)` |
| `2` | `DAT_801ef194` | Header tab + picked-port pill composite | `(160, 96) -> (48, 40)`, with a `-24` x post-shift |
| `3` | `DAT_801ef1a4` | Confirm dialog | `(160, 344) -> (160, 88)` |
| `4` | `_DAT_801f01cc` | Transfer panel (drawn at fixed `y = 0x50`) | `(576, 112) -> (160, 112)` |

In the port, where the widescreen UI layout places this screen, the pieces that
come in from the right (modes `0` and `4`, and the block grid) start further
out by the extra width beside the stage (`SaveSelectOverlayView::side`), so
they slide in from the frame's edge and stop where the table says. With the
layout on *Original* that distance is `0`.

`DAT_1f800393` is the adaptive frame-skip factor - the vsyncs the current tick
spans. The frame-flip path rewrites it from the measured frame cost (`1`
baseline, `2` past `0xF0`, `3` past `0x1FE`, `4` past `0x2D0`), clamped up to
the per-mode floor `_DAT_8007B9D8` (`ghidra/scripts/funcs/80016b6c.txt`);
field scenes run at `2`, the overworld at `3`. Scaling by it keeps the slide's
real-time speed constant.

Port: `save_select::interpolate_anim` is the lerp and
`SaveSelectSession::slide_anim_t()` the timer for modes 0 and 2, for which the
port uses one timer. The pill composite interpolates `(136, 96) -> (24, 40)`
(mode 2 with the `-24` shift applied to the start) for either card. At rest
retail draws each pill twice, subtracting its silhouette and adding its texels,
both at the pre-roll's grey. At full grey the result is the plain pill, and
while the grey ramps the title shows through. The port draws one quad whose
coverage rises twice as fast as its brightness.
`save_slide::the_card_pills_slide_where_the_port_draws_them` compares the pill
quads with retail's packets; `now_checking_{panel,text}_draws_for` take the
mode-0 `x` offset and `confirm_dialog_{panel,text}_draws_for` the mode-3 `y`
offset.

### Messagebox panel geometry (`FUN_801E36C4`)

Every save-UI panel rect goes through one drawer:

```c
void FUN_801E36C4(int center_x, int y, int w, int h) {
  if (y < 0xf1) {                       // off-stage panels are skipped
    func_0x80034b6c(0x44);              // box style
    func_0x8002c69c((center_x - w / 2) + -2, y + 6, w, h);
  }
}
```

`x` is a **centre**, and the box emitter `FUN_8002C69C` inflates the rect by
8 px on every side (as it does for the dialog reading box), so:

```
footprint = (center_x - w/2 - 10,  y - 2,  w + 16,  h + 16)
```

Checked against the GP0 draw list: the header tab `(48, 6, 65, 13)` gives
`(6, 4, 81, 29)`, the Load panel's 14-sprite composition, and the parked "Now
checking" dialog `(160, 97, 169, 26)` gives `(66, 95, 185, 42)`. Measure from
the draw list. In a framebuffer scan the outermost ring of the border looks
like background, so the result is 1 px short on every side.

The port places every messagebox and centred line of `engine-ui::title_save::now_checking`
through the two routines' ports, `engine-title`'s `exec_centered_bar` and
`exec_centered_text`, over a `PrimHost` that records the box and pen they
queue. They include the `y >= 0xF1` test, which matters on one screen. The
confirm dialog slides up from `y = 344`, and while a box's own `y` is still at
or past `0xF1` retail draws nothing for it. A footprint computed without the
test (`y - 2 = 239`) would put a row of border on the stage's last line.

`FUN_801E3EE0` returns `(n + 1) / 2`, where `n` is `FUN_8003CA38`'s byte length
of the label itself: `a0` still holds the label at the `jal` (`0x801E3F0C`),
although the decompiled C does not show the argument. That return times 13 is
the width of the box the card result and damaged-data messages sit in.

#### Confirm dialog panels (mode 3)

The prompt is **two** panels plus stacked options, at slide y `param_4`:

| Element | Retail call | Parked rect (`y = 88`) |
|---|---|---|
| Prompt bar | `FUN_801E36C4(160, y, 284, 13)` | `(8, 86, 300, 29)` |
| Prompt text | `FUN_801E3EE0(msg, 160 + 0x1a, y)` | centred x = 186, glyph top y = 95 |
| `Yes` row | `FUN_801E3EE0(.., 160 + 4, y + 0x20)` | centred x = 164, glyph top y = 127 |
| `No` row | `FUN_801E3EE0(.., 160 + 4, y + 0x30)` | centred x = 164, glyph top y = 143 |
| Options box | `FUN_801E36C4(160, y + 0x20, 42, 26)` | `(129, 118, 58, 42)` |
| Row cursor | `func_0x8002c488(160 - 0x1a, y + ((_DAT_801f01fc + 1) & 1) * 0x10 + 0x24, 0x4e)` | x = 134, y = 124 (Yes) / 140 (No) |

The `No.NN` badge is at the left end of the prompt bar, so the message is
shifted right by `+0x1a`. The message itself opens with four spaces: mode 3
copies the blank template at `0x801CF4F8` into its line (`0x801E24FC..
0x801E2508`) and appends the question with BIOS `A(0x15)` `strcat`
(`0x80056728`), and the `No` row's string has two trailing blanks.
`FUN_801E3EE0` centres a line on its whole measured width (`FUN_80035F04`) and
draws nothing for a line at `y >= 0xF1`, so the question's first glyph is two
space widths right of centre and `No` one space width left. Port:
`engine-ui::confirm_dialog_text_draws_for` centres the padded lines, and the
confirm test in `save_slide` runs the retail drawer and its width measurement.
The rects are measured from a framebuffer with the prompt parked
(`scripts/pcsx-redux/autorun_confirm_dialog_dump.lua`, `scan_panel_rects.py`).
Two things to know when capturing it:

- The mode-3 timer `DAT_801ef1a4` is uninitialised until the confirm first
  runs, so polling it reads stale bytes `>= 0x1000`. Trigger on a breakpoint
  at `FUN_801E1C1C` with `a0 == 3`.
- `takeScreenShot` returns the displayed buffer, which lags the draw; the
  first parked vsync yields a last-slide-step frame one 16 px step low. Settle
  a dozen vsyncs first.

### Bottom info panel renderer (`FUN_801E08D8`)

`FUN_801E08D8(slot_index, view_mode)` draws the focused block's panel: location
name, play time and per-character stats
(`ghidra/scripts/funcs/overlay_save_ui_select_801e08d8.txt`). The grid wrapper
`FUN_801E06C0` calls it once per frame.

**Slide.** The panel has its own vertical slide on `DAT_801ef1a0`, because one
`panel_y` feeds 15+ emit calls:

```c
iVar4 = DAT_801ef1a0 * -0x100;
if (iVar4 < 0) iVar4 += 0xfff;
iVar4 >>= 0xc;
local_34 = iVar4 + 0x18a;   // panel chrome top-y
```

`local_34` runs from 394 (off-screen) at `t = 0` to 138 (parked) at
`t = 0x1000`. The timer is the card-text fade, which starts when the card
answers ([card check](#the-card-check-under-now-checking)).

**View modes.**

| Mode | Content |
|---|---|
| `1` | Slot preview (location, time, per-character rows). |
| `2` | "Not a Legend of Legaia save." |
| `3` | "Able to save." (Save) / "No data" (Load), on the op flag `0x801F0200`. |
| `4` | "Return" (`0x801CF384`). Unreachable; see below. |
| `100` | Blank - forced when `DAT_801ef160 != 0` or `_DAT_801f0204 - 0xC < 2`. |

Modes `2` / `3` / `4` draw one centred line through `FUN_801E3EE0(caption,
0xA0, local_34 + 0x18)`. `FUN_801E3EE0(text, x, y)` measures the string and
calls the raw emitter with `x - width/2` at `y + 7`; every other element on the
panel calls the raw emitter directly.

<a id="which-mode-a-slot-gets-fun_801e3f74"></a>

#### Slot modes (`FUN_801E3F74`)

| Test, in order | Mode |
|---|---|
| `slot == 0xF` | `4` |
| `0x801F2A68[slot] == 0` | `2` - not read off the card yet |
| `0x801F2A48[slot] == 1` | `1` - a readable Legaia save |
| `0x801F2A48[slot] == 0` | `2` - occupied by something the game cannot read |
| otherwise (class `>= 2`) | `3` - a free block |

`0x801F2A68` is a **scanned flag** (written `1` per slot as the read walks the
directory, all sixteen on completion); `0x801F2A48` is the **class byte**.

The mode-`4` case is never reached, because there is no sixteenth cell. The
selector's only caller is `FUN_801E06C0`, called as
`FUN_801E06C0(state[+0x1F4], state[+0x1F8])` (`0x801DFD88`) and forming the
cell as `col + row*5` (`0x801E06D0`). The tick's stepper wraps `col` into
`0..=4` (`slti v0,v0,0x5` at `0x801E017C` / `0x801E0190`) and `row` to `0..=2`
(`slti v0,v0,0x3` at `0x801E01B0` / `0x801E01C0`), so the highest cell is 14.
The linear seed both are re-derived from on entry (`_DAT_8007B7CC`, divided by
5 at `0x801DD918..0x801DD964`) is written at one place on the disc, `sw
s2,-0x4834(v0)` at `0x801DED2C`, which stores the same `col + row*5`. The
`0xB7CC` displacement has three references across the extracted images, all in
this routine.

#### The card notices

When the block scan finds no usable save, the screen shows a notice and the
grid takes no input (`FUN_801DD35C`). The notice is drawn over the grid, whose
cells are all dim and without the hand while it is shown
(`0x801E0798..0x801E07C4`), and the info panel under it is empty. When no card
answers, the check ends with a third notice, without a grid or panel behind it:

| Sub-mode | When | Line | `y` |
|---|---|---|---|
| `0x0C` (`0x801DE680`) | a Load off a card with no Legend of Legaia save | "No Legend of Legaia data on this MEMORY CARD" | `0x6A` |
| `0x0D` (`0x801DE728`) | a Save onto a card with no save of the game's and no free block | "Not enough free blocks on MEMORY CARD" | `0x64` |
| `0x08` (`0x801DE4A4`) | no card answers, in either direction | "No MEMORY CARD inserted" | `0x6A` |

The line is centred at `x = 0xA0` in a box 13 pixels per two bytes wide, as the
commit's result line is. A face button, `L1` or `L2` (mask `0xF5` on the packed
edge word) queues the confirm cue `0x20` and goes to sub-mode `0x14`, the card
ports. The frame that reads the press still draws the box. Under `0x08`,
inserting a card starts the check again (sub-mode `0x07`). An unformatted card
has its own lines (`0x0A`, `0x0F`); neither host of the port mounts one. Port:
`save_screen::CardNotice` and `SaveScreenFlow::card_notice`,
`SaveSelectSession::set_card_missing`.

Port of the caption selector: `save_select::{SlotContent, SlotInfoMode}` +
`engine-ui::slot_info_caption_draws_for`; `SlotInfoMode::for_grid_cell` is the
whole selector, and both hosts use it. Mode `100` corresponds to a phase in
which the port draws no panel. `save_screen`'s
`grid_cursor_never_reaches_the_return_cell` test asserts the cell bound.

#### Mode 1 layout

Read off the disassembly (`0x801E09CC..0x801E0E5C`) and checked against
retail framebuffers of the parked panel. The title row sits at
`y = local_34 + 4` (142 when parked) unless noted:

| Element | Call | x | y |
|---|---|---|---|
| `No.` / numeral badge | `FUN_801E3FF0` records 3 / 2, numeral `u = slot << 4` | 8 / 30 | `local_34 - 8` |
| "Old Filename" (`0x801CF330`) | only when the card filename matches the [second prefix](#file-names-by-release) (`BISCPS-10059PRO-`) | 48 | `local_34` |
| Location (summary `+0x00`) | `FUN_80036888`, after the validity test below | 48 | `local_34 + 4` |
| `Time ` (`0x801CF340`) | `FUN_80036888` | 208 | `local_34 + 4` |
| Hours / minutes / seconds | `FUN_80034E4C(v, 2, x, y)`, two zero-padded 8x12 cells each | 236 / 260 / 284 | `local_34 + 4` |
| Colons (`0x801CF348`) | `FUN_80036888(":")` | 252 / 276 | `local_34 + 4` |

The clock word is **60 Hz frames**, not seconds: the three reciprocal
multiplies split it into `f / 216000`, `f / 3600 - 60h` and
`f / 60 - 60 * (f / 3600)`. An hour count of 100 or more prints
`99:59:59` (`slti v0,a2,0x64` at `0x801E0B38`).

**The location test.** The panel copies `0x24` bytes of the location to the
stack and rejects the string when it is 33 bytes or longer or has any byte
outside `0x20..0xB0` (`0x801E0A2C..0x801E0A78`). A rejected block prints only
its badge: no location, time, or party rows.

Per-character columns iterate `i = 0..slot_buf[+0x28]`, column base
`16 + i * 96` (16 / 112 / 208), row base `s3 = local_34 + 20` (158 when
parked):

| Element | Call | x from column base | y |
|---|---|---|---|
| Face, 16x16 | record 0 with `u = id << 4`, CLUT `0x40 + id` | `+0` | `s3 - 4` |
| Name | `FUN_80036888(name, 0, 0, x + 0x18, s3)` | `+24` | `s3` |
| `LV` marker / level | `FUN_8002C488(x, y, 0xA)` / `FUN_80034B78(lv, 2, x + 0x20, y)` | `+0` / `+32` | `s3 + 13` |
| `HP` marker / current / `/` / max | `0x3F` / `(cur, 4, x + 0x10)` / glyph 6 / `(max, 4, x + 0x3D)` | `+0` / `+16` / `+49` / `+61` | `s3 + 26` |
| `MP` marker / current / `/` / max | `0x40` / `(cur, 3, x + 0x18)` / glyph 6 / `(max, 3, x + 0x45)` | `+0` / `+24` / `+49` / `+69` | `s3 + 39` |

The `/` is `FUN_8003C1F8` glyph 6, the glyph page's 8x12 cell at
`(0x80, 0xD0)` (a `SPRT` at the pen, CLUT `0x7F8D`), not the battle strip's
8x16 sheet slash, whose outline extends one texel to the right at each step of
the stroke. The port draws it from the font's glyph page, with the panel's
text.

Every number is the HUD's 8x12 numeral cell (`FUN_80034B78`, texel row
`0xD0`), filled from the right of a fixed field: the level in 2 cells, HP in
4, MP in 3. The face is the **save-icon sheet's** tile for the member's party
id ([`save-icon.md`](../formats/save-icon.md)).

**Readout tiers.** `_DAT_8007B454` selects the numeral CLUT (`0x7F86 + tier`,
row 510). Per stat pair it is set to `7`, to `6` when `cur <= max / 2`, and to
`9` when `cur <= max / 4`, the halves and quarters rounding toward zero on the
signed halfwords (`0x801E0CF0..0x801E0D50` for HP, `0x801E0D78..0x801E0DD8` for
MP). Both numbers of the pair take the tier; the tier is reset to `7` before
the two `/` glyphs. On screen `7` is the normal grey-white, `6` gold and `9`
orange. There is no separate K.O. colour: `0 / 339` is orange.

**Per-slot data buffer**, slot N at `0x801EF1B8 + N * 0x100`. It is a
verbatim copy of the save block's `0x200..0x300` (byte-equal on every block
of a captured card), so the panel prints the **save summary** that the composer
`FUN_801E1934` wrote at save time. It does not read the character records:

| Offset | SC offset | Type | Field |
|---|---|---|---|
| `+0x00` | `0x200` | char[0x24] | Location (the scene banner name), NUL-padded |
| `+0x24` | `0x224` | u32 | Play clock, 60 Hz frames |
| `+0x28` | `0x228` | u8 | Party member count |
| `+0x29` | `0x229` | u8 | Constant `1` |
| `+0x2A` | `0x22A` | u8 | Save number |
| `+0x2C+i` | `0x22C` | u8 | Party id (0 = Vahn, 1 = Noa, 2 = Gala) |
| `+0x30+i` | `0x230` | u8 | Level |
| `+0x34+2i` | `0x234` | s16 | MP max (record `+0x108`) |
| `+0x3C+2i` | `0x23C` | s16 | HP max (record `+0x104`) |
| `+0x44+2i` | `0x244` | s16 | MP current (record `+0x10A`) |
| `+0x4C+2i` | `0x24C` | s16 | HP current (record `+0x106`) |
| `+0x54+0xC*i` | `0x254` | char[0xC] | Name |

The filename the "Old Filename" test reads is not in this buffer: it is the
directory walk's per-slot record at `0x801F2A88 + slot * 0x40`.

**Grid cells.** The cell drawer `FUN_801E0FD0` takes the same class byte as
the panel. A Legaia save draws record 0 with `u = cell << 4` and CLUT
`0x40 + cell` (`0x801E10BC`) - the save-icon tile of the cell's own save
number, so the fifteen cells show fifteen faces - inside record 1, the
empty-cell frame. An unreadable block draws record 5, the frame lettered
`USED`; a free block record 1 alone. Records 1 and 5 are 32x32 cells of the
save-menu sheet at `(0, 96)` / `(80, 96)` through sub-palette 6.

A cell stands for a save number and not for a card block. The directory walk
sets the class of the slot named by a filename's two digits, and ignores the
block in which the BIOS put the file. A retail capture of a card holding
`BASCUS-94254PRO-05` in block 14 shows that save in cell 5, with `No. 6` on its
info panel.

**"Able to save."** (mode 3 on a Save, `0x801E0EB8..0x801E0F54`) has the save
number's face (record 0, tile = slot) at `(0x58, local_34 + 0x1C)` inside the
empty frame at `(0x50, local_34 + 0x14)`, and the block badge. "No data" and
"Not a Legend of Legaia save." are the caption alone.

**The panel's fill.** `FUN_801E36C4` draws through the box emitter
`FUN_8002C69C`, whose interior is the class-0 marble tiled in 32-texel bands
under a grey ramp from `0x40` to `0x88` over the box's height - the pause
windows' fill. A 29-row box (the header tab) is one band.

**Port.** `SaveSelectSession::info_panel_slide_anim_t()` is that timer. It
stays at 0 while Browsing / Done and until the card answers, rises under the
"Now checking" dialog after that ([above](#the-card-check-under-now-checking)),
and keeps rising through SlotPreview / Confirm, between
`save_select::INFO_PANEL_OFFSCREEN_Y = 394` and `INFO_PANEL_PARKED_Y = 138`.
`engine-ui::slot_info_panel_draws_for` (the sprite half: chrome, badge, faces,
labels, numerals, `/`) and `slot_info_panel_text_draws_for` (location, `Time`,
colons, names) take a `panel_y_offset`, which both hosts get from
`SaveScreenFlow::overlay_model` and pass to `save_select_overlay_draws`; the
per-element constants (`SLOT_INFO_*`) are relative to the panel's y, and the
tier rule is `slot_info_readout_tier`. The rows come from
`legaia_save::card::read_retail_save_summary` through
`engine-menus::save_select::apply_retail_summary` (a block composed with no
summary gets one derived from its own fields first); the grid and both hosts'
Load and Save address a card by save number through
`MountedCard::block_of_save_number` and `card_write::write_save_into_cell` (a
new save goes to the lowest free block). `slot_info_caption_sprites_for` draws
the "Able to save." picture.

## Debug character-parameter editor (`FUN_801D6E18`)

Sub-screen `0x02`, which the sentinel entry-context value `1` opens
(`overlay_save_ui_801d6e18.txt`). It is a developer tool, not part of the save
flow: it steps each field freely and always clamps the stats. It uses
`DAT_801E46AC` and `DAT_801E46C4` like every other sub-screen, but is otherwise
unrelated to them.

Phases on `DAT_801E46AC`: 0 init, 1 active, 2 suspend. The row cursor
`_DAT_8007BB88` runs `0..=0xB` with wrap on Up (`0x1000`) / Down (`0x4000`) of
`_DAT_8007BB84`. Left / Right (mask `0xA000`, sign from `0x8000`) step the
hovered field by 1, scaled x8 when `_DAT_8007B850 & 8` and x8 again (x64) when
`& 2`. Row 0 selects the character (`0..3`, wrap). Row `0xB` adds `step*0x10`
to the XP word. Confirm on row 10 (`_DAT_8007B874 & _DAT_800846D0`) zeroes the
`0x10`-byte span from record `+0x185` with SFX `0x25`. The stores, as record offsets:

| Store site | Record offset | Field |
|---|---|---|
| `0x801D7238` | `+0x000` | cumulative XP |
| `0x801D705C` | `+0x11C` | HP max |
| `0x801D7098` | `+0x11E` | MP max |
| `0x801D7200` | `+0x122` | AGL |
| `0x801D70D4` | `+0x124` | ATK |
| `0x801D7110` | `+0x126` | UDF |
| `0x801D714C` | `+0x128` | LDF |
| `0x801D7188` | `+0x12A` | SPD |
| `0x801D71C4` | `+0x12C` | INT |
| `0x801D7020` | `+0x130` | level ([save-record](../formats/save-record.md)) |
| `0x801D72A4` / `0x801D72D8` | `+0x185` / `+0x186` | skill roster count + first id |

Every tick a trailing pass clamps all four records (`0x801D72F4..0x801D7518`):
first a sanity stage (level outside `1..0xC7`, or a stat halfword outside
`1..0x4E1F`, resets to `1`), then per-field ceilings - max HP `9999`, max MP
`999`, max AP (`+0x120`) `100`, the six battle stats `999`, level `99`. These
are the game's own stat caps.

Port: the input and clamp halves are `engine-menus::debug_char_editor`
(`0x801D6EC0..0x801D7240` and the clamp pass), driven by the `PLAYER_PARAM`
page of `engine-menus::dev_menu_host`, which the native window opens only with
`LEGAIA_DEV_MENU` set. Retail's own renderer half (`0x801D7524` onward,
roughly two thirds of the function's 890 instructions) is not ported; the dev
menu draws its own list.

## Sub-screen `0x15` - the per-character list screen (`FUN_801DA2A0`)

One routine runs **three** per-character lists, selected by the step counter
(`ghidra/scripts/funcs/overlay_save_ui_801da2a0.txt`). Every field it touches
is live pause-menu data. The sources, at `0x801DA538..0x801DA64C`
(displacements in the disassembly are from `0x80084140`; record offsets below
are `0x5C8` lower):

| Step | Row count | Record field |
|---|---|---|
| `2` / `5` | population count of a 64-bit field | `+0x0F4`, the [accessory-passive](../formats/accessory-passive-table.md) ability bitfield |
| `3` / `6` | learned-spell count, Ra-Seru gated | `+0x13C`, gated on `+0x196 + raseru_slot` |
| `4` / `7` | one byte | `+0x185` |
| anything else | `0` | - |

The Ra-Seru condition is the same as in the Magic caster picker: with no
Ra-Seru equipped the spell list is empty.

<a id="which-screen-raises-it-and-which-of-the-three-lists-it-can-reach"></a>

### Callers and lists

The only site in PROT 0899 that writes `0x15` into `DAT_801E46A4` is
`0x801D6C4C`, in the root picker's row-3 arm, so this is the screen behind the
pause menu's **Status** row. (Window `0x15` is a different id space: it is the
Equip screen's party window, opened by script `0x801E4DA0` at `0x801D9ACC`.)
Driving it confirms the frame is the Status page - character column,
derived-stat grid, equipment list, Experience / Next Level, and a `Condition`
page selector that is the second cursor's column
(`scripts/pcsx-redux/autorun_record_screen_capture.lua`).

The character picker's confirm arm at `0x801DA3C8..0x801DA448` folds the
second cursor (`DAT_801E46C0 & 0xFFF`, two columns of four that Left / Right
wrap as `{0,1,2,3}` and `{5,6,7,8}`) by subtracting `5` from anything `>= 6`,
then dispatches:

| Folded cursor | Action |
|---|---|
| `0`, `5` | hop the cursor to the other column |
| `1` | buzz `0x23` |
| `2` | write step `3` (spell list) |
| `3` | write step `4` (the `+0x185` list) |

No code writes step `2`. The stores into `DAT_801E46AC` inside
`0x801DA2A0..0x801DA9F4` are the constants `1` (empty-list reject), `3` and
`4`, plus the settle's `step + 3`. The abilities list is therefore in the code
but cannot be opened in the shipped game.

The code at `0x801DA650..0x801DA6D0` then works as follows:

- An empty list is rejected first. The `len == 0` test runs before the step
  test, so an empty list buzzes `0x23` and drops back to the character
  picker on the frame the screen opens.
- The opening step then advances by three. `step < 5` adds `3`, turning the
  opening steps `2` / `3` / `4` into the running steps `5` / `6` / `7`.
- The row picker stops at the ends of the list. It calls
  [`FUN_801D688C`](#fun_801d688c---shared-list-cursor-navigator) with mode `0`,
  the only call in this overlay that uses the mode with a real row count.

Confirming two rows **swaps** them across three parallel per-character arrays
(`0x801DA768..0x801DA844`): the id byte at `+0x13D`, its companion byte at
`+0x161` and the word at `+0x008`. The exchange takes two presses and uses the
second cursor word. A confirm with bit `0x1000` set selects the hovered row
(and clears the bit), and the next confirm swaps the selected row with the
hovered one and sets the bit again. Cancel with a row selected drops the
selection; a cancel with nothing selected returns to the character picker. Only
the spell list's running step can swap; the other two play a sound and return.

<a id="the-page-in-the-port"></a>

### Implementation in the port

`engine-menus::save_subscreen::{sub15_list_source, sub15_list_len, sub15_frame,
sub15_swap_rows}` has the record arithmetic, and
`engine-menus::list_order::ListOrderSession` is the page: the row picker, the
seven-row window with retail's Left / Right page arithmetic, and the two-press
exchange. Both hosts reach it by confirming on the Magic or Moves page of the
pause menu's Status screen
([field-menu](field-menu.md#status-main-panel-fun_801d33d8)) and draw it at
that page's own positions. Closing it runs
`engine-menu-runtime::field_menu_dispatch::apply_list_order_outcome`, which
counts the rows again and applies the exchanges to the character's bytes. A
cancelled visit therefore changes nothing, and an exchange that names a row the
record no longer has is dropped.

The rows are the shown character's list in record order. The second cursor's
other column has no effect on what the port draws.

<a id="what-a-reopened-status-screen-keeps"></a>

### State kept by the Status screen

When the Status screen is opened again, it shows the same **member** but not
the same **page**. Closing it writes sub-screen `0x01`, and the driver zeroes
the step on the change, so the root picker runs its phase 0 on the way back:
that phase writes `0x1000` over the page word `DAT_801E46C0` (`0x801D6B6C`),
and Status step 0 masks it to page `0` (`0x801DA34C..0x801DA35C`) - every visit
opens on Condition. The party cursor `DAT_801E46C4` has no such reset between
screens: Status step 0 stores it back masked (`0x801DA2DC`, `0x801DA338`) and
the Equip character picker only masks it (`FUN_801D98F0`), so each opens on the
member the other last left the cursor on. Only the driver's state 0 zeroes it
(`0x801DC8FC`), once per pause-menu open.

The Items and Magic target pickers use the same word. The Items
single-target picker (`FUN_801D8308`, sub-screen `0x0A`) and the all-party
confirm (`FUN_801D7FF8`) only mask it in step 0, so a heal opens on the member
the last picker left; the Magic group and single-target screens overwrite it
in step 0 (`0x2000` at `0x801D9300`, `0` at `0x801D9610`), and the single
picker then writes it. The Magic caster picker runs on its own cursor
`DAT_801E46C8`, which the root's row-1 arm stages from the shared one.

In the port that cursor is `World::menu.party_cursor`: the session's menu open
zeroes it, `FieldMenuSubsession::build` opens Status
(`StatusScreenSession::with_cursor`), the Equip picker, the Items target picker
(`PauseItemsSession::with_party_cursor`) and the Magic caster picker
(`SpellMenuSession::with_caster_cursor`) on it, and `tick_open_subsession`
writes back each picker's position. `field_menu::party_cursor_on_entry` is the
per-screen step-0 rule. The retail-exec tests
`list_order::a_reopened_status_screen_keeps_the_member_and_not_the_page` and
`list_order::each_party_screen_opens_on_the_shared_cursor_retail_leaves` run
the root picker's phase 0 and every party screen's step 0 against the port.

## See also

[Save record](../formats/save-record.md) ·
[Save icon](../formats/save-icon.md) ·
[Field menu](field-menu.md) ·
[Shop UI](shop.md) ·
[Inn](inn.md) ·
[Inventory](inventory.md)

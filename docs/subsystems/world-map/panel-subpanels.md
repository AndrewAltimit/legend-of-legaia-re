# World map: sub-panels and light pools

Part of [the world map subsystem](../world-map.md): the equipment rows inside a panel, the
hand-off to the save screen, the dev menu's value editors, the light drawn by field scripts, and
routines whose addresses look like world-map code and are not.

<a id="the-per-entry-equipment-sub-panel"></a>

## Equipment sub-panel

One developer list shows each party member's attack and defence values. `FUN_801F16C0`, the
stacked per-entry label list, publishes each entry's code byte to `DAT_8007B469` and then calls
`FUN_801E5B4C` for that entry, advancing the pen `0x0D` before and `0x2A` after. The `jal` at
`0x801F1778` is `FUN_801E5B4C`'s only reference on the disc. The pause menu's equip preview is
separate and has its own aggregator.

The code byte is a **character index**: the sub-draw multiplies it by `0x414` against the save
block at `0x80084140` and reads that character's five equip slots at `+0x75E`. The list is
therefore the party roster, and each row's panel is that member's equipment stats.

It draws three rows. The aggregation sums all five bonus bytes of the stride-8
equipment table, but only accumulators `1`, `2`, `3` - ATK, UDF, LDF per
[`equipment-table.md`](../../formats/equipment-table.md) - are painted, each
added to the character's base stat at `+0x6DA` / `+0x6DC` / `+0x6DE` (record
`+0x112` / `+0x114` / `+0x116`). INT and SPD are summed and discarded.

| Column | Offset from the pen | Emitter |
|---|---|---|
| Stat label | `x + 0x08` | `FUN_80036888`, pointer from `0x801F29CC + row*4` |
| Current total | `x + 0x38` | `FUN_80034B78`, 3 digits |
| Delta arrow | `x + 0x50` | `FUN_8003C1F8`, only when the totals differ |
| Candidate total | `x + 0x58` | `FUN_80034B78`, 3 digits |

Rows step `0x0E`, or `0x0D` while the op-`0x49` descriptor cell
`_DAT_8007B450` is set; the third row does not step.

- **Ink.** `_DAT_8007B454` is set to `7` before each label. The up-arrow arm stores `1` and the
  down-arrow arm `6` *after* drawing the glyph, so the ink an arrow selects colours the
  **candidate column beside it**.
- **Candidate.** `_DAT_8007BB9C` selects it: `0x1000` / `0x6000` / `0x9000` index the inventory
  list at `0x80084140 + 0x1818` with the shared cursor, `0x3000` uses the cursor as the item id,
  `0x4000` with cursor `1` compares against an empty loadout, and anything else draws the three
  rows with no candidate column.
- **Item kind.** Kind `1` runs the equippability mask and trial-equips into the slot
  `(slot_bits & 0x60) >> 5` resolves; a mask miss replaces the panel with one line at
  `(x + 0x0C, y + 8)` under ink `9`. Kind `2` draws the plain three rows. Any other kind draws
  nothing (the arm at `0x801E6280` branches to the epilogue).

Port: `legaia_engine_dev_menu::dev_menu_leaves::equip_stat_panel` is the whole
sub-draw, composing `aggregate_slot_stats` (twice), `can_equip`,
`resolve_equip_slot` and `stat_deltas`. `submode_hub_actors::entry_list` calls it
where the `jal` sits and splices its rows in as `HubDraw::EntrySubPanel`. The
painter dispatch is `World::tick_submode_screen` -> `HubPainter::for_window`
-> `EntryList`; which record index that dispatch gets is covered on
[the triage page](../../tooling/live-audit-triage/clusters-world-battle-menu.md#what-still-chooses-which-painter-runs).

<a id="where-the-panels-data-comes-from"></a>

### Data sources

Retail addresses every input directly. `field_submode_screen::submode_env`
projects each onto world state (`World::submode_equip_env`):

| Retail read | World source |
|---|---|
| `char[+0x75E..]`, the five equip slots | `World::party.roster`, bytes `+0x196..+0x19B` verbatim (`hub_panel_slots`) |
| `char[+0x6DA/+0x6DC/+0x6DE]` ATK / UDF / LDF | the same record's `+0x112` / `+0x114` / `+0x116` |
| `DAT_80074368[id].+0/+1` kind + stat index | `World::tables.item_effects` |
| `DAT_80074F68[row][+0..+4]` the five bonuses | `World::tables.equipment_table`, re-keyed row-wise through the same `+1` byte |
| `0x80084140 + 0x1818`, the bag id list | `World::party.inventory`, id-ordered |
| `0x8007B42C`, the weapon-slot table | `field_submode_screen::RETAIL_WEAPON_SLOTS` |
| `_DAT_8007BB9C`, the class word | `World::set_hub_equip_mode` |
| `DAT_80074F68[row].+6/+7` mask + slot byte | `World::install_hub_equip_restrictions` |

The last two rows are **supplied by the host**. The class word is a menu-list global the list
machinery publishes ([`field-menu.md`](../field-menu.md)). The engine's list ports carry no mirror
of it, so a hub screen opened without a list up sees `0`, retail's no-candidate arm. The mask and
slot bytes are the two equipment-row columns the boot-time modifier-only view drops; they are kept
on the `DiscEquipInfo` a host builds for its menu runtime. A mode set without them is ignored,
because a zero mask would paint the reject line over every entry. `aggregate_slot_stats` therefore
runs on every painted frame, and `can_equip`, `resolve_equip_slot` and `stat_deltas` run once a
host supplies both.

<a id="the-five-slots-are-not-in-the-engines-order"></a>

### Equipment slot order

Retail's `+0x196` array is `[body, head, weapon, weapon, footwear, goods x3]`:
byte `0` body armour, `1` head, `4` footwear, and the weapon in byte `2` or
`3` per the character halfword at `DAT_8007B42C` (`2, 3, 2` for Vahn / Noa /
Gala). Two disc tables pin it: this panel's `(+7 & 0x60) >> 5` resolution, and
the equip screen's row map `DAT_801E43E8` = `00 01 00 04 05 06 07` (weapon,
overridden per character; helmet `1`; body armour `0`; footwear `4`; three
Goods slots).

The roster record holds those bytes as retail does, so `field_submode_screen::hub_panel_slots`
gives the kernel the first five verbatim. The walk at `0x801E5BE0..0x801E5C74` sums bytes `0..5`,
the per-character Ra-Seru byte among them. The equip session's own array is weapon-first with a
hand-guard slot retail has no row for (`equip_session::ARMAMENT_ENGINE_SLOTS`), and that order
must not be used here. The aggregation does not depend on order, but the trial-equip destination
does, and a record read through the session's indices swaps the body byte with the weapon byte.

An empty slot holds id `0`, whose item-table `+1` byte names bonus row `0x6A`,
eight zero bytes. Retail looks id `0` up like any other and adds zero; the
port does the same.

<a id="the-save-screen-hand-off"></a>

## Save-screen hand-off

Opening the save screen from the field swaps the overlay behind a brightness fade, and the same
exchange carries the Door items' warps. `FUN_801D841C` spawns the in-field save/load screen. Its
`jal` target `FUN_80020DE0` is the actor allocator, and the following `sh 1,0x5c(v0)` uses the
allocator's return value as its base, so the `1` is stored in the new actor's `+0x5C`. Descriptor
`0x800706BC`'s `+0x8` handler word is `0x80024190`, the [in-field save/load screen
driver](../../reference/functions/game-modes.md), whose `+0x5C` is the save-vs-load discriminator:
`1` is save.

`FUN_801EE5D4` (the fill fade) spawns the same descriptor at `0x801EE6D8` from the same pool and
never writes `+0x5C`, which is the load side. Both then do the same tint capture. The two
transitions are therefore the field-side wrappers around the memory-card UI, one per direction,
and the brightness ramp covers the overlay swap.

While the field overlay is paged out the two halves communicate through two globals. Their only
writers in any based image are `FUN_801ED308` and the menu overlay's save/load screens:

| Global | Field side (`FUN_801ED308`) | Menu side (PROT 899) |
|---|---|---|
| `_DAT_8007B440` brightness | ramps up, holds, ramps down | pinned to `0xF2` at `0x801DC9DC` / `0x801D8B60` / `0x801DD190` |
| `_DAT_8007B43C` counter | parks on `< 6`, then decodes it | seeded `1`..`5`, then `+= 3` at `0x801DC9E0` |

### Door of Light and Door of Wind

The seed the menu leaves in the counter is a **return value**: `FUN_801DC6B4`'s epilogue returns
`counter >= 6`, the threshold the hold phase waits on, and the ramp-down arm reads
`phase = counter - 1`. The two seeds that reach the terminal arms are the Door items' Use screens:

- `FUN_801D8A58` consumes a Door of Light (`addiu a0,zero,0x88` into
  `jal 0x80042310` at `0x801D8B20..0x801D8B24`) and stores `4` (`0x801D8B6C`).
- `FUN_801D8B90` consumes a Door of Wind (`0x89` at `0x801D8CC8..0x801D8CD0`)
  and stores `5` (`0x801D8D3C`).

The menu's close adds `3`, so `7` selects phase 6 and handler `0x29` (Riremito) and `8` selects
phase 7 and handler `0x2B` (Rula). See [field-locomotion.md](../field-locomotion.md) for the arts.

The seed also ends the menu. `FUN_801DC6B4` dispatches its screens only from state `2` (jump table
`0x801CEEB0`), and the `3..5` arm at `0x801DC9A4..0x801DC9E4` waits for the brightness, adds `3`
and returns done. A Door pick therefore closes the whole menu and does not return to the root
list, and the art never runs under an open menu.

In the engine `World::tick_pause_session` runs this hand-off for the two items on both play hosts,
on the vsyncs the field's actor pass fires, once a game frame, as the session and the art are
nodes of those lists. Closing the menu is `FinishedSubsession::close_menu`, which every host
passes to the root's `resume`. The panel host mirrors the counter in
`PanelActorHost::release_flash_with`, which refuses to write it unless a hand-off is outstanding,
as only the menu writes it in retail.

<a id="dev-menu-sub-panel-renderers-and-the-value-adjust-input-sm"></a>

## Dev-menu value editors

These routines draw and edit the values in each dev-menu panel. All read the overlay data region
`0x801F28F0..0x801F2Fxx` and the context `_DAT_801C6EA4`.

| Routine | Job |
|---|---|
| `FUN_801E6400` | draws numeric fields |
| `FUN_801E6984` | draws the numbered choice list |
| `FUN_801E6B34` | draws the name-entry screen |
| `FUN_801ECD0C` | map-destination picker, never run by retail |
| `FUN_801E9F64` | edits a row's value from the pad |

### Numeric fields `FUN_801E6400`

Entry `(ctx_ptr)`; 556 bytes, 139 instructions (`801e6400.txt`). Draws two `i16` readouts from
`_DAT_801C6EA4[+0x42]` / `[+0x44]` through the digit emitter `FUN_80034B78` and, keyed on
`_DAT_8007BB9C` (`0x3000` / `0x1000`), one product-scaled value indexed off the 12-byte-stride
table at `0x80074368` by `_DAT_8007BB88`. Labels come from `0x801F29E4` /
`0x801F2AB4..0x801F2AC0`. It only draws, and is not ported (scope row in
`port-catalog-ignore.toml`).

### Numbered choice list `FUN_801E6984`

`FUN_801E6984` (432 bytes, `801e6984.txt`) is the painter of panel-window record 14 in the table
at `0x801F2B98` (record `+0x18`). The only descriptor naming record 14 is `0x801F3304`, installed
by the op-`0x49` sub-op-4 handler (slot `0x23`, `FUN_801EF014`, `lui`/`addiu` at `0x801EF144`).
Its rows are `_DAT_8007B450[+3]` entries of the op-`0x49` operand (`[+2]` is the scroll base) at
`0x10` pitch, bottom-up. It is used by the `kor` / `kor3` / `kor4` scripts only
(`asset field-op-census --only "49 04"`).

It draws the cursor sprite (`FUN_8002B994`) on the entry equal to `_DAT_8007BB88`, a first glyph
cell `entry + 0x4F` (`0x58` on the entry equal to `_DAT_8007BB9C`), for entries above zero a
second cell `0x57` / `0x60`, then two labels and a `0x9C x 0x20` frame box (`FUN_8002C69C`). The
handler seeds both words from a run of story flags named by the operand (`FUN_8003CE64` /
`FUN_8003CE34`) and runs `FUN_801E9DC8` over the rows. Port:
`legaia_engine_field::field_submode::submode_panel_rows` (layout) and `flag_window_tick`
(handler), hosted on the field path by `engine-field::field_submode_flag_window` and drawn on both
hosts.

### Name entry

`FUN_801E6B34` (1084 bytes) is the **name-entry renderer**: the `6 x 17` glyph grid from the
string at `0x801F29F0` (cells laid out with `idx % 0x66`), the cursor (when `_DAT_8007BB94 != 4`)
and three label lines resolved through `_DAT_8007B450[+1]` into the 8-byte-stride name table at
`0x801F2A6C`. Specified in [`boot.md`](../boot.md); port `engine-ui::name_entry_draws_for`. The
`overlay_world_map_top_801e6b34.txt` dump is this routine, not a map grid.

### Destination picker `FUN_801ECD0C`

**Retail never runs it.** Its only reference is slot `1` of the subsystem actor's handler table
`0x801F33B4`, and no store on the disc puts `1` in that actor's `+0x50` - the installer
`FUN_801F1278` writes `7` or a `0x801F33A4` byte (`-1` or `0x21..0x33`), and every handler exit
writes one of `0x02`, `0x13`, `0x1A`, `0x29`, `0x2B`, `0x2C`, `0x30`. Verdict row:
`scripts/ci/image-scoped-verdicts.toml`.

`FUN_801ECD0C` is 1532 bytes in PROT 0897; the 168-byte dumps at this VA are the minigame
overlays' unrelated code. It is a destination / map-list picker keyed on `ctx[+0x54]` (6-case
table `0x801CF4E4`), sizing off the panel descriptor at `0x801F2B98[+0x5C/+0x5E]`. Case 0 seeds
`ctx[+0x94]` with the 16-byte rows `FUN_80019788` returns, raises window `3` from `0x801F2BEC`
(`FUN_80032434`), sorts the rows (count `_DAT_8007B806`, the CDNAME define-table count) on each
row's 3-byte key, then seeks the row whose `FUN_8003CE9C(row + 0xC)` matches the live scene word
`0x80084540`. The cursor is `FUN_801ECA08`'s swap-wrap picker.

### Pad input `FUN_801E9F64`

`FUN_801E9F64` (659 bytes, `overlay_world_map_walk_801e9f64.txt`) is the **input** half of the dev
menu: a 20-case dispatcher on `ctx[+0x9e] - 3` (table `0x801CF294`). Each case edits one row's
value from the cursor word `_DAT_8007BB84` ([edges and repeat](panel-actors.md#pad-words); Right `0x2000` up, Left `0x8000` down). The
counter `_DAT_8007B6D0` wraps in a 12-bit ring, the rate `_DAT_801F2E8C` clamps to `[1, 255]`, the
BGM index `_DAT_801F2E90` cycles the sentinel-terminated (`0x58`) table at `0x801F2E94`, and later
arms poke per-character party records. Port: the two integer bounding kernels and the pad-edge
decode, `legaia_engine_dev_menu::dev_menu_adjust` (`wrap12_step`, `clamp1_255_step`, `pad_step`);
the table-cycle and party-record arms are not ported.

<a id="light-pool-primitive-batch-fun_801e3984-family"></a>

## Light pools

A script-placed light is drawn as a small batch of gradient quads. The emitters share a
**screen-origin + colour-gradient state** block in the overlay data region: `_DAT_801F28F0` /
`_DAT_801F28F4` the origin, `_DAT_801F28F8` / `_DAT_801F2900` the two colour endpoints,
`_DAT_801F2904` a scale word.

- **`FUN_801E3984`** (1148 bytes, `overlay_world_map_top_801e3984.txt`) starts the batch,
  `(rect_ptr, colour_start, colour_end, flag)`. It emits a `DR_MODE` (tpage `0x1E`) through
  `FUN_80059010`, stores the colour endpoints into `0x801F28F8` / `0x801F2900` and the rect's
  `[0]`/`[2]` into the origin globals, and precomputes per-component colour deltas (masks `0xFC` /
  `0xFC00`, quarter-steps).
- **`FUN_801E3658`** / **`FUN_801E3764`** / **`FUN_801E3894`** (`801e3658.txt` etc.) emit the
  shapes. Each allocates a packet off the scratchpad prim cursor `0x1F800314[+0x8C]`, offsets
  every vertex by the origin, tints from the colour globals and posts via `AddPrim`: a gouraud
  quad (tag `0x06`, 28 bytes), a larger gouraud/textured packet (tag `0x08`, 36 bytes), and a flat
  semi-transparent quad (tag `0x05`, 24 bytes, `0x140`-wide branch).

They are field-overlay helpers, and the batch draws the attached light's two colours
([below](#the-fog-rgb-script-is-the-attached-lights)). Port:
`legaia_engine_vm::field_actor_billboard::light_pool_polys`.

<a id="the-fog-rgb-script-is-the-attached-lights"></a>

### Attached-light script `FUN_801E3E00`

`FUN_801E3E00` animates the size, height and two colours of a script-placed light. It is not a
world-map actor tick, and it does not set a haze colour; the walk-view ground's haze colour is a
code literal ([ground texturing](ground-texturing.md#ground-texturing)).

Its only reference on the disc is `jal 0x801E3E00` at `0x801E450C` inside `FUN_801E4470`, taken
when `+0x94` is non-null. `FUN_801E4470` is the tick the field-VM op `0x34` sub-1 spawner
`FUN_801E5668` installs (template `0x801F28B8`), and `+0x74` / `+0x88` are that light pool's two
colours, drawn by `FUN_801E3984`
([script-vm.md](../script-vm/opcodes-effects-music.md#0x34-sub-1-is-an-attached-light)). The
script's operands are sixteen-bit little-endian (`FUN_8003CE9C`); its targets are the two extents
`+0x3C` / `+0x3E`, the two colours and the lift `+0x16`. No world-map MAN carries an op `0x34`
sub-1 (`asset field-op-census`), and no catalogued mednafen state holds the word `0x801E3E00` in
RAM. Port: `legaia_engine_vm::field_actor_billboard::attached_sprite_script_tick`, run from
`World::tick_field_attached_lights`.

<a id="field-overlay-actor-state-machines-sparkle--travel-magic--dev"></a>

## Sparkle and travel-art actors

These actors are state machines like the [panel actors](panel-actors.md) (`ctx[+0x54]` = phase,
`ctx[+0x9e]` = a vsync accumulator, `ctx[+0x10] |= 8` = retire):

| Function | Dump | What it is | Port |
|---|---|---|---|
| `FUN_801E5338` | `801e5338.txt` | Sparkle emitter: up to 8 `SPRT` particles at `rand()` offsets (`FUN_80056798`) around `ctx[+0x14/+0x16]`, each through a 10-frame sprite anim, posted via `AddPrim`; phase `2` waits for all to retire, then sets bit `0x8`. | None - [retail never runs it](#the-sparkle-burst-has-no-spawner) |
| `FUN_801EA9B0` | `overlay_cutscene_dialogue_801ea9b0.txt` | Dev-menu row-action dispatcher ([Row actions `FUN_801EA9B0`](debug-menu.md#fun_801ea9b0---dev-menu-row-action-dispatcher-1000-bytes)). | `dev_menu_action::dev_menu_action` (`engine-dev-menu`) |
| `FUN_801EE094` | `801ee094.txt` | **Riremito** travel-art actor (string `"ON RIREMITO"`): scans the CDNAME define table (`0x80088758`, count `_DAT_8007B806`, `0x10` stride, `s16` define number at `+0xC`) for the TOC index `_DAT_80084628`; a miss parks phase `99` and prints `"UNFIND MAP NUMBER %d"`. | `engine-field::travel_art_actor` |
| `FUN_801EE328` | `801ee328.txt` | **Rula** travel-art actor (string `"ON RULA"`): same define-table search; phase 2 raises the halt bit on `_DAT_8007C364[+0x10]`, scrolls `_DAT_8007C364[+0x16]` and spawns a hold-at-black fade via `FUN_80024E80`. | `engine-field::travel_art_actor` |
| `FUN_801EF014` | `801ef014.txt` | Flag-window picker over the tile descriptor `_DAT_8007B450`: counts selectable cells (`+1`), drives `FUN_801E9DC8`, commits the pick into `_DAT_8007BB88`, exits via `ctx[+0x50] = 0x1A`. | `flag_window_tick` |
| `FUN_801E3E00` | `overlay_world_map_walk_801e3e00.txt` | The attached light's keyframe script, a subroutine of `FUN_801E4470` ([below](#the-fog-rgb-script-is-the-attached-lights)). | `attached_sprite_script_tick` |

<a id="the-sparkle-burst-has-no-spawner"></a>

### Sparkle burst

Retail never runs the sparkle burst, because nothing calls the routine that spawns it.
`FUN_801E5338` is reached only as the tick word of the static template `0x801F2978` (the word is
at `0x801F2980`; the eight-byte-per-row palette table the tick reads is at `0x801F2960`). The one
routine that creates an actor from the template is `FUN_801E5834` (`lui`+`addiu` at `0x801E5858`,
into the allocator `FUN_80020DE0` on list `_DAT_8007C34C`, seeding the row `+0x50`, the screen
origin `+0x14` / `+0x16` and the spawn frames `+0x9C`), and `FUN_801E5834` has no reference of any
form on the disc - no word, `jal`, `j`, branch, `lui` pair, `gp`-relative access or
base-plus-offset walk in `SCUS_942.54`, the based overlay images or any PROT entry
([address-reference-scan.md](../../tooling/address-reference-scan.md)). No catalogued mednafen
state holds a live actor ticked by it. It is filed under the port catalogue's `unreferenced` rows,
like the template tick `80025054`, and has no port.

<a id="addresses-in-this-band-that-are-not-world-map-routines"></a>

## Routines misread as world-map code

- **`FUN_801CFC40`** `(actor, scene, dx, dz, ex, ez)` (`801cfc40.txt`) is the field's **actor
  collision / touch box probe**
  ([`field-locomotion.md`](../field-locomotion.md#collision---fun_801cfe4c), port
  `engine-core::world::field_movement`), not a sprite batcher. Its only stores are the probe point
  into scratchpad `0x1F800020/22/24`, the mutual `+0x98` partner links on a hit, and the result
  accumulator; there is no packet or OT link in its 131 instructions. The list `DAT_801C93C8` with
  count `_DAT_8007B6B8` (cap `0x20`, built by `FUN_801CF754`) is the collision candidate table:
  the loop box-tests each entry's anchor at `tile*128 + (i8)sub*16` against the probe point with
  half-extent `0x40` widened by `(ex, ez)`, then calls `FUN_8003D038(entry[+0x50])` on contact (it
  also delegates to `FUN_801CF9F4`). Every image carries the same body; the static PROT 0897 print
  stops at 110 instructions where Ghidra lost the loop.
- **`FUN_801D5DE0`** is the **casino prize list's row renderer** in the menu overlay (PROT 0899),
  not a world-map tile cursor ([shop.md](../shop.md#row-layout-whose-list-this-is)). Its operands
  (`DAT_801EF0D0`, `_DAT_8007BB98`, `FUN_8002B994`, `_DAT_8007B454 = 7`, and `DAT_801E4518` keyed
  by `_DAT_8007B450[+1]`, the casino prize table) are menu-overlay ones. The three dumps of the VA
  (`801d5e20.txt`, `overlay_menu_801d5de0.txt`, `overlay_shop_save_801d5de0.txt`) are
  byte-identical across 151 instructions and the tagged two name the menu overlay; no world-map
  dump of the VA exists.

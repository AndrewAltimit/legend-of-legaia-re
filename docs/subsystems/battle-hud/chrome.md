# Battle HUD: the screen chrome

Part of [the battle HUD and screen chrome](../battle-hud.md): the sheet and its palettes, the plates, the name plaque, the party readout, the status element, the command chips and the target plaques.

The actor-name plaque, the party status readout and the command-chip cluster.
Port pins: [`engine-ui::battle_chrome`](../../../crates/engine-ui/src/battle_chrome.rs).

## Sprite sheet and palettes

<a id="one-sheet-one-3-slice-two-palettes"></a>

The whole chrome samples the **resident system-UI TIM**
([`title_pak::OVERLAY_SYSTEM_UI_TIM_OFFSET`](../../../crates/ui-formats/src/title_pak.rs),
`PROT.DAT` `0x18E0`). Its pixels upload to VRAM page `(896, 256)` and its CLUT
block packs into VRAM row **511** as side-by-side 16-entry sub-palettes. The
chrome plates use the first sixteen; the
[status badges](widget-table.md#the-status-element-badge-sheet) reach sub-palette 18.

Text comes off the neighbouring menu-glyph atlas at page `(896, 0)` through row
**510** sub-palette 13, as 14x15 blits of 16x16 cells (`cell = ascii - 0x20`,
sixteen cells per row, `u = (i%16)*16`, `v = (i/16)*16`) advanced by each
glyph's own width.

The name plaque, the party bar and every command chip are the **same three
tiles** at two sheet rows:

| Row | Left cap / body / right cap | Sub-palette | Drawn by |
|---|---|---|---|
| `v = 0` | `(208,0)` / `(192,0)` / `(216,0)`, 8x20 / 16x20 / 8x20 | 4 (blue) | party status bar, command chips |
| `v = 64` | `(208,64)` / `(192,64)` / `(216,64)` | 12 (carved gold) | actor-name plaque |

The `v = 64` row is the art
[`title_pak::OVERLAY_SYSTEM_UI_TAB_CAP_L`](../../../crates/ui-formats/src/title_pak.rs)
pins as the field menu's tab banner: the battle plaque and the pause menu's
title tab are one asset (`battle_chrome::gold_plate_matches_tab_banner`).

A run is composed left to right: cap at `x`, 16-wide body tiles from `x + 8`
with the **final tile clipped** to the remainder, cap at `x + 8 + interior`. A
27-pixel interior emits a 16-wide and an 11-wide tile.

## Plate placement

<a id="one-placement-record-derives-every-plate"></a>

A plate's position and size are derived from a **content box**, which is a record of the [placement table](placement-arts-banner.md#screen-element-placement-table-0x80076c10-and-its-copy-helpers). The plate itself is not stored anywhere. One calculation fits every plate surface:

```text
glyph pen = (rec.x, rec.y - 2)
plate     = (rec.x - 8, rec.y - 6),  size (rec.w + 16, 20)
```

`rec.h` is `0x0C` on the plate records, so a plate is always 20 tall, and
`rec.w` **is** the interior width. The `-8` / `-4` content-to-plate bias is the
one `FUN_801DBC30` applies when it frames a box.

| Surface | Record `(x, y, w)` | Glyph pen | Plate |
|---|---|---|---|
| actor-name plaque | `(16, 14, 63)` | `(16, 12)` | `(8, 8)` 79x20 |
| active-actor bar | `(16, 194, 288)` | `(16, 192)` | `(8, 188)` 304x20 |
| `Item` chip | `(204, 34, 48)` | `(204, 32)` | `(196, 28)` 64x20 |
| `Begin` chip | `(104, 88, 36)` | `(104, 86)` | `(96, 82)` 52x20 |

The roster panel is the one exception: it is a fixed 102x48 sprite rather than a
plate run, so its record (`w = 88`, `h = 50`) insets by `(-5, -6)` and widens by
14 instead.

The table is **disc data** - initialised rodata in the executable's data
segment. The runtime writes back only the measured width, the string pointer
and the live seat while an element slides. The disc-gated oracle
`crates/ui-formats/tests/screen_elements_real.rs` re-decodes it off the user's
`SCUS_942.54` and asserts each seat above.

## The actor-name plaque

The plaque names whichever actor is currently acting: the party member on their turn, the monster through its attack. It sits at `(8, 8)`, 20 px tall, in every battle. Retail draws no monster gauge, so a monster's name here is the only thing the HUD shows for it.

The plaque is record **68** (`0x80077270`, element id pair `0x2323`, style pair
`0x0202`). Its `w` tracks the measured name exactly, its live seat is
`(16, 14)` and its parked seat `(16, -24)`, so it slides in from above the
screen. Its `+0x14` points at the name scratch buffer the string was measured
out of (a party-name buffer for a member, a monster-name buffer for an enemy).

The interior is exactly its content:

- no badge: `interior = name width`, first glyph at `(16, 12)`;
- with an element badge: `interior = 20 + 5 + name width`, badge at `(16, 12)`,
  first glyph at `(41, 12)`.

Captured widths: `Noa` 20 (right cap at x=36), `Carl` 23, `Zeto` 24, `Vahn` 27
(cap at 43), `CheDelilas` 62, `Gimard` behind a badge 63 (cap at 79). Total
plate width is `interior + 16`. The badge itself is covered in
[the element-badge section](widget-table.md#the-element-badges-and-their-per-badge-palette).

**Slide.** The plaque slides in when the action starts, together with the target plaque (record 81) for a single monster target. Every category arm of state `0x0C` ends at `jal 0x801E6D84` (`0x801E3028`), which measures the acting actor's name and raises `FUN_801D8DE8(0x44, 0)`, plus `(0x51, 0)` for the target. Mode `0` spawns each at seat A, and `FUN_801D9BBC` glides it to seat B over `ctx[+0x1C] = 0x10` frames.

A frame taken on the step the seed ran therefore shows neither plate. The `super_queue_replace_*` captures, saved with `ctx[+0x07]` already `0x14`, hold record 68 at `(16, -24)` and record 81 at `y = 236`. Both hosts draw the two plates on that glide (`battle_hud::battle_action_plaque_dy` / `battle_target_plaque_dy`).

**One seat, two surfaces.** The plaque and the
[message banner](banners.md#the-full-width-message-banner) share content pen `(16, 12)`.
They are alternatives, not layers. In the port `BattleHudFrame::banner` wins
when a message is up, and `plaque_seat_taken` lets a host claim the seat for a
box it draws itself (the sparring-tutorial prompt).

**Breadcrumb trail.** While a member's command is being chosen, the top of the screen shows the choices so far as tabs. From the command ring on, the plaque sits behind the round prompt's `Begin` chip, which has glided to `(16, 14)` as a gold tab (record 1), and the plaque (record `0x1A`) rests at `(68, 14)`. The commit-confirm screen `0x6E` keeps the tab and sends the plaque back up (`party_basic_attack_vs_gobu_gobu`: record `0x1A` at `(68, -24)`, the `Begin` tab alone at the top left; port `battle_begin_tab_alone`). Choosing a ring arm glides that arm's chip onto the trail as a third tab next to the plaque, at `x = width(name) + 0x54`:

| Third tab | Record | Shown through | Seat stores |
|---|---|---|---|
| `Attack` (SCUS `0x8007B674`) | `0x0D` | attack-mode prompt `0x78`, target cursor `0x5A`, arts entry `0x50` | `0x801D39A0..0x801D39AC` |
| magic arm (the member's Ra-Seru name, `FUN_801D8DE8` case `0xE`) | `0x0E` | the spell window and its target step | `0x801D3968..0x801D3974` |
| `Item` | `0x0C` | the item window (step 5, `0C/0`) | - |
| the selected item's name | `0x3B` | the item target step `0x64` (step `0x12`, `3B/3`), plate sized to the name | - |

`0x0C`, `0x0D` and `0x0E` carry interior `w = 0x30` and a seat-B `x` of `0`
that the step overwrites; the `arts_bar_*` captures read `Begin | Vahn | Attack`
over the direction chips, and `battle_item_window_gaza2_retail` reads
`Begin | Vahn | Item` on plates `8..60`, `60..103` and `103..167`. Port:
`engine-battle-hud::battle_breadcrumb_third_tab`, drawn by
`engine-ui::battle_hud` on both hosts.

<a id="the-party-status-readout---and-it-has-no-gauge"></a>
## The party status readout

The party's HP and MP are shown as numbers on one of two surfaces, which never appear together. Neither draws a gauge: the packet runs contain a label sprite, numerals and a separator, and no HP or MP meter for party or monsters.

**The roster panels** are the resting surface: one 102x48 marbled plate per live
member, texels `(0, 0)` of the system-UI sheet through sub-palette 0, at
`y = 164`, seated at x `109` (solo), `58` / `160` (pair), `7` / `109` / `211`
(trio) - a 102-pixel pitch. Content is panel-relative:

| Piece | Panel-relative seat |
|---|---|
| name glyphs | `(+5, +4)` |
| `LV` label sprite `(192,86)` | `(+64, +6)`, digits at `(+88, +4)`, right edge `+96` |
| `HP` / `MP` label | `(+4, +21)` / `(+4, +36)` |
| current value | right-aligned to `+57` |
| `/` separator | `(+57, row y - 4)` |
| maximum | right-aligned to `+97` |

The panel seats are the layout `FUN_801D84C0` publishes: its per-party-size
anchors (solo `0x72`; pair `0x3F` / `0xA5`; trio `0x0C` / `0x72`, port
[`battle_party_panel::panel_anchors`](../../../crates/engine-battle-vm/src/battle_party_panel.rs))
are the **name pen**, five pixels inside the panel plate.

**The active-actor bar** is one full-width blue run at `(8, 188)`, interior 288, spanning `8..=312`. It appears while one actor is entering a command or playing an action, and shows that actor only:

| Piece | Seat |
|---|---|
| name glyphs | `(16, 192)` |
| `HP` label sprite `(208,86)` 16x10 | `(80, 194)` |
| HP current | right-aligned to x=134, `y = 192` |
| HP `/` separator `(96,64)` 8x16, sub-palette 5 | `(136, 188)` |
| HP maximum | right-aligned to x=178 (three digits start at 154) |
| `MP` label sprite `(224,86)` | `(192, 194)` |
| MP current / separator / maximum | right edge 238 / `(240, 188)` / right edge 274 (two digits start at 258) |

<a id="a-figure-field"></a>

**Field widths.** Each figure has a fixed number of cells, and a longer figure runs past the right edge of its field. The readout spawner `FUN_801D8DE8` registers each figure through `FUN_8003563C` with its field's left edge and a cell count: `4` for both HP figures and `3` for both MP figures, on the panel (`li s0,0x4` at `0x801D958C`, `li s3,0x3` at `0x801D9604`) and on the bar (`0x801D982C`, `0x801D9888`). The record's draw `FUN_80031D00` walks nine places from that left edge (`0x80032064..0x80032148`). A leading zero at a place inside the field leaves a blank cell, one past it takes no cell, and the first non-zero digit and every digit after it draws. A figure that fits is therefore right-aligned, and one with more digits than its field starts on the field's left edge.

This is visible on a wrapped MP. The cast's debit is a halfword `subu` (`0x801E458C`) with no floor, so a Seru cast past the caster's MP reads `65518`, five cells from the MP field's left edge, over the `/`. The `/` is a sprite of the panel's chain and the figures are number records drawn after it, so an overrunning figure covers the slash, which shows only through the digits' transparent texels: Horn's film reads `65363 27` with no slash on top. Port: the HUD's `numerals` takes the field's `(right edge, cells)` pair (`HP_FIELD_CELLS`, `MP_FIELD_CELLS`), and each row lays its separator down ahead of its figures.

**Counting.** The figures count toward the live value over a few frames. They show the displayed words, HP `+0x172` and MP `+0x174`. The battle frame's bar step `FUN_80047430` moves a quarter of a signed accumulator onto each a frame, `+0x10` for HP and `+0x178` for MP (the MP block at `0x800475A4..0x80047620`, on a party seat). The gauge colour (`0x80046B78`) reads the same `+0x174`.

The count moves once a main-loop **pass**, not once a vsync. The step is the head of the actor node tick (`0x800474E8..0x80047638`, ahead of the cursor advance), and nothing in it reads the frame step `DAT_1F800393`, so at step `3` a hit's readout takes three times as many vsyncs to count down as at step `1`. The action SM's `0x51` settle check runs earlier in the pass and reads the bar the previous pass left. A Blade Breath film reads `9582` on Vahn's bar 42 vsyncs into the damage (`17` of `434` to go); on the per-pass ramp and the recording's own frame steps the engine reads `15` of `404` to go at the same pair.

Port: `World::tick_battle_anim_pass` runs `tick_battle_hp_bars` once a pass on retail's cadence (the per-vsync cadence keeps it ahead of the SM). `BattleActor::mp_display` carries `+0x174`, `tick_mp_bar` runs `party_mp_step` beside the HP ramp, and the HUD rows draw it.

**Terra's readout.** Terra's figures are always drawn as question marks, `??? / ???` and `?? / ??`. The readout spawner `FUN_801D8DE8` tests the member's present-party id on both arms, the roster panel's (`lbu v1,0(DAT_8007BD10 + member)` / `li v0,4` / `beq` at `0x801D949C..0x801D94A4`) and the bar's (`0x801D9734..0x801D973C`).

For id `4`, Terra, it registers the four number records through `FUN_8003563C` with type `5` where every other member gets type `2`. The per-frame draw `FUN_80031D00` (`0x80031FAC..0x80032008`) draws a type-`5` record as `FUN_8003C1F8(0xC, x + 8i, y)` once per cell, never reading the value; glyph `0xC` is the 8x12 `?` at `uv = (0xB0, 0xD0)` on the menu-glyph page. Her HP fields take three cells and her MP fields two, placed to keep the usual right edges (bar `x = 0x5E` / `0x8A` / `0xCE` / `0xF2` off the pen, panel `0x1C` / `0x44` / `0x24` / `0x4C`).

Her panel also carries no level or status element. Its frame style is her id plus `0x32` (`FUN_801D84C0`), `0x36`, and the frame emitter `FUN_8002C69C` calls the element `FUN_8002C2E4` only for styles `0x33..=0x35` (`0x8002C70C..0x8002C764`). The retail frame of `terra_party_battle` shows both. The test is on the character id, so a scripted fight that seats her anywhere draws her this way. Port: `BattleSlotHud::hidden_readout`, drawn by `engine-ui::battle_hud` on both hosts.

When the bar takes over, the panels do not stop drawing. Retail moves the whole
cluster to `y = 230`, below the 228-line display window - the same park row the
arts input screen uses
([`minigame-muscle-dome.md`](../minigame-muscle-dome.md#arts-command-input-packet-pinned)).
Which frames show which surface is
[the per-phase rule](round-glides.md).

Inside an action the panels come back up for a party-wide target (`t2 == 8`)
through two openers, each raising records 6, `0x4E` and `0x4F` and leaving `6`
for the Done hold's close:

- the seed's plate routine `FUN_801E6D84`, only for a **monster** caster
  (`sltiu v0,v0,3` on the caster seat at `0x801E7038..0x801E7080`) and only past
  its Run / Arts / Spirit returns;
- the item band's `0x3E` arm (`0x801E404C`), reached from a single branch at
  `0x801E3E88` off its non-gauge-extend path, for any caster.

The seed reads the code before the cast begin `0x28` can rewrite it to a lone
survivor's slot, so a party-wide cast on a solo Vahn keeps the panels up through
the whole action, as `battle_rikuroa_caruban_fire_breath_mid_cast` shows
(`+0x1DD = 0`, panel up). Its recording raises no `DAMAGE` readout either.

The panels rise on a glide rather than appearing at rest. Each opener calls `FUN_801D8DE8` with mode `0` (`a1 = 0` in the delay slot of each `jal`), so they rise from seat A over sixteen vsyncs. A monster's party-wide special shows them still rising through the capture band's reads, because the seed-to-`0x6F` span (two vsyncs to `0x28`, fourteen in `0x6E`) is shorter than the glide. The Dead End Crisis recording draws the panel's top edge at row `173`, nine rows short of its seat, on the vsync the action reaches `0x6F`. Port: the seed's and the item band's raise start `BattleState::action_panels_glide` (`World::note_action_plate_raise`).

The close is the Done band's, so the panels hold through every band the action
runs before it - including the capture band `0x6E..=0x71`, whose state bytes
sit above `0x51` but which exits into `0x50`. A boss special is such an action:
`cort_mystic_circle_mid_cast`, `cort_evil_seru_magic_mid_cast` and
`zeto_big_wave_mid_cast` hold `0x70` / `0x6F` with Cort's or Zeto's `+0x1DD`
at `8` and all three panels up. Port: `battle_panels_visible` keeps them open
below `0x52` and across `0x68..=0x71`.

A party member's magic cast on the whole party therefore keeps the panels hidden at the seed: `orb_summon_mid_cast` holds `ctx[+0x18] = 0` with Orb's `+0x1DD` at `8`.

**Panels raised by a cast module.** The healing summons raise the panels themselves, so the HP can be seen counting up. PROT 0911 (Orb) arm 9's pass calls `FUN_801D8DE8(6, 0)`, then `(0x4E + i, 0)` for each further member, and stores `ctx[+0x18] = 6` (`0x801F7E64..0x801F7ED4`). The panels glide up under the heal in place of the readout bar, and the Done hold closes them like the openers' ([cast-module.md](../cast-module/port-spawns.md#module-stagers-and-spawn-reports)). PROT 0919 (Spoon) and PROT 0930 (Horn) make the same calls on their heal arms (`0x801F83E4..0x801F8450`, Horn's arm `0xA` at `0x801F7BF0..0x801F7C5C`). Horn's film holds the panel through arm `0xB`, its HP tally counting up.

**Target plaque.** The same routine opens the target plaque (record 81) for a monster target, except for Theeder, Zenoir and Mushura (`0x82` / `0x86` / `0x8D`), which it sends down its row arm whatever their target byte (`0x801E6E4C..0x801E6E68`). An every-enemy code `9` opens it on the census's lone survivor `ctx[+0x24B]`, the record's name pointer that seat's `+0x1BC` (`0x801E6FC8..0x801E7008`). The record keeps that name whatever the target byte reads later: Viguro's arm 10 writes the code back, and retail's film holds `Gobu Gobu` to the Done band.

Port: `battle_hud::battle_panels_visible` / `battle_target_plaque`; the module raise is `BattleState::action_panels_glide`.

## Numbers and names

<a id="numbers-are-cells-names-are-glyphs"></a>

Every **number** on the battle screen is a run of fixed 8x12 cells - `v = 208`,
`u = digit * 8` on the font page, sub-palette `tier + 6` (13 on the normal
tier). Only names use the
proportional dialog font. The separator sprite sits four rows above the
numerals it separates.

**Both halves of a `cur / max` pair are right-aligned.** Captures at different
digit counts pin the right edges:

| Field | 2 digits | 3 digits | 4 digits | Right edge |
|---|---|---|---|---|
| bar HP maximum | - | `154` | `146` | `178` |
| bar MP maximum | `258` | `250` | - | `274` |
| panel maximum | `81` | `73` | `65` | `97` |
| panel level | `80` | - | - | `96` |

**A field's width budget is a cell count**: four cells per HP field and per
panel field, three per bar MP field. The panel's numerals close five pixels
short of its right edge, mirroring the five-pixel inset of its name pen. A
proportional-font `9999` is wider than four cells and would overrun the 102-px
plate into the neighbouring panel.

The `LV`, `HP` and `MP` label cells are three texels in **one** sub-palette
(CLUT row 511 sub-palette 1). The gold-versus-green difference is baked into
the texels, so they draw untinted.

## The status element

Each party slot shows one status marker at a time, chosen by a fixed priority ladder in `FUN_8002C2E4` (`ghidra/scripts/funcs/8002c2e4.txt`). Its inputs come from the display record at `0x80084140 + slot * 0x414`, which is the live character record read `0x5C8` bytes early (`0x80084140 + 0x5C8 == 0x80084708`):

| Display offset | Character-record offset | Field |
|---|---|---|
| `+0x6F6` | `+0x12E` | packed status word |
| `+0x6CE` | `+0x106` | current HP |
| `+0x6F8` | `+0x130` | displayed level |

The status word is battle actor `+0x16E` verbatim: `FUN_80047430` copies it with a paired `lhu` / `sh` on both its arms (`0x80047680`, `0x80048040`). The copy is the node tick's, ahead of the draw tick in which an enemy special's proc lands (`FUN_801E09F8`), so the element shows a fresh ailment one pass after the actor holds it. The port keeps the copy in `BattleState::record_status` and gives it to the element (`World::record_status_word`).

The `Faint` arm tests the record's HP `+0x6CE`, which the same tick copies from `+0x14C` (`0x80047FB4..0x80047FBC`). A member felled during the draw therefore wears `Faint` one pass later, together with the drawn `0` (`World::record_alive`). Grade `disassembly` + `capture`.

The port fills each HUD row's word from `World::raw_status_word` (the raw half a cast or a hit's status arm writes, OR the tracker, `BattleHud::sync_status_word`), for the gauge colours below. The tracker alone would miss a Curse a cast wrote, an enemy special's Venom or a rotted limb. The retail differential `battle_gauge` compares the colours with `FUN_80046A20`.

| Condition | Draw |
|---|---|
| word `== 0`, HP `!= 0` | base marker sprite `0x0A` at `(pen + 0x3B, pen + 2)`, then the **level** from `+0x6F8` as two digits at `(pen + 0x4B, pen)` |
| HP `== 0` | sprite `0x20`, tested before any bit - the KO marker wins outright |
| HP `!= 0`, bits set | the ladder's first match, at `(pen + 0x33, pen - 4)` |

The ladder tests `0x0004`, `0x0400`, `0x0800`, `0x0380`, `0x0078`, `0x1000`,
`0x0002`, `0x0001` in that order, emitting sprites `0x1A`, `0x1D`, `0x1E`,
`0x1C`, `0x1B`, `0x1F`, `0x19`, `0x18`. The band `0x18..=0x20` is nine sprites
for the nine conditions the status model tracks, KO being a zero-HP test rather
than a bit. Per-bit provenance is in
[`accessory-passive-table.md`](../../formats/accessory-passive-table.md#status-guard-clear-masks) -
the seven accessory guards each clear exactly one ailment's mask - and the
badge art agrees independently ([the badge sheet](widget-table.md#the-status-element-badge-sheet)).

Three bits - `0x0040` inside the Rot group, and `0x2000` / `0x4000` / `0x8000`,
which survive even Master Guard's clear - have no writer anywhere in the dumped
corpus and stay unassigned.

Port: `BattleSlotHud::status_display_flags` packs the engine's typed status set
into the retail word (mirrored at `engine-battle-vm::status_effects::display_flags`)
and `status_element` runs the ladder. The no-ailment arm is the level, drawn as
a panel row - the `LV` label cell at the panel's `(64, 6)` with its digits at
`(88, 4)`. The ladder is exclusive, so any set bit (or zero HP) replaces that
level with the selected badge at `panel + (56, 0)`, which is the caller's
`pen + (0x33, -4)` off the panel's `(+5, +4)` name pen. The HUD blits retail's
own 48x16 cell there; a host whose atlas cannot reach one badge's sub-palette
falls back to a labelled tag for that badge only.

## The command chips

Chips are blue plate runs around a D-pad glyph. The glyph is texels `(0, 112)` 16x16, sub-palette 7, drawn 15x15 as a textured quad centred on the cluster. The quad is `FUN_801DB8F4`'s (`battle_party_panel::dpad_glyph`), whose UVs run `0..16` over those fifteen pixels. The port draws one glyph for the ring, the attack-mode prompt and the arts entry, since retail's draw is one leaf at one anchor in every state: the arts entry's is at the clusters' seat (`arts_input::DPAD_SEAT`).

The two emulators sample that quad differently. The mednafen command-menu frames (`v0_1_battle_command_menu`, `_submenu`) show the whole cell squeezed into the 15 pixels. PCSX-Redux shows the cell's top-left 15x15 texels one to one. These are the two rasterisers' texel rules, not two draws: the console takes a quad's UV at the pixel plus half a texel, and PCSX-Redux walks a flat quad from its corner UV a whole step a pixel. The port marks the glyph's sprite as such a quad (`ui_tint::ALPHA_WALKED_QUAD`), and under the PCSX-Redux comparison the sprite shader samples it that way (`sprite_uv`). A window's sprites and tiles are other packets, which that emulator samples at the pixel, so the rule applies to the marked draw alone.

An arts-entry chip wider than its 24-wide body cell (an off-class or weapon-arm
command, width `cost - 6`) tiles the cell from the body's left edge and clips
the last tile: `arts_list_vahn_page2`'s 48-wide `Arms` chip is two whole
`uv (215, 96)` sprites. Only the label strip is stretched. Every
chip in one cluster is built at the **same** interior width. The label is
left-aligned at the interior's left edge, four rows down.

| Cluster | Centre | Chip interior | Seats |
|---|---|---|---|
| `Begin` / `Run` | `(160, 92)` | 36 | horizontal pair, plates at x=96 and x=172, y=82 |
| per-actor commands | `(228, 70)` | 48 | four-way diamond, `dx = 44`, `dy = 32` |

The command diamond places `Item` up `(196, 28)`, `Attack` left `(152, 60)`, the element command right `(240, 60)` and `Spirit` down `(196, 92)`. The `Begin` / `Run` cluster has the same position and size in a solo tutorial fight and in a three-member battle. The Muscle Dome's element table names the same four positions (`(204, 34)` / `(160, 66)` / `(248, 66)` / `(204, 98)` through the plate law), so it uses the same cluster; see [`minigame-muscle-dome.md`](../minigame-muscle-dome.md#the-command-cluster-is-the-battle-cluster).

**Right arm of the ring.** The right arm (record 10) shows the name of the character's Ra-Seru, or `-` when the character has none. `FUN_801D8DE8`'s own case (`0x801D8EC8`) picks the string: `0x801F4B9E + char_id * 10` (`Meta` / `Terra` / `Ozma` for `char_id` `1..=3`) when the member's gate `ctx[+0x25F + member]` is set, and index 4 of the run, a lone `-`, when it is clear. The gate has one writer, the party battle-actor init `FUN_80053CB8` (`0x800541D0..0x80054270`), which stores `1` when the record's Ra-Seru equipment byte is non-zero. That byte is `+0x199` (through the `0x80084140` display alias, `+0x761`) for every character but Noa, whose `char_id == 2` arm reads `+0x198`. A fourth character (Terra is `char_id` 4) lands on the `-` entry.

Two "cannot pick this" marks are different widgets: the `-` glyph is an
unavailable command, which still gets its chip, while a *forbidden* command
wears the red cross-out X (`FUN_801DBC30`, port
`battle_party_panel::cross_out_mark`).

**Selection highlight.** On the default settings no chip is highlighted. A highlight exists only under the Battle Command option's cross-button value (`_DAT_800846C8 != 0`), and it changes the chip's plate, not its tint. The menu SM's pre-dispatch block stamps the highlighted arm's text actor `+0x1D = 2` and every other arm `1` (`0x801D0850..0x801D089C` for the Left arm, one such block per direction). That byte is the frame style, so the highlighted chip draws widget record `2`, the carved-gold plate run the actor plaque uses (tile-set 4, sub-palette 12), and the rest record `1`, the blue run. With the directional buttons the block is skipped and all chips are blue.

Every chip packet carries the neutral colour `0x808080` and every label the same glyph palette, the `-` of an unavailable command included: the `koru_strip_forced` and `v0_1_battle_command_submenu` display lists hold both round-prompt chips and all four ring arms on CLUT `0x7FC4` at `0x808080`. Port: `battle_hud::battle_chip_highlight` gates the highlight on `WorldToggles::battle_command`, and `battle_command_ui` draws the gold run for the chip it names.

**Port.** [`engine-ui::battle_command_ui`](../../../crates/engine-ui/src/battle_command_ui.rs)
draws the plate run, both clusters, the shared D-pad glyph cell and the `-`
chip, and both hosts seat their command menu through it. The two clusters are
three **phases**, and the phase a frame is in
([`ChipPhase`](../battle-command-flow.md#the-battle-open-flow---ctx0x06-from-the-intro-timer-to-the-first-swing))
names the seats. The `engine-ui` literals are pinned equal to `battle_chrome`
by `engine-shell`'s
`engine_ui_command_chips_mirror_the_packet_pinned_battle_chrome`.

## The target-select plaque (record `0x29`)

While a target cursor rests on a monster, retail draws one blue plaque with that
monster's name (the item and spell target steps `0x12` / `0x1B` open it for a
pointed party member too) - placement record `0x29` (disc seats `(328, 162)` /
`(200, 162)`, width `96`, style pair `0x0101`). `FUN_801D5854`'s target arm
seats it ([the shift](placement-arts-banner.md#the-record-4142-shift-inside-fun_801d5854)). Captured on
`party_basic_attack_vs_gobu_gobu`: "Gobu Gobu" measures `55`, rests at
`(205, 162)` and reads `x = 333` mid-slide. The commit arms of `FUN_801D388C`
later copy this record into the commit log's target column (`jal 0x801D5718`
with `a1 = 0x29`, `0x801D3E64..0x801D3E70`).

The record's string is the target's name payload `+0x1BC`
(`addiu a0,a0,0x1bc` / `sw a0,0x3ec(s1)` at `0x801D5B40..0x801D5B48`), the
buffer the bottom-right target plaque prints, so a name carrying the caret
escape wears its [element badge](widget-table.md#the-element-badges-and-their-per-badge-palette)
on the picker too, and the measured width grows by `20 + 5`. "Gobu Gobu" is one
of the names with no escape; `Vera` (`^F`) shows the light badge.

**Slide.** On each cursor step the new name slides in from the right while the old one slides out. The step places the pair (records `0x29` / `0x2A`, [the shift](placement-arts-banner.md#the-record-4142-shift-inside-fun_801d5854)) and opens both on mode `0`. The `0x5A` arm's left / right presses run `FUN_801D388C(0xD)` (`0x801D2218` / `0x801D2264`), whose step is `01/3 0D/3 1A/3 29/0 2A/0`, and the item and spell target steps carry the same pair (`0x14`, `0x18`). The new name moves from `max(rest + 0x80, 0x148)` to its rest seat, and the old name from its rest seat out to record `0x2A`'s disc seat B, `x = 328`, on one sixteen-vsync linear glide (`FUN_801D9BBC`). The steps that open the cursor (`0x2D`, `0x30`) carry `29/0` alone, so the first name slides in with nothing going out.

Both hosts draw it from the shared builder (`BattleHudFrame::target_select`,
model `battle_hud::battle_target_select_plate`, seat law
`battle_chrome::target_select_plaque_x`). The glide is
`BattleHud::target_select` (`TargetSelectSlide`), seated by the per-tick HUD
fold and keyed on the pointed actor slot, so two monsters with one name still
slide.

## Enemy target strip

While a target picker's cursor is on the enemy row, both hosts can list the
deduplicated monster names: `battle_hud::battle_enemy_target_rows` builds the
rows off the live monster slots (identical adjacent monsters collapse into one
run whose label takes the dedup suffix, `FUN_801D9D3C`), and each host runs the
centre / relax / clamp layout (`target_picker::layout_enemy_menu_rows`) with
its font as the measurer. The X the layout averages is each monster actor's
`+0x34`, its battle world X (`0x801D9E00`), so each row sits over its group.

<a id="the-widget-class-table---where-every-chrome-sprite-comes-from"></a>

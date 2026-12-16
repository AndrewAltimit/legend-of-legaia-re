# Battle HUD: the placement table and the Arts banner

Part of [the battle HUD and screen chrome](../battle-hud.md): the screen-element placement table, its movers and the Arts announcement banner.

## Screen-element placement table `0x80076C10` and its copy helpers

Every HUD element that slides on and off the screen has a record in one table, which gives its two positions, its box and its text. The table is a 24-byte-stride array at `0x80076C10` in `SCUS_942.54`, 103 initialised records, indexed directly by `FUN_801D8DE8`'s record argument. Three subsystems name it differently ([`memory-map/cells.md`](../../reference/memory-map/cells.md#0x80076c10---one-table-three-names)). The "pose-slot table" is something else, the actor's animation-pose index in [`battle.md`](../battle.md). Parser `legaia_ui_formats::screen_elements`.

<a id="what-each-halfword-is-read-off-the-draw-site"></a>
### Placement record layout

Each record is one element's pair of seats (positions) plus a shared content box.
`FUN_801D8DE8`'s walker unpacks it field by field into `FUN_8003541C`, with one
arm per seat: seat A from `0x801D92E8` (`mode & 1 == 0`), seat B from
`0x801D935C` (`mode & 1 == 1`).

| Offset | Type | Field | Read at |
|---|---|---|---|
| `+0x00` | u8 | element id, seat A | `lbu a0, 0(rec)` |
| `+0x01` | u8 | element id, seat B | `lbu a0, 1(rec)` |
| `+0x02` / `+0x04` | i16 | seat A `x` / `y` | seat A arm |
| `+0x06` | i16 | content width | `lh v0, 6(rec)` at `0x801D92FC` / `0x801D9370` |
| `+0x08` | i16 | box height | `lh v0, 8(rec)` at `0x801D9308` / `0x801D937C` |
| `+0x0A` / `+0x0C` | i16 | seat B `x` / `y` | seat B arm |
| `+0x0E` | u8 | frame style, seat A | `0x801D9288` |
| `+0x0F` | u8 | frame style, seat B - used when `mode & 3 == 1`, else `+0x0E` | `0x801D92A8` |
| `+0x10` | u8 | default **node kind** | `lbu s4, 0x10(rec)` at `0x801D8E8C`, once per call before the seat branch |
| `+0x11`..`+0x13` | - | zero in every record; no image reads them | - |
| `+0x14` | u32 | content **string** pointer | `lw a2, 0x14(rec)` at `0x801D9314` / `0x801D9388`; the guard at `0x801D92C4` nulls it when its first byte is `0` |

Both arms subtract 2 from the seat's y before passing it (`0x801D92F4` / `0x801D9368`), so the text pen is `(x, y - 2)`. Each arm then starts the glide toward the seat it did not spawn from: `FUN_801DB7B0` takes the target as arguments,
`(+0x0A, +0x0C - 2)` on the A path (`0x801D9344`) and `(+0x02, +0x04 - 2)` on
the B path (`0x801D93B8`). The glide's own `+0x08` / `+0x0A` start fields are
read off the *spawned text actor*, not the placement record:
`0x801DB7F4..0x801DB818` dereferences `ctx[+0x1074 + slot*4]` first.

#### Label text and centring

`+0x14` points at the string being drawn. `FUN_80035F04` is the rendered-width
measurement every name banner runs on, and its callers store the return in
`+0x06`. The SCUS site at `0x8004AF44..0x8004AF88` is an example: it measures one string, writes `0xA0 - width/2` into both seats' x of
records 76 and 77, and writes the string pointer into both records' `+0x14`.
The label's glyphs stand with their top row at `150`. A summon module that
prints its own line at the label's place calls `FUN_8003541C` itself with
`y = 0x96` (PROT 0923, `0x801F7240..0x801F7270`), and its glyphs stand two
rows lower, top row `152` (`gimard_burning_attack`'s `Burning Attack`,
Gilium's `Space Cannon`); the port draws that line two rows under the label
(`BattleHudFrame::move_name_module_line`).

**Finisher labels.** A Super or Miracle finisher's label is off centre in retail, because it is placed with the width of another string. The commit measures `0x80076024`
(`Vulture Blade`) first and stores that width (`0x8004BBB8..0x8004BC38` in `FUN_8004AD80`); the
arts-table walk `FUN_8004C650` re-measures only a name the table holds. A finisher's is not in it, so its label starts where a centred `Vulture Blade` would. The port centres it on its own width (`WorldToggles::centre_finisher_label`), and
takes retail's pen under `pin_retail` / `--retail` (`battle_move_name_measured_as`). Grade
`disassembly` + `capture`.

**Run outcome.** Element `0x43` draws the escape and no-escape lines in
a box of its record's fixed width, `288`, not one fitted to the text (`RUN_BANNER_BOX_W`).

**Multi-part arts.** The label leaves out the part number. The table names an art's parts apart (`Hurricane Kick 2`,
`Jurassic Blow 1`); retail's label prints the plain name for each, and so does the port
(`art_display_name`). Grade `capture`.

**Parked seat.** Either seat can be the off-screen one. Record 68, the actor-name
plaque, ships `(16, -24)` at A against `(16, 14)` at B, and record 8, a command
chip, ships `372` against `204`. Record 42 ships the mirror (`200` at A, `328`
at B) so it can slide the other way.

<a id="0x0e0x0f-is-the-frame-style-and-0x10-is-the-kind"></a>
#### Frame style (`+0x0E` / `+0x0F`) and node kind (`+0x10`)

Both follow from the spawner's argument order.
`FUN_8003541C(key, kind, str, x, y, w, h, style)` stores `a1` as the node's kind
byte (`sb s6,0x1c` at `0x80035594`) and the eighth argument as the node's
`+0x1D` (`sb v0,0x1d` at `0x800355C0`). The walker passes the record's
`+0x0E` / `+0x0F` byte as that **eighth** argument (`sw a2,0x1c(sp)` at
`0x801D930C` / `0x801D9380`), while `a1` comes from `$s4`, loaded once from
`+0x10`.

The node's `+0x1D` selects the window **frame style**. The per-frame walker's
shared tail writes it into `gp+0x14C` (`0x800323E0`), and the frame emitter
`FUN_8002C69C` opens by comparing that cell against `0x31`, `0x33`, `0x34` and
`0x35`, each arm calling a different chrome builder
(`0x8002C6E4..0x8002C768`); every other value falls through to the plain frame
drawn from that [widget record](widget-table.md#record-layout). So a record whose style byte
is outside that set draws the ordinary framed box - the battle tutorial box's
`0x44 - waits` (`0x44` or `0x43`) wears the reading box's own chrome either
way.

The initialised table agrees:

- `+0x0E` / `+0x0F` spread over `1..0x44`. The `0x03` / `0x07` / `0x44` values
  quoted against the framed-window and roster-panel rows are frame styles.
- `+0x10` takes only two values across all 103 records, `0` (85 records) and
  `13` (18) - the two kinds the per-frame draw dispatcher `FUN_80031D00` has
  arms for at `0x80010DC0`. The disc sets `13` on the framed-window and
  roster-panel rows and `0` on the plate run.
- A taint scan for a materialised `0x80076C10` plus a runtime index, over
  `SCUS_942.54` and 83 mapped overlay images, finds accesses at `+0x00` /
  `+0x01` / `+0x02` / `+0x04` / `+0x06` / `+0x08` / `+0x0A` / `+0x0C` / `+0x0E` /
  `+0x0F` / `+0x10` / `+0x14` and none at `+0x11` / `+0x12` / `+0x13`.

Some jump-table arms of `FUN_801D8DE8` override the loaded kind before the seat
branch (`addiu s4, s2, -0x13` at `0x801D8FAC`; the literal `6` / `7` / `9` /
`0x1E` stores at `0x801D9504`..`0x801D95F8`), so `+0x10` is the record's default kind.

Evidence grade: **Confirmed** for every field, for the movers below and for
their call sites - disassembled from PROT entry 0898 at base `0x801CE818` and
cross-read against the table's initialised bytes in `SCUS_942.54`.

### The three movers

Three overlay routines copy records inside the table, to reuse an element for new text or to send it off screen. All take
`(dst_index, src_index)`, address `0x80076C10 + index * 0x18` by the
`(i*2 + i) << 3` idiom, and return nothing.

| Function | Role | Fields written into `dst` |
|---|---|---|
| `FUN_801D5718` | Lands an element: both seats become the source's seat B, so nothing is left to glide | `+0x02 <- src+0x0A`, `+0x04 <- src+0x0C`, `+0x06`, `+0x0A <- src+0x0A`, `+0x14` |
| `FUN_801D57E8` | Copies a source's whole geometry into a row that keeps its own id | `+0x02`, `+0x04`, `+0x06`, `+0x0A`, `+0x0C`, `+0x14` - a straight clone |
| `FUN_801D5778` | Sends it off screen: seat A becomes the source's seat B, seat B that point minus one display width | `+0x02 <- src+0x0A`, `+0x04 <- src+0x0C`, `+0x06`, `+0x0A <- src+0x0A - 0x140`, `+0x0C <- src+0x0C`, `+0x14` |

None of the three writes `+0x00`, `+0x08`, `+0x0E`, `+0x10` or `+0x12`, so a
destination keeps its own id, box height and frame; only geometry and content
move. The literal `0x140` is 320, the PSX display width, so a launched element
glides a screen to the left.

Call sites inside the battle animation dispatcher
[`FUN_801D388C`](../../reference/functions.md):

- `FUN_801D57E8(0x29, 0x3D)` at `0x801D4414` and `FUN_801D57E8(0x29, 0x3E)` at
  `0x801D4434`, each immediately after `FUN_801D5854(0, 4)` / `(0, 5)`. Records
  61 and 62 are the two fixed target-scope labels - `+0x14` points at the
  `All` / `All Allies` strings and their widths are already filled in - so the
  pair swaps the plaque's content from a measured actor name to a preset label.
- `FUN_801D5778` in two identical loops (`0x801D50A0`, `0x801D50F8`) over `i` in
  `0..3*ctx[+0x1F]`, copying record `0x2B + i` into `0x35 + i` and arming each
  with `FUN_801D8DE8(0x35 + i, ...)` on the same pass. Each unit is three
  consecutive records; with a three-member party the loop writes `0x35..0x3D`,
  and `0x3D` is the straight copy's source.
- `FUN_801D5718(0x2B + 3n, 0x1A)` at `0x801D4458`, with `n = ctx[+0x1F]` - the
  landing counterpart at the end of the same run.

### The record-41/42 shift inside `FUN_801D5854`

When the target changes, the old name plaque slides out as the new one slides in, using two records. The per-actor pose driver
[`FUN_801D5854`](../battle-action-helpers.md#fun_801d5854---per-actor-pose-driver)
shifts between the adjacent records at `0x80076C10 + 0x3D8` and `+ 0x3F0` (41
and 42) on two of its arms (`0x801D5B08..0x801D5BAC` and
`0x801D5C58..0x801D5CE4`; the `0x29` target arm ends at `0x801D5CDC`). This
fixes the 24-byte stride independently of the movers, and it is how
[the target-select plaque](chrome.md#the-target-select-plaque-record-0x29) is seated:

```text
rec42[+0x14] = rec41[+0x14]         ; the outgoing plaque's string,
rec42[+0x06] = rec41[+0x06]         ; its measured width
rec42[+0x02] = rec41[+0x0A]         ; and its rest x, as rec42's seat A
rec41[+0x14] = actor + 0x1BC        ; the incoming actor's display name
w = FUN_80035F04(actor + 0x1BC)     ; measured, not looked up
rec41[+0x06] = w
rec41[+0x0A] = (0xE8 + w/2 < 0x131) ? 0xE8 - w/2 : 0x130 - w
rec41[+0x02] = max(rec41[+0x0A] + 0x80, 0x148)
```

The content box is centred on x = 232 while it fits and right-aligned at
`x + w = 304` when it does not. Seat A is parked at least 8 pixels past the
right edge of the 320-wide display, so the plaque slides in from the right.
The two arms differ only in whose name it is: one resolves the actor through
the 8-slot table at `0x801C9370` by `actor[+0x1DD]`, the other takes the actor
it was handed.

Record 42's seat B stays the disc's `x = 328` (the arm writes its seat A
alone, `sh a0,0x3f2(s1)` at `0x801D5B24`), so a mode-`0` open walks the
outgoing name off the right edge.

The initialised bytes agree that 41 and 42 are a current / previous pair: their
seats are mirror images (41 is `328` at A and `200` at B, 42 is `200` at A and
`328` at B) and their id pairs are each other's byte swap (`0x150F` /
`0x0F15`).

## Arts announcement banner (`FUN_801E2524` / `FUN_801E2650`)

This pair of routines draws the sliding banner `NEW ARTS!!` / `HYPER ARTS!!` / `MIRACLE ARTS!!` / `SUPER ARTS!!`. The texel rows the emitter addresses are the banner words, and the clock it walks is the banner's slide.

`FUN_801E2524` runs once per frame off the battle context and reads two bytes:

| Byte | Meaning |
|---|---|
| `ctx[+0x28B]` | banner stage: `0` idle, `1..=4` live, `5..=8` a cancel that clears the byte and draws nothing, `>= 9` inert without clearing |
| `ctx[+0x28C]` | slide clock, walked by `DAT_1F800393 << 3`, saturating at `0xF0` |

A live frame emits four layers through `FUN_801E2650`. All share `stage - 1` as
the position selector, but each has its own clock `offset`
(`0x30 / 0x20 / 0x10 / 0x00`) and brightness percent (`5 / 10 / 20 / 50`, only
the last opaque). The four are the same banner at four points of its travel, which gives a ghost trail behind the sliding word. The trail is gated off at clock
`0xF0 / 0xE0 / 0xD0` as the banner lands.

`FUN_801E2650` emits two textured `POLY_FT4`s per layer, both at texpage
`0x27` = `(448, 0)` under CBA `0x7703` - the value-readout sheet's page and
sub-palette. The second quad's texel rect is fixed (the sheet's single shared
`ARTS!!`); the first is position-selected. Sheet layout:
[`formats/effect.md`](../../formats/effect.md#the-battle-value-readouts-glyph-sheet-lives-here-too).

Geometry, per layer:

- travel `t = min(ctx[+0x28C] - offset + 0x30, 0xF0) * 2`;
- quad 1 spans screen X `t - bias` to `seam`, quad 2 spans `seam` to `far - t`,
  so the halves march toward the seam as the clock runs;
- both share the vertical band `0x90 - h` to `0xB2 + h`,
  `h = (0x1E0 - t) * 7 / 20`.

| Position (`stage - 1`) | `bias` | `seam` | `far` | Quad-1 word |
|---|---|---|---|---|
| `0` | `0x198` | `0x90` | `0x2D8` | `NEW` |
| `1` | `0x1AC` | `0xA4` | `0x2EC` | `HYPER` |
| `2` | `0x1B4` | `0xAC` | `0x2F4` | `MIRACLE` |
| `3` | `0x1AC` | `0xA4` | `0x2EC` | `SUPER` |

The switch has no default arm, so a position `>= 4` reaches the CLUT /
tpage writes and `AddPrim` with whatever X the recycled packet held.

<a id="the-raiser-and-why-its-three-writes-are-not-alternatives"></a>
### The raiser

`ctx[+0x28B]` has five writers disc-wide (byte scan of `SCUS_942.54` and every
overlay image for `sb ..,0x28b(..)`). Four are in the SCUS-resident anim commit
`FUN_8004AD80` (see `ghidra/scripts/funcs/8004ad80.txt`). The fifth is the
tick's own clear - `sb zero,0x28b(v0)` at `0x801E263C` in `FUN_801E2524`
(PROT 0898), the `5..=8` cancel arm - the only write in the battle overlay and
the only one that stores zero.

The commit reaches the banner block only for a party actor
(`actor[+0x5A] < 3`, `0x8004B6F4`) whose staged id `actor[+0x1DA]` is the
SpecialStarter `0x1A` (`0x8004B6E8` bounds out anything below `0x10`,
`0x8004B720` selects the id) - the same arm that freezes every actor's `+0x21D`
animation rate. Inside it three writes run in sequence, so a later one replaces an earlier one:

| Site | Condition | Banner |
|---|---|---|
| `0x8004B774` | the per-seat flag `ctx[+0x28D + slot]`, raised by the queue builder `FUN_801EED1C` at `0x801EF5A8` | `3` `MIRACLE` |
| `0x8004B80C` | the queue-builder side-array word `0x801F6990 + (ctx[+0x15] - 1) * 4` is non-zero | that word's low byte |
| `0x8004B87C` | the byte is *still* `0` | `2` `HYPER` |

In every case `0x8004BB44` clears the slide clock `+0x28C`, so a raise restarts the slide.

The side array's two marks are the two remaining stages. The build loop's `1` is `NEW` (`0x801EF788`) and the Super
tail-replace's `4` is `SUPER` (`0x801EFBA8`). Each mark is its banner's stage byte, which the draw turns into the position index as `stage - 1`.

The fourth site is the commit **prologue** (`0x8004ADBC..0x8004ADE8`), ahead of
every other write in the routine: a commit that lands on the actor the context
is already running (`actor[+0x5A] == ctx[+0x13]`) while a banner is live writes
`banner + 4` and clears the clock, asking the next frame to retire the banner
through the `5..=8` band.

**Fanfare.** The raises queue the per-character Arts fanfare through
`jal 0x8004FCC8`, not all on one cue:

| Raise | Cue |
|---|---|
| `MIRACLE` (`0x8004B7D0`) and side-array (`0x8004B840..0x8004B868`) | fixed `0x101` / `0x111` / `0x121`, selected through `0x8007BD10 + ctx[+0x13]`; a commit that hits both fires two |
| `HYPER` default (`0x8004B87C`) | reads the art byte `actor[+0x1DF + ctx[+0x15]]` (`0x8004B8E0`), matches it against `0x1C` / `0x1D` / `0x1E` and picks a cue with a coin flip (`FUN_80056798`, `0x8004B91C`); any other art byte fires none |
| prologue retire | none |

The cue bank is documented in `legaia_art::hyper_fanfare`.

**Port.** `engine-battle-vm::battle_action::flash_ramp` (`step_flash_ramp` +
`flash_quads`), with the raiser and the cancel as `banner_on_starter_commit` /
`banner_cancel_on_commit`, called from the engine's own commit
(`World::commit_staged_battle_anim_at_boundary`, beside the slow-motion arms -
see [Arts presentation](../battle-actor-rendering.md#arts-presentation-slow-motion-and-after-image-ghosts)).
`World::tick_arts_banner` steps the clock once per battle frame, by that frame's
step, as the draw tick does (`jal 0x801E2524` at `0x80048140` in `FUN_800480D8`,
gated to the first body drawn), and `World::battle_arts_banner_quads` is the read
both hosts draw through (`legaia_engine_ui::battle_numerals::arts_banner_prims`).
Walked by the frame step on every vsync, the slide would run three times
retail's speed on a step-`3` frame (retail's banner takes about forty vsyncs to land).
Grade `disassembly` (the call site) and `capture` (the films).

#### Clock on the raising pass

The banner is first drawn at clock `0`. The emitter draws every layer before it walks the clock (`0x801E2560..0x801E25FC`, then
`0x801E2600..0x801E2630`), and the draw tick runs behind every node tick of its pass
(`jal 0x801E2524` at `0x80048140`, after the cast tick at `0x80048130`). The pass whose
node tick raised the banner, through the SpecialStarter commit that clears the clock,
therefore draws it at `0` and walks it by that pass's own step. Thunder Punch's
`--retail-parts` recording raises on a step-`3` pass at vsync `6` and reads `24`, `56`, `88`
on the passes after, `32` a step-`4` pass.

On retail's cadence the port steps the clock in the pass's draw, behind the cast tick
(`World::tick_battle_anim_pass`), and draws the clock that draw read before its walk
(`BattleState::arts_banner_drawn_level`). Stepping it ahead of the node ticks would
draw `32`, `64`, `96` where retail draws `24`, `56`, `88`, a raise step's `8` units
(`16` pixels of travel) ahead for the whole slide. The Hyper and Super Arts films score
Thunder Punch `.974`, Frost Breath `.977` and Dragon Fangs `.915`. Grade `disassembly` (the call order) and `capture` (the
clock words and the films).

<a id="battle-hud-model"></a>

# Cutscene: inline narration and the crawl roller

Part of [cutscenes](../cutscene.md): the narration format and `FUN_80037174`'s crawl roller, its operands and the Seru caption.

<a id="inline-narration-format"></a>
## Narration format

Narration is carried as inline text pages inside the timeline script, not as a `MES` text id. A
**crawl block** is introduced by field-VM op `0x4C` in its outer-nibble-8 form with an extended
target `tt`, the cutscene context `0xF8` in the opening:

```text
0xCC tt 0x80 N          ; op (0xCC = 0x80|0x4C extended), N = page count
1F <ascii…> 00          ; page 1
1F <ascii…> 00          ; page 2
…                       ; N pages total
```

Each page is framed `0x1F <glyph bytes> 0x00`. The bytes are printable ASCII, plus the font's
accented cells `0x80..=0xBF` on the French, German, Italian and Spanish discs, and the dialog
renderer's two-byte name escapes (`0xC1..=0xC7` and an operand byte, any value) are allowed
inside. The page count `N` equals the number of framed pages that follow, which validates the
parse.

### Crawls on an actor's context

A crawl can run on any actor. The op's arm (`0x801E1ECC..0x801E1FBC` in `FUN_801DE840`)
halt-acquires the context it runs on (`ori v0,v0,0x400` at `0x801E1F24`), allocates the roller
over the pages, and reads the target for nothing else. A record waits for its crawl by testing
that context's halt bit (`B3 06 0A` in `vozz`), which the roller clears as it retires its last
page.

Five records outside the opening open one on an actor's context: `town0b` `P2[23]` (`0x5B`),
`rikuroa` `P2[54]` (`0x05`), `vozz` `P2[17]` (`0x06`, Ozma's speech as he hatches), `ropeway`
`P2[31]` (`0x21`) and `map01` `P2[39]` (`0x12`). A retail recording of the `vozz` beat holds the
record on that test for the whole crawl.

The engine's timeline keeps the crawl's target (`CutsceneTimeline::narration_target`) and holds
the test on it, and resolves each page's name escapes through the live name tables
(`World::narration_page_text`).

The context need not be a modal timeline. `rikuroa` `P2[54]`, Terra's speech to Noa after the
Genesis Tree revives, is spawned by the scene's entry script (`44 60`, once `0x2C9` is up), which
the engine runs as a helper context beside the field rather than as the modal timeline; the arm
opens the roller the same way from it. Both installs parse the record's narration blocks
(`World::install_helper_record`, `World::install_cutscene_timeline_record`).

### Title cards

A **title-card block** `[0xCC 0xF8 0x89 b1 b2]` carries the same page framing (after an optional
short placement word), and its pages are the rows of a dialog box that turns itself. A later card
block whose pages are blank scrolls the card out. `map01`'s fly-in uses it for the "twilight of
humanity" card and its clear.

The block is the dialog pager's automatic press, op `4C 89` on the cutscene context
(`_DAT_80073F00 = b1 | b2 << 8`,
[menuctrl](../script-vm-menuctrl.md#4c-89-the-dialog-auto-press)), followed by an ordinary text
segment. The runner parks the record on that segment until the pager has opened the box, typed the
lines and pressed for itself, as it does for any text. The engine runs the same pager over the
lines (`CutsceneTimeline::card_pager`, the held rows in `card_held_box`) and both hosts draw it as
the reading box it is (`World::card_pager_panel`, `dialog_screens::dialog_snapshot`): the record
waits as retail's does, and the box types, holds and scrolls as any box. Pinned by
`engine-session/tests/opening_title_card_pager_disc.rs`. The other cards on the disc (`concend`,
`dream`, `jouine`, `noaru`, `uru`, `urudre2`) set a press of `120` to `300` frames and hold their
records for it.

The pager states of `map01`'s card are in the [case notes](case-notes.md#title-card-timing).

Where a card sits, and whether it wears the box's frame, is the scene block's box register
(`*0x801C6EA4 + 0x10 / +0x12 / +0x14`), which the pager reads on every call and field-VM op `0x4F`
writes ([the reading box](../field-menu/other-windows.md#dialog-reading-box-fun_801d84d0)). The
opening's cards run `4F 01 38 5A`: no frame, rows from `(0x38, 0x5A)` at the pager's 15-line
pitch. `uru` `P2[36]` and `noaru` `P2[31]`'s second card run `4F 01 26 10`, frameless rows at the
box's usual seat, and `jouine` `P2[16]` runs `4F 01 58 58`. A card whose record writes no `4F`
(`dream`'s four, `urudre2`'s, `concend`'s, `noaru`'s first) is an ordinary framed box at the top of
the stage that the script turns. Grade `disassembly` for the register's reader and its two writers;
retail recordings of `map01`'s card on the NA and the Spanish disc put the ink of its three lines
at `y = 92`, `107` and `122` from a left edge at `x = 56`, which is that register's seat.

Every card on the NA disc has been seen in a retail frame, where this rule puts it and with no page
mark:

| Card | How it was recorded | Box |
|---|---|---|
| `map01` `P2[38]` | new game from a cold boot | frameless, `(0x38, 0x5A)` |
| `dream` `P2[4]` | the dream played forward | framed, top |
| `noaru` `P2[31]`, first | cutscene film `noaru_p2_31` | framed, top |
| `dream` `P2[1]`, `P2[2]`, `P2[3]` | spawned | framed, top |
| `urudre2` `P2[9]`, `concend` `P2[0]` | spawned | framed, top |
| `noaru` `P2[31]`, second; `uru` `P2[36]`, all five | spawned | frameless, `(0x26, 0x10)` |
| `jouine` `P2[16]` | spawned, after a door rewritten to `jouine` | frameless, `(0x58, 0x58)` |

*Spawned* means the record was called up in a retail state standing in its scene, from just before
the card (`scripts/pcsx-redux/autorun_record_card_film.lua`). Retail's field VM, pager and
renderer draw it, but the story did not lead there: it shows how the card is drawn, not when.
`dream` `P2[2]` and `P2[4]` type their first line under the rows the `0x24` box before them left
and scroll those out, and the engine's frames do the same. The Spanish disc's records write the
same 32 `4F` triples as the NA disc's, at the same records.

On a PAL disc a pager row's glyph cells draw one row above their pen (`Font::pager_row_lift`): the
PAL dialog face holds its capitals a row lower in the cell than the NA face. Cold-boot recordings of
the French, German, Italian and Spanish discs all start the ink of `map01`'s card on rows `92`,
`107` and `122`, as the NA disc does, and the engine's card has the same ink rows and columns as
the first three. The Spanish recording puts an ordinary reading box's ink there too (a Rim Elm
talk, box at `y = 16`, ink from row `18`). Grade `capture`; the PAL renderer's own store has not
been read, and `map01`'s is the only card recorded on a PAL disc.

Because the card is the pager's box, five rules follow:

- Any context waits on its card. The runner parks every engaged context on its text, so a helper
  record's card holds that record exactly as the modal timeline's does. `uru` `P2[36]`, Tieg's
  parting words, is spawned by his talk (`44 54`) and runs as a helper context; its five cards set
  `180` frames each, and the box after them is Gala's waking line.
- A typed page waits for the press. State `0x19` holds every page end, the last one included, so a
  card's record resumes on the automatic press, not when the typing ends.
- A card's lines load into the box the record left up. A `0x24` box just before a card (`dream`
  P2[2] and P2[4]) hands the card its rows, as it would any next line, and is not drawn on under
  it.
- A card's box takes the format the record writes ahead of its lines. The VM runs the ops between
  the press and the first line before the runner parks on it, so a `4C E0` there formats the
  card's box. `noaru` `P2[31]`'s "Songi" card sets `4C E0 00`, the instant-page latch: retail's
  pager enters the line whole and waits its `120` press from the next frame (states `2`, then
  `0x19` for `120` vsyncs). The card install applies each such `4C E0`
  (`World::write_dialog_window_format`).
- The press closes the card unless the page ends on a `0x24` continuation (`map01`'s card, whose
  rows the blank card scrolls out), and an ordinary line that loads into the box replaces it. The
  play hosts give the field a neutral pad while a card is up (`BootSession::claim_tick`), so a
  card left up past its box would leave the next box waiting for a press that no button delivers. Pinned by
  `engine-session/tests/uru_tieg_fire_droplet_disc.rs`, which drives the record through
  `claim_tick` as both hosts do, and for every other helper record with a card (`concend` P2[0],
  `dream` P2[1..4], `jouine` P2[16], `noaru` P2[31], `urudre2` P2[9]) by
  `engine-session/tests/helper_card_records_disc.rs`.

### Parser

The parser is
[`legaia_scene_formats::cutscene_text`](../../../crates/scene-formats/src/cutscene_text.rs)
(`parse_narration` / `narration_pages`), which distinguishes `NarrationKind::Crawl` (`op0 = 0x80`)
from `NarrationKind::Card` (`op0 = 0x89`); the engine surfaces a card via `World::cutscene.card`.
It decodes the runtime disc bytes - no narration text is in the repo. `opdeene` carries two crawl
blocks, 14 + 8 pages. Inspect with:

```bash
legaia-engine man-scripts --scene opdeene --disc "<disc>.bin" \
  --narration --disasm-partition 2
```

The disc-gated test `crates/engine-scene/tests/opdeene_narration.rs` checks the structure (two
blocks, 14 + 8 pages, every page non-empty ASCII, declared count matches decoded), and
`actor_crawl_narration_disc.rs` the `vozz` block on actor `0x06` and the list of actor-context
crawls.

<a id="narration-playback---the-crawl-roller-fun_80037174"></a>
## Crawl roller (`FUN_80037174`)

The narration scrolls from the bottom of the screen upward. The `[CC F8 80 N]` op spawns an
on-screen-text actor whose handler is `FUN_80037174` (SCUS-static):

- One roller actor holds all `N` pages of a block and runs as a **child context**. The parent
  timeline keeps executing while the pages scroll, so the camera cuts, fades and `WaitFrames`
  authored between crawl blocks play under the text. (A cold-boot capture of `opdeene` crawl 1
  shows the eye cut from an establishing shot through the Genesis-grove foliage to the villager
  tableau while the crawl scrolls; probe
  [`autorun_crawl1_capture.lua`](../../../scripts/pcsx-redux/autorun_crawl1_capture.lua).)
- The spawn is a halt-acquire on its target, the player (`ori v0,v0,0x400` at `0x801E1F24`), and
  the roller clears that bit as it retires its last page. A second block's spawn therefore retries
  until the first roller is gone, and two rollers never stack.
- Each line is drawn centered with **all glyphs at once** (no typewriter), scrolling upward
  inside a clipped window; several lines are visible at once.

<a id="geometry-and-speed-come-from-the-scene"></a>
### Scroll geometry and speed

Each scene sets its own crawl window and speed. The roller reads a config block through
`*0x801C6EA4` (`+0x4C` window top, `+0x4E` line slots, `+0x50` scroll divisor, `+0x52` release
count). The scene reset `FUN_8003A024` stores `0x40 / 8 / 4 / 0` and a `CC F8 E8` seed op
overwrites the first three. A `4C E8` release count is block state too, so it dies with the scene:
`map01`'s closing release of 5 must not reach a later scene's crawl. Every crawl block on the disc
runs on a seed op placed immediately before it, or on the one an earlier block of the same scene
left:

| Scene | Seeds (`top / slots / divisor`), in script order |
|---|---|
| `opdeene` | `0x40 / 8 / 4` (all three words zero - the defaults) for both blocks |
| `opstati` | `0x80 / 5 / 5`, then `0x80 / 5 / 4` |
| `opurud` | `0x80 / 4 / 4` twice, then `0x80 / 4 / 3` (the second block reuses the first seed) |
| `map01` | `0x80 / 5 / 4` |

The line pitch is a fixed 16 (retail `addiu s3,s3,0x10`). The scroll advances with the adaptive
frame step `DAT_1F800393`: the accumulator gains it each frame, and the crawl climbs a pixel when
it reaches the divisor, dropping the remainder.

At frame step `3` and divisor 4 the crawl climbs a pixel every two frames, or 10 px/s. The
cold-boot `opdeene` capture (`s1_newgame_field`) holds the frame-step floor `DAT_8007B9D8` at `3`
and a live roller's accumulator at `3` one frame after a step, so at divisor 4 the crawl climbs a
pixel every two frames - 10 px/s. The same capture pins the roller's `n + 1 = 9` slot states and
its sub-scroll. The floor's writer is the scene: `opdeene`'s prescript record 16 opens with
move-VM ext sub-op `0x2F` operand `3` (stored to `DAT_8007B9D8` at `0x801D45E4`, PROT 0897). The
engine's field scene entry installs the loader's `2`, the stager raises it to `3` before the first
crawl opens, and the roller takes the world's cadence at open.

The narration does not hold back the `town01` hand-off. The roller is timer-driven, and the intro
skip fires mid-narration too
([`World::take_prologue_handoff`](../../../crates/engine-core/src/world/narration.rs) tears down
the playing narration / card / timeline wholesale).

<a id="where-a-record-waits-for-its-crawl"></a>
### Waiting for a crawl

A record that needs its pages to finish waits on `B3 F8 0A`, the halt-bit test on the player.
Nothing else holds the parent, and the terminal SceneChange does **not** wait for a roller. A
per-vsync capture of the zero-input chain (`scripts/pcsx-redux/autorun_opdeene_pacing.lua`: record
PC + roller retire count + scene label) shows the three cases:

| Record | Behaviour |
|---|---|
| `opurud` | parks on `B3 F8 0A` (`+0x491`) until its 5-page roller retires the last page; runs its `3F` four vsyncs later |
| `opstati` | runs its `3F` 70 vsyncs after its roller ends |
| `opdeene` | carries no such test: its `3F` executes with the 8-page Seru-history roller three pages short of retiring, and the scene load tears the roller down with the rest of the actor pool |

The engine's stepper has the same two holds: at a **new** block's op while a prior roller still
scrolls, and at a `B3 F8 0A` while any pages are still up. It does not park at the crawl op or at
the terminal SceneChange. Parking at the crawl op would serialize the roller against the authored
tail: `map01`'s fly-in record follows its final crawl with `WaitFrames` 600 + 330, and the retail
leg span only fits those waits running concurrent with the roller.

Retail has no hidden per-context parallelism beyond this: its actor lists are walked in full every
frame (`FUN_8002519C`), so the timeline, the crawl roller and the camera mover each get one
run-until-yield slice per frame, and the engine runs them the same way. The durations are in
display frames; see [Record pacing](record-pacing.md).

<a id="roller-op-operands-ghidra-traced"></a>
### Roller op operands

The spawner and the geometry config are two distinct sub-ops of field-VM op `0x4C` (`MENU_CTRL`),
dispatched by `switch(op0 >> 4)` then `switch(op0 & 0xF)` inside `FUN_801DE840`
(`see ghidra/scripts/funcs/overlay_0897_801e0c3c.txt`). Both take the cross-context target `0xF8`
(the player / camera-anchor actor).

#### Spawn: `CC F8 80 N`

Op0 is `0x80`: outer nibble `8`, sub `0`. `N` is the page count. The op allocates a child actor
from the template `DAT_801F28A0` (via `FUN_80020DE0`, which copies template `+0x8 = FUN_80037174`
into the actor's handler word `+0xC`), points the child's script pointer `+0x90` at the operand's
`N` byte, and leaves the following bytes framed `[N][page0]…[page(N-1)]`. The parent then measures
each of the `N` pages (`FUN_8003CA38`) to advance its own PC past the whole block and continues.
The roller reads `N` back as the first byte at `+0x90`.

#### Geometry config: `CC F8 E8 …`

Op0 is `0xE8`: outer nibble `0xE`, sub `8`; the op is 10 bytes. The handler at `0x801E3378`
advances the PC by `0xA`, then fetches four signed-16 LE words at operand `+1/+3/+5/+7` via
`FUN_8003CE9C`. `word3` is a selector only - it is never stored:

| `word3` | Action | Store address |
|---|---|---|
| `0` | seed the three geometry words at `_DAT_801C6EA4`: `+0x4C = word0`, `+0x4E = word1`, `+0x50 = word2`; a source word of `0` takes the default `0x40` / `0x08` / `0x04` | stores `0x801E34B0/B4/BC`, defaults `0x801E348C/98/A4` |
| `1` | find the live roller by handler (`FUN_8003CF04`), then **pause** it (`word0 == 0`: actor `+0x10 \|= 0x80000`) or write the stop trigger `+0x52 = word0`; with no live roller (`beqz` at `0x801E33DC`) nothing is written | `0x801E3408` / `0x801E3414` |
| `2` | **resume** the roller (clear `+0x10 & ~0x80000`) | `0x801E343C` |
| `3` | unlink the child and raise the terminal-kill flag (`+0x10 \|= 8`) | `0x801E347C` |

Two similar addresses are easy to confuse with these. Op0 `0x88` (`4C 88`, nibble-8 sub-8) is a
different op that writes `_DAT_80084628/80084624/8008462C`. `FUN_8003CF04` is a list **finder**
(walks `0x8007C34C` matching `node[+0xC] == handler && !(node[+0x10] & 8)`), not a kill function.

The seed words mean the following (from the roller `FUN_80037174`'s reads; `_DAT_801C6EA4` holds a
**pointer** to the seed block, re-loaded with `lw 0x6ea4` before each read):

| offset | role | default |
|---|---|---|
| `+0x4C` | window **top Y**. Slot `i` draws at `Y = (+0x4C) - subscroll + 16*i` (`0x80037554..0x80037564`, `+0x10` per slot at `0x8003760C`), centred at `X = (0x140 - width) >> 1` past its lead byte (`0x80037588..0x800375AC`); see [the line position](#the-crawl-lines-x). | `0x40` (64) |
| `+0x4E` | **line-slot count** `n`. The roller keeps `n + 1` slot states at `actor+0x80…` (`0xFF` empty, `0xFE` blank page, `1` text; written at `0x800373A8`). | `0x08` (8) |
| `+0x50` | scroll **divisor**. A per-actor accumulator (`actor+0x50`) gains the frame step `DAT_1F800393` each frame unless `+0x10 & 0x80000` (`0x80037228..0x80037250`); on reaching `+0x50` it resets to zero and the sub-scroll `actor+0x9E` (0..15) steps (`0x80037254..0x8003727C`). The first pass primes the sub-scroll at `0xF` and the accumulator at the divisor (`0x800371C4..0x800371DC`), so the first page enters at once. | `0x04` (4) |
| `+0x52` | **release line count**. With it non-zero and slot 1 occupied, the roller pauses itself (`actor+0x10 \|= 0x80000`) and clears `+0x52` when the pages retired so far (`actor+0x6A`, plus one if slot 0 is occupied) equal it (`0x800373BC..0x80037428`). Written only by the `word3 == 1` sub-mode. | `0` |

Lines enter and leave a clip window a pixel at a time. The window is `Y` from `(+0x4C) + 4` to
`min((+0x4C) + 16*n - 1, 0xE8)`, `X` from `0` to `0x13F`. It is a `DR_AREA` pair the roller links
after its lines (`0x80037610..0x800376D4`), so it executes before them, and a second pair
restoring the draw environment's area linked ahead of them (`0x80037434..0x800374D4`).

A full 16-pixel climb shifts the slot states up one, counts a retired page when slot 0 held one,
and admits the next page at slot `n`. The block ends when the retired count reaches the page
count: the roller clears its parent's `+0x10` bit `0x400` and kills itself.

The parent is the roller's `+0x94`, the context the crawl op halt-acquired (`sw s5,0x94(v0)` at
`0x801E1F80`); with it null the clear is skipped (`beq a0,zero` at `0x800376FC`). The `4C E8` kill
(`word3 == 3`) frees the same word before it raises `+0x10 |= 8` (`0x801E344C..0x801E3468`), and a
block of no pages retires on its first pass.

The port keeps the link as the roller's parent (`CutsceneNarration::with_parent`, the op's target
byte): a target the channel set carries has its `0x400` raised at the op and cleared by the
retirement or the kill (`World::release_crawl_parents`), so a record's `B3 <id> 0A` reads that
word and an explicit `B2 <id> 0A`, the one cross-context op the halted-target early-out lets
through, frees the wait under the scroll. The player keeps no `+0x10` word in the port, so a
`B3 F8 0A` wait reads the roller. Both roller differentials compare the release.

<a id="the-crawl-lines-x"></a>

<a id="the-lines-x"></a>
#### Line position

A line sits one pixel left of `160 - advance / 2`, whatever its advance's parity, because the
measured width includes the page's lead byte. The roller measures the whole page, its `0x1F` lead
included (`jal 0x80035F04` with `a0 = s1` at `0x80037588`), and draws from the page's second byte
(`a0 = s1 + 1` at `0x80037594`) at `x = (0x140 - width) >> 1`. The measure walks every byte to the
`0x00`, so the lead adds `widths[0x1F] + DAT_800740E8 + 1`: the SCUS width byte for `0x1F`
(`0x80073F3B`) is `0` and the glyph pad reads `0` under the crawl, one pixel in all. The port's
rule is `engine-ui::crawl_line_left_x`, which the retail differential holds to `FUN_80035F04`
(`a_crawl_page_measures_its_lead`).

Centred on `160`, every line of `vozz_ozma_hatching_crawl` stands one pixel right of retail's.
Placed this way the text columns coincide and the state's image reads `.953`, against `.942`
centred. Grade `disassembly` + `capture`.

#### Port

[`CutsceneNarration`](../../../crates/engine-field/src/cutscene_narration.rs) is the port; its
`RollerSeed` is read off the seed op before each block.

Both hosts draw the crawl through `engine-screens::field_screens::cutscene_narration_stage_draws`,
which cuts every glyph quad to the clip window's rows, so a line entering at the foot or leaving
at the head shows the part inside, as retail's `DR_AREA` pair leaves it. The area's rows are
absolute (`top + 4 + 240 * buffer`, `0x80037660..0x80037698`) while the glyph sprites take the
field's draw offset `(0, 4)`, so on screen the window is `top..bottom - 4`: a display-crop of a
retail state in `opdeene`'s first crawl holds its text on rows `64..=187`, and a line enters four
rows later than the window the roller computes would let it (`RollerSeed` keeps the computed
window, `stage_clip_window` the shown one). It draws in the dialogue white (`(206, 206, 206)`, ink
7), the colour a retail film of `opdeene`'s first crawl reads off every glyph.

The roller counts display vsyncs: `World::tick` is one retail vsync and hands it
`display_frame_step`, and the roller runs one pass of the handler per `frame_step` vsyncs (the
cadence it was opened at), adding that step to its accumulator the way retail adds `DAT_1F800393`.
Disc-gated `crates/engine-scene-host/tests/opdeene_narration_playback.rs` cold-boots `opdeene` and
drives the crawl blocks to completion; `opening_full_chain_e2e.rs` asserts the block cadence
across all five scenes.

<a id="the-single-line-balloon-is-a-different-op"></a>
### Single-line balloon (`4C E1`)

The single-line balloon is a separate op from the crawl. `4C E1` (spawner `FUN_8003C764` → handler
`FUN_801DA7F0`, dispatcher case at `0x801E30B8` / `C8`) draws one centered line:
`X = (320 − width)/2`, `Y = 180`, a 120-frame timer, killing its predecessor (in `FUN_801DA7F0`'s
own first lines), and ending early when the player-engaged flag `_DAT_8007C364 +0x10 & 0x80000`
re-raises after the spawning engagement drops. Port: `legaia_engine_dialog::text_balloon`.

<a id="the-it-was-the-seru-caption-is-an-image"></a>
### The "It was the Seru." caption

The caption between `opdeene`'s two crawls is an image, not text. It shows as a centered line over
the villager-tableau shot, and no font string or balloon is involved. It is a baked **112×32 4bpp
TIM** (two CLUT palettes - the fade steps) in the `opdeene` geometry pack **PROT entry 0749** at
LZS-decoded offset `0x01EC30`, VRAM `fb=(384,0)`, among that pack's scene textures
(`tim-scan extracted/PROT/0749_opdeene.BIN`). The scene renderer draws it as a screen-space
textured quad.

<a id="who-draws-it"></a>
#### Drawing parts

Two move-VM stager parts draw it: records 21 and 22 of `opdeene`'s stager bundle, spawned as
children (`25 15`, `25 16`) of record 20, itself a child (`25 14`) of record 4, which the opening
timeline `P2[18]` installs at `+0x65D` (`34 30 03`).

Both programs open `07 (0, 0, 792)` / `(1, 1, 792)`, `15 0400` (camera-locked,
[renderer](../renderer/view-matrix.md#camera-relative-nodes-fun_8001cf50)), `23` (the draw-kind-4
sprite arm: the 112x32 rect at tpage `6`, CLUT `0x40` = `(0, 1)`), then `0C` with colour word
`0xC9..` / `0xCA..` - ABR `1` for the face, ABR `2` for the shadow one pixel down-right - and
level `0xFFF` (fully cued to black), and `0D FFBC` ramps the level to `0`: the fade-in. The
`new_game_cutscene_intro_a` capture holds both nodes on the actor lists (`+0x56 = 4`,
`+0x9E = 0x4000`, `+0x52 = 0x400`) and their two `GT4` packets in the ordering table, shadow
first. The engine spawns and draws the same two parts
([`effect_sprite_arm`](../../../crates/engine-effects/src/effect_sprite_arm.rs)); the image-blit
overlay below predates that and still draws its own fade on a beat of its own, about 160 frames
ahead of the parts.

#### Evidence

Cold-boot probes in `scripts/pcsx-redux/` rule out every text path:

- Text-path census (`autorun_text_census.lua`): over the whole `opdeene` leg the only text
  renderers that fire are the crawl roller `FUN_80037174` and the MES glyph renderer
  `FUN_80036888`, rendering only the 22 ASCII crawl pages (resident at `0x80109D89` /
  `0x8010A581`). The balloon spawner `FUN_8003C764`, text-actor register `FUN_8003541C`,
  single-line `FUN_8003CC98` and dialog-glyph emitter `FUN_8003C1F8` fire zero times.
- Blit census (`autorun_seru_blit_probe.lua`): the image-blit `FUN_8002BDC4` and icon drawer
  `FUN_8002C488` also fire zero times, and no MES rendering happens during the caption window.
- A full-RAM dump during display finds the string in no encoding (ASCII, 2-byte-glyph or
  interleaved) - the pixels live only in VRAM.

#### Port

The host draws the caption as one centered, alpha-tinted sprite. On entering `opdeene`,
[`cutscene_caption::decode_opdeene_caption`](../../../crates/engine-scene/src/cutscene_caption.rs)
locates the TIM in PROT 0749's LZS sections and decodes it to RGBA (its background palette entry
is `0x0000`, so `psx_tim::decode_rgba8` gives it alpha 0), stored on `World::cutscene.caption`.
[`World::tick`](../../../crates/engine-core/src/world/frame_tick/mode_tick.rs) fades
`caption_alpha` in after the first crawl block scrolls out (`World::cutscene.narration_seq == 1`
and narration inactive) and back out after a ~2 s hold (`CAPTION_HOLD_FRAMES`) or when the second
crawl opens, whichever comes first. The host uploads the image once as a sprite atlas and emits
one centered, alpha-tinted `SpriteDraw`. Disc-gated oracle:
`crates/engine-scene-host/tests/opdeene_caption_playback.rs`.

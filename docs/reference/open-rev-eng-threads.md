# Open reverse-engineering threads

The live reverse-engineering **questions** about Legaia's runtime: what is
settled, what remains, and what evidence would close each one. It is the short
page of a three-page register - most questions about the retail game are
answered, so the bulk of the register is the settled and falsified pages.

## What this page is for

Before starting a hunt, look for it here. If the question is not on this page,
it is probably already answered or already disproved - the two companion pages
below hold those, and checking them first is cheaper than re-deriving them.

| Page | Holds | Read it when |
|---|---|---|
| This page | Live hunts: `open`, `partial`, `mostly resolved` | You are picking up work, or want to know whether a question is still contested. |
| [`re-settled-threads.md`](re-settled-threads.md) | Answered questions, each carrying an evidence grade | You need the answer to something, or you are about to build on a claim and want to know how firmly it is pinned. |
| [`re-do-not-re-walk.md`](re-do-not-re-walk.md) | Falsified hypotheses, reasoning intact | A reading of the bytes looks obvious and you want to check nobody has already disproved it. |

A closed thread leaves this page: its answer moves to the settled register, and
a reading it disproved moves to the falsified register with its reasoning.
Nothing on any of the three pages counts ports, tests, or coverage. Captures
and disassembly dumps live in the linked docs and under `ghidra/scripts/funcs/`.

## What an evidence grade means

Every settled row carries one of four grades, naming what its own stated
evidence rests on:

| Grade | The row cites |
|---|---|
| `disassembly` | Instructions, addresses, opcode encodings, branch or store sequences. The strongest grade. |
| `capture` | A runtime capture, save state, probe, firehose, or disc-derived oracle. |
| `decompiled-C` | Ghidra's C output, a `FUN_x(...)` call signature, a Ghidra label or plate comment, or a claim about store order / store count / a boolean operator with no instruction behind it. |
| `inference` | Reasoning from surrounding facts, corpus absence, or analogy, with no direct evidence cited. |

`decompiled-C` marks a claim **nobody has confirmed against instructions** - not
a claim known to be wrong. The C is a rendering: dropped register arguments,
`||` printed as nested `if`s, reordered or omitted stores, and hand-written
Ghidra annotations read as fact have each put a wrong statement on these pages.
The catalogue of those rendering artifacts, which is also the grading rubric, is
[`ghidra.md` § decompiler artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims).
When a `decompiled-C` row is load-bearing for something you are about to build,
re-derive it from the disassembly first.

## Status conventions

| Status | Meaning |
|---|---|
| **open** | Active hunt. A concrete next step exists; the row names it. |
| **partial** | The main result is pinned; a residual sub-question remains. |
| **mostly resolved** | The mechanism is pinned; one leg is unconfirmed. |

A row may qualify the status in parentheses - `partial (transcode closed)`,
`open (narrowed)` - naming how far it got.

## How a thread is laid out

Each area below holds a table of one-line rows with four cells: the question,
its status, what is known with its evidence grade, and the concrete next step
that would close it. An area with no live hunt says so and points at the settled
and falsified pages for that area. The measurements behind a row live in a `###`
write-up after the table, which the row's last cell links to; a write-up opens
on what is **Known** and ends on the **Next step**.

## Recently corrected

Readings a re-audit against the disassembly or a capture recently overturned.
They are listed here as well as in the registers, because a claim that was wrong
once is the cheapest place to look for a claim that is still wrong. The list
stays short: an older correction leaves it and keeps its row in the
[settled](re-settled-threads.md) or [falsified](re-do-not-re-walk.md) register.

- **The dance hall's top band was draw order, not beam edges.** The open
  reading took the beams' error over the stage sign as which pass draws them.
  Set packet by packet against the displayed pass's table, the engine's beams
  stand on its corners; the table links them nearer than the sign's letters
  and draws them over it, where the port's per-pixel depth cut them at the sign.
  The hall goes through the field's per-prim leaves (`FUN_80043390`), so PSX
  mode links it per primitive (its floor records at their farthest corner) and
  `minigame_dance_retail_go_out` reads `1.000`
  ([settled](re-settled-threads/rendering-camera.md#threads)).
- **The pad exchange is half a blank's interrupt, not a small part of it.**
  The interpreter's notes read the SIO exchange it skips as small beside the
  rest of the vertical blank's interrupt. A PCSX-Redux profile of the handler
  `FUN_8006D030` (which the kernel runs when the verifier `FUN_8006CFC8`
  returns `1`) reads `12658` cycles a blank, flat, against the handler's own
  `12700`: `5.9` hblanks a blank that no interpreter run had carried
  ([a pass's window](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)).
- **A semi-transparent quad links at its four corners' mean, not at each
  triangle's centroid.** The blend pass read the centroid as "the GTE avg-Z the
  table bins on"; the quad leaf `FUN_80043C6C` runs `AVSZ4` over all four
  saturated `SZ` (`0x80043D58`), so a split quad's halves share one key. On
  Mystic Shield's degenerate fan quads the centroid sorted the pit over the smoke
  ([renderer port](../subsystems/renderer-port/link-order.md#the-battle-sorts-by-each-primitives-link)).
- **Zenoir's creature cannot step over its victim.** The step-over reading took
  the range window as the victim's size alone (`14 * 16`, 448 across) against a
  510-unit stride. `FUN_8004E2F0(7, victim)` also sums the creature's size, read
  off its cast record through `0x801C9348[4]` (`30` for Zenoir), so the window is
  `(30 + 14) * 3 / 5 * 16 = 416` either side, and arm 8 exits on every walk
  ([settled battle](re-settled-threads/battle.md)).
- **The member who finished the fight strikes the victory pose, not the leader.**
  The action SM's victory arm writes the acting slot `ctx[+0x13]` last:
  `FUN_801E295C`'s `s5` is `ctx + 0x11` (`0x801E2994`), so its `sb v1,0x2(s5)`
  stores (`0x801E66EC`, `0x801E6740`, `0x801E6760`) are `ctx[+0x13]` stores. A
  search for `0x13(` offsets missed them and read the leader as the poser
  ([settled](re-settled-threads/battle/actions.md#battle-end---the-results-sequencers-timeline-and-who-strikes-the-pose)).
- **Worn gear teaches a summon, and the port never ran it.** The stat aggregator's
  grant and revoke scans were documented and tagged, but no code wrote the spell
  list: a Talisman taught nothing and a final-form Ra-Seru no Meta, Terra or Ozma.
  Running `FUN_80042558` off the disc against the port showed it, and the same
  instrument showed level-ups never rolling their stat spread
  ([method](../tooling/retail-kernel-differential.md)).
- **The record's `+0x08` array is spell experience, and `+0x00` / `+0x04` are XP
  words.** `FUN_801E70BC` compares it against `0x8007656C` (`lw 0x5D0(v0)` at
  `0x801E7208`), so "no consumer has been traced" was stale
  ([battle.md](../subsystems/battle.md#the-three-parallel-spell-arrays)).
- **The gold shop's 99 cap lives in the list, not the stepper.** The glitch
  page read the stackable path as capped by the stepper's `min(gold / price, 99, 99 - held)`;
  run off the disc, the stepper `FUN_801DB7F4` opened at 99 held still buys the
  copy the list seeded (`0x801DB2B4`). Its "every build has a reachable sibling"
  reading overstated it: the USA list builder marks a row built at 99
  (`0x80030F0C`) and the list refuses it before either buy path runs
  ([glitches](glitches/items-and-equipment.md), [shop](../subsystems/shop.md#screen-composition)).

## Field / locomotion

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| What parts the long cutscenes from retail's clock? | open (measured) | Of `63` filmed beats `54` end within `4` vsyncs of retail, held to a committed baseline ([cutscene films](../tooling/walk-film.md#cutscene-films)). Most jumps the list read as ops were frame cost (`noaru`'s tree, `bubu2`'s tints), a BGM commit a frame early (`ropeway`), a side-band load (`uru` `P2[32]`) or a pager off the frame grid; a box still pages late where the model's frame body falls short of a whole vsync retail's crosses. Grade `disassembly` + `capture`. | `uru` `P2[34]`'s parts, the films that run early once their boxes page on time, then `noaru`'s box frame and the camera on `jouind` `P2[4]` and `nilboa` `P2[20]` ([write-up](#the-cutscene-films-that-end-off-retail)). |

### The cutscene films that end off retail

**Known.** [`cutscene-films.py`](../../scripts/ci/cutscene-films.py) plays a beat on both sides and reads the engine's lag at every stop of the record's program counter ([cutscene films](../tooling/walk-film.md#cutscene-films)). A negative lag is the engine ahead.

| Film | Last op | Where the lag moves |
|---|---|---|
| `noaru` `P2[31]` | `+11` | `+2` at most text boxes from `+0xC1F` on |
| `uru` `P2[32]`, `[34]` | `-1`, `-1` | camera off on `592` and `549` vsyncs, from vsyncs `468` and `718` |

`nilboa` `P2[11]` and `bylon` `P2[17]` paged their boxes a frame late while the model counted a frame's vblanks from the vblank rather than from the `VSync` return a handler after it: their box frames priced `253..259` against retail's `269..286`, under the rung the pad sample needs. Counted from the return both land every op ([a frame's interrupts](../subsystems/engine/frame-cost-terms.md#a-frames-interrupts)). Grade `capture`.

Three of the old jumps were not ops. `noaru` `P2[31]`'s `95` vsyncs at `+0xC00` are the `WaitFrames 380` at `+0xB5D`: `94` frames on both sides, of `6` vsyncs on retail and `5` in the port. The frame draws Songi's tree through the shatter renderer and runs under a voiced line's CD polls; the model priced the shatter as a plain draw ([a shattering model](../subsystems/engine/derived-frame-cost.md)).

`noaru` `P2[31]`'s `16` at `+0x70B` was a title card: the `4C E0 00` between the card's press and its line never ran, so the port typed a box retail loads whole. `bubu2` `P2[2]`'s steps were its frames at step `2` where retail's run `3`: its tinted models draw through the depth-cued leaves ([a tinted model's leaves](../subsystems/engine/derived-frame-cost.md)). Grade `disassembly` + `capture`.

`uru` `P2[32]`'s `18` at `+0x2E0` is a side-band load. The record stores request `0x806` at `+0x1D8` (op `36` sub `1`) and parks on its sub `2` gate at `+0x1E0`. Retail's slot walk stands at stage `0` for `20` vsyncs before its read and acknowledges `84` vsyncs after the store. Stage `0` waits on `FUN_8003DE7C(1)`, which on the retail path answers the stream queue's read in flight (`gp+0x988`); its countdown `gp+0x91C` is the development path's and rests at `120` on the film.

A film with the stream words watched (`LEGAIA_WATCH`) holds `gp+0x988` up from `364` to `382` under a `16`-sector read, the battle pre-stage's `PLAYER` head, issued on the frame of the store. The port's walk waits on the pre-stage's read ([the side-band slot's walk](../subsystems/audio/bgm-swap.md#the-side-band-slots-walk)), and with the poller's pre-stage pass on its frame's clock (the `4C 33` restart meets its first pass a frame on, [the pre-stage's reads](../subsystems/cutscene/timeline-port.md)) the head read issues on retail's vsync and the walk acknowledges on retail's: the film's last op lands on retail's vsync. Grade `disassembly` + `capture`.

`uru`'s three records are live a vsync early: their spawner, the scene's system script `P1[0]` (`44 50`, `44 52`, `44 4E`), is the last node of the actor list, so retail's walk passes the new record over until the next frame ([op `0x44`](../subsystems/script-vm/opcodes-spawn-state.md#0x44-spawn_record)). `edkorout`'s system script spawns on the same frame, so the spawner's kind does not tell the cases apart. The list order does, and the port keeps none. It costs the films no time: the port's row shows each record a vsync before retail's first, and each record's first stop lands on retail's vsync (`32` on `P2[30]`, `[32]` and `[34]`). Grade `capture`.

`ropeway` `P2[31]`'s `-3` from vsync `96` was its BGM commit. The record selects at `+0x9D`..`+0xA9` and parks on the sub-op `0xA` commit; retail's stage word reads `4` on vsync `93`, bit 3 rises on the stage-4 pass at `95`, and the commit lands on that frame ([a script-owned swap's commit](../subsystems/audio/bgm-swap.md#the-swap-takes-a-settle-and-a-read)). The port raised bit 3 with the word, a frame early. Its install also ran unpriced in every film (no director routes the start there): retail's install frame costs `554` hblanks, past the `0x1FF` rung, and the ring holds step `3` for sixteen frames. Both are fixed; the film ends `2` vsyncs early (was `4`) and its camera is off on `1279` vsyncs (was `2615`). Grade `disassembly` + `capture`.

The ripple's cost was the rest of `ropeway`'s gap ([the field ripple](../subsystems/engine/derived-frame-cost.md)): priced, the film holds retail's camera on all but `3` of its first `1500` vsyncs. It is on now, beside two terms read off walk-film states of `uru` `P2[34]` (`captures/film-retail/_w77-s2`). Grade `capture`.

Unpriced on `uru`, the ripple's frames read `257` hblanks to retail's `325`, short of the whole vsync of body the pad builder needs to sample the vsync the page lands on ([when the game sees a press](../subsystems/field-locomotion/frame-law.md#when-the-game-sees-a-press)), so the first two boxes paged a frame late (`+2` each). Those cancelled what the record lost from vsync `414`: its twelve `4C 61` cross-fades, whose jobs (`FUN_801E4794`) cost `40908` cycles a frame on retail and were unpriced, and the actor pass, `340` hblanks on retail at `446` against the model's `319` for the same `36` parts. Both are priced now: the parts build on the default arm's shape `3`, `715` cycles a packet against the plain rings' `609`. Grade `capture`.

The same mechanism moves `kor5_raise` under placed outcomes, the other way: those frames run `4` vsyncs on both sides, and the outcomes' `735..1001` against the pool's `741..786` puts the body past `789` hblanks, so each box pages a frame sooner, `16` vsyncs over the film. Grade `capture`.

`noaru` `P2[31]`'s text boxes from `+0xC1F` on each close a frame later than retail's. Part of it was the pager's call count leaving the frame grid ([the pager on the game frames](../formats/mes.md#the-pager-on-the-game-frames)): with the calls on the game frames its last op goes from `+20` to `+14`, and `teien` `P2[1]`'s from `+6` to `0`. Grade `capture`.

The camera is a second measure: any of its eight words differs on `14.8%` of the films' vsyncs. On half of those the engine holds retail's whole pose within `12` vsyncs either side, which is the clock again. Two films are not the clock's: `jouind` `P2[4]` is off on `1418` vsyncs and finds retail's pose on `6` of them, and `nilboa` `P2[20]` is off from the vsync the player is stood on its tile to the end, on every word, with its ops on time. Grade `capture`.

The films that run early once their boxes page on time lose most of it to one-frame spikes retail's ring holds for sixteen frames and the port's does not: in `conc2` `P2[11]` and `P2[12]` the record's camera cut behind a box's close (`retail-exec frame-cost` on `_w77-s2/conc2_p2_12` states: the decoration pass `87` to `196` hblanks and the ground `26` to `66` from the frame the box collapses), which the port draws a frame later because the box before it settles a frame late; `korb3` `P2[2]`'s opening frames, where retail's follow camera re-centres on the poked player and draws a second model the port's does not (its focus stays on the state's until the record's first shot). Grade `capture`.

Four causes stand under those spikes, each measured and none landed alone. `conc2` `P2[12]`'s frames rise `12..17` hblanks with a box up against `497` before it; the box term prices them ([the dialogue box](../subsystems/engine/derived-frame-cost.md)), and with it on the film ends `1` vsync late (widest `3`), `korb3` `P2[2]` `0` (widest `6`) and `noaru` `P2[31]` `+2`, but `bubu2` `P2[2]` runs `98` late: its frames price `20` hblanks under retail's `537` from vsync `2000`, under the `526` a frame needs for the pad sample to fall a vsync later, so a page lands a frame late and the record meets `AD 17 08` past the clip loop's end and waits a whole loop. Grade `capture`.

In `conc2` `P2[12]` neither the box nor the view held the frames up. The record's camera cut at `+0x185` lands on the frame from retail vsync `210`, which reads `538` hblanks and runs three vsyncs; the port priced it `522..523` and ran it two, so every op from `+0x1A4` on stood a vsync early and the next cut (`+0x24F`) reached the camera a vsync ahead. The `15` hblanks between the two readings are the second vblank's handler, which retail's frame takes and the port's price did not: `522` hblanks from the `VSync` return is past the vblank `526` hblanks into the vsync pair, so the frame is a three-vsync one.

With a frame's length counted from the return ([a frame's interrupts](../subsystems/engine/frame-cost-terms.md#a-frames-interrupts)) `conc2` `P2[11]` and `P2[12]` hold retail's camera on every vsync and `koin1b` `P2[5]` on all but `1`. Grade `disassembly` + `capture`.

The three `uru` films stand on a biased anchor. `uru_field_run`'s saved ring reads `453..456` hblanks and the films' first frames `446..448`: the state was saved on PCSX-Redux's interpreter core, and a profile of the same frames on that core (`autorun_field_frame_profile.lua`) reads `453..455`, where the films are the recompiler's.
The model unanchored prices the frame `448`. On the films' own opening level (`cutscene-films.py --film-anchor`) the port reads `10..13` hblanks under retail through the record's emitter beat (vsyncs `718..810` of `P2[34]`), which the anchor's `7` hides.
`retail-exec frame-cost` on states of that beat (`captures/film-retail/_w81-s3/uru_p2_34_states`, vsync `790`) puts the shortfall in every pass a little: the tick passes `46` against `51` hblanks (the parts' ticks, [the derived model](../subsystems/engine/derived-frame-cost.md), and an emitter's spawning tick, `3515` cycles against `838` idle), the actor pass `380` against `384`, the decoration `112` against `114`, the ground `162` against `163.5`, the work outside the passes `4` against `6`. Against that, a frame across two vblanks reads `19.5..20` hblanks over its interrupt-free work in these films where the model charges `22.6`.
`korb3_field_walk`'s ring stands over its film the same way: a profile of the state on the interpreter core settles at `436..438` hblanks where the recompiler's film settles at `430..432`, each six under its first frames, which the battle pre-stage's read still loads ([a frame's interrupts](../subsystems/engine/frame-cost-terms.md#a-frames-interrupts)).

What the films still miss on the default anchor: `P2[34]`'s frame at vsync `716` prices `514` against retail's `528`, one hblank short of its second vblank, and the film runs a vsync early to `1417`; `P2[32]` crosses the `0x1FE` rung a frame early at vsync `470` (`511` against `506`); `P2[30]` runs its emitter beat's lighter frames at step `3` (`715`) where retail's pass the `0x2D0` rung on every frame. Grade `capture`.

That loop end is the second. An `A2` poke runs the clip tick `FUN_800204F8` at the op (`jal` at `0x801DEAB4`) and the actor's own tick `FUN_8003BC08` runs it again (`0x8003BDC4`), so a poked clip takes two steps on its bind frame, which `2740` of `2803` paired binds over the films read. Clips `9` and `16` behind a `B1 <id> 18` (the party-bank bit rising) read one step on `19` of `32` binds (`koin1b` `P2[5]` flat `32` at `2781`: retail's cursor `8`, the port's `16`), so their loop ends a frame early and `koin1b` runs `2` vsyncs early from `0x99A`. Which binds skip the actor's own step is open; skipping it on every bind moves the films' summed last op from `144` to `617`. Grade `disassembly` + `capture`.

The third is `korb3`'s opening. Retail's follow camera runs on the record's first frame: the poked player's footing conform (`y` `-192` to `-168`) counts as a move, and the ease and the focus pin run once before the record's engaged bit holds the camera, so the focus lands on the player at vsync `32` and the frames from there cost `539` against the port's `464`. The port holds the camera from the install, eases on a pass credit one vsync off the game frames, and reads the hold after the record's slice; with all three moved to retail's order its frames price `539` from vsync `50`, `nilboa` `P2[20]`'s camera holds retail's on every vsync (`967` off before), and `conc2` `P2[13]`'s carried pin lags a pass (`6592` off, was `2`). Grade `capture`.

The fourth is the score itself: the walk film's seat played the state's score past the record's own changes, which the score handover and the fade term now price ([walk film](../tooling/walk-film.md#the-game-frames-phase), [the volume fade](../subsystems/engine/derived-frame-cost.md)). Grade `disassembly` + `capture`.

`kor5` `P2[3]`'s clones were priced as plain bodies. A clone's fade fraction is its `+0x78` (`FUN_801D820C` adds the rate to it every frame), and the model arm hands `+0x78` to the dispatcher as its blend (`lhu a2,0x78(s0)` at `0x8001BC80`), so a clone past its first tick draws through the depth-cued leaves. Priced there, the burst steps to `3` on retail's frame (`1455`) and the film's last op goes from `-9` to `-8`; no other film moves. What is left is the jump at `+0x517`, the ops after `C3 17 0A` (an arc jump) that wait on the jumper landing.
The arc helper now steps once a game frame by the frame step, as `FUN_801D5C08`'s pool visit does (it stepped one a vsync), and its heights land on retail's samples frame for frame (`-121`, `-285`, `-344`, `-387` on the first five frames). Both sides land on the arc's eleventh frame, but retail's frame from vsync `1452` runs three vsyncs at step `2`, so its landing is a vsync later than the port's and the record's `-3` stays. Grade `disassembly` + `capture`.

`koin1b` `P2[5]`'s `-5` at `+0xE79` is a score burst. Retail's box-open frame costs `538` against `473` around it: at vsync `3746` the track's read offset jumps `146` bytes and nine voices key, inside the frame's second vblank, and the ring holds step `3` for sixteen frames. The port keys the same chord on the vblank that opens a frame, so it is not charged.
From the track's attach at `3642` the port's score runs `4` vsyncs ahead of retail's while the record runs `2` to `3` ahead. The first key after an attach is not part of that lead.

A PCSX-Redux breakpoint film of `kor5_post_436_organic` (exec breakpoints on the calc `FUN_80062F98` and on `SpuSetKey(1, ..)` at `0x8006B854`, with the walk film's once-a-vsync sample beside them) puts the film's sample about `17000` cycles ahead of each vsync's calc. The play flag is up at sample `9` and calc `9` reads the header (offset `111` at sample `10`).
Calc `24` stages the first note-on (offset `148` and the voice records' `+0x6` up at sample `25`), and calc `25`'s head flush writes the KON (`ra` `0x80065F7C`). The port writes its KON at the end of the vsync the note-on fired in, which is that same flush, and its sounding mask rises on sample `25` as retail's does.
The film read the port's key-on row against retail's voice records, one row apart, so every field-sound film showed the key a vsync sooner (`15` against `16`). It pairs both on the flush's vsync now. A shadow-score delay was never owed: it moved the set's summed last op from `142` to `140` and lost `ropeway` `P2[31]` (`-1` to `-2`, camera `673` to `931` vsyncs off). Grade `capture` + `disassembly`.

The box term, measured over the whole set, takes the summed last op from `142` to `106` with `bubu2` set aside (`korb3` `-9` to `0`, `noaru` `P2[31]` `14` to `2`, `conc2` `P2[12]` `-5` to `1`, `bylon` `12` to `6`), and it brings each film's boxed frames to within a few hblanks of its boxless frames' price error. `bubu2` alone runs `98` late.
On the film's state at vsync `2500` (`_w76-s3b/bubu2_p2_2`) `retail-exec frame-cost` reads the frame's work at `506..513` hblanks and `534..540` with the interrupts and pad exchange (the film reads `529..533`), so retail's frames take the second vblank's interrupt and the press lands a frame sooner. The port prices the work at `492`, `498` with the box term. With the term on, its tick pass (`43..44` hblanks) is retail's (`42..46`): the pager's `12188..16992` cycles are the box, and the player's `12775` is mostly its floor sample (`9969` cycles in `FUN_80019278`), which the floor-scan term prices.
Retail's decoration, ground and fog passes (`175645`, `52887`, `25985` cycles, `retail-exec field-units`) are the port's to a hblank. What is short is the actor pass (`729932` cycles against the port's `334` hblanks, about `6` under) and `2..3` hblanks of driver work.
The frame's depth-cued kind-`16` and `17` primitives run `243` cycles each on the actor pass, where the pooled mix prices `199` and `188`, but not on the three tinted bodies. Each body is one object of `299` primitives, one dispatcher call with its tint as `a2` (`0xBB8`, `0x12C`, `0x200` words logged at `0x80043390`), and its primitives run about `52k` cycles past its morph. The player and the two party heads are cued as well (`a2 = 0x12C` and `0x200`, ten objects each), and they carry the linked share. Grade `capture`.

That margin is what `bubu2` lacks. Pricing the actors' depth-cued primitives `5%` over the pooled mix with the box term on brings `bubu2` to `+5` and the set's summed last op to `111` (`10%`: `+4`, `108`), with `uru` `P2[34]` one or two vsyncs later. A scale is not the law: the actor pass's depth-cued primitives run `130..295` cycles a kind from state to state (`retail-exec field-units` over `koin1b`, `bubu2`, `kor5`, `conc2`, `korb3`, `noaru`, `uru`), as the share linked, rejected and off-screen tested moves with the camera. Grade `capture`.

Priced by its own outcomes (`WorldToggles::field_cost_actor_outcomes`, off), each model is the shape the frame draws: the placement's spawn mesh cut to its clip's bone count, moved by its op-`0x4B` morph and posed at the live clip (the world's clip player, which both hosts draw from and the headless films step), and the player's model at its clip's pose, at the actor's position and heading, through the decoration leaves' outcome table ([a tinted model's leaves](../subsystems/engine/derived-frame-cost.md)).

On that frame retail's actor pass (`retail-exec actor-draws`) runs `729333` cycles: the player `84611`, the two party heads `79102` and `63116`, the three bodies `128763..131647` with their morphs (`188226` cycles of morph between them, which the model prices at `189147`), four placed meshes `25221..31943`, and `2421` for the `34` actors it draws nothing of. Under the outcomes the player prices `85.0k`, the heads `80.7k` and `63.5k`, and the bodies `130.5k..131.7k`; priced at their rest shapes they read `14k` under each and the film ran `36` vsyncs early. The pass now prices `722k`, `1.1%` under; what is left is the four placed meshes, `96.9k` against retail's `109.9k` (`98.3k` with `field_cost_placed_outcomes`). Grade `capture`.

That is still under the edge. Retail's frames from vsync `2000` read `527..545` hblanks on the ring, each across two vblanks; the model's work lands at `505..521` with the box term, mostly short of the `512` a frame needs before its one-vblank interrupts (`13.8`) carry it past `526`. Measured over the set (summed `|last|`, widest, camera vsyncs off; the default reads `138`, `178`, `27894`):

| Terms | Set | `bubu2` `P2[2]` last | Other drops |
|---|---|---|---|
| box | `201`, `246`, `28438` | `+98` | `uru` `P2[34]` `-7` to `-9` |
| outcomes | `237`, `276`, `29210` | `+100` | three `uru` cameras `+14..16` |
| box + outcomes | `206`, `249`, `28515` | `+104` | `uru` `P2[34]` `-9`, cameras |
| box + outcomes, bodies at their rest shape | `126`, `178`, `28346` | `-23` | `uru` `P2[34]` `-9` |
| box + outcomes, heads and player only | `112`, `155`, `27743` | `+10` | `uru` `P2[34]` `-9` |
| box + outcomes + placed outcomes (record seats, mean paths) | `108`, `153`, `28379` | `+3` | `nilboa` `P2[11]` camera `716` to `1800`, `uru` |
| box + outcomes + placed outcomes (far sort, moved seats) | `101`, `146`, `27773` | `-2` | `nilboa` `P2[11]` camera `716` to `1796`, `ropeway` `P2[31]` camera `673` to `1059`, `uru` `P2[34]` `-8` and cameras `+10..190` |

No row holds every film, so the three terms stay off. `bubu2` is bimodal: a page that lands a frame late meets `AD 17 08` past the clip loop's end and waits a whole loop, so the film reads near `0` or near `+100` and little between. Grade `capture`.

The placed meshes price on retail's figures once their far-corner bit takes the far-corner sort's path ([placed outcomes](../subsystems/engine/derived-frame-cost.md)): `25.2k`, `25.5k`, `27.5k` and `31.9k` against `25221`, `25475`, `27285` and `31943` (the three far-sorted ones read `2.3k..6.1k` under on the mean paths). With the three terms the set's summed `|last|` reads `101` and `bubu2` `-2`. Grade `capture`.

`nilboa` `P2[11]`'s camera is not the placed meshes. A recording with states at vsyncs `605` and `1000` (`captures/film-retail/_w78-s2c/nilboa_p2_11`) draws one placed mesh, `12537` cycles, which the outcome prices at `12.5k`; the six rock pieces a script moved to `(14912, 11072)` stand behind the camera (view depth `-2458`, `-6273`), and the walk drops them for `61` cycles each. The pool priced them at their record seats, `26` hblanks a frame, and that hid the real shortfall: the visible-tile window.
Retail's `0x1F8003E8..EB` is `[-20, -9, 14, 16]` from the vsync the probe seats the player, the start tile's `[-8, -11, 7, 14]` before. A breakpoint film on every store into the window (`FUN_801DBC20` logged with `ra`) names the writer: the player tick's per-frame zone re-query (`FUN_801DE3E0`, `ra` `0x801DE400`, scratchpad bit `22` raised by `nilboa`'s system script), which loads the walk-on tile's record on the seat's vsync and then stops, the record holding the player ([the per-frame site](../subsystems/script-vm-menuctrl.md#0x4c-nibble-0x380x3e---the-camera-zone-arms)).
The `EB` `12` read on alternate vsyncs is the render pass's own clamp, sampled mid-pass and put back at its end. The port ran the query in the camera's tick, behind the record slices, so the record's hold kept it from ever running; it now runs in the player's tick and the port's window is retail's from the seat on. Its decoration loop walked `875` cells to retail's `1540` and its ground window `345` to `714` on the old window. Grade `capture` + `disassembly`.
With the window right and the terms off, the frames after vsync `612` price `271` hblanks where retail's read `233`: the phantom meshes, so the frame's pad sample falls a vsync later and the text pages of `0x1C8..0x206` confirm a frame early (`last` `-12` to `-16`, camera `716` to `1805` vsyncs off). With the three terms the frames price `299` / `229` / `179` at vsyncs `40` / `700` / `1000` against retail's `298` / `235` / `185`, but vsyncs `200..612` read `250..262` where retail's cross the vblank at `270..287`, so two pages confirm a frame late (`last` `+4`, camera `1796`). Grade `capture`.
The phantom meshes were the record seats: the walk's tile cull and near reject read where a script moved each placed object (`FUN_8001ADA4` reads `+0x14..+0x18` and `+0x34`), and the default pricing now does too. Terms off, the film ends at `+4` (`-16` before); `retail-exec field-units` on a state at vsync `430` reads the decoration, ground and tick passes at `100.4`, `12.7` and `30.0` hblanks against the model's `100`, `12` and `29`, and the actor pass at `117.1` against `109` with the terms on: the three party bodies (`50166`, `60787`, `56837` cycles, untinted) are the `8` short. Grade `capture`.
Their primitives are not the shortfall: priced by their outcomes through the opaque leaves they read within `3%` of the pooled mix. The objects are: `retail-exec field-units` reads all forty objects of the player and the bodies at `1228` cycles (the blend arm, three turns) against the mean's `919`, and the four model set-ups at `1775` against `1297` ([a model object's path](../subsystems/engine/derived-frame-cost.md)). With the objects priced by their path the actor pass reads `115` hblanks and the frame `255`, still under the `263` its pad sample needs, so the film stays at `+4` and `1796`. Grade `capture` + `disassembly`.
Measured over the set (summed `|last|`, widest, camera vsyncs off; the default reads `125`, `168`, `26027`): the object paths alone `150`, `189`, `26429` (`bubu2` `P2[2]` `0` to `+19`); the three terms `110`, `149`, `25579`;
With the three terms and the object paths the set reads `103`, `148`, `25042`, every film within its row but `nilboa` `P2[11]`'s camera, `ropeway` `P2[31]`'s camera (`673` to `1059`), `uru` `P2[34]` (`-7` to `-8`, camera `1350` to `1540`) and `uru` `P2[30]` / `P2[32]`'s cameras (`+14`, `+16`). Grade `capture`.
Measured over the set (summed `|last|`, widest, camera vsyncs off; the default read `138`, `178`, `27894`): the window alone `139`, `181`, `27798` (`nilboa` `P2[20]` camera `967` to `254`, `noaru` `P2[29]` `958` to `500`, `noaru` `P2[31]` `14` to `11`; `nilboa` `P2[11]` as above); with the three terms `99`, `146`, `26821`, every film within its row but `nilboa` `P2[11]`'s camera, `ropeway` `P2[31]` camera `673` to `1059`, `uru` `P2[34]` `-7` to `-8` (camera `1350` to `1540`), `kor5` `P2[3]` `-6` to `-7`. Grade `capture`.
The three films the combination fails are not one unit. States saved on each film (`captures/film-retail/_w79-s3c/states_*`) read through `retail-exec field-units` against the engine's unanchored passes: `ropeway` `P2[31]`'s actor pass at vsync `3226` runs `151.2` hblanks where both pricings read `159..160`, and at the seat `94.6` where the default reads `100` and the terms `94`, so the terms correct the seat and leave the later frame's `+8` whole (the frame at `3229` prices `723`, past `0x2D0`; retail's `713`).
`uru` `P2[32]`'s actor pass at `1458` runs `380.1` where the terms read `367` and the default `386`, so its frames price `711` under the step-`4` rung retail's cross.
`uru` `P2[34]`'s at `431` runs `307.2` with `24` default-arm sprite parts where the engine drew `27` (default) or `30` (terms): the record that spawns their emitter left its side-band barrier (`36 02 80` at `+0x1D3`) early, because the battle pre-stage's reads ran the door-hop law's time and fell a read behind retail's ([the pre-stage's reads](../subsystems/cutscene/timeline-port.md)). On the measured read law the emitter spawns on retail's vsync and the film ends at `-3`. Grade `capture`.
`ropeway`'s `+8` is its two rings behind the camera, priced as drawn where retail's walk builds them and drops them at the near reject; priced as built, the frame lands under the rung and the film's camera holds `673` with the terms on. With that, `kor5` `P2[3]`'s gated and depth-cued static-mesh part, the arcs priced by their columns and the loaded frames' own law, the four terms are on ([the terms together](../subsystems/engine/frame-cost-terms.md#the-field-cost-terms-together)): the set reads `76`, `117`, `19618`. Still off retail under them: `uru` `P2[30]` / `P2[32]`'s final shot (`709..714` hblanks against retail's `718..725` on the `0x2D0` rung, the tinted bodies' outcomes) and `kor5` `P2[3]`'s clone bursts. Grade `capture` + `disassembly`.

**Next step.** `uru` `P2[32]`'s tinted bodies' primitive outcomes at vsync `1458` (one body `104392` cycles on retail's walk against the engine's `91034`), and `kor5` `P2[3]`'s clone bursts, whose peak price holds two frames past retail's. Then the model set-up's spread (`695..1785` cycles a model over the profiled states: `FUN_80026988`, `FUN_8005B3A8` or `FUN_8001CF50`, the `+0x72` scale) and the record's turned object (`+0x9A`), which are `nilboa` `P2[11]`'s last `3` hblanks at vsync `430`.
After that: the score's first key against its attach on a breakpoint film, which `A2` binds skip the actor's own clip step (a list-order or party-bank read of `FUN_8003BC08`'s callers), then the follow camera's first-slice pass with `conc2` `P2[13]`'s carried pin on retail's phase, then the box term once `bubu2`'s tinted frames price over `526`; `uru`'s pre-stage read against retail's `364`, `jouind` `P2[4]`'s shots from vsync `806` and `2052`.

Answered questions: [settled field / locomotion](re-settled-threads/field.md), [settled text / dialog](re-settled-threads/text-dialog.md); falsified readings: [field / locomotion](re-do-not-re-walk.md#field--locomotion), [menus / UI](re-do-not-re-walk.md#menus--ui).

## Battle / rendering

Most live hunts in this area are about pacing rather than law: the port's battle frames carry retail's poses, and what parts a film from its recording is which vsync a pass lands on. That is the frame step, the count of vsyncs a battle frame takes, which follows from the frame's own cost. A row's write-up below the table holds the measurements.

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why do a few strikes and casts fall under the measured frame step? | open (measured) | On the step's edge the residue is a per-fight offset in the frame's price that no census count reads: the fitted prices stand over retail's on triangles and under on quads. Grade `capture`. | A per-unit price that holds on a fight off the average mix, read on the step-edge strikes and Koru's arm-4 line ([write-up](#the-frame-steps-per-fight-offset)). |
| What holds the party arts' films under retail's? | open (narrowed to knife edges on the `0x2D1` rung) | The step agrees with retail's on `.983` of the arts films' frames and every cue lands; `45` passes of `2698` are off, most within `25` hblanks of the edge, and `33` with the HUD and list-walk opt-ins. Grade `capture`. | The strikes' per-fight offset, which keeps the two opt-in terms off ([write-up](#the-party-arts-frame-cost)). |
| What does a full party cost a summon arm? | open (narrowed to pricing: the unit is named) | The hidden members still tick: one battle anim tick a body and a facial animator a party member, `8` to `9` hblanks of work a frame, which a voiced arm's CD stop watch stretches about threefold. Grade `capture`. | Per-frame costs in the summon arm tables, so the engine has a base to add the bodies' work to at the arm's stretch ([write-up](#a-full-partys-cost-on-a-summon-arm)). |
| What does a real console's frame cost read? | partial (measured) | The GPU half is modelled with no free constant and the CD half is PCSX-Redux's response time; on Mednafen's CPU model with the GTE's latency in, a battle pass costs `.93` of PCSX-Redux's cycles. Grade `capture`. | A real console's frame ring in a full party's strike and a cast's voice ([write-up](#a-real-consoles-frame-cost)). |
| What is left of the battle camera against retail? | open (narrowed to sub-unit rows) | On retail's steps and words the strike and arts films hold `0.00` and `0.01` px, the enemy casts `0.001` and the Seru `0.021`; no film is over `0.4` px. Plain runs part on pacing. Grade `disassembly` + `capture`. | `s9F`'s row height and `s86`'s focus, `4` units each ([write-up](#the-battle-camera-against-retail)). |
| What holds Seru arms low on every film seat? | open (narrowed) | Ozma's arms 8 and 9, Theeder's first sweep frame, Viguro's arm 12 and Zenoir's arm 7 hold retail's objects in retail's places, and what is left is ribbon and ray edges or the frame pairing. Slippery's arm 10 is the recording emulator's line rasteriser. Kemaro's spear leaves its jaws a pass before retail's. Grade `disassembly` + `capture`. | A primitive read of Zenoir's arm 7 against a RAM image, and a part recording of Kemaro's arm 13 ([write-up](#seru-arms-low-on-retails-steps)). |
| What step do a summon's opening states run on Mednafen? | open (narrowed to Theeder's close-up tail) | The interpreter reads Mednafen's `0x34` CPU words to a few hblanks, and the census links retail's counts under the flash once the state's place in `0x34` is read off the caster's clip. Census-priced on the console clock (the default), the opening runs retail's steps on Nighto and Swordie; Theeder's flash falls to step `2` thirty vsyncs early, its close-up tail short by the `summon.dat` read's sectors and the slot's last pass. Grade `capture`. | What the slot's last pass costs retail, which differs between the two slots ([write-up](#a-summons-opening-on-mednafen)). |
| What does the `"ME"` reader cost on a console's timing? | partial (rate modelled) | On PCSX-Redux the reader runs `2.275` cycles an instruction; on a console's and Mednafen's timing it runs out of the instruction cache at `1.165`, the retail interpreter's console clock (Mednafen's cache and load model) over every `readef.DAT` entry. A commit pass over that decode is one more blank, or its own shout's polls. Grade `capture`. | A real console's commit pass ([write-up](#the-me-readers-rate-on-a-consoles-timing)). |
| Which floors place most battle effects' corners? | open (narrowed) | The sprite arm's unsplit quads take the node chain's eye points, placed on retail's pixels by default (Death Game's cards). Split quads read the same placed or not; ribbons, rings and parts land nearer retail on the camera's float read than on the eye-space probe. Grade `disassembly` + `capture`. | A part's packets in a RAM image against its node's eye points ([write-up](#the-floors-of-a-battle-effects-corners)). |

### The frame step's per-fight offset

**Known.** Medusa's strike, Windhash, Spoon's Hyper Heal and Moldy Worm's strike read lower once the ring feeds ordinary frames: on Medusa a party member mid-fade near the lens moves the replay's gate, on Moldy Worm and Devil Pump a bearing unit. Death Trigger parks in `0x19` under the capture's seats.

On the step's edge (Neo Grude, King Frog, Mush Mush) the residue is a per-fight offset that no count reads: on the census's pricing it is the price ([a fight's offset](../subsystems/battle-stage-camera/frame-cost-leaves.md#a-fights-offset-is-the-price)), the fit's triangles priced over their leaves and its quads under ([what the fitted prices trade](../subsystems/battle-stage-camera/frame-cost-leaves.md#what-the-fitted-prices-trade)). Grade `capture`.

On retail's trajectory, with retail's raw `701..0x2CF` entries scored (`film-step-model.py`, which had kept retail's entry for every frame at or over `0x2BC` and read `1.0` on Neo Grude's and the Mage's strikes), the strike and arts sets read retail's step on `.988` of their census-priced passes on the line, `.989` on the derived pricing and `.992` on the grounded table: `67`, `66` and `42` passes off. The Mage's plain miss is that rung: its `0x1F` and `0x20` frames cost retail `706..715`, and the line prices two of them `721` and `727`.
The interrupts are not the offset: with the pad exchange charged the interpreter's run of a pass stands `1` to `6` hblanks under its recording, interrupts and all ([settled battle](re-settled-threads/battle.md)), and on Gobu Gobu's state every routine is the recording's to `10` cycles, the ring's last `2` hblanks the counter's reading ([the pad exchange](../tooling/retail-frame-cost.md#the-pad-exchange)). Grade `capture`.

Filmed plain, the grounded table gains `.152` over the arts and `.233` over the enemy casts, does not move the Seru casts and loses `.024` over the strikes; seven films fall past `.01`, Frog's and Neo Grude's strikes among them. Pass by pass on the recordings' steps its decodes, walker and grid are the retail runner's to a fraction of a hblank, and the interrupts' level that moved between fights is the GPU DMA's, which the table counts ([the three strikes against the runner](../subsystems/battle-stage-camera/frame-cost-grounded.md#the-three-strikes-against-the-runner)). Grade `capture`.

The battle-end films meet the same edge on a full party. On `garmel_levelup_vahn` retail runs Vahn's `0x20` frames from vsync `385` at step `3` on entries `689..719`; the line prices the same passes `722..730` from the state's sixteenth pass on and runs them at `4`. On `ropeway_noa_javelin_kill` retail's exit fade (`0xE3`) costs `496..509`, so its ring falls to step `2` fourteen frames in and the fade lasts `65` vsyncs; the line prices it `517..522`, holds `3` and lasts `66`. On `rugi_flee` retail's run band `0x65` costs `456..494` and enters `0x66` at step `2`; the line prices its last passes `512..523` and enters at `3`. The grounded table prices all three `483..715`, on retail's side of each rung. Grade `capture`.

Filmed with the grounded table (`--engine-env LEGAIA_BATTLE_GROUNDED_FRAME_COST=1`), both garmel films read `.988` against `.980` and Vahn's `0x20` steps are retail's frame for frame, while `ropeway_noa_javelin_kill` falls from `.990` to `.829`: an earlier step there deals Noa's kill another pose (`0x14` against retail's `0x12`). Grade `capture`.

That pose is the stream hold's. The grounded table prices the Done band and the stream hold (`0xE0`) `500..509`, under the rung, where retail's ring keeps step `3` on its `0x51` entries of `512..532`; the side-band request drops a vsync early (`29` against `30`), the pose pick draws on another vsync's `rand()` word, and the exit fade, entered on step `2`, still lasts `66`. The exit fade's length is the step alone: its phase counter steps by the frame step to `67`, retail's from `5` at three a frame until its ring falls to `2`, and a fade that fell on retail's frame would end on retail's vsync. Grade `capture`.

The census is not what the line misses. Held leaf by leaf and fate by fate against the retail runner on states recorded inside the films (`LEGAIA_RAM_AT`, then `retail-exec battle-cost --mode parts`), the census counts each leaf's primitives within a few per cent on the ropeway exit fade, Garmel's `0x20` sixteenth pass, Gobu's results and `rugi_flee`'s run band, and the dispatcher objects exactly.
Priced on the runner's own counts, the leaf fit reads `10` to `20` hblanks over the recorded entries on each full party (ropeway's exit fade `518` against `505`), and its classes miss in opposite directions: the shadows' packets at `.438` an hblank cost `.15` on the runner (`FUN_80028158`, `10.8` hblanks for three bodies against `31.5`),
the grid's share runs `16` to `22` over (`FUN_801D02C0`), a winding-rejected triangle (`68` to `92` cycles a pass) is priced at `105`, and the objects' dispatch, draw and decode run `13` to `30` under. On Garmel's sixteenth pass the walker adds a few more (four sweeps against the runner's three, `65` child steps against `46`). Gobu's lone Vahn reads the other way, `18` under, the party shortfall taking off more than its results frames lack. Grade `capture`.

Re-fitted on the interpreter's own frames, the same terms hold together (`frame_clock::regrounded_leaf_frame_work`, opt-in as `WorldToggles::battle_leaf_regrounded`): the grid at its walk's cycles, a shadow packet at its builder's `.15`, and each drawn body's draw, decode and tick as a term of its own (`12.1` hblanks), the rest fitted by least squares on `619` frames of `194` fights (library battle states and states recorded inside films, no live effect child, outside the summon and capture bands) against the ring entry with its interrupts and the party shortfall added back.
On the half of the fights held out the fitted line reads `+4.2` over at rms `15.8`, the regrounded price `-0.8` at `14.3`. Filmed, Garmel's battle end takes retail's steps (`garmel_levelup_vahn` `.980` to `.992`), but the ropeway's Done band, stream hold and results hold then price `505..516` where retail's ring keeps step `3` on entries of `512..541` the interpreter's frames do not carry (the early Done band reads `10` to `25` over the runner and its blanks' interrupts), and at step `2` the frame span law (`FRAME_END_HBLANKS`) gives a `506..510` frame three vsyncs where retail's exit fade runs such frames in two: the film falls `.990` to `.942`, its results hold `60` vsyncs long. `jou_gala_ironhead_kill` re-deals its end words (`.9885` to `.9827`). Grade `capture`.

The span half is settled ([the frame step](../subsystems/battle-stage-camera/frame-step.md)): at an end of `6` hblanks the ropeway's results hold and exit fade run retail's `258` and `66` under the regrounded price. The ring's half is the drive. A `--cd-trace` recording of the ropeway film (`--gpu-cost` beside it) holds every frame CPU-bound, and from the Done band through the results a data read starts every `24` vsyncs (`Setloc`, `Setmode 0xA0`, `ReadN`, each `CdControl` waiting in `CdSync` on its acknowledge interrupt): the frames that start one cost `7` to `44` hblanks over their neighbours,
 `22` on the mean over ten, and they are the `512..541` entries that hold retail's step at `3`. The port prices no such read, so under the regrounded price its Done band falls to `2`, the stream hold ends two vsyncs early and the pose pick draws another word (`0x13` against `0x12`, `.854`). Grade `capture`.
The reads go through the queue `FUN_8003E800`, and marks on it (`LEGAIA_CD_MARKS`) in the garmel, gimard and ropeway battle ends name the same passes on all three: the Done band's first (the side-band read, from `0x80055A4C`), the stream request's raise and its drop, `17` vsyncs past the drop (from `0x8001FD18`), the results frame (the teardown staging, PROT 0978, from `0x8003ECE8`) and five reads of the staging's streamer `FUN_801F6B24` (from `0x801F7060` .. `0x801F72A0`) `29..30`, `51..54`, `73..78`, `95..102` and `121..132` vsyncs past it.
Priced on those passes under the regrounded price (`frame_clock::battle_end_read_starts`, `END_READ_START_WORK`), the ropeway's pose is retail's again and its stream hold `30`: both garmel films read `.990` against `.980`, the ropeway `.982` against `.990`, `jou_gala_ironhead_kill` `.983` against `.9885`, and the battle end's `rand()` and length rows still part on the garmel and ropeway films. Grade `capture`.

Vsync by vsync against the recordings, the battle end's rows that part under the regrounded price come from three places, none of them a read seat.
Garmel's two films: the price stands `20..30` hblanks over retail through the load and results holds (`465` against `437..449`, `480..484` against `448..462`), so the results hold's first pass, dear on both sides (retail `493`, the price `517` with its read), crosses `0x1FF`, and sixteen passes run at step `3` where retail's run `2`: the hold ends a vsync long and the exit fade draws other words.
The ropeway: the Done band prices `506..510` flat where retail's entries scatter `498..532` around the same mean, and the ring's maximum of sixteen keeps retail's step at `3` while the price's falls to `2` sixty-three vsyncs in. The scatter is not a read (the `--cd-trace` recording starts none between the band's first pass and the stream request), and the retail interpreter, GPU DMA timed (`--mode dma`), prices the same frames `488..496` from a state inside them.
`jou_gala_ironhead_kill`: the shout's polled frames (`p_kind` loaded) take their span from the census work under the polls, and `11` hblanks less closes one a vsync early (tick `417` against `418`), which moves every later `rand()` draw by a vsync. `gaza2_s81_kill`'s results hold reads a vsync short with the price off as well. Grade `capture`.
That row is the recording's, not the span law's. The hold's second pass, the results frame, costs the port `1034` hblanks and runs four vsyncs at the span law's end of `6` (five at `20`). On the cached recording retail's runs five (its ring stores the clamp `0x2BC`), the hold `256`; on a fresh `--cd-trace` recording of the same film (`captures/film-retail/_w75-s2b/gaza2-cd`) the same frame ends its work at `844.6` hblanks, runs four, and the hold reads `255`, the port's. Grade `capture`.

A module line's frames carry the same offset. `nilboa_koru_pre_gigaton_press` reads `.981` plain and `.988` on retail's steps, every cue in place and `0x6E` at `1.000`; what is left is arm 4 under the module's line, `349` retail vsyncs against `297` engine ticks, the line's frames short by the census's per-fight offset times the poll share ([a line's frames](../subsystems/battle-stage-camera/frame-cost-hud.md#a-lines-frames-carry-the-offset)).
Every counted term in, the polled-leaf price runs it `318` and Call Wave's arm 2 long ([the ring builds](../subsystems/battle-stage-camera/frame-cost-cd.md#the-ring-builds)). The `koru_pre_*` stills read `1.000` seated on the backdrop weight their screen drew and the held pass's walker task ([the walker tasks](../tooling/retail-compare/displayed-frame.md#the-walker-tasks-name-the-root)), so the arm's span is the film's one residual. Grade `capture`.

Measured as the engine's default across the battle rows, the regrounded price helps the cast audio
rows and costs the films. `evil_medallion_rage_battle`'s `cast` reads `0.9533` from `0.8493`: its two
one-ghost `0x1F` frames price `712` and `715` where the fitted line's `726` crossed the step-`4` edge
over Mednafen's `708` and `709`, on a census that matches the interpreter's leaf by leaf on the
recording's images. The steal's `cast_core` reads `0.9040` from `0.8967`. No other of the 45 cast states'
rows moves by `0.0005`, and none of the `609` battle stills' channels moves at all: they stand on
seeded steps. Of the gate film set, `jou_noa_chain_mid`'s image falls `.9996` to `.9648` and
`noaru_barra_v2_pre_multi_cutter__65`'s `.9994` to `.9877`, cues unchanged. The battle-end set loses
eighteen rows (the ropeway's load hold `.986` to `.947` and exit fade `.997` to `.966`, Garmel's results
holds a vsync long, three films' end `rand()` words). It stays off. Grade `capture`.

**Next step.** A price that holds on a fight off the average mix. Neither grounded primitive price is that on its own: priced at the interpreter's class means or leaf by leaf, the films' per-fight offsets read wider than on the fitted prices, because the fit's terms stand in for each other. The terms would have to be re-grounded together, each against the interpreter's own part of the same frame (`retail-exec battle-cost --mode parts`), and the offsets of Neo Grude, King Frog and Mush Mush, and Koru's arm-4 line, read on the result.

### A full party's cost on a summon arm

**Known.** Six full-party recordings set against the lone caster's read the same on every clamped arm and `14`..`25` hblanks dearer on some arms under the clamp, `29`..`135` on four (Barra's arms 3 and 4 in both fights, Gimard's arm 6, Iota's arm 3) ([the arm step table](../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)). An arm a longer fight runs past the lone recording's length also runs its tail on the closing frame's row (Gimard's arm 12). Grade `capture`.

The unit is the bodies' own ticks. Priced by the retail runner on states from inside Barra's arm 3 (`retail-exec battle-cost --mode parts` / `spans`, the lone caster's and Gala's on `battle_kor_spoon_strike`), the two frames call every routine and link every primitive alike except the battle anim tick `FUN_80047430`, once a body (`2` against `5`), and inside a party member's the facial animator `FUN_8004C7B4` with its MoveImages (`1` against `3`): `8` to `9` hblanks of interrupt-free work.
A `--cd-trace` recording of each cast reads the clip's stop watch at `.64` to `.67` of every frame of arms 3 to 6 on both sides, so that work is about a third of what the frame costs: arm 4's work `84` / `95` hblanks (lone / full), its cost `235` / `277`. Arm 3's dear first frames carry the fight's stage besides. Hiding the members draws nothing, but it does not stop their ticks ([the arm table](../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)). Grade `capture`.

**Next step.** The engine holds the counts, but its summon arm tables carry rungs, not costs. Tables that carry each frame's lone cost (`cast-arm-cost-rows.py` reads it off the same recordings) give the term a base: the bodies' work over the arm's poll share, checked on the full-party Barra and Gimard films before it goes on by default.

### A real console's frame cost

**Known.** The frame's entry is `max(cpu, dma + draw of the previous pass's table)` from one vsync. The GPU half is modelled on the v2 GPU's measured costs with no free constant, which reads mednafen's waits to `8` hblanks at the median ([what a real console's frame costs](../subsystems/battle-stage-camera/frame-cost-console.md#what-a-real-consoles-frame-costs)). The CD half is PCSX-Redux's response time ([the CD stop watch](../subsystems/battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)). The instruction cost is two cycles an instruction on PCSX-Redux and the R3000's cache, load and GTE timing on Mednafen. What is left is whether hardware runs at Mednafen's. Grade `capture`.

The retail interpreter's console clock prices the GTE as Mednafen does (a command runs its latency beside the CPU, the next GTE access waits it out): a battle pass's CPU window reads `.93` of its PCSX-Redux cycles (sd `.02`, `1740` passes of the strike and arts states), `.85` without the latency ([a pass's window](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)).

The ratio is each routine's own, `.64` for the ground grid to `1.39` for a culled primitive, and a Mednafen film's frames seated in the interpreter read Mednafen's CPU word on that clock to about a hblank, with eighteen hblanks of interrupts a blank ([a Mednafen frame in the interpreter](../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)). The engine prices both timings on it ([the console's clock](../subsystems/battle-stage-camera/frame-cost-console.md#the-consoles-clock)), so Mednafen's side is closed. Grade `capture`.

The GPU half read the host's drawn meshes, and they held fewer polygons than retail's table. On `player_steal_skeleton_pre` (a Mednafen film, `frame-cost-film.py --ram-out`) the `0x1E` frames after Vahn's first shout are the GPU's: the CPU ends at `495`, `495` and `416` hblanks and the entries read `546`, `520` and `516`, the wait on Mednafen's rules over a table of `2368..2378` polygons reading `511..512`.
The engine prices those passes `492..495` on its own table of `2255..2266`, under the step-`3` rung `0x1FF`, so its ring falls to `2` where retail's holds `3`. Retail's table links the bodies' faces whose `NCLIP` is zero (`172` of `1042` body packets on one frame; the leaves cull a negative area only, [the dispatch table](../subsystems/renderer.md#per-prim-dispatch-table-fun_80043390)), and the census counts them (`1028` body polygons against the host's `881`).

Priced on whole screen pixels with a zero area kept, the same passes read `521..523` and the cast's sound moves from `.724` to `.837`, its score on retail's own steps (`cast_core` `.927` to `.904`); with the leaves' off-screen reject added as well they read `498`, the host's table still about `100` polygons short of the census's. Grade `capture`.

What the steal's `cast_core` window still misses is when its cues key, not what they sound like. Held half a second at a time against the recording (`pcm-retail --per-second`, then each half second's best lag), the engine's cast reads `.90` to `.99` wherever it keys on retail's vsync, and every half second that scores near `0` scores `.81` to `1.000` one or two vsyncs off:
the swing cue `25` of each strike keys a vsync late, and from the second strike's hit (`76`, `775`, then `22`, `22` and `13`, `3.4` seconds on) every cue keys two vsyncs early. Both channels show the same split, the engine's own steps and retail's (`cast_core_steps`, where the drain holds each batch on retail's frame time), and both strikes enter their states on retail's vsyncs, so it is the second strike's hit pass, a frame (three vsyncs) early against its swing, not the frame cost. Keyed on retail's vsyncs, the four half seconds from `3.5` read `.998` to `1.000`. Grade `capture`.

The steal's frames keep their step. In the Mednafen RAM film of the same state (`frame-cost-film.py --ram-out`), libetc's last `VSync` return (`0x800797D4`) moves every three vsyncs through both strikes; what reads as a four-vsync frame on the main loop's counter (`gp+0x480`, at `73`, `78`, `183` and `189` vsyncs past the state) is the counter stepping late behind each `0x11` commit pass, whose `"ME"` decode (`FUN_8002B28C`, `118` hblanks of the pass's `399` on the console clock, the frame stood in the interpreter with `battle-cost --frame-image`) sits inside the cost window. Against those returns the engine's cast on retail's steps commits the second `0x11` a vsync early (`184` against the frame that opens at `185`).
Keyed at the vsync the drain's work ends in rounded up in place of down (`World::battle_ring_drain_vsyncs`), the whole cast's sound rises `.837` to `.862` and its core window falls `.904` to `.873`, so the keying law is not the miss either. Grade `capture`.

The voices settle it. A Mednafen film of the state with each voice's envelope phase and start address a vsync beside libetc's returns (the cue voices are `20..23`) keys every ring cue a vsync after the engine's cast through the step-`2` frames, where the engine's frames open a vsync ahead of retail's (its first frame three vsyncs against retail's four), and two vsyncs after it from the step-`3` frames on, where the two frames open on the same vsyncs from `77`: `76` at `209` against `207`, `22` at `242` and `256` against `240` and `254`, `13` at `271` against `269`, the first strike's `82`, `25`, `7` and `775` the same.
So the second strike's commit is not early: the cue's key is late against its frame at step `3`, by two vsyncs more than the drain law (`World::battle_ring_drain_vsyncs`, the pass's CPU price over `263`) puts it, where at step `2` the law and retail agree. Grade `capture`.

The drain does not key the cue. Each ring slot goes to the cue key-on `FUN_80065034` (`0x80016D94`, `0x80016E70`), which stages the voice's attributes and sets its bit in the key-on accumulator `0x801CDB48` (through the note-on `FUN_80067550`); the sound tick `FUN_80062F98`, entered once a vertical blank, flushes at its head (`jal 0x80065BAC` at `0x80062FDC`), and the flush writes the accumulator to the SPU (`SpuSetKey(1, ..)`, `jal 0x8006B854` at `0x80065F74`). So a cue keys on the first blank after the drain: the pass's CPU end over `263`, rounded up. Grade `disassembly`.
A PCSX-Redux probe of a Gobu strike (breakpoints on the drain's calls, the flush and the key write) keys all `15` drained cues at the next flush, `83` to `151` hblanks after the drain, the drains `374..431` hblanks into step-`2` frames. On the steal's Mednafen film the same law, read on retail's own CPU end (`gp+0x3A8`, stored before the GPU wait), puts every one of the `26` key-ons on the vsync its voice opens: `+2` on the step-`2` frames (CPU `342..365`), `+2` or `+3` on the step-`3` frames (`352..495` and `555..706`). Grade `capture`.
What separates the port's keys from retail's on the steal is the frames, not the law: on retail's vsyncs the port's step-`2` cues key one early (the law rounds down) and its step-`3` cues two early, because its frames from the first step-`3` frame (vsync `76` against retail's `77`) open a vsync ahead: the art commit's pass at vsync `74` (its `"ME"` decode under the shout's polls) costs retail `540` hblanks, so the step-`2` frame runs three vsyncs, and the port prices it `515`, under the span law's edge of `520`, and runs two.
The retail interpreter on that frame's Mednafen RAM image (`battle-cost --frame-image --console-clock --mode irq`) reads its work `411` hblanks with two interrupts (`13.7`) where its neighbour reads `336` with one; the port's work is `402` (`343` on the neighbour), and the polls' share takes both to the cost. Grade `capture`.
Rounded up on the port's own prices (`LEGAIA_DIAG_RING_DRAIN_ROUND_UP`), the cast channels lose more than they gain: `battle_melee_hit_spark`'s core `.998` to `.953`, the steal's `.897` to `.873` (its whole cast `.778` to `.820`), `cort_guilty_cross_mid_cast`'s cast `.913` to `.860`, Gimard's second Tail Fire core `.971` to `.985`, `-0.27` net over the cast states' channels. On the melee the cast already fits a vsync late on the rounded-down law (its offset `-696` samples), so rounding up puts it past the one-vsync reach. The default stays rounded down. Grade `capture`.

The commit pass's shortfall is the commit's own work: the interpreter's console clock reads the member tick's and the seek selector's cycles `8` hblanks over the frames before, beside the decode's `61` ([the steal's frames](../subsystems/audio/pcm-drive.md#the-steals-frames-stand-on-a-rung)). With that and each ring batch held on its own pass's price, every ring cue of the steal keys on retail's vsync on the port's own clock, and its `cast` reads `.986`. Grade `capture` + `disassembly`.

**Next step.** A real console's ring (`0x80084098`) with `gp+0x3A8` / `gp+0x3AC`, logged through a full party's strike and a cast's voice, decides both halves. The bodies' share is now priced on the census's linked packets ([the GPU wait on the census's packets](../subsystems/battle-stage-camera/frame-cost-gpu.md#the-gpu-wait-on-the-censuss-packets)); the stage, grid and effects are still the host's draws.

### The battle camera against retail

**Known.** Ranked by `cast-camera-rank.py` over the strike, arts, Seru and enemy film sets, the residue is pacing, not framing law: where the worst films part, the engine holds retail's pose of the pass before or after to the unit (`kor_shade_pre_fatal_decision`'s `0x6E` chase). What sets the pass is the frame step ([a heavy fight's hit frames](../subsystems/battle-stage-camera/frame-cost-gpu.md#a-heavy-fights-hit-frames)) and, in the harness, where a film opens. The player summons, filmed per arm on retail's steps, hold no sustained error over `5` px: what is left there is the exit band's pass a vsync apart ([the image table](../tooling/cast-sequence-oracle/image-table.md#a-plain-films-low-arm-can-be-the-recordings)). Grade `capture`.

Ranked again over the strike set (`65` films) the mean sustained error is `0.24` px, every film but `retona_king_frog_strike` (`2.9`) and `jou_nova_v3_strike` (`2.4`) under `1.5`; over the arts set (`22` films) it is `0.74`, Dragon Fangs' super open (`7.3`) and Heaven's Drop at `h6` (`4.9`) the two over `1`, both parting late in a string the step paces. Grade `capture`.

Filmed on retail's own steps and `rand()` words (the strict films), the step is out of the camera and what is left is law. The strike set (`108` films) holds a mean sustained `0.000` px and the arts set (`53`) `0.007`. The enemy casts (`163`) read `0.011` and the Seru (`29`) `0.027`; before the fixes below they read `0.019` and `0.129`. Grade `capture`.

Each fix was a framing order inside a cast module, read from its disassembly:

- PROT 0941's Steal calls case 6 before each arm turns the thief, so a pass frames the heading the pass before left; its `0xFF` arm frames nothing ([its notes](../subsystems/cast-module/routine-catalogue-bodies.md#fourteen-trampoline-arm-bodies)).
- A pass whose last gate returns `0` spends its drift for the whole pass, in the capture band's `0x70` and the summon band's `0x36` (Glare, Dark Typhoon, Big Wave, Lapis Wave, Iota).
- PROT 0917's climb gates on the TR y global, which the walker that lands arm 0's cut has already reset.
- PROT 0903's `0xFF` arm frames case 8 once more.
- Spoon's arm 6 and Nighto's arm 5 build their passing tween over the whole pass's drift.

On those films the strict score gains up to `.052` (`retona_hells_rat_steal` `.933` to `.985`), and none falls. Grade `disassembly` + `capture`.

What is left over `0.1` px:

- `s9F`'s arm `0xC` row height (TR y `4` units, the mean `+0x3E` over the living monsters, `0x801F7CC4`), `0.30` px.
- `s86`'s focus (`4` units), `0.31` px.

Grade `capture`.

Two films closed. Fatal Decision's arm 11 stages the victim's reaction and frames it before the victim's anim tick commits the clip, so case 8 reads an idle victim ([its notes](../subsystems/cast-module/notes-enemy-casts-late.md#prot-0954-fatal-decision)): a `--watch` recording holds the victim's `+0x1D9` at `0` through the arm's pass, and the port, which committed the clip at once, framed over the flinch (TR y target `745` for retail's `640`).
Staged, `jou_nightmare_forced_fatal_decision` reads `0.00` px from `1.73` (strict `.9985` to `.9996`).
`s84`'s yaw ladder was the step of the pass Gizam's release ends ([its notes](../subsystems/cast-module/notes-seru.md#prot-0906-gizam)): priced under arm 5's key, the first arm-6 pass ran step `4` for retail's `3`, the counter drifted one unit over, and the Done band's case-6 tween stepped `136` a frame for `135`.
Re-priced on arm 6, every camera row of the film equals retail's (strict `.9720` to `.9846`). Grade `disassembly` + `capture`.

**Next step.** The two rows left are sub-unit: `s9F`'s mean over the living monsters' `+0x3E` and `s86`'s focus, each against a RAM read of the pass.

### Seru arms low on retail's steps

**Known.** Read arm by arm on retail's steps, a few arms of the player Seru set stay low. Ozma's bolt arms 7 to 9 read about `.98` with the `rand()` stream intact.
The bolts of arms 8 and 9 are retail's packet for packet: RAM images of arm 8 (vsyncs `1450`, `1460`, `1480`) read against the engine's primitive census (`LEGAIA_DIAG_BATTLE_PRIMS_TICKS`) pair all `36..39` of each table's bolt packets with none moved on the ticks that table was built on (record 1 of `1460` with ticks `1004..1006`, record 0 with `1008..1010`), so what holds those arms is which pass's ring the paired frame shows, not the ring.
Zenoir's arm 7 (`.931` at its lowest) reads low the same way: paired frames hold the same creature and rays, and the differences run along the rays' edges. It has had no primitive read against a RAM image, so this is a reading of the pictures. Grade `capture`.
Slippery's arm 10 (`.977`) holds retail's `rand()` words, damage and camera; the recording lacks the rain streaks that lean one way, which is PCSX-Redux's shaded-line routine and not the game's ([its notes](../subsystems/cast-module/notes-summon-holds.md#prot-0920-slippery)).
Viguro's arm-12 bolts, the same ribbon call, land stroke for stroke on retail's, pass for pass, leaving one-pixel fringes along each segment. A RAM image of its lowest frame (vsync `1289`) pairs every bolt packet and all `172` of the green streak packets with the census of the paired tick (`1356`) at a median offset under a pixel, none moved, so the arm's residual is below the packet: the rasteriser's edges, not the geometry.
Theeder's first sweep frame, where retail holds a screen-wide wedge ([its notes](../subsystems/cast-module/notes-seru.md#prot-0904-theeder)). The engine's census on the paired tick (`1193` of the `0x82` film) holds arm 11's exit packet, the core alone from the root `(181, 130)` to the rest tip, which stands behind the eye and saturates to `(-1024, 1023)`; its first fan pair comes a tick later (`1194`) and projects through arm 12's framing (root `(162, 98)`). Retail's frame holds that pair through arm 11's view, so the first sweep pass's packet is both a pass early and a view late against the port's.
The disassembly settles which pass draws what. Arm 11's exit pass arms the instant cut to arm 12's framing (`FUN_801D829C`, frame count `1`, at `0x801F7814`) and then calls the fan routine on the rest tip (`0x801F792C`), which finds the count arm 10 zeroed (`0x801F7760`) and draws the core alone; the pass stores the next arm (`0x801F7F04`) and returns, so nothing of arm 12 runs on it. Arm 12's first pass draws the one pair. Both project through `FUN_800195A8`'s `RotTrans` on whatever matrix the GTE holds.
The recording's frames show what that order makes of the cut: the last charge pass (`244`) is on screen at vsyncs `1141` / `1143` in arm 11's close shot, and the next two shots already hold arm 12's scene with the pair; the exit pass's core-alone frame is never captured. Read so, the cut a module arms shows on the following pass's scene, whose packets project through the view the exit pass drew: retail's paired frame is the first sweep pass, the engine's tick (`1193`) the exit pass, whose scene already shows the cut.
Landing Theeder's module shots a pass late in the engine (a trial over every shot of `0x82`) dropped the film `.998` to `.988`, since every other frame of the film pairs on the cut as the engine lands it; the residual is the pairing of that one frame, not the module. Grade `disassembly` + `capture`.
An arm low on the plain seat alone is the recording's pacing, not the director ([the image table](../tooling/cast-sequence-oracle/image-table.md#a-plain-films-low-arm-can-be-the-recordings)). Grade `capture`.

The arms that closed are in the settled register ([battle](re-settled-threads/battle.md)) and on the [cast module](../subsystems/cast-module/notes-summon-creatures.md) page.

Freed's arm 4 (`0x8A` film, `.906` at its lowest, retail vsync `653`, engine tick `677`) was the scoring instrument, not the arm. Under the PCSX-Redux instrument (`LEGAIA_PSX_CAPTURE_RASTER=pcsx-redux`) the engine drew one-pixel dark and bright lines along the crystals' quad seams that neither the recording nor the engine's console-rule frame shows (`(2, 2, 2)` in 5-bit where retail reads `(24, 31, 31)`).
The crystals are a raised node's far-arm mesh, which retail links as two `GT3` packets fanned on `v0`-`v3`. Emitted as a fan on shared corners, the primitive plan read each pair as one `GT4` in packet order, the instrument took the quad as folded, and its widening margins pointed inward ([the fan's record](../subsystems/renderer-port/gpu-rules.md#a-far-arm-fan-is-two-triangles)).
Drawn as two triangles under the instrument, the seams close; the `0x8A` film reads `.9643` to `.9660`, the `0x90` film, whose creature and floor slab take the same arm, `.9676` to `.9831`, and the enemy set's `teien_berserker_pre_stone_circle__B9` `.9747` to `.9910`. No film and no battle still falls. Grade `disassembly` + `capture`.

Kemaro's bite (PROT 0918) parts by one pass. On the `0x90` film (retail vsync `2303`, engine tick `2204`, `.977`) the frame that first shows the bite's ring and cross still holds the spear in retail, on its way out of the right edge, and the port's spear is gone; the frame before it, retail's spear stands at rest and the port's has started (`.988`). The arm's close stands at `.999`. Arm 19 is the film's other low run (`.973`). Grade `capture`.

The `0x90` film's lowest run was not an arm. The Done band's close-up under the magic-level banner (state `0x51`, retail vsyncs `2611..2647`) read `.75` a pair with the camera equal on every channel the film compares, the pixels parting only on the near floor below row `141`. The band eases the focus height back to `0` from where the cast left it, and retail's floor stands at the focus height, which the port's stood under ([the grid follows the focus](../subsystems/battle-stage-camera/background.md#the-grid-follows-the-focus)).
With the floor lifted the run reads `1.000` and the film `.9636` to `.9676` on retail's steps and words; Rogue Thunder's capture arm `0x6A` band (`.806` over `53` passes) was the same floor, and its film reads `.9740` to `.9911`. No other film of the Seru and enemy sets moves. Grade `disassembly` + `capture`.

`s84`'s Done band (`.66` a pair over `28` passes) was the [camera's](#the-battle-camera-against-retail) yaw ladder, the pass Gizam's release ends priced on the wrong arm; re-priced, the band reads `.99` and up and the film `.9720` to `.9846`. Grade `disassembly` + `capture`.

Ozma's body close-up (`sA0` arms 7 and 8, `.82` a pair) was the creature's quads cut along the wrong diagonal. The creature's node raises `+0x42`, which sends its objects through the table renderer, and that renderer fans each quad from its first corner as two `GT3`s on `v0`-`v3`, each in its own bucket ([a raised actor's quads](../subsystems/renderer/mesh-leaf.md#what-a-raised-0x42-draws)); the port drew them as the dispatcher's `GT4`, cut on `v1`-`v2`.
A RAM image of the arm, drawn by `ot-soft`, reproduces retail's frame to the pixel and holds `169` of the creature's quads as such pairs, and a `--watch` on one packet finds the fan's stores (`0x80027CD8`, `0x80027E68`).
Re-cut on both hosts, every Seru film whose creature raises `+0x42` rises and no film falls: `sA0` `.9735` to `.9967`, `s9E` `.9840` to `.9977`, `s8D` `.9846` to `.9960`, `s8B` `.9910` to `.9957`, `s99` `.9876` to `.9909`, Thunder Needle `.9760` to `.9837`. Grade `disassembly` + `capture`.

**Next step.** A primitive read of Zenoir's arm 7 against a RAM image. For Kemaro, a `--retail-parts` recording of arm 13: which pass first adds to the spear's node, against the port's first step of it ([where a film leaves retail's words](../tooling/cast-sequence-oracle/seru-set.md#where-a-plain-film-leaves-retails-words)).

### The party arts' frame cost

**Known.** What is left of the party arts' films (`scripts/ci/film-sets/arts.txt`) is the frame step, and of the step a handful of passes whose price sits within a few hblanks of the `0x2D1` rung, the cost at which a frame takes one more vsync. The terms read off the PCSX-Redux recordings are the polygon base, the close shot's base, the shout's own pass, a voice line's span in passes, where a shout's polls end, an effect's ring builds and a weapon trail's sweep. The census and the span law price them, both on by default (`WorldToggles::battle_poly_frame_cost`, `battle_frame_span_law`), with the arts shout's seek timing (`World::time_arts_voice_seek`). The paragraphs below state each term and what a trial of the alternatives reads.

**Where the films stand.** On the recording's own steps (`--retail-steps`) the arts set reads `.9944` against `.9835` plain, so the step is worth about `.011` of the set's image. The census on retail's trajectory (`film-step-model.py`) reads retail's step on `.988` of the census-priced passes once retail's raw entries over `0x2BC` are scored (`.998` with them left out, which hid the `0x2D1` rung), the grounded table on `.994`. A plain run reads it on `.980` of frames (`film-step-model.py --plain`), and every cue of the set lands, Tri-Somersault's `0x019` and Super Ironhead's `18` included.

Of the `45` plain passes off retail's step, `13` are frames retail runs over `0x2D0` that the census prices under it (Heaven's Drop, Tri-Somersault's one pass at `713`, the Chains' `0x1F` at `719`, the first loaded pass of a seeking shout), `30` are frames retail runs at `676..719` that the census prices `721..750` (Heaven's Drop, the Flying Knees, the Chains' and Tri-Somersault's `0x20`, Dragon Fangs' lone ghost), and two sit on the `0x1FF` rung in the Done band. The over-priced thirty are the HUD an arts frame shows and the fight's own offset.

Two runs of clamped frames are work the census's flat units do not carry; each is priced by a term of its own, on by default. Frost Breath's eight `0x20` passes carry two texture-`1` ring builds at `38928` cycles each, `36` hblanks ([the ring builds](../subsystems/battle-stage-camera/frame-cost-cd.md#the-ring-builds)); Tri-Somersault's slow-motion `0x1E` passes carry Vahn's sixteen-step weapon-trail sweep, sixteen keyframe decodes a frame, `81` to `106` hblanks where the unit priced `43` ([a weapon trail's sweep](../subsystems/battle-stage-camera/frame-cost-hud.md#a-weapon-trails-sweep)). Without the two terms the arts read `.9862`, a plain run's step on `.979` of frames and `56` passes off; with the HUD and the list walk beside them, `.9912`, `.988` and `33`.

Heaven's Drop keeps `16` of them (`13` with the opt-ins): its late `0x20` frames price `20` to `35` over retail's `687..716` through the dead target's sink with the counts and the walk's own cost matching the interpreter's, the leaves' triangle prices over their leaves' ([what the fitted prices trade](../subsystems/battle-stage-camera/frame-cost-leaves.md#what-the-fitted-prices-trade)).

The over-priced eight are the HUD an arts frame shows, two plaques where the leaves' intercept holds a strike's: priced, with the actor render's list walk, the arts read `.9878`, a plain run's step agrees on `.985` of frames and `41` passes stay off, but two strike films fall past `.01`, so both terms stay opt-in ([the HUD a frame shows](../subsystems/battle-stage-camera/frame-cost-hud.md#the-hud-a-frame-shows)).

Neither fall is a term priced wrong: Frog's strike sits on the `0x1FF` rung under the second blank's interrupt and agrees with retail's step on more passes with the terms than without, and Neo Grude's frames price over retail's before either term ([the second blank's gap](../subsystems/battle-stage-camera/frame-cost-leaves.md#the-second-blanks-gap)). What would let them on is the strikes' per-fight offset, not another term.

No draw term stands behind the worst rows: on the recording's steps Dragon Fangs reads `.997` with its return state at `.995` or over, so neither a separation push (`FUN_80050BB8`) nor a missing effect parts its return from retail's: a plain run's one pass off retail's step is the lone-ghost pass ([the knife edge](../subsystems/battle-stage-camera/frame-cost-hud.md#the-knife-edge-on-retails-own-code)), `716` on retail and `745` on the leaves (`738` with the opt-in terms), on a stretch the fight prices `13` to `22` over retail either side of it, and the clip runs a game tick ahead from there to the Done band; the lowest parts left on those steps are the opening pairs of films that begin inside a shout (Flying Knee's `0x1F`, `.923` over `23` pairs). Grade `capture`.

**The Super Arts' return.** The return state `0x20` of a Super Art opens in slow motion with the ground grid's gate closed and the backdrop pair fading, and a share charged on the backdrop pair's flag charges those frames the grid's walk: `--cd-trace` recordings read them at `2.78` times the leaves' work where every frame that draws the grid reads `3.11`. The share follows the grid's gate ([the backdrop share is the grid's walk](../subsystems/battle-stage-camera/frame-cost-leaves.md#the-backdrop-share-is-the-grids-walk)), and Dragon Fangs' return runs its polled passes on retail's lengths: `.939` against `.923`, Heaven's Drop `.987` against `.973`, Super Ironhead `.996` against `.985`. Grade `disassembly` for the gate, `capture` for the ratios and films.

**The base under a close shot.** `battle_jou_party_gala_super_ironhead_super_open` stands with one Theeder alive and costs `442` hblanks a bare `0x1E` frame, where the action-state table's full-party row is `622`. The census counts what the shot links, so it holds this case: the film's frames are off retail's step on `2` of `223`, both within `25` hblanks of an edge.

**An arts shout's own pass.** The commit that issues the shout costs over `0x2D0` itself (Tri-Somersault's `--cd-trace` recording issues `SeekL` inside frames `1509` and `1539`), and the seek timing loads it ([an arts shout's seek](../subsystems/battle-stage-camera/frame-cost-cd.md#an-arts-shouts-read)). On Slash Kick and Sonic Javelin the shout's first polled frame runs `6` and `7` vsyncs on both sides and the next `8`, but on step `3` where retail's runs `4`: retail's commit frame costs over `0x2D0` (Sonic Javelin's `737` on a `--cd-trace` recording, its `CdlSetloc` / `CdlSeekL` interrupts `8` hblanks of it) and the port's `714`. Adding the three interrupts to the cue pass seats retail's step on Sonic Javelin and the film falls `.9664` to `.9506`, so it is not ported. Grade `capture`.

**A polled frame's length.** On retail's trajectory (`--cd-trace` recordings, each engine pass on the recording's step) a fully polled frame that draws the grid costs `3.11` times the leaves' work at the median, `3.08` to `3.16` film by film, and `2.90` times its own cost less the CD interrupt spans on every film. Over those `356` frames the span lands on retail's vsync count for `.86` at a ratio of `3.1` and `.77` at `3.2` (`frame_clock::ARTS_SHOUT_CENSUS_RATIO_MILLI`). A plain run still reads better at `3.2`: with `3.11` the set's mean reads `.9821` (Tornado Flame `-.0196`, Dragon Fangs `-.0104`), so the default stays ([an arts shout's window](../subsystems/battle-stage-camera/frame-cost-cd.md#an-arts-shouts-window)). Grade `capture`.

Each loaded pass is a knife edge at either ratio: Super Ironhead's first shout prices three frames `1565..1581` where `1558` parts six vsyncs from seven, and a frame a vsync long moves every later pass boundary under the line.

**Where a shout's polls end.** The stop watch pauses the drive `13.7` vsyncs and `12` a thousand of the span past the clip's span, counted from its `CdlReadS` (twenty-six shouts of the arts films' `--cd-trace` recordings, spans `44` to `366`), and the read goes out `3.20` vsyncs after the seek on a seeking shout. The port's window ends there, to the hblank, and the pass the `Pause` lands in runs its remaining work at full speed. The image channel pairs on the game clock and does not move (`.9835` against `.9834`); over the films' `65` strike-state segments the port's ticks stand `52` vsyncs from retail's summed film by film, against `123`, and `8936` in all against retail's `8938`. Grade `capture`.

A module line's polled frames take the same share of the CPU as an arts shout's: the polls' share is one law, and the lines differ in the census's work ([the polls' share is one law](../subsystems/battle-stage-camera/frame-cost-cd.md#the-polls-share-is-one-law)).

**What the census missed under the lines.** With the effect nodes' ring builds and the far-arm parts priced, `3.2` times the leaves' work reads the enemy lines' fully polled spans on retail's count for `.634` of `6200` frames against `.432` ([the ring builds](../subsystems/battle-stage-camera/frame-cost-cd.md#the-ring-builds)). Filmed, the builds and far-arm terms move the four sets by `-.0056` summed over `226` films, and with the polled-leaf price Call Wave's arm 3 falls (`-.046` lone target), its image following the pass the line ends on: the line's end to the pass is what the terms wait on. Grade `capture`.

**The base is the polygons a shot links.** On the arts and strike films retail's unloaded frames read `35 + .181` a linked polygon (rms `39` hblanks, the step right on `.93` of frames held out by film) against the table's rms `84` and `.76`, and the enemy casts' Done-band settles run from `300` to `688` on a full party along the same line. Body triangles, their on-screen share and the ground grid's drawn cells, the counts the world holds, do not predict the linked count held out by film ([the step agreement table](../tooling/cast-sequence-oracle.md#the-step-agreement-table)).

The polygon pricing is the [census](../subsystems/battle-stage-camera/frame-cost-census.md#the-census), on by default on both hosts.

**A voice line's span in passes.** A frame under the polls runs `6` to `9` vsyncs on the recordings and `5` with the span law off, so with it off Tornado Flame's `357`-vsync line covers about `50` of retail's passes and `70` of the port's: its return state `0x20` runs on under the polls and reads `.795`, and the *HYPER ARTS!!* banner, timed on vsyncs, outlasts retail's against the action. The [span law](../subsystems/battle-stage-camera/frame-step.md#a-frames-span) prices the span and is on by default.

Counting the span in passes off the table's work (each loaded pass draining the line by the vsyncs retail's frame would run) reads the enemy sample's step agreement `.860` against `.817` without it, and its films `.9388` against `.9417`: the table's work is too far from a frame's own, and Aluru Cannon's `0x2B`, loaded through all of retail's `317` vsyncs, runs out of line early. What holds is the narrow case: the same count read only at the Done band ([a spent voice line loads no Done-band frame](../subsystems/battle-stage-camera/frame-cost-gpu.md#a-voice-line-loads-no-done-band-frame)).

Tri-Somersault's cue `0x019` stands between cursors `186` and `192` of the Somersault clip, a `6`-tick window that retail reaches one pass after the first lone ghost because the frame after that ghost runs step `3` (cursor `+18`, not `+24`). The port runs that frame on step `3` and the film plays all `28` cues. Grade `capture`.

**Next step.** The HUD an arts frame shows and the actor render's list walk are priced and opt-in, because two strike films fall with them on; what would let them on is the strikes' [per-fight offset](#the-frame-steps-per-fight-offset), not another term. The passes left after that are knife edges with no term of their own.

### The ME reader's rate on a console's timing

**Known.** The battle frame clock prices an art commit's `"ME"` decode (`FUN_8002B28C`) by the battle CD timing (`frame_clock::me_decode_steps_work`). On PCSX-Redux's it is `2.275` cycles an instruction, the retail interpreter's clock over every `readef.DAT` entry and within `2%` of seven breakpoint-traced calls in the battle-end films. On a console's and Mednafen's it is `1.165` (`ME_DECODE_CONSOLE_CYCLES_PER_STEP_MILLI`), and the results sequencer's two heavy-pass terms are not priced there.

The two emulators part on the CPU, not on the CD, the DMA or the interrupts. PCSX-Redux's interpreter charges two cycles an instruction and one a data access whatever the region. Mednafen (`1.29.0`, `psx/cpu.cpp`, `psx/psx.cpp`) runs code out of the R3000's 4 KiB instruction cache at one cycle an issued instruction, charges a line fill on a miss, overlaps a main-RAM load with the instructions after it until one reads its register, and charges nothing for a scratchpad load or a store. The reader's loop fits in the cache and its codec works out of the scratchpad, so it runs near one cycle an instruction there.

The retail interpreter's console clock (`psx_retail_exec::console_clock`) follows that model; over every `readef.DAT` entry it reads the reader at `1.153` to `1.186` cycles an instruction (`retail-exec`'s `the_archive_reader_costs_its_console_cycles`).

The Mednafen recordings of the victory load-hold measurement (`evil_medallion_rage_battle` and `player_steal_skeleton_pre` played to the battle's end, the frame-cost ring per frame) show a decode pass as the commit frame's cost over the steady frames around it:

| Recording, vsync | Stream | Instructions | Commit / around | Over | At `1.165` |
|---|---|---|---|---|---|
| Rage, `9098` | `0x22` | `171779` | `716` / `612` | `104` | `93` |
| steal, `128936` | `0x19` | `115377` | `484` / `410` | `73` | `62` |
| steal, `129047` | `0x19` | `115377` | `496` / `402` | `94` | `62` |
| steal, `128967` | `0x27` | `111462` | `541` / `431` | `110` | `60` |
| steal, `129078` | `0x27` | `111462` | `543` / `445` | `98` | `60` |

Every pass sits over the modelled decode, by `11` to `50` hblanks, and the decode is not what parts them. Seated in the interpreter, Rage's commit pass costs `709` hblanks on the console clock with its interrupts in, against the `716` recorded: the longer pass reaches one more vertical blank, eighteen hblanks on Mednafen. The steal's first `0x19` commit issues a shout and costs `441` there against the `484` recorded, the clip's polls opening inside it; its first `0x27` runs under those polls whole, `411` against `541` ([the console's clock](../subsystems/battle-stage-camera/frame-cost-console.md#the-consoles-clock)). Grade `capture` for the passes, the emulator's source for the model.

A shout's commands load its own pass from its seek's end, and the port times them there ([the console's clock](../subsystems/battle-stage-camera/frame-cost-console.md#the-consoles-clock)). What stays open is a real console's rate.

**Next step.** A real console's commit pass, as for [its frame cost](#a-real-consoles-frame-cost).

### A summon's opening on Mednafen

**Known.** Priced on a seeking drive, the side-band stage drops `-1` to `5` vsyncs past the module's arm 1 on Orb, Theeder, Nighto and Swordie, where retail drops it `-1` to `9` past ([the side-band token](../subsystems/cast-module/cast-voice.md#the-side-band-token)). Grade `capture`.

The flash's frames are retail's ring law over frames the interpreter reproduces. Frame-stepped Mednafen recordings of both states (`frame-cost-film.py --ram-out`, `captures/film-retail/_w76-s4c/mednafen-0x34/`),
each frame's image seated in the retail interpreter (`battle-cost --frame-image --console-clock --mode irq`), read Mednafen's CPU word `gp+0x3A8` through `0x34` to within `5` hblanks on one-blank frames and `20` under on two-blank ones, the eighteen hblanks a blank Mednafen adds ([a Mednafen frame](../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)). Theeder's flash costs `371` falling to `149`, Nighto's `202` falling to `86`. Theeder's ring holds step `3` sixteen passes past the close-up's last `531`, then `2`; Nighto's opens on `3` for a pass, runs `2`, and ends on `1`. Grade `capture`.

The port's opposite steps were the still harness's, not its price. The retail-compare child seats the capture's step (`LEGAIA_BATTLE_FRAME_STEP='3,51'` on Theeder, `'3,52'` on Nighto) with the party cost step off, which is where `2` and `3` came from. Run plain on Mednafen's drive (`LEGAIA_BATTLE_CD_TIMING=mednafen`, the cast-sequence recorder `LEGAIA_DIAG_CAST_SEQ`), the port prices both close-ups `505` then `460` and both flashes a flat `460..462` (`measured_frame_cost`'s full-party row, read off PCSX-Redux's steps): Theeder's flash runs `3` four passes then `2`, Nighto's `2` throughout. Grade `capture`.

The census links what retail links under the flash. The Mednafen state is saved about `22` vsyncs into `0x34`, not on its first pass: the caster's cast clip loops on cursors `128..136` and leaves the loop `20` vsyncs before `0x35` on Mednafen, the port and PCSX-Redux alike, and `0x34` runs `60` vsyncs on the port and on PCSX-Redux's Nighto film (`_w69-seru/films/s85`). Held at that place, the port's census reads `506`, `505`, `498`, `462`, `449`, `437` and `422` where retail's table links `507`, `471`, `461`, `444`, `428` and `398`; both drop to the backdrop's `40` / `41` on the same pass, when the caster's body leaves the draw tick (`FUN_8001ADA4` stops calling the body draw `FUN_80048A08`; seated in the interpreter, `--mode groups`), and both fall to `24` / `25` by `0x35`.
Before that place the port's `1031` packets are three bodies the close-up still frames, which the recording holds no frame of. From it on retail draws the caster's body alone: every other body keeps its lit word (`0x20080200` until `0x35`'s hide), and the draw tick leaves it out, as the port's draw plan does a pass or two later. Grade `capture`.

Priced on the census on the console clock (`WorldToggles::battle_summon_opening_census`, on by default, `LEGAIA_BATTLE_SUMMON_OPENING_CENSUS=0` lowers it), the per-vsync step through `0x33..0x35` against the four Mednafen recordings (`_w73-s21/mednafen-summons`, aligned on `0x35`'s entry) reads `.797` on Nighto against `.464` on the band's row, `.895` on Swordie against `.737`, `.688` on Theeder against `.645`, and `.942` on Orb either way. Nighto's flash runs `3` to `33` vsyncs before `0x35` (retail `34`), then `2`, and enters `0x35` at `1`; Swordie's falls to `1` `13` vsyncs before (retail `16`). Grade `capture`.

Theeder's does not. Retail's close-up tail climbs `488`, `499`, `505`, `506` and `531` on its ring, which holds step `3` sixteen passes past the `531` to `16` vsyncs before `0x35`; the census prices the same passes `476..489` on the console clock (`501..509` on PCSX-Redux's), and its last dear pass is the close-up's first, so the flash falls to `2` `44` vsyncs before. The linked counts agree there (`1574` and `1351` against retail's `1591` and `1350`), so the tail's excess is work the census does not count. Grade `capture`.

Most of that excess is the `summon.dat` read. A frame-stepped recording of the tail with its RAM images (`captures/film-retail/_w76-s4d/mednafen-theeder-tail/`), each frame's image seated in the interpreter (`battle-cost --frame-image --console-clock --mode irq --pad-exchange`), reads Mednafen's word to `-7..+0` hblanks on the passes with the drive paused or seeking (`2911`, `2912`, `2916`, `2922`) and `13`, `15`, `19` and `14` hblanks short on passes while the drive streams the slot's sectors (`DriveStatus 5`, `2.5` sectors a vsync): about `1.9` hblanks a sector, which the interpreter, with no drive, does not run.
The pass the first slot's last sector lands on (`2910`, `CdlPause` issued behind it) reads `37` short, the second slot's (`2921`) `8`. The census's console price stands about `10` hblanks under the interpreter on the tail (`476..480` against `486..493`). Grade `capture`.

A sector term alone would not move the step: it lifts the port's tail to about `495`, under the `512` rung, and the pass that crosses it on retail is the slot's last, whose excess differs between the two slots. Neither is priced.

The default ladder seed reads the same with the census pricing the opening and without it: part C reaches `35` of `35` milestones on its first attempt with no reload either way, part B `140` of `140`. The stream re-deals from the Caruban fight on, so the frames differ (the credits at `17598124` against `18041330`). Grade `capture`.

The `CdlPause`'s completion is not that pass's work. The same recording carries Mednafen's pending command each frame (`frame-cost-film.py`'s `cmd`, `cmd_phase`, `cmd_left`: the drive's `PendingCommand`, its phase and its counter): on the row the pause is issued (`23843`, frame `2910`) the command is already `9` in phase `2` with `1215878` cycles to its second response, and the counter runs out `2.15` vsyncs on (`649756`, `83631`, `0` on the next three rows), inside frame `2911`, whose word the interpreter reads to `-7..+0`. The first response stands ahead of the issue row, so what frame `2910` runs past the interpreter is the issue side: the last sector's interrupt and the poller's `CdControl` up to the first response. Grade `capture`.

Mednafen's completion time is its own estimate, not a console's: `Command_Pause` (`src/psx/cdc.cpp`) writes the first response and returns the delay to the second as `1124584` cycles, plus `CurSector * 42596 / 4500` for the head's place on the disc, plus a random `0..100000` (`PSX_GetRandU32`), doubled at single speed and marked in the source as an approximation. A completion read off a Mednafen recording can therefore move by up to `100000` cycles (`0.18` vsyncs) between two runs of one frame, and only the console can price it. Grade `docs`.

**Next step.** What the first slot's last pass costs retail (`37` hblanks over the interpreter, the second slot's `8`): the cycle the poller issues `CdlPause` at and the cycle its first response lands, against the pass's end of frame, for both slots, to name whether a wait on the first response is the difference.

Answered questions: [settled battle / arts / level-up](re-settled-threads/battle.md), [settled rendering / camera](re-settled-threads/rendering-camera.md), [settled world map](re-settled-threads/world-map.md); falsified readings: [battle](re-do-not-re-walk.md#battle--arts--level-up), [rendering / camera](re-do-not-re-walk.md#rendering--camera).

### The floors of a battle effect's corners

**Known.** A PSX-mode battle frame hands its placed parts, draw-kind-4 nodes, ground shadows and billboards to the vertex stage as world points, which the stage reads back through the camera's `f32` rows floored to q3.12: one to three units off the eye point `ActorGtePlace` computed, mostly low in `Y` and `Z`.
The probe `LEGAIA_DIAG_FX_EYE=1` draws those eye points themselves ([renderer port](../subsystems/renderer-port/posed-bodies.md#what-else-a-battle-places)). The placement's camera words match the scratchpad's saved matrix and translation (`0x1F8003C8`) in `battle_retona_viguro_lv2_thunder_break_mid_cast`, and `FUN_800195A8`'s law reproduces all 400 corners of a recorded ribbon run (`captures/w59-F/s87_ribbon`).
Under the probe `taiku_puera_death_game` rises `.9643` to `.9943`, but every Seru film falls (net `-.29`; `-.16` with camera-relative nodes left on the float read) and 190 of 581 battle stills fall (net `-.76`; parts alone `-.028`, the summon rays of `freed_summon_mid_cast` and `swordie_summon_mid_cast` `.9999` to `.989`). Grade `capture`.

The sprite arm's unsplit quads are settled: their corners are whole halfwords (`FUN_8002A5A4`) run through the model draw's matrix and translation, the chain the placement computes, and placed on the pixel each corner's divide writes they put Death Game's cards on retail's columns (`taiku_puera_death_game` `.9643` to `.9942`; [renderer port](../subsystems/renderer-port/posed-bodies.md#what-else-a-battle-places)). Bank 3's split quads split in model space with floored midpoints (`FUN_80045BB4`); placed on their pixels `s84`'s bubbles read `.9847` as on the float read, though the eye-space probe drops them to `.9763`, so that probe's own projection loses on near, wide pieces. The probe's other kinds (`k4ring`, `k4ribbon`, `parts`) lose the Seru films. Grade `disassembly` + `capture`.

**Next step.** Place the rings, ribbons and parts on their pixels (`ActorGtePlace::place_node_on_pixels`) one kind at a time against the Seru films, then read one summon ray's packets out of a state's ordering table beside the node words (`+0x14`, `+0x24`, `+0x52`, `+0x72`) and the camera, and find the chain whose floors give both: the camera-relative arm (`FUN_8001CF50`), the render scale's place in the product, or a matrix the cast loads that is not the camera's.

## Audio / BGM

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why does Theeder's score not subtract out of its recording? | open (narrowed) | One held note of the score is keyed a vsync late against the notes keyed before and after it. Lost sequencer calcs cannot do that: a loss holds every later event alike, so it never shortens the gap between two notes. Grade `disassembly` + `capture`. | What holds one key-on a vsync with the score's clock unchanged, since neither a lost calc nor an accumulator writer known to run off the lock can: a mednafen state ahead of the cast, run with that voice's KON and KOFF bits watched ([write-up](#why-does-theeders-score-not-subtract-out-of-its-recording)). |

Answered questions: [settled audio](re-settled-threads/audio.md); falsified readings: [audio / sound driver](re-do-not-re-walk.md#audio--sound-driver).

### Why does Theeder's score not subtract out of its recording?

**Known.** `theeder_summon_mid_cast` reads `0.71` on the [cast channel](../subsystems/audio/pcm.md#the-cast-channel)
with the state's [Monaural](../subsystems/audio/pcm-cast.md#the-monaural-states) seated and its cast offset free
to a frame step. What is left is the score's held notes, not its keying and not its sound:

- The score keys alike from its top: `seq-differential` on track `2013` reads `3354` of `3354`
  key-ons with `key 0`.
- Band by band (30 Hz to 22 kHz, octaves) the track render's level is the recording's within `1` dB
  over the first four seconds, so no part of the spectrum is missing.
- Split note by note (`audio-note-fit.py`), every note keyed after the state fits at offset `0`, and
  the gain of each falls from `1.0` to `0.55` from `2.1` to `2.9` s - the duck's `161 / 215` through
  the square taper. Two notes held from before the state, on tone `0x8008`, are what the whole-mix
  correlation loses: re-phasing those two alone lifts the first four seconds from `0.61` to `0.88`.
- At the state's own instant the port's voice for one of them (pitch `0x3AB`) stands six ADPCM blocks
  past the state's - one vsync at its pitch, `91` vsyncs after its key-on - while two others on the
  same tone keyed `151` and `69` vsyncs back stand where retail's do.

So retail keyed one note of that score a vsync later than a run from the top does.

**Tried and ruled out.** Standing the held
notes on the state's SPU instead (decoder, pitch counter, envelope, one vsync short of the match for
the port's KON lead) moves the cast row to `0.79` but costs the clean track rows a little, and it is
not kept. Three readings are ruled out. The tone's loop hiding a vsync on the other two: the pad
(`0x8008`, loop at `0x8038`) loops `666` blocks (`18648` samples) and a vsync moves its voices
`75`, `113` and `169` samples at pitches `0x1A2`, `0x272` and `0x3AB`, so a one-vsync shift shows
on every voice (read off the state's SPU RAM and voice registers). The silent history's phase: seated on the state's index,
the keying differential reads no `key` or `voice` row on `2013` and the cast row does not move. A
parked KON: the KON path never defers ([a key-on is never deferred](../subsystems/audio/trace-oracle.md#a-key-on-is-never-deferred)).

**The measured mechanism.** Watched over this cast, the calc is not once a vsync: mednafen loses two of `1079`, the vsyncs
whose vblank lands inside the drainer's cue key-on, which holds the calc's lock
([settled](re-settled-threads/audio.md#does-the-scores-calc-run-once-a-vsync-across-a-summon)). A
lost calc delays every later event and the flush of the notes staged the vsync before it, so a
loss between that note's key-on and its flush keys it a vsync late, as measured. What does not
fit yet is the note keyed `151` vsyncs back standing on time, which a loss after it would put a
vsync early against the render's alignment on the state's wait. The duck's re-volume is ruled
out (`seq-differential --duck` keys `2013` alike under any ramp), and so is cue contention for
the voices (the seated `--cues` run keys `2013` alike). A PCSX-Redux Theeder cast (`0x82` from
`party_basic_attack_vs_gobu_gobu`, `cast-sequence.py --calc-clock`) enters `FUN_80062F98` once a
vsync across `1451` vsyncs, which the lock does not contradict: a locked call is entered and returns
at its first branch.

On PCSX-Redux's clock the cast loses no calc. `theeder_pre_cast_vs_gobu_gobu` (that cast, saved
`248` vsyncs before it begins) run under `--calc-clock`, which reads the lock word and the flush
index at every calc entry, enters all `1451` calcs with the lock clear and steps the flush index
once a calc. Its `22` cue key-ons hold the lock `1628` to `5421` cycles each, and the nearest one
lets it go `41606` cycles (about `19` hblanks) before a vblank. So which drains straddle is the
emulated machine's frame cost to within a few hblanks: two of nine on mednafen, none on the
emulator whose cost scale the frame-cost model takes. The port's calc never skips, which is what
that scale measures; a model of the straddle would have to place each drain inside its frame
finer than any frame-cost model does. Grade `capture`.

**A lost calc is not what moved that note.** The calc flushes at its head, before any score
event (`jal 0x80065bac` at `0x80062FDC`), and each sequence's wait moves by a fixed tick a call
(`FUN_800639A0`, `+0x90` against `+0x54`), so a skipped calc is never made up: it holds the flush it
skipped and every later event by one vsync alike. Losses therefore only ever lengthen the time between
two notes of the score, whatever the render's alignment. The three notes on tone `0x8008` were keyed
`151`, `91` and `69` vsyncs before the state by the render. In the state the gap between the first two
reads `61` vsyncs and the gap between the last two `21`. One loss between the first two explains the
`61`, but no loss shortens `22` to `21`. The middle note was keyed late on its own, and the score's
clock did not move with it. The release path is not the race either: `FUN_800653C8` takes the calc's
lock (`0x800653D4..0x800653F0`) around its key-off `FUN_80067480`, whose read-modify-write of the
key-on accumulator (`0x80067504..0x80067544`) would otherwise put a flushed note back for the next
flush. Grade `disassembly` for the clock, `capture` for the gaps.

**No writer races the flush in a battle.** Every routine that read-modify-writes the key-on
accumulator `0x801CDB48` runs under the calc's lock or inside the calc: the cue key-on `FUN_80065034`
(holding it from `0x800650A4`) and its two calls, `FUN_80066F4C` and the note-on `FUN_80067550`; the
release `FUN_800653C8`; and the sequencer's note-on `FUN_80066308` and the key-offs it reaches through
`FUN_8006688C` and `FUN_800684CC`, all called from `FUN_80062F98`. The two that take no lock from the
main loop are `SsSeqClose` (`FUN_80061D18`, which keys off through `FUN_800684CC`) and the all-voice
reset `FUN_80064BD0` (from the executable reload `FUN_80017714` and the field overlays' dialogue
paths), and neither runs across a cast whose score plays on. `FUN_8006688C` has two more callers that
no static call reaches: the note callback `FUN_80061B24` (installed at `_DAT_801CD220` by
`FUN_80026234`) and the selector-`0x21` key-off `FUN_80066AC4`; neither is shown to run off the lock.
So no writer known to run off the lock can put the flushed note back. Grade `disassembly`.

**Next step.** A state from the mednafen battle that leads into `theeder_summon_mid_cast`, run with
that voice's KON and KOFF bits and its envelope watched per vsync: whether its note keyed once a vsync
late or keyed on time and keyed again (a re-key looks the same at the state). The library holds no
state of that fight before the cast, and neither do the emulator's own slots and their backups (none
is on `jouind` with the state's party and Gilium HP); a new mednafen Theeder cast filmed from its fight's start is the way left.

## Title / boot / overlays

No open threads. Answered questions: [settled title / boot / overlays](re-settled-threads/title-boot-overlays.md); falsified readings: [title / boot / overlays](re-do-not-re-walk.md#title--boot--overlays), [no overlay function lives below `0x801CE818`](re-do-not-re-walk.md#no-overlay-function-lives-below-0x801ce818).

## Containers / data blobs

No open threads. Answered questions: [settled measurement + corpus](re-settled-threads/measurement-corpus.md), [settled animation](re-settled-threads/animation.md); falsified readings: [containers / placeholder slots](re-do-not-re-walk.md#containers--placeholder-slots).

## Measurement + tooling

One live hunt, and it is about the instruments rather than the game: a capture-graded
claim is only as good as the save state it was measured on.

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Which save-state library entries still hold a patched executable? | open (narrowed) - audited and tagged; the rest need human play | A state made on a patched disc keeps that build's `SCUS_942.54` in RAM forever. `patch_taint_audit.py` tags each state's `resident_patch`; the S1..S5 anchors, `first_town_interactive` and `teien_field_run` are re-shot retail ([taint](../tooling/pcsx-redux-automation.md#patched-disc-taint)). Grade `capture`. | Re-shooting the [family table](../tooling/pcsx-redux-automation/patched-disc.md#resident-patch-families-in-the-save-state-library)'s states on an unpatched image closes it: `rikuroa_*`, `dolk2_market_noa`, `minigame_*_pcsx`, `cort_evolved_*`, `battle_gaza2_*` with `gaza2_pre_neo_star_slash`, and mednafen's `overworld_battle_bg_angle_*`. |

Answered questions: [settled measurement + corpus](re-settled-threads/measurement-corpus.md); falsified readings: [measurement readings](re-do-not-re-walk.md#measurement-readings).

## Adding a thread

A thread belongs here when:

1. There is something *specific* that would close it - a probe to run, a dump to read, a function to port. "Generally understand X better" is not closable; skip.
2. The next step is non-obvious from the code or git log. If `grep` would surface it, no row needed.
3. The detail lives elsewhere (a docs page, a disassembly dump). The row is the pointer, not the analysis.

A row states three things plainly: the question, what is known with the grade of the evidence behind it, and the next step. A row with no next step is not a live hunt; a measurement with no question belongs on the page of the subsystem it measures.

When the thread closes, move its answer to the matching area of [`re-settled-threads.md`](re-settled-threads.md) with an evidence grade, move any reading it disproved to [`re-do-not-re-walk.md`](re-do-not-re-walk.md) with its reasoning, and delete the row here. Do not leave a "closed here" note behind: this page lists live hunts only.

## Related pages

- [`re-settled-threads.md`](re-settled-threads.md) - the answered questions, each with an evidence grade. Check here before opening a hunt.
- [`re-do-not-re-walk.md`](re-do-not-re-walk.md) - the falsified hypotheses, reasoning intact.
- [`docs/tooling/port-catalog.md`](../tooling/port-catalog.md) - per-function dumped x documented x ported x ignored axes. `port-catalog.py --missing-ports` is the function-level companion to this page's question-level index.
- [`docs/reference/functions.md`](functions.md) - canonical function directory; the place to learn what a `FUN_<addr>` mentioned in a row does.
- [`scripts/ci/port-catalog-ignore.toml`](../../scripts/ci/port-catalog-ignore.toml) - addresses explicitly *not* worth investigating (statically-linked PsyQ infra). Disjoint from this page.
- [`docs/tooling/worklist-classification.md`](../tooling/worklist-classification.md) - classifies each `--missing-ports` row by whether it is a portable function entry at all. `INTERIOR`, `SHARED_TAIL`, `DUPLICATE` and `VA_ALIASED` rows are not work.
- [`docs/tooling/call-target-integrity.md`](../tooling/call-target-integrity.md) - why a decoded `jal` target is a property of the bytes, not the load base, and the one dump window whose targets are therefore untrustworthy.
- [`docs/subsystems/vm-inventory.md`](../subsystems/vm-inventory.md) - every VM-shaped subsystem with its op space, port status and whether anything live calls the port.
- [`docs/tooling/ghidra.md` § decompiler artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims) - the C-rendering artifacts that have each put a false claim into these docs.

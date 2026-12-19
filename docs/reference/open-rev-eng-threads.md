# Open reverse-engineering threads

This page lists the open reverse-engineering **questions** about Legaia's
runtime: what is known about each, what remains, and what evidence would close
it. It is the shortest page of a three-page register, because most questions
about the retail game are answered and are on the settled and falsified pages.

<a id="what-this-page-is-for"></a>

## How the register is organised

Look here before starting work on a question. If it is not on this page, it is
probably already answered or disproved, and one of the two companion pages
below holds it.

| Page | Holds | Read it when |
|---|---|---|
| This page | Open questions: `open`, `partial`, `mostly resolved` | You are picking up work, or want to know whether a question is still contested. |
| [`re-settled-threads.md`](re-settled-threads.md) | Answered questions, each carrying an evidence grade | You need the answer to something, or you are about to build on a claim and want to know how firmly it is pinned. |
| [`re-do-not-re-walk.md`](re-do-not-re-walk.md) | Falsified hypotheses, with the reasoning | A reading of the bytes looks obvious and you want to check nobody has already disproved it. |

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

`decompiled-C` marks a claim **nobody has confirmed against instructions**; it does not mean the
claim is known to be wrong. The decompiled C is approximate: dropped register arguments, `||`
printed as nested `if`s, reordered or omitted stores, and hand-written Ghidra annotations read as
fact have each put a wrong statement on these pages. The catalogue of those rendering artifacts,
which is also the grading rubric, is [`ghidra.md` § decompiler
artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims). Before
building on a `decompiled-C` row, derive it again from the disassembly.

## Status conventions

| Status | Meaning |
|---|---|
| **open** | Under investigation. A concrete next step exists; the row names it. |
| **partial** | The main result is known; a smaller question remains. |
| **mostly resolved** | The mechanism is known; one part is unconfirmed. |

A row may qualify the status in parentheses - `partial (transcode closed)`,
`open (narrowed)` - to say how far it got.

## How a thread is laid out

Each area below holds a table of one-line rows with four cells: the question,
its status, what is known with its evidence grade, and the concrete next step
that would close it. An area with no open question says so and links to the
settled and falsified pages for that area. The measurements behind a row are in
a `###` write-up after the table, which the row's last cell links to. Every
write-up has the same parts: the **question**, **why it matters**, what is
**established** with its evidence grade, what was **ruled out**, and the
**next step**. Scores are per film, with `1.000` meaning every compared frame is
identical to retail's. Measurements made under different settings are only
compared within one table.

## Recently corrected

These readings were recently disproved by a re-audit against the disassembly or
a capture. They are repeated here because work done on the basis of an old
reading may need checking. Older corrections leave this list and keep their row
in the [settled](re-settled-threads.md) or [falsified](re-do-not-re-walk.md)
register.

- Theeder's music: the sequencer misses one update, and no individual note is late. Three held
  notes on one tone had been read as `151`, `91` and `69` vsyncs old, which a missed update cannot
  explain, because it does not shorten the gap between two notes. Those ages were derived from the
  voices' positions in a looped tone. Two of the three notes were keyed together `813` vsyncs
  earlier and had looped. One missed update between them and the next note reproduces the samples
  of all nine held voices in the save state
  ([settled](re-settled-threads/audio.md#what-keyed-theeders-held-notes-apart)).
- Cutscene camera cut in `conc2` `P2[12]`: the port's cost for the decoration and ground passes
  had been read as ten hblanks too low. Those passes cost what retail's do. The frame itself is
  `522` hblanks from the `VSync` return, which passes the vblank `526` hblanks into its vsync
  pair, so it takes three vsyncs. `uru`'s "ten-body actor pass" had a similar cause: every pass is
  slightly short, measured against a save state from another emulator core
  ([settled](re-settled-threads/field/camera-render.md#threads)).
- Party leader swap: a script can swap the leader without a button press. The swap controller
  `FUN_801D27E0` had been read as reacting only to the Square button. Its state-0 case also
  responds to the leader's presence flag while a script is running (`0x801D294C..0x801D2990`),
  which is how `nilboa`'s tunnel ending and its Delilas intro change the leader ([the leader's
  flag](../subsystems/cutscene/script-helpers.md#a-script-hands-control-on-by-raising-the-leaders-flag)).
- Light beams in the dance hall: the error over the stage sign came from the draw order. The
  earlier reading attributed it to the pass that draws the beams. A packet-by-packet comparison
  shows the engine's beams at retail's corners. Retail's ordering table links them nearer than the
  sign's letters and draws them over it, while the port's per-pixel depth test cut them off at the
  sign. The hall goes through the field's per-prim leaves (`FUN_80043390`), so PSX mode links it
  per primitive (its floor records at their farthest corner) and `minigame_dance_retail_go_out`
  reads `1.000` ([settled](re-settled-threads/rendering-camera.md#threads)).
- Cost of the pad read: the controller exchange takes about half of the vertical blank's interrupt
  time. The notes on the interpreter, which skips the SIO exchange, had described it as small. A
  PCSX-Redux profile of the handler `FUN_8006D030` (which the kernel runs when the verifier
  `FUN_8006CFC8` returns `1`) reads `12658` cycles a blank, flat, against the handler's own
  `12700`: `5.9` hblanks a blank that no interpreter run had carried ([a pass's
  window](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)).
- Depth of semi-transparent quads: a quad is linked at the mean of its four corners. The port's
  blend pass had used each triangle's centroid, read as "the GTE avg-Z the table bins on"; the
  quad leaf `FUN_80043C6C` runs `AVSZ4` over all four saturated `SZ` (`0x80043D58`), so a split
  quad's halves share one key. On Mystic Shield's degenerate fan quads, the centroid drew the pit
  over the smoke ([renderer
  port](../subsystems/renderer-port/link-order.md#the-battle-sorts-by-each-primitives-link)).
- Range check in Zenoir's summon: the creature cannot step over its target. The earlier reading
  computed the range window from the target's size alone (`14 * 16`, 448 across) against a
  510-unit stride. `FUN_8004E2F0(7, victim)` also sums the creature's size, read off its cast
  record through `0x801C9348[4]` (`30` for Zenoir), so the window is
  `(30 + 14) * 3 / 5 * 16 = 416` either side, and arm 8 exits on every walk ([settled
  battle](re-settled-threads/battle.md)).
- Victory pose: it is played by the party member who finished the fight. The action state
  machine's victory case writes the acting slot `ctx[+0x13]` last: `FUN_801E295C`'s `s5` is
  `ctx + 0x11` (`0x801E2994`), so its `sb v1,0x2(s5)` stores (`0x801E66EC`, `0x801E6740`,
  `0x801E6760`) are `ctx[+0x13]` stores. A search for `0x13(` offsets missed them, which led to
  the reading that the leader poses
  ([settled](re-settled-threads/battle/actions.md#battle-end---the-results-sequencers-timeline-and-who-strikes-the-pose)).

## Field / locomotion

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why do some long cutscenes run at a different speed from retail? | open (narrowed to a few films' frame cost) | Of `63` filmed beats `62` end within `4` vsyncs of retail and the camera differs on `1.0%` of the set's vsyncs ([cutscene films](../tooling/walk-film.md#cutscene-films)). The remaining differences are in frames whose cost is close to a threshold of the frame step. On its own anchor `korb3` `P2[2]` parts where its frames price within `3` hblanks of a rung that retail's clear. `uru` `P2[32]` / `P2[34]` hold another camera through their emitter beat. Grade `capture`. | Retail's work on `korb3`'s rung frames (vsyncs `747..774` and `3763..3790`) read on the film's own core, then `uru`'s emitter beat ([write-up](#the-cutscene-films-that-end-off-retail)). |
| How are the field VM's after-images (`4C 14`) drawn? | partial (they live on retail's frames and neither host draws them) | Retail draws an opaque copy of the source's body through the depth-cued leaves, its colour word as the far colour and its fraction as the blend. Grade `disassembly` + `capture`. | Draw each live clone at its frozen pose and compare with a retail frame of the leap ([write-up](#field-after-images)). |

### The cutscene films that end off retail

**Question.** Which cutscene films still run at a different speed from retail, and what makes the frames concerned cost more or less in the port?

**Why it matters.** A field frame lasts as many vsyncs as its work needs. If the port prices a frame on the wrong side of a step threshold, the rest of the scene plays a vsync early or late and the camera follows it.

**How it is measured.** [`cutscene-films.py`](../../scripts/ci/cutscene-films.py) plays the same scene in the port and in retail, and measures the engine's lag at every stop of the record's program counter ([cutscene films](../tooling/walk-film.md#cutscene-films)). A negative lag means the engine is ahead. Costs are in hblanks. The *anchor* is the starting cost the model takes from the save state's ring of recent frame costs.

**Established.** Over the set the summed last-op lag is `13` vsyncs, the summed widest lag `35`, and the camera is off on `1868` of `194607` vsyncs. Every field cost term is on by default ([the terms together](../subsystems/engine/frame-cost-terms.md#the-field-cost-terms-together)). These films still differ:

| Film | Last op | Widest | Camera off | Where it differs |
|---|---|---|---|---|
| `korb3` `P2[2]` | `+8` | `10` | `481` of `5500` | `+4` at `+0x1CD` (vsync `495`), then by ones to `+10` at `+0xC46`; yaw and pitch from vsync `545` |
| `uru` `P2[32]` | `-1` | `2` | `592` of `2169` | pitch from vsync `468` (`+0x2E0`), `-2` from `+0x2E3` |
| `uru` `P2[34]` | `-1` | `2` | `547` of `2336` | pitch and eye from vsync `718` (`+0x425`), `-1` from `+0x434` |
| `deroa` `P2[9]` | `0` | `2` | `0` of `7999` | widest `2` at `+0x10E5` / `+0x13C8` |
| `bubu2` `P2[2]` | `+1` | `1` | `3` of `7999` | `+1` at `+0x173B` (vsync `7668`), the last frames `3` hblanks over the `0x2D0` threshold on the anchor's level |
| `kor5` `P2[3]` | `+1` | `1` | `52` of `6685` | `+1` at `+0x5A3`: step `3` held one sample too long |
| `uru` `P2[30]` | `0` | `1` | `183` of `2199` | eye `y` from vsync `822`, then every other pair from `1888` |

Grade `capture`.

#### Starting cost of the save states

Two of the save states carry higher frame costs than the films recorded from them, so the model starts those films about `7` hblanks too high. `uru_field_run` and `korb3_field_walk` were saved on PCSX-Redux's interpreter core, where a profile of the same frames (`autorun_field_frame_profile.lua`) reads `453..455` and `436..438` hblanks. The recompiler's films read `446..448` and `430..432` ([a frame's interrupts](../subsystems/engine/frame-cost-terms.md#a-frames-interrupts)).

Starting from the film's own opening level instead (`cutscene-films.py --film-anchor`) helps two films and hurts two: the camera of `korb3` `P2[2]` is off on `294` vsyncs and that of `uru` `P2[32]` on `487`, while `uru` `P2[30]` and `P2[34]` get worse ([the film anchor](../tooling/walk-film.md)). Grade `capture`.

#### `korb3` on its own anchor

On the film's own anchor `korb3` `P2[2]` reaches vsync `495` on retail's frame: the `+4` there is the state's anchor and nothing else. The film parts in two later places, each on a rung of the frame step. Both sides are read off the ring samples, retail's from the recording and the port's from `LEGAIA_RC_WALK_COST=1` (`engine.cost.csv`, the re-priced sample of each frame). Grade `capture`.

| Band | Retail's samples | The port's samples | Effect |
|---|---|---|---|
| Step `3`, vsyncs `671..804` | `505..507` on a frame that ends before its second vblank, `527..535` on one that takes it; none in between | `508..514` on every frame | The last two-blank frame is at vsync `756`, and retail falls to step `2` sixteen samples later, at `802`. The port's samples to vsync `774` read `511..512`, at the `0x1FF` rung, so it falls at `822` |
| Step `4`, vsyncs `3763..3874` | over `0x2D0` on every frame (the ring stores the clamp `0x2BC`) | `718..722` from vsync `3765` | The port takes step `3` on four of its first eight frames, and the lag grows from `+1` to `+5` |

The port charges a one-blank frame its work plus `13.8` hblanks of interrupts, so a frame of `498` hblanks of work samples `511`. Retail's samples on the same frames (`505..507`) put its work `5` or `6` hblanks lower, or its one-blank interrupts lower. The two cases cannot be told apart from the ring alone.

The step-`4` band opens where the cast adds an effect actor (kind `4`). `retail-exec actor-draws` on the film's states (`captures/film-retail/_w80-s2x11/korb3_p2_2_states`) lists four of them at `17689` cycles each and two at `72105`, each pair of linked packets about `33` hblanks, and the port's actor pass steps by the same `33` to `34` a part. On the interpreter with interrupts (`frame-cost --interrupts` from vsync `3754`), the three frames read `687`, `689` and then the spike (master driver `721` hblanks). The port prices them `685`, `685` and `719`. The recorder's ring reads `708`, `696` and `697` for the first two, on the recompiler. Grade `capture`.

The passes balance differently from retail's. On the states at vsyncs `500` and `3754` the interpreter's decoration pass costs `209.5` and `211.5` hblanks and the port's `195` and `197`. The actor pass and the tick pass agree to a hblank, and the CLUT-cell cycler's `41` hblanks (eight cells) have no pass of their own in the port's parts. The frame totals still agree, so the shortfall is made up elsewhere in the price.

#### The emitter beat in `uru`

On the film's own level the model prices the emitter beat (vsyncs `718..810` of `P2[34]`) `10..13` hblanks under retail, which the anchor's extra `7` hides. `retail-exec frame-cost`, run on a state inside the beat (`captures/film-retail/_w81-s3/uru_p2_34_states`, vsync `790`), shows that every pass is a little short:

| Pass | Port | Retail |
|---|---|---|
| Tick passes (the parts' ticks; an emitter's spawning tick costs `3515` cycles against `838` idle) | `46` | `51` |
| Actor pass | `380` | `384` |
| Decoration | `112` | `114` |
| Ground | `162` | `163.5` |
| Work outside the passes | `4` | `6` |

In the other direction, a frame that spans two vblanks costs `19.5..20` hblanks over its interrupt-free work in these films, and the model charges `22.6`. Grade `capture`.

#### Frames that decide the `uru` films

Three frames on the default anchor decide the three `uru` films. Grade `capture`.

| Film | Frame | Port | Retail | Effect |
|---|---|---|---|---|
| `P2[34]` | vsync `716` | `514` | `528` | One hblank short of its second vblank. |
| `P2[32]` | vsync `470` | `511` | `506` | Crosses the `0x1FE` threshold a frame early. The ops from vsync `512` to `761`, the spike frame at `699` included, follow from it. |
| `P2[30]` | the emitter beat's lighter frames | `715`, step `3` | over the `0x2D0` threshold on every frame | Runs them a step short. |
| `P2[30]` | vsyncs `1509..1600`, the spawned record's opening | `721..728`, step `4` throughout | `717..719` on half the frames, over `0x2D0` on the rest | Runs them a vsync long, and from `1888` the two sides sit on opposite halves of a step-`4` frame. |

The `P2[34]` frame at vsync `716` is a difference between two emulator cores. The film was recorded on PCSX-Redux's recompiler, which charges the heavier frames `8..14` hblanks more than the interpreter does. The port stays within `5` hblanks of the interpreter through the beat. The interpreter figures come from `retail-exec frame-cost --interrupts` on the film's own states (`captures/film-retail/_w81-s3/uru_p2_34_states`). Costs of the beat's frames from vsync `701`:

| Source | Frame costs |
|---|---|
| Interpreter | `454`, `451`, `475`, `492`, `515`, `565`, `580`, `576`, `600`, `596` |
| Port | `455`, `455`, `474`, `494`, `514`, `562`, `581`, `581`, `601`, `601` |
| Recompiler's ring (the film) | `457`, `454`, `477`, `500`, `528`, `573`, `587`, `585`, `608`, `610` |

On the interpreter the frame from `715` costs `515` and takes two vsyncs (`525.9` hblanks with the waits), as the port's `514` does. The recompiler's `528` takes three. Grade `capture`.

A correct term can move these films off retail as often as on while the anchor is `7` too high. `P2[34]`'s frame at vsync `434` opens on a four-note vblank and prices `503` on the anchor. Any term that adds `4` hblanks to it, such as a spawned child's `3.6` ([the derived model](../subsystems/engine/derived-frame-cost.md)), makes it take three vsyncs where retail's `504` takes two. On the film's own level the same frame prices `499` and keeps its length.
On that level, with the parts' ticks and spawns priced, the film keeps retail's frames to vsync `716`, where it costs `509` against the `515` the second vblank needs. Its two-vblank frames cost `528` against `538..542`, because the mean costs per class of pass are `8` hblanks short between them. Grade `capture`.

#### The cut frame in `tunnelc` `P2[14]`

`tunnelc` `P2[14]` cuts the camera at `+0x4D2..+0x4FD`, and retail stores `512` hblanks for that frame (vsync `1755`), past the `0x1FE` threshold. Both of the scene's VRAM scrollers fire on that frame: `retail-exec actor-ticks` on a film state at vsync `1752` reads their ticks at `5306` and `5304` cycles where a waiting tick reads `720`, and the interpreter's profile shows each firing tick's GPU syncs. The port priced every scroller at the class mean and fired them a game frame late. It now prices a scroller by whether it fires, and the walk film seats each countdown off the state ([a scroller's tick](../subsystems/engine/derived-frame-cost.md#a-scrollers-tick)). The cut prices `513`, the film steps `3` from there with retail, and its `rand()` stream agrees end to end. Grade `capture`.

#### Smaller differences

- `kor5` `P2[3]`: the jumper leaves five after-images (`4C 14`) over the leap, and the price of each frame is the count still alive. The port spawns and retires them on retail's frames ([the clone's life](../subsystems/script-vm-menuctrl.md#when-a-clone-ticks)), and prices the frames on the way out within `1..8` hblanks of the ring (`575`, `546`, `510`, `480` against `574`, `538`, `504`, `478`). The `510` sits on the `0x1FE` rung where retail's `504` is under it, so the port leaves step `3` one sample later (`1525` against `1520`), and the `+1` follows. Grade `capture`.
- `dolk` `P2[9]`, vsync `846`: not a difference in the game. Retail's vblank falls inside one long tick, whose fade op has run and whose camera op has not, and the recorder samples the words half-written; the next vsync agrees. At `2365` the port's fade-restore frame prices `516` against retail's `504`, across the `0x1FE` rung. Grade `capture`.
- `garmel_songi` (states `_w80-s1/songi_box`), the box frames before Songi: the interpreter reads `250..254` hblanks of work and the port `250`. The interpreter's ring, `252..261`, is `3.1..3.9` over its work, which is the pacer's own measure. The port's passes are `1.8` hblanks under (decoration `-1.7`, actor pass `-1.1`, fog walk `-1.0`, tick pass `+2.1`) and its work outside the passes is `2` under. The fog walk links the same `34` quads on both sides. Grade `capture`.
  The field-sound film's recorder runs PCSX-Redux's recompiler, and its ring reads `263..274` over the box from vsync `117`, where the port prices `249..251`: under the vblank, the port's pad sample lands a vsync earlier, the Cross at vsync `124` is read a frame later, and the box closes one press period late, so both of the record's `0x20B` / `0x209` cues key `8` vsyncs late. Grade `capture`.
- `film_117`, first frame: `retail-exec field-units` itemises the decoration pass at `274048` cycles against the port's `272408`. Box cells with a record that the gate does not draw take a `139`-cycle path which the model prices at `99` (`16` of `17` such cells can be counted from the table). The fog walk keeps `48` half-sheets where the model counts the `34` it links; the `14` below row `0xF0` are kept but not drawn. Pricing the record cells adds `0.2` hblanks and moves neither cue.

**Ruled out.**

- Charging the work outside the passes at its measured `5.5`. Three films then leave retail's steps: the camera of `bubu2` `P2[2]` goes from `3` vsyncs off to `115`, `conc2` `P2[12]` from `0` to `40`, and `uru` `P2[32]` from `592` to `604`. Grade `capture`.

Questions the films have answered are in the settled register ([scripts](re-settled-threads/field/scripts.md), [camera and drawing](re-settled-threads/field/camera-render.md)), and the readings they disproved are in the falsified one ([field scripts](re-do-not-re-walk/field-scripts.md), [measurement](re-do-not-re-walk/measurement.md)).

**Next step.** In this order:

1. `korb3` `P2[2]`, the only film more than `4` vsyncs off. Read retail's work on the rung frames of [its own anchor](#korb3-on-its-own-anchor) (vsyncs `747..774` and `3763..3790`) on the recorder's own core: states saved there (`LEGAIA_SAVE_AT`) and a cycle-stamped PCSX-Redux profile (`autorun_field_frame_profile.lua`), since the interpreter reads the step-`4` band's opening frames `7` to `21` hblanks under the film. That decides whether the port's one-blank interrupt charge or its work is high.
2. `uru`'s emitter beat: the parts' ticks and the spawning tick, which are the largest of the per-pass shortfalls.

Answered questions: [settled field / locomotion](re-settled-threads/field.md), [settled text / dialog](re-settled-threads/text-dialog.md); falsified readings: [field / locomotion](re-do-not-re-walk.md#field--locomotion), [menus / UI](re-do-not-re-walk.md#menus--ui).

<a id="field-after-images"></a>

### Field after-images are not drawn

**Question.** What do the field VM's after-images (`4C 14`) need to be drawn on both hosts as retail draws them?

**Why it matters.** Ninety-four sites in six scenes (`vozz`, `retona`, `urudre3`, `kor5`, `nilboa`, `noaru`) leave a trail behind a leaping or dashing figure, and the port shows none.

**Established.** The port spawns, ticks and retires each clone on retail's frames, and keeps the pose and heading it froze (`Actor::clone_pose`) and its source (`Actor::clone_of`); only the frame-cost model reads them. Retail draws an opaque copy of the source's body through the depth-cued leaves, `+0x74` as the far colour and `+0x78` as the blend ([the clone](../subsystems/script-vm-menuctrl.md#when-a-clone-ticks)), which is how a placement under the draw tint (op `4C 81`) is drawn. The film of `kor5` `P2[3]` shows them at vsyncs `1449..1480`: a second figure behind the jumper, turning olive as it fades. Grade `disassembly` + `capture`.

**Next step.** Draw each live clone through the hosts' tinted placement path at `clone_pose`, linked as a list-`0` node. For a retail frame, run the film's recipe ([cutscene films](../tooling/walk-film.md#cutscene-films)) with `LEGAIA_SAVE_AT=1458` or `1474`; from `1467` the camera is at rest. The image child of `retail-compare` stops a beat too late on those frames, so compare through the film.

## Battle / rendering

Most open questions in this area are about timing. The port's battle frames show retail's poses, and the remaining differences between a film and its recording are in the vsync on which a frame appears. That depends on the frame step, the number of vsyncs a battle frame takes, which follows from the cost of the frame.

These terms recur in the write-ups, and [frame cost
vocabulary](../subsystems/battle-stage-camera/frame-cost-census.md#words-the-pricing-passages-use) defines the rest:

- *hblank*: the unit of cost, `263` to a vsync.
- *ring*: retail's buffer of the last sixteen frame costs. The highest entry sets the step, at thresholds of `0xF1`, `0x1FF` and `0x2D1` hblanks.
- *price*: the cost the port computes for a frame, in place of measuring it.
- *census*: the port's count of the primitives retail would link, from which it prices a frame.
- *pass*: one run of the battle's per-frame logic, which lasts as many vsyncs as the step says.
- *arm*: one state of a cast module's script.
- *plain* film: one played on the port's own prices. A film *on retail's steps* takes its step, and a film *on retail's steps and words* also its random numbers, from the recording.

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Why do a few strikes and casts fall under the measured frame step? | open (measured) | On the step's edge the residue is a per-fight offset in the frame's price that no census count reads: the fitted prices stand over retail's on triangles and under on quads. Grade `capture`. | A per-unit price that holds on a fight off the average mix, read on the step-edge strikes and Koru's arm-4 line ([write-up](#the-frame-steps-per-fight-offset)). |
| What holds the party arts' films under retail's? | open (narrowed to knife edges on the `0x2D1` rung) | The step agrees with retail's on `.983` of the arts films' frames and every cue lands; `45` passes of `2698` are off, most within `25` hblanks of the edge, and `33` with the HUD and list-walk opt-ins. Grade `capture`. | The strikes' per-fight offset, which keeps the two opt-in terms off ([write-up](#the-party-arts-frame-cost)). |
| What does a full party cost a summon arm? | open (narrowed to pricing: the unit is named) | The hidden members still tick: one battle anim tick a body and a facial animator a party member, `8` to `9` hblanks of work a frame, which a voiced arm's CD stop watch stretches about threefold. Grade `capture`. | Per-frame costs in the summon arm tables, so the engine has a base to add the bodies' work to at the arm's stretch ([write-up](#a-full-partys-cost-on-a-summon-arm)). |
| What does a real console's frame cost read? | partial (measured) | The GPU half is modelled with no free constant and the CD half is PCSX-Redux's response time; on Mednafen's CPU model with the GTE's latency in, a battle pass costs `.93` of PCSX-Redux's cycles. Grade `capture`. | A real console's frame ring in a full party's strike and a cast's voice ([write-up](#a-real-consoles-frame-cost)). |
| What is left of the battle camera against retail? | open (narrowed to sub-unit rows) | On retail's steps and words the strike and arts films hold `0.00` and `0.01` px, the enemy casts `0.001` and the Seru `0.000`, with every Seru film's camera equal on its settled drive seat. Plain runs part on pacing. Grade `disassembly` + `capture`. | The plain runs' pacing, which is the frame step's ([write-up](#the-battle-camera-against-retail)). |
| What holds Seru arms low on every film seat? | open (narrowed) | Ozma's arms 8 and 9 and Viguro's arm 12 hold retail's objects in retail's places, and what is left is ribbon and ray edges or the frame pairing. Theeder's first sweep frame is settled (the core glow's vertex wraps at the GPU's 11 bits), as are Barra's and Mule's backdrop origins on a pass that hands over. Zenoir's arm-7 rays and arm-8 focus are settled. Freed's arms 8 and 9 are settled (the ring nodes' scale goes over their shards). Slippery's arm 10 is the recording emulator's line rasteriser. Kemaro's bite is on retail's pass; its arm 19 reads `.996`. Grade `disassembly` + `capture`. | Kemaro's arm-19 fade, a level apart on its last frames ([write-up](#seru-arms-low-on-retails-steps)). |
| What step do a summon's opening states run on Mednafen? | mostly resolved (retail's frames accounted for; the port's price is short on Theeder) | The interpreter reads Mednafen's `0x34` CPU words to a few hblanks, and the census links retail's counts under the flash. Census-priced on the console clock (the default), the opening runs retail's steps on Nighto and Swordie. Theeder's close-up tail is work, the `summon.dat` read's sectors and, on its last pass, one more vertical blank; the port prices neither and its flash falls to step `2` early. Grade `capture`. | The read's sectors and the blank they reach priced on the tail's passes, over a census that stands ten hblanks under the interpreter there ([write-up](#a-summons-opening-on-mednafen)). |
| What leaves Nova Scythe Wind's frames off retail? | open (a hypothesis) | The difference follows the UV stepping across quads the projection squeezes, which the port steps differently. The retail recording is `captures/film-retail/_w75-s3/nova_scythe`. Grade `capture` for the difference, `inference` for the cause. | The squeezed quads' UVs and screen corners from a GPU trace of the recording, rasterised under the console's rule against the port's packets. |
| What light shades a battle body's light-source rows? | open | Gala's weapon `0x19` carries two objects of flags `0x11`. The body draw `FUN_80048A08` sends them to the `NCCT` leaf but loads no light matrix (`ctc2` to registers `0..7` alone), so they shade under the matrix the last lit node left, which `FUN_8001ADA4` loads (`0x8001B34C..0x8001B368`). The port draws them at the neutral colour: on `jou_gala_back_punch_x3_open` the swung weapon is up to `689` pixels too bright a frame. Grade `disassembly` for the missing load, `capture` for the difference. | The GTE's control registers `8..12` out of a battle save state, against the field's last lit draw ([lighting](../subsystems/renderer/lighting.md#the-light-source-rows)). |
| What draws the single pixels along after-image ghosts' edges? | open | On the arts films' ghost passes retail lights `100` to `300` scattered pixels more than the port, most of them on a ghost's edges or in one-row runs a few pixels long. They are most of what those films still differ by. Grade `capture`. | A RAM image of such a pass (`jou_noa_super_tempest_open`, vsync `755`), its table's ghost packets drawn one at a time through `ot-soft`. |
| Which frames outlast their step with no side-band read up? | open (measured on Eye Beam) | Eye Beam's film is retail's on retail's steps and words (a homing hit's turn draws from the pass after it lands). Its state `0x2B` still runs `113` vsyncs on retail and `111` on the port there: two passes span a vsync past the step they drain by, the ones whose cost lifts the step (`537` hblanks at step `2`, `814` at step `3`), as `VSync` waits on the step the frame before stored (`0x8001719C..0x800171D8`). Grade `disassembly` + `capture`. | `over=n` on a PCSX step track for those frames alone: written for every pass under step `4` that outlasts its step, Genocidal Cannon falls to `.988`, so its two marked frames need telling apart from Eye Beam's by their own time. |
| What covers Lip Kid's pixel `(138, 79)`? | open (narrowed to coverage or vertex placement) | No Lip Kid primitive reaches that pixel under PCSX-Redux's rasteriser, and the port paints it through a folded quad. Grade `capture`. | A GTE trace of quads `800..802` of the strike's table, with each corner's screen position against the port's. |
| Why is Evil Seru Magic's sky black under the white fade on one arm-28 frame? | open (narrowed to one additive layer) | Retail's frame at vsync `4488` reads `30` over rows `0..22` where the port's reads `31`. No opaque stage primitive reaches those rows under that shot: the tables of the RAM images (`captures/film-retail/_w84-s2f/esm_ram`) link the white fade quad (`0x2B`, level `241`, `30` over a cleared buffer) and, from `4486`, one additive textured quad (`0x3E`, page `0x36`). The buffer on display at `4488` holds `30` and reads `31` a frame later. Grade `capture`. | The `0x3E` quad's first drawn frame: its packet in the tables at `4486` and `4489` and the buffer rows `244..` between, against the pass the port first draws it on. |

### The frame step's per-fight offset

**Question.** Why does a battle frame's price in the port differ from retail's by an amount that is constant within one fight and different between fights?

**Why it matters.** When a fight's frames cost close to a step threshold, an offset of `10` to `20` hblanks puts them on the wrong side of it, and the fight then runs a vsync per frame too fast or too slow.

**Established.** The offset comes from the fitted prices. The fit charges triangles more than their routines cost and quads less ([compensating errors](../subsystems/battle-stage-camera/frame-cost-leaves.md#what-the-fitted-prices-trade)), so a fight whose mix of primitives is off the average is priced high or low as a whole ([a fight's offset](../subsystems/battle-stage-camera/frame-cost-leaves.md#a-fights-offset-is-the-price)). It shows on the strikes whose frames lie on a threshold: Neo Grude, King Frog and Mush Mush. Grade `capture`.

Three pricings exist. The *fitted line* is the default. The *grounded table* (`--engine-env LEGAIA_BATTLE_GROUNDED_FRAME_COST=1`) adds up cycle counts of retail's own routines. The *regrounded price* (`WorldToggles::battle_leaf_regrounded`) fits the same terms as the line again on the interpreter's frames. The last two are opt-in.

#### Step agreement on retail's trajectory

With retail's raw `701..0x2CF` entries scored, `film-step-model.py` reads the strike and arts sets as follows. Grade `capture`.

| Pricing | Passes on retail's step | Passes off |
|---|---|---|
| Fitted line | `.988` | `67` |
| Derived pricing | `.989` | `66` |
| Grounded table | `.992` | `42` |

The raw entries matter because the script had kept retail's own entry for every frame at or over `0x2BC`, and so read `1.0` on Neo Grude's and the Mage's strikes. The Mage's miss on a plain run is at that threshold: its `0x1F` and `0x20` frames cost retail `706..715`, and the line prices two of them `721` and `727`.

#### The census against the runner

The census counts primitives correctly; the error is in the price per unit. On states recorded inside the films (`LEGAIA_RAM_AT`, then `retail-exec battle-cost --mode parts`), it counts each leaf's primitives within a few per cent of the retail runner, and the dispatcher's objects exactly, on the ropeway exit fade, the sixteenth `0x20` pass of Garmel's fight, Gobu's results and the run band of `rugi_flee`.

Priced on the runner's own counts, the line reads `10` to `20` hblanks over the recorded entries on each full party (the ropeway's exit fade `518` against `505`). Its classes miss in opposite directions. Grade `capture`.

| Class | Priced | Runner |
|---|---|---|
| Shadow packets (`FUN_80028158`) | `.438` hblanks each, `31.5` for three bodies | `.15` each, `10.8` for three bodies |
| Ground grid (`FUN_801D02C0`) | `16` to `22` over | |
| A winding-rejected triangle | `105` cycles | `68` to `92` cycles |
| The objects' dispatch, draw and decode | `13` to `30` under | |
| Walker, Garmel's sixteenth pass | four sweeps, `65` child steps | three sweeps, `46` child steps |

Gobu's results, with Vahn alone, read the other way, `18` under: the party shortfall takes off more than those frames lack.

#### The grounded table on films

Filmed plain, the grounded table scores higher on every set that moves: arts `+.679` summed over `71` films, strikes `+.478` over `170`, enemy casts `+.493` over `163`, items `+.018`, the Seru casts unchanged. Every cue lands. Twelve films fall by more than `.01`, two of them losing identical frames ([the table](../subsystems/battle-stage-camera/frame-cost-grounded.md#the-grounded-table)).

Pass by pass on the recordings' steps, its decodes, walker and grid match the retail runner's to a fraction of a hblank. The interrupt level that moved between fights is the GPU DMA's, which the table counts ([the corrections from three strikes](../subsystems/battle-stage-camera/frame-cost-grounded.md#the-three-strikes-against-the-runner)). Grade `capture`.

#### Battle ends on a full party

The frames of a battle's end lie on the same thresholds. The grounded table prices all three of these `483..715`, on retail's side of each threshold:

| Film | Frames | Retail | Fitted line |
|---|---|---|---|
| `garmel_levelup_vahn` | Vahn's `0x20`, from vsync `385` | `689..719`, step `3` | `722..730` from the state's sixteenth pass on, step `4` |
| `ropeway_noa_javelin_kill` | exit fade (`0xE3`) | `496..509`; falls to step `2` fourteen frames in and lasts `65` vsyncs | `517..522`; holds step `3` and lasts `66` |
| `rugi_flee` | run band `0x65` | `456..494`; enters `0x66` at step `2` | `512..523` on the last passes; enters at step `3` |

Filmed with the grounded table, both garmel films read `.999` against `.986`, every hold `1.000`, and Vahn's `0x20` steps match retail's frame for frame. `ropeway_noa_javelin_kill` reads `.992` against `.990` once the table also prices the end's read starts and the results sequencer's passes ([the end's reads](../subsystems/battle-stage-camera/frame-cost-grounded.md#a-battle-ends-reads-and-its-results-frame)); its results hold is two vsyncs long (`257` against `255`). Its stream hold then runs retail's `30` vsyncs and deals retail's pose.

What is left there is the exit fade, which enters on step `2` and lasts `66` vsyncs for retail's `65`. Its length depends on the step alone: the phase counter rises by the frame step to `67`, and retail's rises from `5` at three a frame until its ring falls to `2`. A fade that fell on retail's frame would end on retail's vsync. Grade `capture`.

#### The per-path term at the battle ends

The [per-path term](../subsystems/battle-stage-camera/frame-cost-leaves.md#body-on-bank-2) (`LEGAIA_BATTLE_LEAF_PATHS=1`) lifts Garmel's four holds to `.994` / `1.000` / `1.000` / `1.000` (end gate, stream, load, results) from `.961` / `.968` / `.966` / `.974`, and both films' `0x20` run retail's `71` passes against the line's `67`.
It does so by a margin of a hblank or two.
On passes `12..29` of the `0x20` it prices `705..718` where retail's step-`3` frames cost `693..714` and the line `717..730`, so the term lands under the step-`4` threshold without reaching retail's cost.
Under it both films' end-gate `rand()` word parts from retail's, which the line keeps.
The bank pick is the smaller part of it.
Bank 2's leaves `FUN_800457C4` and `FUN_80045988` are one and five instructions shorter than bank 1's `FUN_800453BC` and `FUN_80045584`, and the bank-2 term alone holds these rows at `.990` ([case notes](../subsystems/battle-stage-camera/frame-cost-case-notes.md#bank-2-and-per-path-terms)).
The rest is every leaf priced at its own path while the frame's mix changes: over passes `12..18` the stage's primitives leave the shot (the census's stage links fall from `335` to `0`) and the tumbling monster's come in.
Grade `disassembly` for the handler lengths, `capture` for the costs.

On the battle-end set the term raises every image row it moves and lowers none: Garmel's end gate, three holds and exit fade read `1.000` on both films, ropeway's end gate, stream and load holds `1.000` with retail's `rand()` word at each, and Gaza's end gate, stream, load and results holds `1.000` / `.998` / `.998` / `.997`.
The one value it costs is Garmel's word at the end gate and the stream hold, four draws over.
Pass by pass, both sides run `71` passes of the `0x20` and differ on two.
The term prices the eighteenth `722`, over the step-`4` edge, where retail's costs `714` and stays at step `3`.
Retail's forty-eighth (vsync `511`, as `ctx[+0x87C]` wraps to `0`) stores the clamp between neighbours of `704` and `703` and runs four vsyncs, where the term prices `716`.
Each flips the phase of an emitter that draws four words on every second pass at step `3` and on every pass at step `4`, and the two flips leave the surplus of four.

Neither pass is the per-path term's own error. It reprices the primitives alone, and on these frames (four bodies, two ghosts, `96` shadow packets, `132` grid cells) the rest of the fitted line stands `12` hblanks over the grounded table, which reads retail's cost within `3`: the shadow unit holds `42` hblanks where the ring build costs `14.5`, the grid `112` where the walk costs `97`, and the bodies' draws and decodes `61` where they cost `77`.
Retail's heavy pass is the one that binds the attacker's idle clip again (`+0x1D9` goes from the art's `17` to `0` on vsync `512`), a decode neither price carries more than `2.5` hblanks of.
Grade `capture`.

Gaza's short section has another cause, which the per-path term does not move.
In `gaza2_s81_kill` the spell's state `0x36` phase `12` runs `82` passes where retail's runs `96`.
All fourteen are the phase's tail.
Retail's frames there cost `210..214` hblanks and take step `1`, while one of `216` takes step `2`.
The line prices the same frames `225..226` (the derived pricing `218`) and keeps step `2`.
These frames hold one body, `16` objects and `119` grid cells and nothing else.
The step law holds step `2` while any of the last sixteen entries reaches `0xF1`, and the line's entries for the phase's one-body frames before the tail read `243..256` where retail's read `228..238`, so the overcharge is on every sparse frame of the phase, about `12..15` hblanks.

The grid and the shadows priced at their own cycles do not close it.
The line's grid term (`74` and `.29` a cell) runs over the walk's `68` and `.18`, and its shadow price (`10.5` hblanks a body) over the ring build's `3.6`, but the fit pays those excesses back through its intercept.
Held at their own cycles on the `--retail-steps` strike, arts and enemy films, a refit puts `21..26` hblanks back into the intercept and `4..5` a drawn body, which leaves the sparse frame `2..4` hblanks dearer, not cheaper.
Each set held out of that refit reads the step no better than the line (strike `.974..981` against `.978`, arts `.984..989` against `.986`, enemy `.995..996` against `.996`), so the line stands.
What the sparse frames lack is HUD: the template tick links `25` packets there against the `76` the intercept holds (`frame_clock::HUD_PACKETS_NO_SURFACE`), some `6` hblanks at `266` cycles a packet. That term is the opt-in `LEGAIA_BATTLE_LEAF_HUD`.
Over the whole of state `0x36` the per-path term runs `247` passes, the line `248` and retail `265`.
Grade `capture`.

#### Gaza's results commit pass

`gaza2_s81_kill`'s results hold runs `255` ticks for retail's `256`, the one results hold of the set off retail's length on a win.
The vsync is the pose's commit pass, the second of the hold. A `--gpu-cost` recording reads that frame `1059` hblanks unclamped where the port prices `1036`, under the fifth vsync.

The short term is the vblank interrupts the frame takes, not the decode.
Marks on the reader's call and return (`0x8004BCC8`, `0x8004BCD0`) span `529.9` hblanks with two vblanks inside; Gala's `0x13` is `462711` reader steps, `489.0` at the reader's rate, so the two interrupts take `40.9`.
The same marks on `jou_gala_ironhead_kill` (Gala's `0x11`, `446053` steps) span `493.8`, `22.4` for two, which is the port's `11.6` each (`derived_cost::VBLANK_IRQ_CYCLES`).
On both, the sound driver's calc `FUN_80062F98` is entered `8.0` hblanks into the interrupt, so the difference is the calc.
Marks on its entry, its end (`0x800631D0`) and each slot's calls price it at `3.4` hblanks on a vblank whose score reads no event, under both scores.
Of the two vblanks inside Gaza's reader one is a beat: its calc runs `19.3` hblanks, `16.0` of them in one slot's sequencer pump (`0x80063068` to `0x80063070`, `FUN_80063974`), and the other runs `6.7`.
With the two entries that makes `42.0`, against the `40.9` the span leaves.
(The marks are a second recording of the film. Its stream dealt another pose, but its vblanks fall within `61` cycles of the first's and the score stands on the same event.)
The calc reaches `22`..`32` hblanks on other beats of both films, and its mean over a state is `3.4`..`9.4`.
The frame also reaches a fourth vblank, `1037.4` hblanks in, which the port's edge count (`work / 263`) does not: retail's frame opens `12` hblanks past a vblank.
Outside its decode the frame costs what its neighbours do (`525.9` against `525.5` and `527.7`), and the sequencer's pass reads `1.8`.

So the port's price lacks the notes a vblank dispatches: `VBLANK_IRQ_CYCLES` is the quiet interrupt.
The grounded table already charges each blank its own calc ([score calc](../subsystems/battle-stage-camera/frame-cost-grounded.md#a-blanks-score-calc)); the default line's commit price (`frame_clock::with_uncounted_work`) does not.
Charging it there leaves this film as it is, for two reasons that come first. The blank counts are read from the pass the battle SM opened last (`BattleState::pass_open_score_tick`), and no results pass opens one, so they answer nothing in the results hold.
And on the film's seated score the port's beat falls on the fifth vblank past the commit (`11.4` hblanks over a quiet calc) where retail's falls on the first (`15.9`): the film's clock or the score's seat is off by three or four vblanks by then. Grade `capture`.

#### CD reads at the end of a battle

The ring's high entries at the end of a battle are data reads. A `--cd-trace` recording of the ropeway film, with `--gpu-cost`, shows that the CPU limits every frame. From the Done band through the results, a read starts every `24` vsyncs (`Setloc`, `Setmode 0xA0`, `ReadN`, each `CdControl` waiting in `CdSync` on its acknowledge interrupt). A frame that starts one costs `7` to `44` hblanks more than its neighbours, `22` on the mean over ten. These are the entries of `512..541` that keep retail's step at `3`.

The reads go through the queue `FUN_8003E800`. Marks on it (`LEGAIA_CD_MARKS`) name the same passes in the garmel, gimard and ropeway battle ends:

| Read | Queued from | When |
|---|---|---|
| Side-band read | `0x80055A4C` | the Done band's first pass |
| The stream request | `0x8001FD18` | its raise, its drop, and `17` vsyncs past the drop |
| The teardown staging, PROT 0978 | `0x8003ECE8` | the results frame |
| Five reads of the staging's streamer `FUN_801F6B24` | `0x801F7060` .. `0x801F72A0` | `29..30`, `51..54`, `73..78`, `95..102` and `121..132` vsyncs past the results frame |

Grade `capture`.

#### The regrounded price

`frame_clock::regrounded_leaf_frame_work` keeps the line's terms and grounds three of them: the grid at its walk's cycles, a shadow packet at its builder's `.15`, and each drawn body's draw, decode and tick as a term of its own (`12.1` hblanks). The rest are fitted by least squares on `619` frames of `194` fights (library battle states and states recorded inside films, with no live effect child, outside the summon and capture bands). The target is the ring entry with its interrupts and the party shortfall added back.

On the half of the fights held out of the fit, the line reads `+4.2` over with an rms of `15.8`, and the regrounded price `-0.8` with `14.3`. On film, as the default, it helps the cast audio rows and lowers the film scores, so it stays off (`LEGAIA_BATTLE_LEAF_REGROUNDED=1` raises it; a [decided default](../subsystems/engine/decided-defaults.md)). Engine-wide it fails on the rows below, so it is not a candidate default until they are fixed. Grade `capture`.

| Row | Fitted line | Regrounded price |
|---|---|---|
| `evil_medallion_rage_battle`, `cast` | `0.8493` | `0.9533` |
| The steal, `cast_core` | `0.8967` | `0.9040` |
| The `609` battle stills; the other rows of the 45 cast states | - | no change (under `0.0005`) |
| `jou_noa_chain_mid`, image | `.9996` | `.9648`, cues unchanged |
| `noaru_barra_v2_pre_multi_cutter__65`, image | `.9994` | `.9877`, cues unchanged |
| Ropeway, load hold | `.986` | `.947` |
| Ropeway, exit fade | `.997` | `.966` |
| Battle-end set | - | eighteen rows fall, among them Garmel's results holds a vsync long and three films' end `rand()` words |

The gain on the medallion comes from its two one-ghost `0x1F` frames, which price `712` and `715` where the line's `726` crossed the step-`4` threshold; Mednafen reads `708` and `709`, on a census that matches the interpreter's leaf by leaf on the recording's images. The stills do not move because they run on seeded steps.

With the frame span fixed at an end of `6` hblanks, the ropeway's results hold and exit fade take retail's `258` and `66` under this price, which settles the span half ([the frame step](../subsystems/battle-stage-camera/frame-step.md)). The rest is the CD reads. Priced on the passes above (`frame_clock::battle_end_read_starts`, `END_READ_START_WORK`), the battle ends score:

| Film | Compared with | Regrounded, before the span and read terms | Regrounded, with both |
|---|---|---|---|
| Both garmel films | `.980` | takes retail's steps (`garmel_levelup_vahn`) | `.990` |
| `ropeway_noa_javelin_kill` | `.990` | `.942` | `.982`, retail's pose, stream hold `30` |
| `jou_gala_ironhead_kill` | `.9885` | `.9827`, end words dealt differently | `.983` |

- Before those two terms the ropeway's Done band, stream hold and results hold priced `505..516` where retail's ring keeps step `3` on entries of `512..541`, which the interpreter's frames do not carry (its early Done band reads `10` to `25` over the runner and its blanks' interrupts). At step `2` the span law (`FRAME_END_HBLANKS`) gave a `506..510` frame three vsyncs where retail's exit fade runs such frames in two, and the results hold ran `60` vsyncs long.
- With the span fixed and the reads unpriced, the Done band falls to step `2`, the stream hold ends two vsyncs early and the pose pick draws another word (`0x13` against `0x12`, `.854`).

#### Rows still off under the regrounded price

The `rand()` and length rows of the garmel and ropeway films still differ. Compared vsync by vsync, the causes are these. None is a missing read. Grade `capture`.

- Garmel's two films: the price is `20..30` hblanks over retail through the load and results holds (`465` against `437..449`, `480..484` against `448..462`). The results hold's first pass is dear on both sides (retail `493`, the port `517` with its read), crosses `0x1FF` in the port, and sixteen passes then run at step `3` where retail's run `2`. The hold ends a vsync long and the exit fade draws other words.
- The ropeway: the Done band prices a flat `506..510` where retail's entries scatter `498..532` around the same mean. The ring keeps the maximum of sixteen entries, so retail's step stays at `3` while the port's falls to `2` sixty-three vsyncs in. The scatter is not a read, since the `--cd-trace` recording starts none between the band's first pass and the stream request. The retail interpreter with GPU DMA timed (`--mode dma`) prices the same frames `488..496` from a state inside them.
- `jou_gala_ironhead_kill`: the shout's polled frames (`p_kind` loaded) take their length from the census work under the polls. `11` hblanks less closes one a vsync early (tick `417` against `418`), which moves every later `rand()` draw by a vsync.
- `gaza2_s81_kill`: the results hold is a vsync short with any pricing, and the recording is the reason. The hold's second pass, the results frame, costs the port `1034` hblanks and takes four vsyncs at the span law's end of `6` (five at `20`). On the cached recording retail's takes five (its ring stores the clamp `0x2BC`) and the hold `256`. On a fresh `--cd-trace` recording (`captures/film-retail/_w75-s2b/gaza2-cd`) the same frame ends its work at `844.6` hblanks and takes four, and the hold reads the port's `255`.

#### Frames under a module's voice line

A voice line's frames carry the same offset, multiplied by the share of the CPU the CD polls take ([a line's frames](../subsystems/battle-stage-camera/frame-cost-hud.md#a-lines-frames-carry-the-offset)). `nilboa_koru_pre_gigaton_press` reads `.981` plain and `.988` on retail's steps, with every cue in place and `0x6E` at `1.000`. What is left is arm 4 under the module's line, `349` retail vsyncs against `297` engine ticks.

With every counted term in, the polled-leaf price runs that arm `318` and makes Call Wave's arm 2 too long ([the ring builds](../subsystems/battle-stage-camera/frame-cost-cd.md#the-ring-builds)). The `koru_pre_*` stills read `1.000` when seated on the backdrop weight their screen drew and the held pass's walker task ([the walker tasks](../tooling/retail-compare/displayed-frame.md#the-walker-tasks-name-the-root)), so the arm's length is the film's only residual. Grade `capture`.

**Ruled out.**

- The interrupts as the source of the offset. With the pad exchange charged, the interpreter's run of a pass is `1` to `6` hblanks under its recording, interrupts included ([settled battle](re-settled-threads/battle.md)). On Gobu Gobu's state every routine matches the recording to `10` cycles, and the ring's last `2` hblanks are the counter's own reading ([the pad exchange](../tooling/retail-frame-cost.md#the-pad-exchange)). Grade `capture`.
- Correct prices per primitive on their own. Priced at the interpreter's class means or leaf by leaf, the films' per-fight offsets are wider than on the fitted prices, because the fit's terms compensate for each other.

Some strikes are low for other reasons. Medusa's strike, Windhash, Spoon's Hyper Heal and Moldy Worm's strike read lower once the ring feeds ordinary frames: on Medusa a party member in mid-fade near the lens moves the replay's gate, and on Moldy Worm and Devil Pump the difference is one bearing unit. Death Trigger parks in `0x19` under the capture's seats.

**Next step.** A price that holds on a fight off the average mix. The terms have to be grounded together, each against the interpreter's own part of the same frame (`retail-exec battle-cost --mode parts`), and then checked on the offsets of Neo Grude, King Frog and Mush Mush and on Koru's arm-4 line.

### A full party's cost on a summon arm

**Question.** How many hblanks does each extra party member add to a frame of a summon, given that the summon hides the party?

**Why it matters.** A summon that runs at the lone caster's cost can play some of its arms a step too fast in a full party. An *arm* is one state of the cast module's script.

**Established.** Hidden members are not drawn, but their per-frame ticks still run. Six full-party recordings were compared with the lone caster's. Every clamped arm reads the same. Some arms under the clamp cost `14`..`25` hblanks more, and four cost `29`..`135` more: Barra's arms 3 and 4 in both fights, Gimard's arm 6 and Iota's arm 3 ([the arm step table](../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)). An arm that runs past the lone recording's length in a longer fight also runs its tail on the closing frame's row (Gimard's arm 12). Grade `capture`.

The extra work is the bodies' own ticks. The retail runner priced states from inside Barra's arm 3 (`retail-exec battle-cost --mode parts` / `spans`, the lone caster's and Gala's on `battle_kor_spoon_strike`). The two frames call every routine and link every primitive the same number of times, except for these two, which add `8` to `9` hblanks of interrupt-free work:

| Routine | Runs | Lone | Full party |
|---|---|---|---|
| Battle anim tick `FUN_80047430` | once a body | `2` | `5` |
| Facial animator `FUN_8004C7B4`, with its MoveImages | once a party member, inside the tick | `1` | `3` |

The voice clip multiplies that work by about three. A `--cd-trace` recording of each cast has the clip's stop watch at `.64` to `.67` of every frame of arms 3 to 6 on both sides, so the work is about a third of the frame's cost. Arm 4 works `84` hblanks alone and `95` in a full party, and costs `235` and `277`. The dear first frames of arm 3 also carry the fight's stage. Grade `capture`.

**Ruled out.** Drawing as the source: hiding the members stops their draws and leaves their ticks running ([the arm table](../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)).

**Next step.** The engine has the counts, but its summon arm tables hold steps and not costs. Tables that hold each frame's lone cost (`cast-arm-cost-rows.py` reads it off the same recordings) would give the term a base: the bodies' work over the arm's poll share. Check it on the full-party Barra and Gimard films before turning it on by default.

### A real console's frame cost

**Question.** Does a real PlayStation take as long over a battle frame as the emulators the port is measured against?

**Why it matters.** The port can price frames on PCSX-Redux's timing or on Mednafen's, and the two differ. Only a recording from hardware can say which one a console matches.

**Established.** A frame's entry is `max(cpu, dma + draw of the previous pass's table)`, counted from one vsync. Grade `capture`.

| Half | State |
|---|---|
| GPU | Modelled on the v2 GPU's measured costs with no free constant. It reads Mednafen's waits to `8` hblanks at the median ([cost of a frame on a console](../subsystems/battle-stage-camera/frame-cost-console.md#what-a-real-consoles-frame-costs)). |
| CD | PCSX-Redux's response time ([the CD stop watch](../subsystems/battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch)). |
| CPU | Two cycles an instruction on PCSX-Redux; the R3000's cache, load and GTE timing on Mednafen. Whether hardware runs at Mednafen's rate is not known. |

#### The console clock

The retail interpreter's console clock prices the GTE as Mednafen does: a command runs its latency beside the CPU, and the next GTE access waits for it to finish. On that clock a battle pass's CPU window reads `.93` of its PCSX-Redux cycles (sd `.02`, `1740` passes of the strike and arts states), and `.85` without the latency ([a pass's window](../tooling/retail-frame-cost.md#a-passs-window-and-its-interrupts)).

The ratio varies by routine, from `.64` for the ground grid to `1.39` for a culled primitive. A Mednafen film's frames, seated in the interpreter, read Mednafen's CPU word on that clock to about a hblank, with eighteen hblanks of interrupts a blank ([a Mednafen frame in the interpreter](../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)). The engine prices both timings on it ([the console clock](../subsystems/battle-stage-camera/frame-cost-console.md#the-consoles-clock)), so nothing is left to explain on Mednafen's side. Grade `capture`.

#### The GPU wait

The GPU half counts what retail links. On `player_steal_skeleton_pre` (a Mednafen film, `frame-cost-film.py --ram-out`) the GPU limits the `0x1E` frames after Vahn's first shout. The CPU ends at `495`, `495` and `416` hblanks and the entries read `546`, `520` and `516`. The wait on Mednafen's rules, over a table of `2368..2378` polygons, reads `511..512`.

Retail's table links the bodies' faces whose `NCLIP` is zero, because the leaves cull a negative area only ([the dispatch table](../subsystems/renderer.md#per-prim-dispatch-table-fun_80043390)). On one frame they are `172` of `1042` body packets. The host's drawn meshes leave them out, so the wait is priced on the census's linked packets ([the GPU wait on the census's packets](../subsystems/battle-stage-camera/frame-cost-gpu.md#the-gpu-wait-on-the-censuss-packets)). The stage, grid and effects are still counted from the host's draws. Grade `capture`.

#### The steal's cues

The steal's ring cues agree with Mednafen's timing. A cue keys on the first blank after its drain. The art commit's pass carries the commit's own work beside its `"ME"` decode, so it takes three vsyncs at step `2`, as retail's does. Every ring cue of the steal keys on retail's vsync on the port's own clock, and its `cast` reads `.986` ([the steal's frames](../subsystems/audio/pcm-drive.md#the-steals-frames-stand-on-a-rung), [settled](re-settled-threads/battle/timing.md#threads)). Grade `capture` + `disassembly`.

**Next step.** Log a real console's ring (`0x80084098`) with `gp+0x3A8` / `gp+0x3AC` through a full party's strike and a cast's voice, which decides both the CPU and the CD half. A strike with an art's commit in it would also read the [`"ME"` decode](../subsystems/battle-stage-camera/frame-cost-console.md#the-me-reader-on-the-consoles-clock).

### The battle camera against retail

**Question.** Where does the port's battle camera still differ from retail's, and is the cause the camera's own rules or the pace of the fight?

**Why it matters.** Every battle film is scored on its pixels, and a camera that is a few pixels off moves all of them.

**Established.** On retail's own frame steps and `rand()` words the camera matches to well under a pixel. On a plain run, which uses the port's own pricing, it differs because the fight's pace does. The table gives the mean sustained error in pixels for each film set (`cast-sequence.py --camera-only`, which compares cameras without scoring frames once the drive seat is settled, and `cast-camera-rank.py`). Grade `capture`.

| Film set | Films | Plain run | Retail's steps and words |
|---|---|---|---|
| Strikes | `170` | `0.29` | `0.000` |
| Arts | `71` | `1.7` | `0.011` |
| Enemy casts | `163` | `2.6` | `0.001` |
| Seru | `29` | `18` | `0.000` |

Where the worst films part, the engine holds retail's pose of the pass before or after, to the unit (the `0x6E` chase of `kor_shade_pre_fatal_decision`). What decides the pass is the frame step ([hit frames of heavy fights](../subsystems/battle-stage-camera/frame-cost-gpu.md#a-heavy-fights-hit-frames)) and, in the harness, where a film opens. The player summons, filmed per arm on retail's steps, hold no sustained error over `5` px, and what is left there is the exit band's pass a vsync apart ([the image table](../tooling/cast-sequence-oracle/image-table.md#a-plain-films-low-arm-can-be-the-recordings)).

#### Plain runs

The largest errors on smaller sets of plain films: over `65` strikes the mean is `0.24` px, with every film under `1.5` but `retona_king_frog_strike` (`2.9`) and `jou_nova_v3_strike` (`2.4`). Over `22` arts films it is `0.74`, with two over `1`: Dragon Fangs' super open (`7.3`) and Heaven's Drop at `h6` (`4.9`). Both part late in a string, where the step sets the pace.

A film at the top of a plain list has one of three causes. Grade `capture`.

| Cause | Example |
|---|---|
| A fast orbit turns one pass into a large angle. | `s8B`'s arm 16 turns about `1250` units a pass. The port leaves step `3` a pass before retail at its `216`th vsync, and the rest of the cast stands `1254` units round (`330` px). |
| A `rand()` word deals another cast. | `retockin`'s Evil Shadow kills its victim on the port's stream (arm 11), where retail's survives (arm 12). `s8D`'s arm 12 parts on equal steps; its run on retail's words holds `0.25` px. |
| The port's price and retail's are on opposite sides of a step threshold. | Of ten such first partings, the grounded table is on retail's side on eight: Biron Rage (`539` against the line's `509`), Power Slash, Fire Tackle, Neo Static Raising, Swordie's, Neo Grude's and Mush Mush's strikes, and Theeder's Thunderbolt. It misses King Frog's strike (`721` for `719`) and Zenoir's Fire Claw. |

A heal's clip is a separate case. Retail's frames under the funnel's clip take `8` and `9` vsyncs on a full party and `5` and `6` on the lightest; the port's polled price gives `6` and `7`. The clamp ends within four vsyncs of retail's on both, but the port's cast is `11` to `43` vsyncs further on, so its `0x40` runs step `4` where retail's has fallen to `3`. Grade `capture`.

#### Framing order inside the cast modules

On films run with retail's steps and words, the strikes (`108` films) read `0.000` px and the arts (`53`) `0.007`. The errors that remained were in the casts, and each came from the order in which a cast module frames and moves. The order retail uses, read from the modules' disassembly:

- PROT 0941's Steal calls case 6 before each arm turns the thief, so a pass frames the heading the pass before left. Its `0xFF` arm frames nothing ([its notes](../subsystems/cast-module/routine-catalogue-bodies.md#fourteen-trampoline-arm-bodies)).
- A pass whose last gate returns `0` spends its drift for the whole pass, in the capture band's `0x70` and the summon band's `0x36` (Glare, Dark Typhoon, Big Wave, Lapis Wave, Iota).
- PROT 0917's climb gates on the TR y global, which the walker that lands arm 0's cut has already reset.
- PROT 0903's `0xFF` arm frames case 8 once more.
- Spoon's arm 6 and Nighto's arm 5 build their passing tween over the whole pass's drift.

Framing in that order alone took the enemy casts (`163`) from `0.019` px to `0.011` and the Seru (`29`) from `0.129` to `0.027`. The causes in the next table bring the enemy casts to the `0.001` of the first table. The score on retail's steps and words rises by up to `.052` (`retona_hells_rat_steal` `.999`) and falls on no film. Grade `disassembly` + `capture`.

Three more casts had a cause of their own:

| Cast | Cause | Result |
|---|---|---|
| `s9F`, PROT 0933 arm `0xC` | The row height is read on the pass that cuts to the row, and the port read it a tick late. Details below. | Camera equal on every vsync (`291` rows off before) |
| Fatal Decision, PROT 0954 arm 11 | The arm stages the victim's reaction and frames it before the victim's anim tick commits the clip, so case 8 reads an idle victim ([its notes](../subsystems/cast-module/notes-enemy-casts-late.md#prot-0954-fatal-decision)). A `--watch` recording holds the victim's `+0x1D9` at `0` through the arm's pass. The port committed the clip at once and framed over the flinch (TR y target `745` for retail's `640`). | `jou_nightmare_forced_fatal_decision` `0.00` px from `1.73` (strict `.9999`) |
| `s84`, Gizam's release ([its notes](../subsystems/cast-module/notes-seru.md#prot-0906-gizam)) | The first arm-6 pass was priced under arm 5's key and ran step `4` for retail's `3`. The counter drifted one unit over, and the Done band's case-6 tween stepped `136` a frame for `135`. | Every camera row equal |

Grade `disassembly` + `capture`.

PROT 0933's arm `0xC` reads the row between the gate and the cut. The loop sums `-(+0x3E)` over the living monsters (`lh v0,0x3e(v0)` at `0x801F7CC4`, `subu s3,s3,v0` at `0x801F7CD0`), shifts the sum by two and divides it by their count (`0x801F7D50..0x801F7D7C`). It stores the quotient straight into the cut's TR y (`sh v1,0x2a(sp)` in the delay slot of `jal 0x801D829C` at `0x801F7DA0`). PROT 0931's arm 26 has the same shape (`0x801F80C8..0x801F812C`).

The port kept the mean in the arm's writes, behind the director, so the cut framed the row a tick behind: `-1043` where the arm's pass holds `-1044`, TR y `4172` for retail's `4176`. Writing it ahead of the director on those two arms makes `s9F` and `s9D` equal retail's. The recording ends at vsync `3297`, before the cut, so neither film's pixels move (`.9984`, `.9976`). Grade `disassembly` + `capture`.

#### What is left

`s86`'s camera now equals retail's on every one of its `1374` rows. The Seru set, run on retail's steps and words (`cast-sequence.py --retail-steps --rand-track --camera-only` over `scripts/ci/film-sets/seru.txt`), reads `0.000` px over `29` films, and no row of any film holds a sustained error. Grade `capture`.

A film's drive seek seat is part of its seat. The seat is read off the frame report ([the drive seek time](../tooling/cast-sequence-oracle/seru-set.md#drive-seek-time)), and a camera-only run on a fresh directory once skipped that and ran every film on the default `2`. Three recordings settle on `4`, and on `2` they lost a pass to the drive: `s9C`'s arm 3 ran one step-`3` pass where retail runs two, and TR y stood a pass behind (`1551` against `1602`) through arm 4 (`16.7` px); `s8C`'s arm 4 read `1.8` px and `s9A`'s arm 7 `0.9`. The port's arm is not the cause: on seat `4` each of the three is equal on every row, as are the earlier waves' strict films of `s9C`, which settle the seat. The camera-only driver now scores frames until the seat is settled. Grade `capture`.

**Ruled out.** A single ratio for the heal clip's polled frames. At `3.4` (`LEGAIA_BATTLE_MODULE_LINE_RATIO=3400`) Orb's heal on the ropeway gains `.021` and Spoon's in `bubu2` loses `.012`. Grade `capture`.

**Next step.** The plain runs, whose camera parts where the frame step does ([the frame step's per-fight offset](#the-frame-steps-per-fight-offset)).

### Seru arms low on retail's steps

**Question.** When a player's Seru cast is replayed on retail's own frame steps, why do a few of its arms still score below the rest, and is the cause in the port?

**Why it matters.** On retail's steps the pacing is out of the comparison, so a low arm is either a drawing error in the port or a fault of the recording or the comparison. Each has to be told apart before anything is changed.

**Established.** Most of the low arms are explained. In the table, *cause* says whether the difference is in the port, in the recording or in how frames are paired. Scores are per pair of frames, with `1.000` identical.

| Cast and arm | Cause | State |
|---|---|---|
| Kemaro (PROT 0918, `0x90` film), arm 13 | Spear and ring on retail's pass | fixed |
| Kemaro, arm 19 | The stage's fade back in, a level apart; `.996` | open |
| Ozma, arms 8 and 9 | Frame pairing | explained |
| Ozma, arms 7 and 8, body close-up | The port cut the creature's quads on the wrong diagonal | fixed |
| Zenoir, arms 7 and 8 | The port placed the ray groups a pass ahead; the camera's focus | fixed |
| Freed (`0x8A`), arms 8 and 9 | The port scaled the rings before shattering them | fixed |
| Freed, arm 4 | The scoring instrument | fixed |
| Slippery, arm 10 | The recording emulator's line drawing | explained |
| Viguro, arm 12 | Rasteriser edges, under a pixel | explained |
| Theeder (`0x82`), first sweep frame | The port did not wrap the core glow's vertex to the GPU's 11 bits | fixed |
| Done band close-up, `0x90` film and Rogue Thunder | The port's floor did not follow the focus height | fixed |
| `s84`, Done band | Camera yaw | fixed |

An arm that is low only on the plain run reflects the recording's pacing and not the director ([the image table](../tooling/cast-sequence-oracle/image-table.md#a-plain-films-low-arm-can-be-the-recordings)). Grade `capture`. The arms that closed are also in the settled register ([battle](re-settled-threads/battle.md)) and on the [cast module](../subsystems/cast-module/notes-summon-creatures.md) page.

#### Kemaro's bite

The bite is on retail's pass. A `--retail-parts` recording of the `0x90` film (`captures/film-retail/_w84-s5/s90_parts`) and the engine's `LEGAIA_DIAG_CAST_PARTS` on retail's steps and words both make the spear's first move (`z` `0` to `-1024`, then `-2048`) on the pass that seats the ring and cross (retail vsync `2293`, engine tick `2201`), as arm 13's shared gate on the undrained word requires (`0x801F7C2C..0x801F7D38`). Arm 13 reads `1.000` and the film `.9997` strict on the new recording and on the cached one.

Arm 19 is the film's lowest run, `.996` over `97` pairs. Its lowest pairs, `.973` to `.989` at retail vsyncs `2539..2553`, are the stage fading back in: the difference is spread thinly over the ground and the backdrop (mean `1.7` a channel, luma `153` against `152`), a fade level apart rather than a misplaced object. Grade `disassembly` + `capture`.

#### Ozma

Arms 7 to 9, the bolts, read about `.98` with the `rand()` stream intact. The bolts of arms 8 and 9 match retail's packet for packet. RAM images of arm 8 (vsyncs `1450`, `1460`, `1480`), read against the engine's primitive census (`LEGAIA_DIAG_BATTLE_PRIMS_TICKS`), pair all `36..39` of each table's bolt packets with none moved, on the ticks that table was built on (record 1 of `1460` with ticks `1004..1006`, record 0 with `1008..1010`). What lowers the score is which pass's ring the paired frame shows.

The body close-up (`sA0` arms 7 and 8) read `.82` a pair because the port cut the creature's quads along the wrong diagonal. The creature's node raises `+0x42`, which sends its objects through the table renderer. That renderer fans each quad from its first corner as two `GT3`s on `v0`-`v3`, each in its own bucket ([a raised actor's quads](../subsystems/renderer/mesh-leaf.md#what-a-raised-0x42-draws)), and the port drew them as the dispatcher's `GT4`, cut on `v1`-`v2`.
A RAM image of the arm, drawn by `ot-soft`, reproduces retail's frame to the pixel and holds `169` of the creature's quads as such pairs. A `--watch` on one packet finds the fan's stores (`0x80027CD8`, `0x80027E68`).

With the quads cut retail's way on both hosts, every Seru film whose creature raises `+0x42` rises and no film falls: `sA0`, `s9E` `.9987`, `s8D` `.9973`, `s8B` `.9982`, `s99` (with its row's clip and shadow radius since ported) `.9998`, Thunder Needle `.9914`. Grade `disassembly` + `capture`.

#### Zenoir

Arm 7's difference was the position of its rays. A RAM image inside the arm (`captures/film-retail/_w81-s5d/s86_arm7_ram`, retail vsync `1101`) holds the two live ray groups with the engine's own words on the same clip cursor. Each ray's radii, spin and phase are equal (`(45, 549)` at `371`, phase `256`), so the `rand()` draws are retail's. The groups' positions differed:

| Group | Retail | Port |
|---|---|---|
| First | `(278, -334, -2540)` | `(278, -336, -2542)` |
| Second | `(278, -338, -2546)` | `(278, -339, -2546)` |

The stager places them on the creature's display position `+0x3C..+0x40`. Only the draw's pose decode `FUN_8004998C` stores those words, and the stager runs in a part's tick ahead of that pass's draw. Retail's point is therefore the centroid of the clip cursor one pass back (`-334` at cursor `544`, where the port read `560`'s `-336`). Placed on the position the previous pass drew with, the arm reads `.994` and the film `.9953`; a position one pass ahead costs the arm `.06`. Gizam's stager arms 4 and 5 read the same point (`s84` `.9905`). Grade `disassembly` + `capture`.

The arm's last frame and arm 8's six pairs were the camera's focus, which arm 7 cuts to the creature's body pair. The creature's last frame blends toward the clip queued behind it ([the HP word](../subsystems/cast-module/damage-draws.md#the-creatures-hp-word-opens-its-last-frames-blend)), and with that the film reads `.9984`. Grade `disassembly` + `capture`.

#### Freed's assembly

In `0x8A` arms 8 and 9 the port did two steps in the wrong order. A RAM image of arm 8 (`captures/film-retail/_w81-s5g/s8A_arm8_ram`, vsync `869`) draws, through `ot-soft`, the frame retail shows at `879` to the pixel. Its packets are `422` semi-transparent `GT3` shards (page `0xA8`, CLUT `0x7A00`) from fourteen ring nodes on one seat, with deformation row `0`, `+0x7A` at `640` rising `64` a pass, and render scale `+0x72` at `0xE00` falling `0x100` a pass.

The port built each ring already scaled and shattered that, so every corner rounded once more ahead of a push of six centroids, and `288` of the `422` shards were a pixel off. Shattered in the build's halfwords and scaled after ([the shatter port](../subsystems/renderer/shatter.md#port)), `398` are on retail's corners, the paired frame differs in `12` pixels of one step, arm 8 reads `.9997` and arm 9 `.9962`. The creature's own re-forming body (`536` `FT3`, page `0x17`) takes its shards on the GTE's eye points. Grade `capture`.

#### Freed's arm 4

The scoring instrument caused this one (`0x8A` film, `.906` at its lowest, retail vsync `653`, engine tick `677`). Under the PCSX-Redux instrument (`LEGAIA_PSX_CAPTURE_RASTER=pcsx-redux`) the engine drew one-pixel dark and bright lines along the crystals' quad seams, which neither the recording nor the engine's console-rule frame shows (`(2, 2, 2)` in 5-bit where retail reads `(24, 31, 31)`).

The crystals are a raised node's far-arm mesh, which retail links as two `GT3` packets fanned on `v0`-`v3`. Emitted as a fan on shared corners, the primitive plan read each pair as one `GT4` in packet order. The instrument then took the quad as folded, and its widening margins pointed inward ([the fan's record](../subsystems/renderer-port/gpu-rules.md#a-far-arm-fan-is-two-triangles)).
Drawn as two triangles under the instrument, the seams close on the `0x8A` film, on the `0x90` film, whose creature and floor slab take the same arm, and on the enemy set's `teien_berserker_pre_stone_circle__B9` (`.9973`). No film and no battle still falls. Grade `disassembly` + `capture`.

#### Slippery and Viguro

Slippery's arm 10 (`.977`) has retail's `rand()` words, damage and camera. The recording lacks the rain streaks that lean one way. PCSX-Redux's shaded-line routine leaves them out, and the game draws them ([its notes](../subsystems/cast-module/notes-summon-holds.md#prot-0920-slippery)).

Viguro's arm-12 bolts use the same ribbon call and land on retail's stroke for stroke and pass for pass, leaving one-pixel fringes along each segment. A RAM image of its lowest frame (vsync `1289`) pairs every bolt packet and all `172` of the green streak packets with the census of the paired tick (`1356`) at a median offset under a pixel, none moved. The residual is in the rasteriser's edges and not in the geometry.

#### Theeder's first sweep frame

On this frame retail shows a screen-wide wedge ([its notes](../subsystems/cast-module/notes-seru.md#prot-0904-theeder)). It is the exit pass's own packet and not a fan pair of the next pass. Arm 11's exit pass draws the core alone, from the root `(182, 132)` to the rest tip, which is behind the eye and saturates to `(-1024, 1023)`. The core's left glow is the quad `[a - 2, a, b - 2, b]`: its third corner is `x = -1026`, which the GPU reads as a signed 11-bit `1022`. The quad's second half is the triangle from the root to both bottom corners of the coordinate space, the wedge.

The recording's pixels carry the packet's Gouraud: the core colour `(8, 8, 24)` in 5-bit over the ground at the apex and the left, falling to `(7, 7, 20)` at the right edge, toward the wrapped corner's black. PCSX-Redux draws the quad because its `checkCoord4` tests the last corner's span only where the first corner is negative too; a console's span limit skips it, so the wedge is the recording emulator's picture of a packet the game does emit.

The port wraps every screen packet's vertices and keeps the quad under the emulator's rule (`screen_prim::gpu_wrap_packets`), and the frame reads `exact` `.993` (`.866` before). Where the folded quad's two halves overlap, each adds its own colour, and the overlay shader shades each fragment as the half it was rasterised for. The earlier reading, that the paired frames belonged to different passes, is withdrawn: with the wedge drawn on the exit pass's tick the pairing holds. Grade `disassembly` + `capture`.

#### The Done band's close-up

The `0x90` film's lowest run is in the Done band, in the close-up under the magic-level banner (state `0x51`, retail vsyncs `2611..2647`). It read `.75` a pair with the camera equal on every channel the film compares, and the pixels differed only on the near floor below row `141`. The band eases the focus height back to `0` from where the cast left it. Retail's floor stays at the focus height and the port's stayed below it ([the grid follows the focus](../subsystems/battle-stage-camera/background.md#the-grid-follows-the-focus)).

With the floor lifted the run reads `1.000` and the film rises on retail's steps and words. Rogue Thunder's capture arm `0x6A` band (`.806` over `53` passes) had the same cause, and its film rises with it. No other film of the Seru and enemy sets moves. Grade `disassembly` + `capture`.

`s84`'s Done band (`.66` a pair over `28` passes) was the [camera's](#the-battle-camera-against-retail) yaw, from the pass at the end of Gizam's release being priced on the wrong arm. Priced on the right one, the band reads `.99` and up and the film `.9989`. Grade `disassembly` + `capture`.

**Ruled out.**

- Landing Theeder's camera shots a pass later in the engine. Tried on every shot of `0x82`, it lowered the film from `.998` to `.988`, because every other frame of the film pairs on the cut as the engine lands it. Grade `disassembly` + `capture`.
- Giving a module arm's own spawn on the body point (`SpawnAnchor::CreatureBody`, `CreatureBodyFacing`) the one-pass delay that Zenoir's ray groups need. Placed on the position the previous pass drew with, Mule's arms 14 and 15 (PROT 0929) fall `.13` and `.37` a pair and Viguro's arm-7 spawns `.017`, while Gizam's arm 7 and Kemaro's films do not move. Those anchors keep the live position. Grade `capture`.

**Next step.** Kemaro's arm 19: read the stage fade's level on both sides across retail vsyncs `2533..2553` (the tint word on the stage, `tint.csv` of the recording) to see which pass the port's fade steps a level early or late.

### The party arts' frame cost

**Question.** Why do the films of the party's arts score below retail, and which of their frames still take the wrong number of vsyncs?

**Why it matters.** The voice lines and banners of the arts are timed on vsyncs. If the port's frames are shorter than retail's, the voice and the banner outlast the action.

**Established.** What is left of the arts films (`scripts/ci/film-sets/arts.txt`) is the frame step, and within the step a few passes whose price is within a few hblanks of `0x2D1`, the cost at which a frame takes one more vsync. On the recording's own steps (`--retail-steps`) the set reads `.9944` against `.9835` plain, so the step is worth about `.011` of the set's image. Every cue of the set lands, Tri-Somersault's `0x019` and Super Ironhead's `18` included.

| Run | Passes on retail's step |
|---|---|
| Census on retail's trajectory (`film-step-model.py`), retail's raw entries over `0x2BC` scored | `.988` |
| The same with those entries left out, which hides the `0x2D1` threshold | `.998` |
| Grounded table on retail's trajectory | `.994` |
| Plain run (`film-step-model.py --plain`) | `.980` of frames |

Four terms bring the plain runs closer. The ring builds and the weapon trail are on by default. The HUD an arts frame shows and the actor render's list walk are opt-in. The rows come from different recordings of the same films, so compare them only approximately; where a row has its own baseline it is given:

| Plain run | Set score | Frames on retail's step | Passes off |
|---|---|---|---|
| All four terms off | `.9862` | `.979` | `56` |
| Ring builds and weapon trail on (the default) | `.9870` | `.983` | `45` of `2698` |
| All four on | `.9912` | `.988` | `33` |
| HUD and list walk on, the other two not yet priced | `.9878` from `.9835` | `.985` from `.980` | `41` |

Grade `capture`.

#### The passes that are off

Of the `45` plain passes off retail's step:

- `13` are frames retail runs over `0x2D0` that the census prices under it: Heaven's Drop, Tri-Somersault's one pass at `713`, the Chains' `0x1F` at `719`, and the first loaded pass of a seeking shout.
- `30` are frames retail runs at `676..719` that the census prices `721..750`: Heaven's Drop, the Flying Knees, the Chains' and Tri-Somersault's `0x20`, and Dragon Fangs' lone ghost. The cause is the HUD an arts frame shows and the fight's own offset.
- `2` are at the `0x1FF` threshold in the Done band.

Heaven's Drop accounts for `16` of them (`13` with the opt-ins). Its late `0x20` frames price `20` to `35` over retail's `687..716` through the dead target's sink. The counts and the walk's own cost match the interpreter's, and the excess is in the leaves' triangle prices ([compensating errors](../subsystems/battle-stage-camera/frame-cost-leaves.md#what-the-fitted-prices-trade)).

The HUD an arts frame shows is two plaques, where the leaves' intercept holds a strike's. The HUD and list-walk terms stay opt-in because two strike films fall by more than `.01` with them ([HUD packets](../subsystems/battle-stage-camera/frame-cost-hud.md#the-hud-a-frame-shows)). Neither fall comes from a wrong price in those terms. Frog's strike is at the `0x1FF` threshold under the second blank's interrupt and agrees with retail's step on more passes with the terms than without. Neo Grude's frames price over retail's before either term ([the interrupts at a vertical blank](../subsystems/battle-stage-camera/frame-cost-leaves.md#the-second-blanks-gap)).

#### Terms that price an arts frame

The census and the span law price these frames, both on by default (`WorldToggles::battle_poly_frame_cost`, `battle_frame_span_law`), with the arts shout's seek timing (`World::time_arts_voice_seek`). A *shout* is an art's voice clip, and a *polled* frame is one the clip's CD polling stretches.

| Term | What it adds |
|---|---|
| The polygons a shot links | Retail's unloaded frames on the arts and strike films read `35 + .181` a linked polygon (rms `39` hblanks, the step right on `.93` of frames held out by film) against the table's rms `84` and `.76`. The enemy casts' Done-band settles run from `300` to `688` on a full party along the same line. This is the [census](../subsystems/battle-stage-camera/frame-cost-census.md#the-census), on by default on both hosts. |
| Ring builds | Frost Breath's eight `0x20` passes carry two texture-`1` ring builds at `38928` cycles each, `36` hblanks ([the ring builds](../subsystems/battle-stage-camera/frame-cost-cd.md#the-ring-builds)). |
| Weapon trail | Tri-Somersault's slow-motion `0x1E` passes carry Vahn's sixteen-step sweep, sixteen keyframe decodes a frame, `81` to `106` hblanks where the unit priced `43` ([weapon trail sweep](../subsystems/battle-stage-camera/frame-cost-hud.md#a-weapon-trails-sweep)). |
| A close shot's base | `battle_jou_party_gala_super_ironhead_super_open`, with one Theeder alive, costs `442` hblanks a bare `0x1E` frame, where the action-state table's full-party row is `622`. The census counts what the shot links, so the film is off retail's step on only `2` of `223` frames, both within `25` hblanks of a threshold. |

Grade `capture`.

#### The Super Arts' return

The return state `0x20` of a Super Art opens in slow motion, with the ground grid's gate closed and the backdrop pair fading. The share charged for the backdrop follows the grid's gate, because what it pays for is the grid's walk ([the grid share](../subsystems/battle-stage-camera/frame-cost-leaves.md#the-backdrop-share-is-the-grids-walk)). `--cd-trace` recordings read the return's frames at `2.78` times the leaves' work, and every frame that draws the grid at `3.11`. Charged on the backdrop pair's flag, those frames would pay for a walk they do not make.

With the share on the gate, Dragon Fangs' return runs its polled passes on retail's lengths (`.939` against `.923`), Heaven's Drop reads `.987` against `.973` and Super Ironhead `.996` against `.985`. Grade `disassembly` for the gate, `capture` for the ratios and films.

#### The commit that issues a shout

The commit pass that issues a shout itself costs over `0x2D0` (Tri-Somersault's `--cd-trace` recording issues `SeekL` inside frames `1509` and `1539`), and the seek timing loads it ([an arts shout's seek](../subsystems/battle-stage-camera/frame-cost-cd.md#an-arts-shouts-read)). On Slash Kick and Sonic Javelin the shout's first polled frame takes `6` and `7` vsyncs on both sides and the next `8`, but on step `3` where retail's runs `4`. Retail's commit frame there costs over `0x2D0` (Sonic Javelin's `737` on a `--cd-trace` recording, `8` hblanks of it its `CdlSetloc` / `CdlSeekL` interrupts) and the port's `714`. Grade `capture`.

#### The length of a polled frame

On retail's trajectory (`--cd-trace` recordings, each engine pass on the recording's step) a fully polled frame that draws the grid costs `3.11` times the leaves' work at the median, `3.08` to `3.16` film by film, and `2.90` times its own cost less the CD interrupt spans on every film. Each loaded pass is close to a threshold at either ratio: Super Ironhead's first shout prices three frames `1565..1581` where `1558` separates six vsyncs from seven, and a frame a vsync long moves every later pass boundary under the line. The ratio is `frame_clock::ARTS_SHOUT_CENSUS_RATIO_MILLI`:

| Ratio | Frames on retail's vsync count, over `356` | Plain run |
|---|---|---|
| `3.1` | `.86` | set mean `.9821` at `3.11` (Tornado Flame `-.0196`, Dragon Fangs `-.0104`) |
| `3.2` (the default) | `.77` | reads better ([window of a shout](../subsystems/battle-stage-camera/frame-cost-cd.md#an-arts-shouts-window)) |

A module line's polled frames take the same share of the CPU as a shout's. The lines differ in the census's work ([the share of the polls](../subsystems/battle-stage-camera/frame-cost-cd.md#the-polls-share-is-one-law)). With the effect nodes' ring builds and the far-arm parts priced, `3.2` times the leaves' work reads the enemy lines' fully polled spans on retail's count for `.634` of `6200` frames against `.432` ([the ring builds](../subsystems/battle-stage-camera/frame-cost-cd.md#the-ring-builds)). Grade `capture`.

#### Where a shout's polls end

The stop watch pauses the drive `13.7` vsyncs plus `12` a thousand of the span after the clip's span, counted from its `CdlReadS` (twenty-six shouts of the arts films' `--cd-trace` recordings, spans `44` to `366`). On a seeking shout the read goes out `3.20` vsyncs after the seek. The port's window ends there, to the hblank, and the pass the `Pause` lands in runs its remaining work at full speed.

The image channel pairs on the game clock and does not move (`.9835` against `.9834`). Over the films' `65` strike-state segments the port's ticks are `52` vsyncs from retail's summed film by film, against `123`, and total `8936` against retail's `8938`. Grade `capture`.

#### The length of a voice line in passes

A frame under the polls takes `6` to `9` vsyncs on the recordings and `5` with the span law off. Without the law, Tornado Flame's `357`-vsync line therefore covers about `50` of retail's passes and `70` of the port's. Its return state `0x20` runs on under the polls and reads `.795`, and the *HYPER ARTS!!* banner, timed on vsyncs, outlasts retail's against the action. The [span law](../subsystems/battle-stage-camera/frame-step.md#a-frames-span) prices the span and is on by default.

Tri-Somersault's cue `0x019` falls between cursors `186` and `192` of the Somersault clip, a `6`-tick window. Retail reaches it one pass after the first lone ghost, because the frame after that ghost runs step `3` (cursor `+18`, not `+24`). The port runs that frame on step `3` and the film plays all `28` cues. Grade `capture`.

**Ruled out.** All graded `capture`.

- A missing draw term behind the lowest rows. On the recording's steps Dragon Fangs reads `.997` with its return state at `.995` or over, so neither a separation push (`FUN_80050BB8`) nor a missing effect separates its return from retail's. Its one plain pass off retail's step is the lone-ghost pass ([the knife edge](../subsystems/battle-stage-camera/frame-cost-hud.md#the-knife-edge-on-retails-own-code)): `716` on retail, `745` on the leaves and `738` with the opt-in terms, on a stretch the fight prices `13` to `22` over retail on either side. The clip runs a game tick ahead from there to the Done band. The lowest parts left on those steps are the opening pairs of films that begin inside a shout (Flying Knee's `0x1F`, `.923` over `23` pairs).
- Charging the commit's three CD interrupts to the cue pass. It gives Sonic Javelin retail's step, and the film falls from `.9664` to `.9506`.
- Predicting the linked polygons from body triangles, their on-screen share and the ground grid's drawn cells, which are the counts the world holds. They do not predict the linked count held out by film ([the step agreement table](../tooling/cast-sequence-oracle.md#the-step-agreement-table)).
- Counting a voice line's span in passes off the action-state table's work, each loaded pass draining the line by the vsyncs retail's frame would take. The enemy sample's step agreement reads `.860` against `.817` without it, and its films `.9388` against `.9417`. The table's work is too far from a frame's own, and Aluru Cannon's `0x2B`, loaded through all of retail's `317` vsyncs, runs out of line early. The same count holds in one narrower case, read only at the Done band ([spent voice lines in the Done band](../subsystems/battle-stage-camera/frame-cost-gpu.md#a-voice-line-loads-no-done-band-frame)).
- The ring-build and far-arm terms on enemy lines as they are. Filmed, they move the four sets by `-.0056` summed over `226` films, and with the polled-leaf price Call Wave's arm 3 falls (`-.046` lone target), because its image follows the pass the line ends on. The terms need the line's end to be right to the pass first.

**Next step.** Remove the strikes' [per-fight offset](#the-frame-steps-per-fight-offset), which is what keeps the HUD and list-walk terms from being on by default. The passes left after that are within a few hblanks of a threshold and have no term of their own.

### A summon's opening on Mednafen

**Question.** How many vsyncs does each frame take in the opening states of a summon (`0x33` the close-up, `0x34` the flash, `0x35` after it) on Mednafen, and does the port price them the same?

**Why it matters.** Mednafen models the CPU's cache, load and GTE timing, so its openings test the port's price on a clock PCSX-Redux does not have. A wrong step here also moves everything after it in the cast.

**Established.** The retail interpreter accounts for Mednafen's frames, and the port's census counts what retail links. Priced on that census, the port runs retail's steps on Nighto and Swordie. On Theeder it prices the end of the close-up too low, so the flash falls to step `2` early.

#### Retail's frames

Frame-stepped Mednafen recordings of Theeder's and Nighto's openings (`frame-cost-film.py --ram-out`, `captures/film-retail/_w76-s4c/mednafen-0x34/`) were seated frame by frame in the retail interpreter (`battle-cost --frame-image --console-clock --mode irq`). It reads Mednafen's CPU word `gp+0x3A8` through `0x34` to within `5` hblanks on one-blank frames and `20` under on two-blank ones; Mednafen adds eighteen hblanks a blank ([a Mednafen frame](../tooling/retail-frame-cost.md#a-mednafen-frame-in-the-interpreter)). Grade `capture`.

| Summon | Cost of the flash | Steps |
|---|---|---|
| Theeder | `371` falling to `149` | `3` for sixteen passes past the close-up's last `531`, then `2` |
| Nighto | `202` falling to `86` | `3` for a pass, then `2`, ending on `1` |

#### What the flash links

The census links what retail links under the flash. Held at the same place in the cast, the port's census and retail's table read:

| Source | Packets linked, pass by pass |
|---|---|
| Port | `506`, `505`, `498`, `462`, `449`, `437`, `422` |
| Retail | `507`, `471`, `461`, `444`, `428`, `398` |

Both drop to the backdrop's `40` / `41` on the same pass, when the caster's body leaves the draw tick (`FUN_8001ADA4` stops calling the body draw `FUN_80048A08`; seated in the interpreter, `--mode groups`), and both fall to `24` / `25` by `0x35`.

The place matters because the Mednafen state is saved about `22` vsyncs into `0x34` and not on its first pass. The caster's cast clip loops on cursors `128..136` and leaves the loop `20` vsyncs before `0x35` on Mednafen, the port and PCSX-Redux alike, and `0x34` runs `60` vsyncs on the port and on PCSX-Redux's Nighto film (`_w69-seru/films/s85`). Before that place the port's `1031` packets are three bodies the close-up still frames, and the recording has no frame of them. From it on, retail draws the caster's body alone. Every other body keeps its lit word (`0x20080200` until `0x35`'s hide) and the draw tick leaves it out, as the port's draw plan does a pass or two later. Grade `capture`.

#### The port's steps

The census prices the opening on the console clock by default (`WorldToggles::battle_summon_opening_census`; `LEGAIA_BATTLE_SUMMON_OPENING_CENSUS=0` turns it off). The table gives the share of vsyncs through `0x33..0x35` on retail's step, against the four Mednafen recordings (`_w73-s21/mednafen-summons`, aligned on `0x35`'s entry). Grade `capture`.

| Summon | Census | The band's table row | Flash |
|---|---|---|---|
| Nighto | `.797` | `.464` | `3` to `33` vsyncs before `0x35` (retail `34`), then `2`, entering `0x35` at `1` |
| Swordie | `.895` | `.737` | falls to `1` `13` vsyncs before (retail `16`) |
| Theeder | `.688` | `.645` | falls to `2` `44` vsyncs before (retail `16`) |
| Orb | `.942` | `.942` | |

With the band's table row (`measured_frame_cost`'s full-party row, read off PCSX-Redux's steps), a plain run on Mednafen's drive (`LEGAIA_BATTLE_CD_TIMING=mednafen`, the cast-sequence recorder `LEGAIA_DIAG_CAST_SEQ`) prices both close-ups `505` then `460` and both flashes a flat `460..462`: Theeder's flash runs `3` for four passes and then `2`, and Nighto's `2` throughout.

On a seeking drive, the side-band stage drops `-1` to `5` vsyncs past the module's arm 1 on Orb, Theeder, Nighto and Swordie, where retail drops it `-1` to `9` past ([the side-band token](../subsystems/cast-module/cast-voice.md#the-side-band-token)). Grade `capture`.

The default ladder seed plays the same with the census pricing and without it: part C reaches `35` of `35` milestones on its first attempt with no reload either way, and part B `140` of `140`. The `rand()` stream differs from the Caruban fight on, so the frames differ (the credits at `17598124` against `18041330`). Grade `capture`.

#### The end of Theeder's close-up

Retail's last close-up passes climb `488`, `499`, `505`, `506` and `531`, and the `531` holds step `3` for sixteen more passes, to `16` vsyncs before `0x35`. The census prices the same passes `476..489` on the console clock (`501..509` on PCSX-Redux's), and its last dear pass is the close-up's first. The linked counts agree there (`1574` and `1351` against retail's `1591` and `1350`), so the difference is work the census does not count. It has three parts. Grade `capture`.

| Part | Size | Evidence |
|---|---|---|
| The `summon.dat` read | about `1.9` hblanks a sector, at `2.5` sectors a vsync | The interpreter, which has no drive, is `13`, `15`, `19` and `14` hblanks short on passes while the drive streams the slot's sectors (`DriveStatus 5`), and `-7..+0` on passes with the drive paused or seeking (`2911`, `2912`, `2916`, `2922`). |
| One more vertical blank, on the last pass | eighteen hblanks | The word `530` is `37` over the interpreter's `493`, where the streaming passes before it are `13` to `19` over. Those are caught working on one vsync edge and waiting in `VSync` on the next; the `530` pass is caught working on two (`23840`, `23841`). The `19` hblanks of streaming carry it past the second edge. |
| The census's own price | about `10` hblanks | `476..480` against the interpreter's `486..493` on the same passes. |

The measurements come from a frame-stepped recording of those passes with RAM images (`captures/film-retail/_w76-s4d/mednafen-theeder-tail/`), each image seated in the interpreter (`battle-cost --frame-image --console-clock --mode irq --pad-exchange`).

A sector term alone would not change the step. It lifts the port's passes to about `495`, under the `512` threshold and short of the second edge. The port crosses both only with the census's ten hblanks added as well.

**Ruled out.**

- The port's price as the source of the opposite steps that the still comparison showed. The retail-compare child seats the capture's step (`LEGAIA_BATTLE_FRAME_STEP='3,51'` on Theeder, `'3,52'` on Nighto) with the party cost step off, and those seats are the `2` and `3` it reported. Grade `capture`.
- The `CdlPause` behind the slot's last sector. At vsync `23842` the `530` word is already written and the CPU waits in `VSync`, with the drive still reading (`DriveStatus 5`, command `6`) and the cast still in `0x33`; the pause appears in the next row, with the next pass drawing. That pass reads `454` against the interpreter's `451`, and the second slot's last pass `8` over, so neither the command nor its first response costs a visible wait. Grade `capture`.
- Mednafen as a source for the pause's completion time. `Command_Pause` (`src/psx/cdc.cpp`) writes the first response and returns the delay to the second as `1124584` cycles, plus `CurSector * 42596 / 4500` for the head's place on the disc, plus a random `0..100000` (`PSX_GetRandU32`), doubled at single speed. The source marks it as an approximation. The figure can move by up to `100000` cycles (`0.18` vsyncs) between two runs of one frame, and only a console can price it. Grade `docs`.

**Next step.** Fix the port's price for the end of the close-up. First compare the census's ten hblanks with the interpreter's parts of one of these passes (`battle-cost --frame-image --mode parts`). Then add `1.9` hblanks a sector while a `summon.dat` slot streams, and the blank those sectors reach. Check it on Theeder's flash and on Orb, Nighto and Swordie, whose openings must not change.

Answered questions: [settled battle / arts / level-up](re-settled-threads/battle.md), [settled rendering / camera](re-settled-threads/rendering-camera.md), [settled world map](re-settled-threads/world-map.md); falsified readings: [battle](re-do-not-re-walk.md#battle--arts--level-up), [rendering / camera](re-do-not-re-walk.md#rendering--camera).

## Audio / BGM

Answered questions: [settled audio](re-settled-threads/audio.md); falsified readings: [audio / sound driver](re-do-not-re-walk.md#audio--sound-driver).

### A slot-7 monster bank under a slot-8 bank

*Status:* open - grade `inference` (the slot bases and the load order)

Slot `7`'s base is `0x65010` and slot `8`'s `0x6C810`, `0x7800` bytes on, and the battle loader
streams slot `7`'s bank first (`FUN_800520F0`, states `0` and `2`). Twenty-nine `monster.snd`
banks hold more sample bytes than `0x7800`. In a mixed formation whose smaller id has one of
them, slot `8`'s bank would land over that tail, and the smaller id's later samples would play
the larger id's bytes. No library state holds such a formation, so no sound RAM shows it, and the
port plays both banks whole. Its sibling, a slot-`8` bank that reaches the reverb work area, is
[settled](re-settled-threads/audio.md#a-slot-8-monster-bank-that-runs-into-the-reverb-work-area).

*Closes it:* the sound RAM of a mixed formation whose smaller id has a bank over `0x7800` bytes
(a PCSX-Redux or Mednafen state of the fight), read against both banks' bytes.

## Title / boot / overlays

No open threads. Answered questions: [settled title / boot / overlays](re-settled-threads/title-boot-overlays.md); falsified readings: [title / boot / overlays](re-do-not-re-walk.md#title--boot--overlays), [no overlay function lives below `0x801CE818`](re-do-not-re-walk.md#no-overlay-function-lives-below-0x801ce818).

## Containers / data blobs

No open threads. Answered questions: [settled measurement + corpus](re-settled-threads/measurement-corpus.md), [settled animation](re-settled-threads/animation.md); falsified readings: [containers / placeholder slots](re-do-not-re-walk.md#containers--placeholder-slots).

## Measurement + tooling

One question is open. It concerns the save states used for measurement: a claim graded
`capture` depends on the save state it was measured on.

| Thread | Status | What is known | What would close it |
|---|---|---|---|
| Which save-state library entries still hold a patched executable? | open (narrowed) - audited and tagged; the rest need human play | A state made on a patched disc keeps that build's `SCUS_942.54` in RAM forever. `patch_taint_audit.py` tags each state's `resident_patch`; a run over the library finds every labelled tainted state tagged and no tagged state clean ([taint](../tooling/pcsx-redux-automation.md#patched-disc-taint)). Grade `capture`. | Re-shooting the [family table](../tooling/pcsx-redux-automation/patched-disc.md#resident-patch-families-in-the-save-state-library)'s states on an unpatched image closes it: `rikuroa_*`, `dolk2_market_noa`, `minigame_*_pcsx`, `cort_evolved_*`, `battle_gaza2_*` with `gaza2_pre_neo_star_slash`, and mednafen's `overworld_battle_bg_angle_*`. |

Answered questions: [settled measurement + corpus](re-settled-threads/measurement-corpus.md); falsified readings: [measurement readings](re-do-not-re-walk.md#measurement-readings).

## Adding a thread

A thread belongs here when:

1. There is something *specific* that would close it - a probe to run, a dump to read, a function to port. "Generally understand X better" cannot be closed and does not qualify.
2. The next step is non-obvious from the code or git log. If `grep` would surface it, no row needed.
3. The detail lives elsewhere (a docs page, a disassembly dump). The row links to the analysis and does not repeat it.

A row states three things plainly: the question, what is known with the grade of the evidence behind it, and the next step. A question without a next step does not belong here, and a measurement without a question belongs on the page of the subsystem it measures.

When the thread closes, move its answer to the matching area of [`re-settled-threads.md`](re-settled-threads.md) with an evidence grade, move any reading it disproved to [`re-do-not-re-walk.md`](re-do-not-re-walk.md) with its reasoning, and delete the row here. Do not leave a "closed here" note behind: this page lists only open questions.

## Related pages

- [`re-settled-threads.md`](re-settled-threads.md) - the answered questions, each with an evidence grade. Check here before opening a thread.
- [`re-do-not-re-walk.md`](re-do-not-re-walk.md) - the falsified hypotheses, with their reasoning.
- [`docs/tooling/port-catalog.md`](../tooling/port-catalog.md) - per-function dumped x documented x ported x ignored axes. `port-catalog.py --missing-ports` is the function-level companion to this page's question-level index.
- [`docs/reference/functions.md`](functions.md) - canonical function directory; the place to learn what a `FUN_<addr>` mentioned in a row does.
- [`scripts/ci/port-catalog-ignore.toml`](../../scripts/ci/port-catalog-ignore.toml) - addresses explicitly *not* worth investigating (statically-linked PsyQ infra). Disjoint from this page.
- [`docs/tooling/worklist-classification.md`](../tooling/worklist-classification.md) - classifies each `--missing-ports` row by whether it is a portable function entry at all. `INTERIOR`, `SHARED_TAIL`, `DUPLICATE` and `VA_ALIASED` rows are not work.
- [`docs/tooling/call-target-integrity.md`](../tooling/call-target-integrity.md) - why a decoded `jal` target is a property of the bytes, not the load base, and the one dump window whose targets are therefore untrustworthy.
- [`docs/subsystems/vm-inventory.md`](../subsystems/vm-inventory.md) - every VM-shaped subsystem with its op space, port status and whether anything live calls the port.
- [`docs/tooling/ghidra.md` § decompiler artifacts](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims) - the C-rendering artifacts that have each put a false claim into these docs.

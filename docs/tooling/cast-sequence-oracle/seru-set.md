# Cast-sequence oracle: the Seru set

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): how to read the Seru films with
and without the recording's frame steps and random words, and what their differences came from. An
*arm* is one numbered step of a cast module's state machine; a *pass* is one battle frame, which
lasts as many vsyncs as its frame step.

<a id="the-seru-set-on-three-seats"></a>

## Reading the set in three runs

Run the Seru films of [`film-sets/seru.txt`](../../../scripts/ci/film-sets/seru.txt) three times.
The run in which an arm's score rises shows the cause:

| Run | An arm that improves here differs by |
|---|---|
| plain | (the baseline) |
| `--retail-steps` | the frame's cost, which sets the frame step |
| `--retail-steps --rand-track` | the random words (Gizam's bubbles, Aluru's and Iota's ray fans, Ozma's arm 21) |
| none of them | the port's model or its drawing |

Rank the arms in the last row by the pairs they lose in their best run, and read their disassembly
first.

A part-for-part comparison is the quickest way into such an arm. `parts.csv` on both sides
(`--retail-parts` against `LEGAIA_DIAG_CAST_PARTS`) names the record whose position, angle trio or
level differs, and the arm's spawn call or handle block then shows which word retail reads.

### The step track

A pass must run its module on the frame's own step (`World::module_frame_step`). If the
recording's step is applied after the state-machine step that runs the module, the module and the
director read the previous frame's step on every step change. The track therefore hands each step
on as the step the next frame claims ([frame step of a track
line](camera.md#a-frames-step-belongs-to-its-own-pass)). Without this, Nova's arm 16 drifts one
tick per change and misses a pass.

Two related rules apply on the pass where one arm hands over to the next:

- The rest of that pass's camera drift is not applied again after the passing arm's cut, which
  retail builds from the drifted globals ([cast
  module](../../subsystems/cast-module/camera.md#the-rest-of-a-handing-over-pass)).
- Terra's whirl parts and its row's orbit step once a pass, not once a vsync.

With both, the arm-7 whirl heights match a `--retail-parts` recording part for part, and the
victim's live pair matches the recording's `body.csv` through arms `0xA` and `0xB`.

## Differences found in the Seru set

These were found in arms that scored low in all three runs, and the port includes the fixes.

### Camera

- **Display pair.** A shot that frames the victim's or the creature's display pair `+0x3C` /
  `+0x40` frames another point if the port reads the seat ([cast
  module](../../subsystems/cast-module/notes-summon-creatures.md#the-victims-display-pair)):
  Barra's arm `0xF`, Gizam's arm-9 cut.
- **Kemaro.** The victim under the tint pass's cursor-dim arm, and the shots on the arm-9 part's
  height (arm `0x12`).
- **Fixed amount a pass.** Some arm steps add a fixed amount each pass and do not scale with the
  frame step: Nova's arm-16 victim turn and camera yaw ([cast
  module](../../subsystems/cast-module/notes-directors.md#body-paced-directors)).
- **Ground shadow.** Its pitch / roll gate reads the battle body's `+0x44` / `+0x48`
  ([renderer](../../subsystems/renderer/battle-actor.md#the-ground-shadow)), so Kemaro's frozen
  victim casts none.
- **Shakes on TR y.** Each is a module word that the tick body steps once a battle frame, not once
  a vsync: Kemaro's arm-4 parity halfword, Puera's arms-14 / 15 alternation word and Juggernaut's
  epilogue shake word ([cast
  module](../../subsystems/cast-module/notes-summon-holds.md#the-tr-y-shakes-are-a-frames)).
  Kemaro's arm 4 drifts the pitch, not the yaw. With the three in, `camera.csv` matches retail's
  pitch and TR y pass for pass through those arms.

### Bodies and parts

- **Mushura's arm 12** depends on where the victim stands. Arm 6's pass steps the victim back a
  sixth of its body radius, and arm 7's pre-hit turns it down the lane before the reaction slides
  it. With both, the victim's position matches a retail RAM image frame for frame. What still
  differs comes from the chase itself: the targets it trades and the hits that move the row.
- **Kemaro's arms `0x12` and `0x13`** differed in the drawing. The spear that arm 9 spawns and
  arms 13..17 walk by handle moves with them, and arm 17's two discs, placed on retail's trio, lie
  under the band wash that covers them in retail ([cast
  module](../../subsystems/cast-module/notes-summon-creatures.md)).
- **Barra's arms 6..0xB and Gizam's arm 5** differed in values that the module itself stores.
  - Barra's sky is a scanline wash whose sample origin is moved every pass by two module words,
    and its arm 6 removes the ground only in the arc's second half ([cast
    module](../../subsystems/cast-module/notes-summon-creatures.md#barras-sky)).
  - Barra's arm-7 white pulses are a four-record cloud cycle stepped once a pass, so their timing
    follows the frame steps (the arm scores near `1.0` on retail's steps only).
  - Gizam's arm 4 hides its creature by its colour word as well as its flag, so it is not drawn at
    the caster through the phase-5 hole ([cast
    module](../../subsystems/cast-module/notes-seru.md#prot-0906-gizam)).
  - Theeder prints its own captions.
- **Zenoir's arm-7 rays** start at the creature's display trio, and Gizam's stager spawns move
  with them ([cast module](../../subsystems/cast-module/notes-summon-creatures.md)).
- **Single stores.** Theeder's creature colour, ring and packet view ([cast
  module](../../subsystems/cast-module/notes-seru.md#prot-0904-theeder)), the bank on Mushura's
  trail discs, the depth and the handle copies of Barra's dive parts, the display trio under
  Viguro's charge ball, and the tint arm that Nova's landing clears.

Aluru's kill verdict is taken on retail's word ([the rand stream](rand-stream.md)), which is a
value set by the harness.

### Random words

The words that a pass draws are the generator steps from the word the rand track sets to the
frame's last one, on either side. This separates an arm that draws other words from one that draws
the same words in another place. A `--watch 0x80009010` recording names each draw's caller (`ra`).

- **Horn's arm 4** draws retail's words one pass apart: the sparkle loop (stager arm 0, every
  third frame at step `4`) falls a pass later against the wisp loop than retail's. Arm 3, the
  drive poll, starts the wisp emitter. The recording holds that arm for two passes and the seek
  seat for one (`retail_live_wait` `6`). The seek time is the recording drive's, so the film set
  carries `LEGAIA_SEAT_DRIVE_SEEK=5` for this cast, set by the harness.
- **Horn's arm `0xB`** shows the roster panel that its heal raises ([battle
  HUD](../../subsystems/battle-hud/chrome.md#the-party-status-readout---and-it-has-no-gauge)), and
  Horn moves the party to its own positions for the cast.
- **Viguro's arms 10..14** keep the target plaque when the module writes the every-enemy code
  back, because retail's record keeps the lone survivor's name. Its arm 12 differed by two words a
  pass where the effect walker's mirror draws are made ahead of the pass ([effect
  VM](../../subsystems/effect-vm.md#engine-port)), as in Ozma's arms 18..25. With both, every pass
  of those arms draws retail's words in retail's order. Arm 12 still differs in the brightness of
  the bolts and the floor.
- **Nova's arm 16** draws `32` words a pass for the whirlwind rings' jitter
  ([cast module](../../subsystems/cast-module/notes-directors.md#body-paced-directors)).
- **Spoon's arm 8** spawns effect `0x14` every sixth pass, with `24` children of two leg words
  each (`0x801DFF6C` / `0x801DFFD4`). The walker draws one mirror word a child as it seeds them
  (`0x801E01D4`), `6, 3, 3, 6, 3, 3` over the six passes. The spawn is the calling part's stager
  call; run after the walker, it walks the master one pass late. With the walker's sweeps ported
  ([effect VM](../../subsystems/effect-vm.md#engine-port)), every arm-8 pass ends on retail's word
  on `--retail-steps --rand-track`. Arm 7 turns the heal's fans and columns to `0x800 - facing`,
  where Orb's arm 9 adds the facing ([cast
  module](../../subsystems/cast-module/notes-summon-creatures.md)).
- **Gilium's and Juggernaut's stager calls** place their records inside the calling part's step,
  not a battle frame later on the module's next tick.
- **Ozma's arm 21** draws retail's words with the walker's sweeps. What still differs is a drop in
  the frame step partway through the arm ([open
  threads](../../reference/open-rev-eng-threads.md#battle--rendering)).

Two arms depend on the recording: Juggernaut's arm 26 scores very differently against two retail
recordings of the same cast, because the ring phase is the recording's, and Terra's vortex differs
in phase, not shape. The other open differences are in the [open
threads](../../reference/open-rev-eng-threads.md#battle--rendering).

<a id="the-bands-pass-count"></a>

## Pass counts

Every pass draws at least one random word, so the two sides must run the same number of passes in
each arm for the random stream to stay aligned. The passes can be compared in a plain run: each
recording's `frame` column counts retail's battle frames, and the engine's `rand` column changes
once a pass (the frame driver's draw). The counts depend on four things:

- **The module read.** The invoke state `0x32` waits for the read of the cast's module, so its
  length depends on the module's: the nine short modules' recordings run `7` passes where the
  others run `8` ([state
  `0x32`](../../subsystems/battle-action/states-attack-magic.md#state-0x32---summon---invoke)).
- **The opening arms**, which have no row in the step table, cost the band's own frame (every
  recording runs them at step `1`).
- **Cost changes inside an arm.** The arm needs a table row wherever a recording's frames change
  step, not one typical step for the whole arm ([the arm step
  table](../../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)).
- **Overruns.** A frame that overruns its step (`+N` under `slow frames`) does not change the
  count. See [the frame span](../../subsystems/battle-stage-camera/frame-step.md#a-frames-span).

The port includes the first three. With them a plain film's stream stays on retail's words for as
long as the counts match: every state and arm of Gimard's `0x81` film ends on the recording's seed
word with only the cast-begin seat. A plain run scores within a few thousandths of the
`--retail-steps` run, the pass count accounts for the rest, and the cue score is `1.000` on the
whole set in both.

### Drive seek time

An extra invoke pass puts a short module's stream one word ahead, and a pass too few later in the
band puts it back. The same happens at the module's drive poll, where the recording's drive takes
`4` vsyncs on most casts and the film's seek seat gives `2` ([the drive seek
seat](clock-and-waits.md#the-drive-seek-seat)): one pass, one word.

The driver reads the right value off the recording (`settle_drive_seek`). It films on the default
`2`, reads the poll's live shift from the score, films once more on `2 - shift`, and keeps the new
value only if the shift moved. The value is cached beside the film under the recording's id
(`drive-seek.txt`). It settles at `4` on `0x87`..`0x8D`, `0x90` and `0x99`, `8` on `0x9A`, and `4`
on Vera's `0x83` once its seek is issued on the arm's exit ([the module's
voice](../../subsystems/cast-module/notes-seru.md#prot-0905-vera)).

### Pass and draw timing in single arms

- **Gizam's hole (arm 5)** is not a 256-vsync clock. The module's own record reduces its waits by
  the pass's step, and run off the record's calls the arm takes retail's count ([PROT
  0906](../../subsystems/cast-module/notes-seru.md#prot-0906-gizam)).
- **Vera's poll arm** runs `2` passes on retail. The engine runs `1` unless the seek is issued at
  the seek arm's exit, which is where retail's call is.
- **Ozma's arm 9** makes its eight ribbon calls and two rumble words behind its countdown gate
  (`bgtz` at `0x801F772C`), so the pass on which the countdown ends draws neither. A host that
  holds a pass on its first tick and completes it on its last has to keep this gate, or it draws a
  thirteenth ring there.
- **Ozma's arm 15** places its ring of `32` jittered columns on its passing pass, and retail draws
  their `96` words on that same frame (callers `0x800289FC`, `0x80028A80`, `0x80028AAC` on a
  `--watch` recording). The summon parts' words are therefore drawn after the part tick
  (`deal_summon_draw_rands`; a part that halts on a pass draws none on it). Drawn before it, parts
  placed by the tick would draw a frame late. With this the plain stream matches retail's words
  through arm 22.
- **Iota's arm** opens on a frame that overruns its vsync, so the cost rows can read it on the
  previous frame's entry ([the arm step
  table](../../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)). Read
  on its own, the arm opens on step `2` as retail's does. Barra's arm 3 opens on the same kind of
  frame. The full-party tower Iota film's arm 3 runs `65` step-`1` frames, which no single row
  describes.
- **Gimard's numeral.** The full-party Gimard film's numeral reads `170` where retail's reads
  `181`; on `--rand-track` it reads `181`. The roll itself is right, and the numeral depends on
  the number of passes before it.

- **Magic-level banner.** The Done band of every Seru film whose cast levels its spell shows the
  banner. Its record glides down from above the top edge over sixteen frames, as every spawner
  element does ([battle
  HUD](../../subsystems/battle-hud/banners.md#the-full-width-message-banner)).

## Exit camera of the summon band

The band's last states (`0x37`, `0x38`, `0x50`) use the summon return's camera ([summon-band
camera](../../subsystems/cast-module/camera.md#summon-band-camera)). `0x37` arms case 6, `0x38`
walks it and `0x50` arms it again. Cases 6, 7 and 8 arm the builder again on every pass, and the
walker adds `ceil(gap / 12) * step` (`Glide::chase`). Where the two sides run the same frame
steps, the engine's camera matches retail's to the unit.

- **Starting pose.** `0x37` starts from the done arm's pose. Aluru, Theeder and Viguro end on an
  arm that frames the caster through case 8 and returns done on the same pass, and retail's walker
  steps that tween before `0x37`'s case 6 rebuilds from it on the next pass. Dropping the module's
  shot on the state change before stepping it loses that step. On Aluru's recording the pitch
  opens at `108` on `0x37`'s first frame and eases to `0` (`81`, `54`, `39`, `27`, ..) while TR z
  holds `4915` three more frames.
- **Exit depth.** `0x37` stores the exit depth `0x800` after its own case-6 call, so that pass
  still frames on the route depth (Aluru's TR z endpoint holds `4915` through `0x38`), and `0x38`
  calls no framing case at all. Either one read differently frames the exit a state early.
- **Mushura's yaw** is its arm-13 shot's, framed on the creature's position at the end of its
  chase.
- **Frame step.** On Jedo's `0x9D`, Gilium's `0x95` and `0x9F`, retail's pass that leaves `0x36`
  overruns its step-`1` frame to two vsyncs (`frame` counter `2527` over vsyncs `3789..3790` on
  `0x9D`). `0x37` then runs one step-`2` pass and walks case 6's fresh tween two vsyncs at once,
  where the port runs that pass at step `1` and walks one. The `1.4x` first `0x38` pass is the
  second pass's re-arm from the walked pose. The overrun is that pass's cost, which the band's
  tail keeps on its measured table
  ([`push_frame_cost`](../../subsystems/battle-stage-camera/frame-step.md#a-frames-span)).

<a id="where-a-plain-film-leaves-retails-words"></a>

## First difference from retail's random words


The engine's `meta.csv` holds the stream's word on each tick and the recording's on each vsync.
The first pass whose word differs from retail's shows where to look, and the generator distance
from the last shared word to each side's next words gives the number of draws the two frames made.
A `--watch 0x80009010` recording of the same cast names each draw's `ra`.

The plain films differ at pool spawns that a tick body makes, at a selector stored after the
installer, and at draws due on a pass that the film makes late or not at all ([the draws a
recording names](../../subsystems/cast-module/damage-draws.md#the-draws-a-recording-names)).
Iota's stager caller lives until late in arm 9, as retail's does, and the arm cost rows read a
stale first row at any step, not only at step `1`.

The engine's `meta.csv` carries the stream's word each tick, the recording's each vsync, so
the first pass whose word is not retail's is a place to look, and the LCG distance of each
side's next words from the last shared one says how many draws the two frames made. A
`--watch 0x80009010` recording of the same cast names each draw's `ra`. Read that way, the
plain films part at pool spawns a tick body makes, at a selector stored behind the installer,
and at draws due on a pass the film makes late or not at all
([the draws a recording names](../../subsystems/cast-module/damage-draws.md#the-draws-a-recording-names)).
Iota's stager caller lives to late in arm 9, as retail's does, and the arm cost rows read a
stale first row at any step, not only at step `1`.

Other places differ from retail on a pass. Each was read off a film's frames and settled in the
module's disassembly ([cast module](../../subsystems/cast-module/notes-seru.md#prot-0905-vera)):

- director fades that take a step on their spawn pass: Vera's rise and cut flashes, Gizam's and
  Juggernaut's stager flashes;
- a director's camera nudge in the rest of a handing-over pass;
- Vera's arm-10 rise;
- Swordie's and Theeder's readout flag, kept down past the fold ([battle
  HUD](../../subsystems/battle-hud/action-phase.md#action-phase-records)). The row readouts open
  two passes after the flag: the readout pass answers the flag at the start of the next pass, and
  its records glide from the pass after;
- Zenoir's caption, cleared on the slam;
- two camera arms: Juggernaut's exit band leaves the body's yaw ladder, and Mushura's arm `0xD`
  arms again on the camera's own focus, not on the creature ([cast
  module](../../subsystems/cast-module/notes-summon-creatures.md)).

Swordie's arm-10 blades are on time: a `--retail-parts` recording beside `LEGAIA_DIAG_CAST_PARTS`
places every blade at retail's point on the same pass, relative to each hit, with the same level
walk.

### Open differences

- Viguro's first sparks appear a frame after retail's (the creature takes its selector on the
  stager call's frame, as retail's does, but the engine's frame grid around the call is a vsync
  off the recording's).
- The port walks a pool effect on the spawn's own frame, where retail first walks it on the frame
  after. Ozma's arm 11 draws its `30` stager words and the effect's `64` seeding words on one tick
  where retail draws them a frame apart, and Meta's arm-7 mirror words come a frame early.
- Gimard's arm-12 case-8 ease takes five sixths of its TR z gap on its first pass where retail
  takes a third.
- Kemaro's arm 4 drifts part of a pass past retail's last.
- Theeder's first sweep fan.

## Evil Seru Magic

Cort's Evil Seru Magic (`0xAD`, PROT 0966) records from `chitei2_cort_pre_mystic_circle` with the
queued action rewritten (`--spell 0xAD --caster 3 --target 8`); the cast runs `4713` vsyncs, so
the recorder's frame cap goes up with it (`LEGAIA_MAX_SHOTS=2600`).

The recording's HP columns drop on three frames (vsyncs `865`, `1437` and `4218`: arm 11's last
frame, arm 14's first and arm 26's pass) and its `rates.csv` walks the party's knockdown through
arm 27 at rate `2`. The port runs the stager's calls from its placed records, inside the calling
part's frame as retail's `jal` does, and arm 27's rate store as the disassembly writes it ([cast
module](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)).

The cast has a row in the capture band's step table (`CAPTURE_ARM_STEPS`,
`CAPTURE_ARM_COST_TAILS`), and with it every arm of the band runs retail's pass count. The
recording runs every arm to the sweeps' end at the highest step, except arm 24, whose cost changes
class three times as its parts gather. Arm 28 draws the party alone.

### Sweeps and get-ups

Each sweep's hit draws the damage path's rolls for each target (`0x801DD508`, `0x801DD510`,
`0x801DD594`). The evade roll at `0x801DD640` is drawn only for a target whose defence term passes
its test. The effect pool's child spawns follow (`0x801E01D4`, one word a child).

In the arm after a sweep (13, 15, 28) the recording draws three such children, two on one frame
and one nine frames on. The members' get-ups (`+0x1F2`, clip `5`: `28` keyframes, effect records
gated on frames `25` and `29`) end a pass ahead of their natural end: retail's node cursor reads
`400`, `416` and then `0` on the next clip. The walk never reads the frame that the second record
waits for, and no fourth child spawns.

The cut comes from arms 12..15. Each opens on a walk that stages idle with the `+0x1DC` bump on a
seat whose cursor has reached `frames - 2`, and the same pass's anim tick advances once more and
cuts ([PROT
0966](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)). The anim
tick's own natural end is exact, and the second sweep's get-ups end on it. A watch on the seats'
`+0x1DA` / `+0x1DC` names the stores (`0x801F765C`, `0x801F7674`) and the cut (`0x80047A40`) on
one pass.

A row's `rand` column is sampled per vsync, so a burst inside a frame eight vsyncs long can read
as two rows (`82` and `3` for one frame's `85`).

### Juggernaut and the row

From arm 10 the recording's frames show Juggernaut (seat 7), and the arms from 11 on frame the
creature, driven through its clip, rate and walk stores. Arms 12..15 slide it, arm 19 paces its
walk by the frame delta, and arm 21 puts the caster on `z = 0x400`.

A recording with `LEGAIA_RAM_AT` dumps on arms 10, 12, 14, 19, 22 and 26 gives positions that the
frames cannot show:

- the row stands at a sixth of the formation column, not a third, and its radius is the halved
  `320` that the separation pass reads;
- arm 18 moves the row to `z = -1024` in front of Juggernaut;
- arm 27 frames the caster after it is put back, so arm 28's shot centres `z = 944`.

Arm 26's pass spawns three fades: a white flash, a held blue grade kept in the part pool until arm
27 clears it, and the delayed white-in, so arm 27 opens white.

### Cursor, mesh and shadow

The creature's cursor moves `32` sixteenths a pass at rate `8` on step `4`, on both sides. On the
recording's vsyncs it moves `32` every five to seven, because the pass itself runs slow. Keyed by
action state, arm and pass, `creature.csv`'s clip, staged byte, cursor, position and facing agree
on every pass of arms 11..28 of `s99` and of `chitei2_cort_pre_mystic_circle__AD`; a pose read one
or two keyframes either side lowers `s99` by five points or more.

Two drawing faults caused the loss in arms 11..24: the table renderer's clip ([what a raised
`+0x42` draws](../../subsystems/renderer/mesh-leaf.md#port)) and, on arms 11..13, the shrunk row's
ground shadow drawn at its full radius. With both fixed the film reads `exact` `.9998`. Grade
`disassembly` + `capture`.

The party is this cast's row, and arms 11 to 17 had three more faults:

- the members' halved node radius, which the draw plan read as a party seat's fixed `640`;
- the step that the get-up's cut owes (`+0x0E`, halved by arm 0, times the cut's frame over the
  clip's count), without which the row was off retail's from arm 13 on;
- Juggernaut's rest mesh on arm 11's first frame, before his first node tick.

A backdrop wall's texels still differ on a few passes of arms 4 and 10, cause unknown. Grade
`disassembly` + `capture`.

### Shield sphere in arm 22

The sphere in arm 22 does not belong to the cast. The state holds Cort's [Mystic
Shield](../../subsystems/cast-module/camera.md#the-mystic-shield-effect) from an earlier turn, and
the actor pass copies the seat's render scale onto it every frame. Arm 21 halves the caster, so
retail's sphere is at half size through arm 27. In a `--retail-parts` recording it is the only
part whose words change across arms 21 and 22: kind `4` from arm 22's first pass at scale `0x800`.

The shield page's scroller does not hold the page's last rows. Its period is `2` (`+0xC4`) and the
step `3` or `4`, so it fires every pass whatever its countdown `+0xC6` holds, and setting the
state's countdown on the replay's scroller changes no pair.

### Phase byte and first frames

Retail's `ctx[+0x279]` still holds the previous cast's phase on the cast begin (`0x28` under phase
`5` here), where the replay reads `0`. The cast-begin seat therefore keys the phase only inside
the module bands (`0x35`, `0x36`, `0x70`). The stream then matches retail's word for word from arm
15 to the end. One pass too few of `0x6E`'s poll keeps it one draw behind until arm 14's evade
roll.

Arm 3's first frame already holds arm 2's red flash one step in, because the tick body's fades
take the spawning frame's step ([a fade takes its spawning frame's
step](../../subsystems/cast-module/port.md#a-fade-takes-its-spawning-frames-step)).

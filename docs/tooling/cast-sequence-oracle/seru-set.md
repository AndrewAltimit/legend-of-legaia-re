# Cast-sequence oracle: the Seru set's rand seats

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the Seru set on three seats and Evil Seru Magic.

## The Seru set on three seats

Run three ways, plain, `--retail-steps` and `--retail-steps --rand-track`, the Seru films of
[`film-sets/seru.txt`](../../../scripts/ci/film-sets/seru.txt) split their residue. An arm
the step track lifts is the frame's cost; one the rand track lifts is the deal (Gizam's
bubbles, Aluru's and Iota's ray fans, Ozma's arm 21); an arm that reads low on all three
seats is the model's or the draw's. Ranked by the pairs it loses on its best seat, the held
arms are the place to read the disassembly. The camera classes found there are each a few
lines of the director:

- a shot that frames the victim's or the creature's display pair `+0x3C` / `+0x40` where a
  read of the seat frames another point
  ([cast module](../../subsystems/cast-module/notes-summon-creatures.md#the-victims-display-pair)):
  Barra's arm `0xF`, Gizam's arm-9 cut;
- Kemaro's victim under the tint pass's cursor-dim arm, and its shots on the arm-9 part's
  height (arm `0x12`);
- an arm step that is a fixed amount a **pass**, not a frame product: Nova's arm-16 victim
  turn and camera yaw
  ([cast module](../../subsystems/cast-module/notes-directors.md#body-paced-directors));
- the ground shadow's pitch / roll gate, which reads the battle body's `+0x44` / `+0x48`
  ([renderer](../../subsystems/renderer/battle-actor.md#the-ground-shadow)): Kemaro's frozen
  victim casts none.

The step track has a trap of its own: a pass that applies the recording's step after the SM
step that runs the module has the module pass and the director read, on every step change,
the step the last frame ran. The track hands each step on as the step the next frame claims
([a frame's step belongs to its own pass](camera.md#a-frames-step-belongs-to-its-own-pass)),
so the module reads the frame's own step (`World::module_frame_step`); without it Nova's arm
16 drifts a tick a change and misses a pass. The rest of a handing-over pass's camera drift
is not re-applied after the passing arm's cut, which retail builds from the drifted globals
([cast module](../../subsystems/cast-module/camera.md#the-rest-of-a-handing-over-pass)), and
Terra's whirl parts and its row's orbit step once a pass, not a vsync at a time. With both,
the arm-7 whirl heights match a `--retail-parts` recording part for part and the victim's
live pair matches the recording's `body.csv` through arms `0xA` and `0xB`.

Classes of residue read off held arms and carried in the port:

- **Mushura's arm 12** is held by its victim's stand, not by the chase or the reaction clip:
  arm 6's pass steps the victim back a sixth of its body radius, and arm 7's pre-hit turns it
  down the lane before the reaction slides it. With both, the victim stands where a retail
  RAM image holds it, frame for frame; what the chase does from there (the targets it trades,
  the hits that knock the row about) is the chase's own residue.
- **Kemaro's arms `0x12` and `0x13`** are held by the draw: the spear arm 9 seats and arms
  13..17 walk by handle moves with them, and arm 17's two discs, seated on retail's trio, lie
  under the band wash that covers them in retail
  ([cast module](../../subsystems/cast-module/notes-summon-creatures.md)).
- **Barra's arms 6..0xB and Gizam's arm 5** are the module's own stores. Barra's sky is a
  scanline wash whose sample origin two module words slide every pass, and its arm 6 takes
  the ground away only from the arc's second half
  ([cast module](../../subsystems/cast-module/notes-summon-creatures.md#barras-sky)); Gizam's
  arm 4 hides its creature by its colour word as well as its flag, so it does not stand at the
  caster through the phase-5 hole
  ([cast module](../../subsystems/cast-module/notes-seru.md#prot-0906-gizam)); Theeder prints
  its own captions. Barra's arm-7 white pulses are a four-record cloud cycle stepped once a
  pass, so where they fall is the frame cadence (the arm reads near `1.0` on retail's steps
  only).
- **The camera's TR y shakes** are each a module word the tick body steps once a battle
  frame: Kemaro's arm-4 parity halfword, Puera's arms-14 / 15 alternation word and
  Juggernaut's epilogue shake word, none stepped on every vsync of the pass
  ([cast module](../../subsystems/cast-module/notes-summon-holds.md#the-tr-y-shakes-are-a-frames)).
  Kemaro's arm 4 drifts the pitch, not the yaw. With the three in, `camera.csv` holds
  retail's pitch and TR y pass for pass through those arms.
- **Aluru's kill verdict** is taken on retail's word ([the rand stream](rand-stream.md)), a
  harness seat.

What holds on every seat after those is read against the recordings' seed words. The words a
pass draws are the LCG steps from the word the rand track seats to the frame's last one, on
either side, so an arm that draws other words parts from one that draws the same words in
another place; a `--watch 0x80009010` recording names each draw's caller (`ra`).

- **Horn's arm 4** draws retail's words a pass apart: the sparkle loop (stager arm 0, every
  third frame at step `4`) falls a pass later against the wisp loop than retail's. The wisp
  emitter is seated by arm 3, the drive poll, which the recording holds two passes and the
  seek seat one (`retail_live_wait` `6`). The seek is the recording drive's, so the film set
  carries `LEGAIA_SEAT_DRIVE_SEEK=5` for this cast. A harness seat.
- **Horn's arm `0xB`** shows the roster panel its heal raises
  ([battle HUD](../../subsystems/battle-hud/chrome.md#the-party-status-readout---and-it-has-no-gauge)),
  and Horn re-seats the party for its cast.
- **Viguro's arms 10..14** keep the target plaque when the module writes the every-enemy code
  back: retail's record keeps the lone survivor's name. Its arm 12 parts by two words a pass
  where the effect walker's mirror draws are made ahead of the pass
  ([effect VM](../../subsystems/effect-vm.md#engine-port)), as in Ozma's arms 18..25. With
  both, every pass of those arms draws retail's words in retail's order; what is left in arm
  12 is the bolts' and the floor's brightness.
- **Nova's arm 16** draws `32` words a pass for the whirlwind rings' jitter
  ([cast module](../../subsystems/cast-module/notes-directors.md#body-paced-directors)).
- **Spoon's arm 8** spawns effect `0x14` every sixth pass, `24` children with two leg words
  each (`0x801DFF6C` / `0x801DFFD4`), and the walker draws one mirror word a child as it seeds
  them (`0x801E01D4`), `6, 3, 3, 6, 3, 3` over the six passes. The spawn is the calling part's
  stager call; run behind the walker, it walks the master a pass late. The engine takes the
  walker's sweeps ([effect VM](../../subsystems/effect-vm.md#engine-port)), and on
  `--retail-steps --rand-track` every arm-8 pass ends on retail's word. Spoon's heal turns
  against the creature's facing: arm 7 turns its fans and columns to `0x800 - facing`, where
  Orb's arm 9 adds the facing
  ([cast module](../../subsystems/cast-module/notes-summon-creatures.md)).
- **Zenoir's arm-7 rays** stand on the creature's display trio, and Gizam's stager spawns with
  them ([cast module](../../subsystems/cast-module/notes-summon-creatures.md)).
- **Gilium's and Juggernaut's stager calls** seat their records inside the calling part's
  step, not a battle frame later on the module's next tick.
- **Ozma's arm 21** draws retail's words with the walker's sweeps; its residue is the step's
  fall partway through the arm
  ([open threads](../../reference/open-rev-eng-threads.md#battle--rendering)).

Juggernaut's arm 26 reads very differently against two retail recordings of the same cast,
so its ring phase is the recording's, and Terra's vortex parts on phase rather than shape.
The rest is listed in the
[open threads](../../reference/open-rev-eng-threads.md#battle--rendering).

A part-for-part read is the quick one for a held arm: `parts.csv` on both sides
(`--retail-parts` against `LEGAIA_DIAG_CAST_PARTS`) names the record whose position, angle
trio or level differs before any disassembly is open, and the arm's spawn call or handle
block then says which word retail reads. Read that way on retail's steps, the low arms were
each a store or a seat on the wrong word: Theeder's creature colour, ring and packet view
([cast module](../../subsystems/cast-module/notes-seru.md#prot-0904-theeder)), the bank on
Mushura's trail discs, the depth and the handle copies of Barra's dive parts, the display
trio under Viguro's charge ball and the tint arm Nova's landing clears.

<a id="the-bands-pass-count"></a>

### The band's pass count

Each recording's `frame` column counts retail's battle frames arm by arm, and the engine's
`rand` column changes once a pass (the frame driver's draw), so the two sides' passes compare
without a seat. They part at four kinds of place:

- the invoke state `0x32` waits on the read of the cast's module; its hold reads the module's
  length, so the nine short modules' recordings run `7` passes where the others run `8`
  ([state `0x32`](../../subsystems/battle-action/states-attack-magic.md#state-0x32---summon---invoke));
- the band's opening arms, which no table row prices, cost the band's own frame (every
  recording runs them at step `1`);
- an arm whose frames change cost partway needs a table row wherever a recording's frames
  change rung, not one modal step
  ([the arm step table](../../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is));
- a frame that overruns its step (`+N` under `slow frames`) is the
  [frame span](../../subsystems/battle-stage-camera/frame-step.md#a-frames-span)'s and moves
  no count.

The port carries the first three. A pass count is a draw count, so with them the plain film's
stream stays on retail's words for as long as the counts hold: every state and arm of
Gimard's `0x81` film ends on the recording's seed word with no seat but the cast begin's. One
draw count is a call, not a pass: Ozma's arm 9 makes its eight ribbon calls and two rumble
words behind its countdown gate (`bgtz` at `0x801F772C`), so the pass that spends the word
draws neither, and a host that holds a pass on its first tick and passes it on its last deals
a thirteenth ring there unless it keeps the gate. The plain seat reads within a few
thousandths of the step seat; what parts them is the pass count, and the cue score holds
`1.000` on the whole set on both seats.

An extra invoke pass stands a short module's stream one word on, which a pass run short later
in the band takes back. The same holds at the module's drive poll, where the recording's drive
takes `4` vsyncs on most casts and the film's seek seat gives `2`
([the drive seek seat](clock-and-waits.md#the-drive-seek-seat)): one pass, one word. The
driver reads that seat off the recording (`settle_drive_seek`): it films on the default `2`,
reads the poll's live shift from the score, re-films once on `2 - shift` and keeps the seat
only if the shift moved, cached beside the film under the recording's id (`drive-seek.txt`).
It settles `4` on `0x87`..`0x8D`, `0x90` and `0x99`, `8` on `0x9A`, and `4` on Vera's `0x83`
once its seek leaves on the arm's exit
([the module's voice](../../subsystems/cast-module/notes-seru.md#prot-0905-vera)). Harness
seats.

Three more places part the stream, each a pass or a deal a frame off:

- Gizam's hole (arm 5) is not a 256-vsync clock: the module's own record drains its waits by
  the pass's step. Run off the record's calls the arm runs retail's count
  ([PROT 0906](../../subsystems/cast-module/notes-seru.md#prot-0906-gizam)).
- Vera's poll arm runs `2` passes on retail, `1` unless the seek is issued at the seek arm's
  way out, which is where its call sits.
- Ozma's arm 15 seats its ring of `32` jittered columns on its passing pass and retail draws
  their `96` words on that same frame (callers `0x800289FC`, `0x80028A80`, `0x80028AAC` on a
  `--watch` recording). Dealt before the part tick, a frame's words would leave parts seated
  by the tick drawing a frame late, so the summon parts' words are dealt behind the part tick
  (`deal_summon_draw_rands`; a part that halts on a pass draws none on it), and the plain
  stream holds retail's words through arm 22.

The arm table's first-row trap shows on Iota's film: its arm's first frame overruns its vsync,
so the cost rows can read it on the frame before's entry
([the arm step table](../../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is));
read on its own, the arm opens on step `2` as retail's does. Barra's arm 3 opens on the same
kind of frame. The full-party tower Iota film's arm 3 runs `65` step-`1` frames, which no lone
row reads.

The Done band of every Seru film whose cast levels its spell carries the magic-level banner.
Its record glides down from above the top edge over sixteen frames as every spawner element
does ([battle HUD](../../subsystems/battle-hud/banners.md#the-full-width-message-banner)).

The full-party Gimard film's numeral reads `170` where retail's reads `181`; on `--rand-track`
it reads `181`. The roll draws retail's words once each pass is seated on them, so the
numeral follows the pass count ahead of it, not the roll.

The band's last states (`0x37`, `0x38`, `0x50`) are held by the summon return's camera. On
Aluru's recording the pitch opens at `108` on `0x37`'s first frame and eases to `0` (`81`,
`54`, `39`, `27`, ..) while TR z holds `4915` three more frames. The pose `0x37` arms from is
the done arm's: Aluru, Theeder and Viguro end on an arm that frames the caster through case 8
and returns done on the same pass, and retail's walker steps that tween before `0x37`'s case 6
rebuilds from it on the next pass
([summon-band camera](../../subsystems/cast-module/camera.md#summon-band-camera)); dropping
the module's shot on the state change before stepping it loses that step. The band's exit is
easy to frame a state early twice over: `0x37` stores the exit depth `0x800` behind its own
case-6 call, so that pass still frames on the route depth (Aluru's TR z endpoint holds `4915`
through `0x38`), and `0x38` calls no framing case at all. The walk law is retail's: cases 6, 7
and 8 re-arm the builder every pass and the walker adds `ceil(gap / 12) * step`
(`Glide::chase`). Mushura's yaw is its arm-13 shot's, framed on where its chase left the
creature.

<a id="where-a-plain-film-leaves-retails-words"></a>

### First difference from retail's random words

The engine's `meta.csv` carries the stream's word each tick, the recording's each vsync, so
the first pass whose word is not retail's is a place to look, and the LCG distance of each
side's next words from the last shared one says how many draws the two frames made. A
`--watch 0x80009010` recording of the same cast names each draw's `ra`. Read that way, the
plain films part at pool spawns a tick body makes, at a selector stored behind the installer,
and at draws due on a pass the film makes late or not at all
([the draws a recording names](../../subsystems/cast-module/damage-draws.md#the-draws-a-recording-names)).
Iota's stager caller lives to late in arm 9, as retail's does, and the arm cost rows read a
stale first row at any step, not only at step `1`.

Six more places part from retail on a pass, each read off a film's frames and settled in the
module's disassembly ([cast module](../../subsystems/cast-module/notes-seru.md#prot-0905-vera)):
director fades that take a step on their spawn pass (Vera's rise and cut flashes, Gizam's and
Juggernaut's stager flashes), a director's camera nudge in the rest of a handing-over pass,
Vera's arm-10 rise, Swordie's and Theeder's readout flag kept down past the fold
([battle HUD](../../subsystems/battle-hud/action-phase.md#action-phase-records)), and Zenoir's caption
cleared on the slam. The row readouts open two passes after the flag: the readout pass answers
the flag at the next pass's head and its records glide from the pass after. Two camera arms
frame a point that is easy to misread: Juggernaut's exit band leaves the body's yaw ladder,
and Mushura's arm `0xD` re-arms on the camera's own focus, not on the creature
([cast module](../../subsystems/cast-module/notes-summon-creatures.md)).

Swordie's arm-10 blades are not late: a `--retail-parts` recording beside
`LEGAIA_DIAG_CAST_PARTS` seats every blade at retail's point on the pass retail does, relative
to each hit, with the same level walk.

Open:

- Viguro's first sparks land a frame after retail's (the creature takes its selector on the
  stager call's frame, as retail's does, but the engine's frame grid around the call sits a
  vsync off the recording's).
- A pool effect retail first walks on the frame after its spawn, the port walks on the spawn's
  own frame (Ozma's arm 11 draws its `30` stager words and the effect's `64` seeding words on
  one tick where retail draws them a frame apart; Meta's arm-7 mirror words land a frame
  early).
- Gimard's arm-12 case-8 ease takes five sixths of its TR z gap on its first pass where retail
  takes a third, Kemaro's arm 4 drifts a part pass past retail's last, and Theeder's first
  sweep fan.

The summon band's exit camera (`0x37` arms case 6, `0x38` walks it, `0x50` re-arms) reads
retail's to the unit wherever the two sides run the same frame step through it. Where it
parts, it parts on the step, not the law: on Jedo's `0x9D`, Gilium's `0x95` and `0x9F`
retail's pass that leaves `0x36` overruns its step-`1` frame to two vsyncs (`frame` counter
`2527` over vsyncs `3789..3790` on `0x9D`), so `0x37` runs one step-`2` pass and walks case
6's fresh tween two vsyncs at once, where the port runs that pass at step `1` and walks one.
The `1.4x` first `0x38` pass is the second pass's re-arm off the walked pose. The overrun is
the handing pass's cost, which the band's tail keeps on its measured table
([`push_frame_cost`](../../subsystems/battle-stage-camera/frame-step.md#a-frames-span)).

## Evil Seru Magic

Cort's Evil Seru Magic (`0xAD`, PROT 0966) records from `chitei2_cort_pre_mystic_circle` with
the queued action rewritten (`--spell 0xAD --caster 3 --target 8`); the cast runs `4713`
vsyncs, so the recorder's frame cap goes up with it (`LEGAIA_MAX_SHOTS=2600`). The recording's
HP columns drop on three frames (vsyncs `865`, `1437` and `4218`: arm 11's last frame, arm
14's first and arm 26's pass) and its `rates.csv` walks the party's knockdown through arm 27
at rate `2`. The port runs the stager's calls off its seated records, inside the calling
part's frame as retail's `jal` does, and arm 27's rate store as the disassembly writes it
([cast module](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)).

The cast has a row in the capture band's step table: its recording clamps every arm to the
sweeps' end but arm 24, whose cost changes class three times as its parts gather, and arm 28
draws the party alone (`CAPTURE_ARM_STEPS`, `CAPTURE_ARM_COST_TAILS`). With the row every arm
of the band runs retail's pass count.

Each sweep's hit draws the damage path's rolls a target (`0x801DD508`, `0x801DD510`,
`0x801DD594`) and the evade roll at `0x801DD640` only for a target whose defence term passes
its test, then the effect pool's child spawns (`0x801E01D4`, one word a child). In the arm
behind a sweep (13, 15, 28) the recording draws three such children, two on one frame and one
nine frames on. The members' get-ups (`+0x1F2`, clip `5`: `28` keyframes, effect records gated
on frames `25` and `29`) end a pass ahead of their natural end: retail's node cursor reads
`400`, `416` and then `0` on the next clip, so the walk never reads the frame the second record
waits for, and no fourth child spawns. The anim tick is not the cause: its natural end is
exact, and the second sweep's get-ups end on it. Arms 12..15 cut the get-ups: each opens on a
walk that stages idle with the `+0x1DC` bump on a seat whose cursor has reached `frames - 2`,
and the same pass's anim tick advances once more and cuts
([PROT 0966](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)).
A watch on the seats' `+0x1DA` / `+0x1DC` names the stores (`0x801F765C`, `0x801F7674`) and
the cut (`0x80047A40`) on one pass. A row's `rand` column is sampled per vsync, so a burst
inside a frame eight vsyncs long can read as two rows (`82` and `3` for one frame's `85`).

From arm 10 the recording's frames hold Juggernaut, seat 7, and the arms from 11 on frame the
creature, driven through its clip, rate and walk stores, with the arms 12..15 slide, arm 19's
walk paced by the frame delta and the caster on arm 21's `z = 0x400`. A recording with
`LEGAIA_RAM_AT` dumps on arms 10, 12, 14, 19, 22 and 26 reads the seats the frames cannot: the
row stands at a sixth of the formation column, not a third; arm 18 moves it to `z = -1024` in
front of Juggernaut; its radius is the halved `320` the separation pass reads; and arm 27
frames the caster after it is put back, so arm 28's shot centres `z = 944`. Arm 26's pass
spawns three fades: a white flash, a held blue grade parked in the part pool until arm 27's
flush, and the delayed white-in, so arm 27 opens white.

The creature's cursor moves `32` sixteenths a pass at rate `8` on step `4`, on retail and
on the port alike. On the recording's vsyncs it reads `32` every five to seven, which is the
pass running slow, not another cadence: keyed by action state, arm and pass, `creature.csv`'s
clip, staged byte, cursor, position and facing agree on every pass of arms 11..28 of `s99`
and of `chitei2_cort_pre_mystic_circle__AD`, and a pose read one or two keyframes either side
drops `s99` by five points or more. What arms 11..24 lost was the table renderer's
clip ([what a raised `+0x42` draws](../../subsystems/renderer/mesh-leaf.md#port)) and, on
arms 11..13, the shrunk row's ground shadow drawn at its full radius; the film reads
`exact` `.9998`. Grade `disassembly` + `capture`.

Evil Seru Magic's row is the party's, and its arms 11 to 17 lost three things of their own:
the members' halved node radius, which the draw plan read as a party seat's fixed `640`; the
step the get-up's cut owes (`+0x0E`, halved by arm 0, times the cut's frame over the clip's
count), without which the row stood off retail's from arm 13 on; and Juggernaut's rest
mesh on arm 11's first frame, before his first node tick. What is left
is a backdrop wall's texels on a few passes of arms 4 and 10, cause unknown. Grade `disassembly` + `capture`.

Arm 22's sphere is not the cast's. The state holds Cort's
[Mystic Shield](../../subsystems/cast-module/camera.md#the-mystic-shield-effect) from an
earlier turn, and the actor pass copies the seat's render scale onto it every frame; arm 21
halves the caster, so retail's sphere stands at half size through arm 27. A `--retail-parts`
recording names it: the only part whose words move across arms 21 and 22 is the sphere, kind
`4` from arm 22's first pass at scale `0x800`.

Retail's `ctx[+0x279]` still reads the previous cast's phase on the cast begin (`0x28` under
phase `5` here), where the replay reads `0`, so the cast-begin seat keys the phase only inside
the module bands (`0x35`, `0x36`, `0x70`); the stream then holds retail's word for word from
arm 15 to the end, and one pass of `0x6E`'s poll short it runs a draw behind until arm 14's
evade roll.

Arm 3's first frame already holds arm 2's red flash one step in: the tick body's fades take the spawning frame's step
([a fade takes its spawning frame's step](../../subsystems/cast-module/port.md#a-fade-takes-its-spawning-frames-step)).
The shield page's scroller does not hold the page's last rows: its period is `2` (`+0xC4`) and
the step `3` or `4`, so it fires every pass whatever its countdown `+0xC6` holds, and seating
the state's countdown on the replay's scroller moves no pair.

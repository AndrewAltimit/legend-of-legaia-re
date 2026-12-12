# Cast-sequence oracle: the Seru set's rand seats

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the Seru set on three seats and Evil Seru Magic.

## The Seru set on three seats

Run three ways, plain, `--retail-steps` and `--retail-steps --rand-track`, the 29 Seru
films of [`film-sets/seru.txt`](../../../scripts/ci/film-sets/seru.txt) split their residue.
An arm the step track lifts is the frame's cost; one the rand track lifts is the
deal (Gizam's bubbles, Aluru's and Iota's ray fans, Ozma's arm 21); an arm that reads
low on all three seats is the model's or the draw's. Ranked by the pairs it loses on
its best seat, the held arms are the place to read the disassembly, and the camera
classes found there are each a few lines of the director:

- a shot that frames the victim's or the creature's display pair `+0x3C` / `+0x40`
  where a read of the seat frames another point ([cast module](../../subsystems/cast-module/notes-summon-creatures.md#the-victims-display-pair)):
  Barra's arm `0xF` `.630` to `.941`, Gizam's arm-9 cut `.845` to `.997`;
- Kemaro's victim under the tint pass's cursor-dim arm, and its shots on the arm-9
  part's height (arm `0x12` `.638` to `.820`).
- an arm step that is a fixed amount a **pass**, not a frame product: Nova's arm-16
  victim turn and camera yaw ([cast module](../../subsystems/cast-module/notes-directors.md#body-paced-directors)),
  which on retail's steps add turn for turn with the recording (arm 16 `.690` to
  `.724`, film `.865` to `.881`);
- the ground shadow's pitch / roll gate, which reads the battle body's `+0x44` /
  `+0x48` ([renderer](../../subsystems/renderer/battle-actor.md#the-ground-shadow)): Kemaro's frozen
  victim casts none (arm `0x12` `.820` to `.825`).

The step track has a seat's own trap: a pass that applies the recording's step after
the SM step that runs the module has the module pass and the director read, on every
step change, the step the last frame ran. The track hands each step on as the
step the next frame claims ([a frame's step belongs to its own pass](camera.md#a-frames-step-belongs-to-its-own-pass)),
so the module reads the frame's own step (`World::module_frame_step`). Without it Nova's arm 16 drifts a tick a change and misses one of its 83
passes. Over the 29 films the step seat's mean reads `.909` with the hand-on against `.901` (`0x99`
`.857` to `.912`, Gola Gola's `0x8C` `.872` to `.909`). `0x9F` reads `.863` for `.895` on
arms 9..11 with it, and the lookahead is not the cause there: it moves arm 8's handing-over
tick one tick earlier, onto a pass that has two laws of its own. The rest of the pass's
camera drift is not re-applied after the passing arm's cut,
which retail builds from the drifted globals ([cast module](../../subsystems/cast-module/camera.md#the-rest-of-a-handing-over-pass)),
and Terra's whirl parts and its row's orbit step once a pass, not a vsync at a time.
With both carried, the arm-7 whirl heights match a
`--retail-parts` recording part for part, the victim's live pair matches the
recording's `body.csv` through arms `0xA` and `0xB`, and `0x9F` reads `.960` on
retail's steps.

The Mushura film's arm 12 is held by its victim's stand, not by the chase or the
reaction clip: arm 6's pass steps the victim back a sixth of its body radius, and
arm 7's pre-hit turns it down the lane before the reaction slides it, and with both
the victim stands where a retail RAM image holds it, frame for frame. Over the set:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9065` | `.9079` | `0x8D` `.907` to `.922`, `0x9E` `.906` to `.926` |
| `--retail-steps` | `.9091` | `.9133` | `0x9F` `.863` to `.960`, `0x9E` `.918` to `.937` |
| `--retail-steps --rand-track` | `.9314` | `.9356` | `0x9F` `.863` to `.960`, `0x9E` `.920` to `.940` |

Mushura's arms 8..11 lift on every seat (arm 10 `.890` to `.987`). Its arm 12 chase
reads `.792` / `.750` / `.736` on the three seats, against `.789` / `.796` / `.778`:
it starts from retail's stand, and what it does from there (the targets it
trades, the hits that knock the row about) is the chase's own to read. Gilium's `0x95` loses `.002` plain, a few hundredths on arms `0xD`,
`0x10` and `0x11` whose camera stands nearer the recording's.

Kemaro's arms `0x12` and `0x13` are held by the draw: the spear that arm 9 seats and arms
13..17 walk by handle has to move with them, and arm 17's two discs, seated on retail's trio,
lie under the band wash that covers them in retail
([cast module](../../subsystems/cast-module/notes-summon-creatures.md)). With both, arm
`0x12` reads `.982` and arm `0x13` `.973` on every seat, against `.825` and `.741` without, and no
other film of the set moves:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9079` | `.9084` | `0x90` `.935` to `.950` |
| `--retail-steps` | `.9133` | `.9138` | `0x90` `.936` to `.950` |
| `--retail-steps --rand-track` | `.9356` | `.9361` | `0x90` `.936` to `.950` |

Barra's arms 6..0xB and Gizam's arm 5 are the module's own stores. Barra's sky is a
scanline wash whose sample origin two module words slide every pass, and its arm 6
takes the ground away only from the arc's second half
([cast module](../../subsystems/cast-module/notes-summon-creatures.md#barras-sky)); Gizam's arm 4 hides its
creature by its colour word as well as its flag, so it does not stand at the caster
through the phase-5 hole ([cast module](../../subsystems/cast-module/notes-seru.md#prot-0906-gizam));
and Theeder prints its own captions. No other film of the set moves:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9080` | `.9100` | `0x8F` `.884` to `.921`, `0x84` `.874` to `.893`, `0x82` `.954` to `.957` |
| `--retail-steps` | `.9183` | `.9207` | `0x8F` `.924` to `.973`, `0x84` `.880` to `.899`, `0x82` `.962` to `.964` |

Barra's arm 7 reads `.995` on retail's steps and `.75` on the engine's own: its white
pulses are a four-record cloud cycle stepped once a pass, so where they fall is the
frame cadence, not the module.

The camera's TR y shakes are another class, each a module word the tick body steps
once a battle frame: Kemaro's arm-4 parity halfword, Puera's arms-14 / 15 alternation
word and Juggernaut's epilogue shake word, none of them stepped on every vsync of the
pass ([cast module](../../subsystems/cast-module/notes-summon-holds.md#the-tr-y-shakes-are-a-frames)).
Kemaro's arm 4 drifts the pitch, not the yaw. With the three in,
`camera.csv` holds retail's pitch and TR y pass for pass through those arms. Aluru's
film takes its kill verdict on retail's word ([the rand stream](rand-stream.md)), a
harness seat:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9108` | `.9132` | `0x90` `.950` to `.976`, `0x8E` `.835` to `.864` (seat), `0x94` `.930` to `.937`, `0x99` `.894` to `.899` |
| `--retail-steps` | `.9216` | `.9239` | `0x90` `.951` to `.977`, `0x8E` `.819` to `.849` (seat), `0x94` `.955` to `.963`, `0x99` `.913` to `.919` |

What holds on every seat after those is read against the recordings' seed words. The words a
pass draws are the LCG steps from the word the rand track seats to the frame's last one,
on either side, so an arm that draws other words parts from one that draws the same words
in another place; a `--watch 0x80009010` recording names each draw's caller (`ra`).

- **Horn's arm 4** draws retail's words, a pass apart: the sparkle loop (stager arm 0,
  every third frame at step `4`) falls a pass later against the wisp loop than retail's.
  The wisp emitter is seated by arm 3, the drive poll, which the recording holds two
  passes and the seek seat one (`retail_live_wait` `6`). With
  `LEGAIA_SEAT_DRIVE_SEEK=5` on this film arm 4 reads `.983` against `.694`; the seek
  is the recording drive's, so the film set carries it for this cast. A harness seat.
- **Horn's arm `0xB`** shows the roster panel its heal raises
  ([battle HUD](../../subsystems/battle-hud.md#the-party-status-readout---and-it-has-no-gauge)).
- **Viguro's arms 10..14** keep the target plaque when the module writes the every-enemy
  code back: retail's record keeps the lone survivor's name. Its arm 12 parts by two words a
  pass where the effect walker's mirror draws are made ahead of the
  pass ([effect VM](../../subsystems/effect-vm.md#engine-port)), as in Ozma's arms 18..25.
  With both, every pass of those arms draws retail's words in retail's order, and what
  is left in arm 12 is the bolts' and the floor's brightness.
- **Nova's arm 16** draws `32` words a pass for the whirlwind rings' jitter
  ([cast module](../../subsystems/cast-module/notes-directors.md#body-paced-directors)).
- **Spoon's arm 8** spawns effect `0x14` every sixth pass, `24` children with two leg
  words each (`0x801DFF6C` / `0x801DFFD4`), and the walker draws one mirror word a child
  as it seeds them (`0x801E01D4`), `6, 3, 3, 6, 3, 3` over the six passes. The spawn is the calling part's stager call; run behind the walker, it walks the master a pass late and draws the same `78` words a cycle as `3, 6, 3, 3, 6, 3`. The engine takes the walker's sweeps
  ([effect VM](../../subsystems/effect-vm.md#engine-port)), and on
  `--retail-steps --rand-track` every arm-8 pass ends on retail's word (`105` of `105`). The arm's image reads `.586`, as it does run behind the walker: no spawn is missing. What holds it is the heal's turn: a `--retail-parts` recording holds every
  arm-7 fan and column, and every part they spawn, `68` yaw units short of the engine's
  through the whole arm, twice the creature's facing. Arm 7 turns them to
  `0x800 - facing`, where Orb's arm 9 adds the facing
  ([cast module](../../subsystems/cast-module/notes-summon-creatures.md)); turned
  retail's way, arm 8 reads `.980` against `.737`.
- **Ozma's arm 21** draws retail's words with the walker's sweeps and its image does not move: its
  residue is the step's fall partway through the arm
  ([open threads](../../reference/open-rev-eng-threads.md#battle--rendering)).

Over the ten films of the Gobu Gobu set that read lowest (without the above, with it, and
with the film set's Horn seat as well):

| Seat | Without | With | With Horn's seat too | Moved |
|---|---|---|---|---|
| plain | `.8868` | `.8888` | `.8886` | `0x9C` `.854` to `.866`, `0x87` `.898` to `.907` |
| `--retail-steps` | `.8948` | `.8967` | `.8963` | `0x9C` `.856` to `.867`, `0x87` `.898` to `.907` |
| `--retail-steps --rand-track` | `.9415` | `.9447` | `.9507` | `0x9C` `.901` to `.972`, `0x87` `.916` to `.930`, `0x8B` `.929` to `.937` |

The sound channel holds `1.000` on all ten, on every seat.

Three more arms that hold on every seat are points and turns read off the wrong
word, each found by holding a `--retail-parts` recording against `LEGAIA_DIAG_CAST_PARTS`
on the rand track, where the parts' own `rand()` words already match: Spoon's heal turns
against the creature's facing (arm 8), Zenoir's rays stand on the creature's display trio
(arm 7, and Gizam's stager spawns with them), and Horn re-seats the party for its cast
(arm `0xB`) ([cast module](../../subsystems/cast-module/notes-summon-creatures.md)). Over
the 29 films, no sound cue moving:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9243` | `.9269` | `0x91` `.888` to `.954`, `0x9C` `.864` to `.875`, `0x84` `.893` to `.895` |
| `--retail-steps` | `.9366` | `.9396` | `0x91` `.893` to `.967`, `0x9C` `.864` to `.875` |
| `--retail-steps --rand-track` | `.9592` | `.9631` | `0x91` `.893` to `.967`, `0x86` `.936` to `.960`, `0x9C` `.972` to `.983` |

Gilium's and Juggernaut's stager calls seat their records inside the calling part's step,
not a battle frame later on the module's next tick
([cast module](../../subsystems/cast-module/notes-summon-creatures.md)). Seated on the
caller's frame, no cue moving:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9269` | `.9279` | `0x95` `.942` to `.960`, `0x99` `.927` to `.938` |
| `--retail-steps` | `.9396` | `.9407` | `0x95` `.967` to `.985`, `0x99` `.925` to `.937` |
| `--retail-steps --rand-track` | `.9631` | `.9642` | `0x95` `.967` to `.986`, `0x99` `.979` to `.991` |

Juggernaut's arm 26 reads `.44` against one retail recording and `.80` against another of
the same cast, so its ring phase is the recording's, and Terra's vortex parts on phase
rather than shape. The rest is listed in the
[open threads](../../reference/open-rev-eng-threads.md#battle--rendering).

<a id="the-bands-pass-count"></a>

### The band's pass count

Each recording's `frame` column counts retail's battle frames
arm by arm, and the engine's `rand` column changes once a pass (the frame driver's draw),
so the two sides' passes compare without a seat. They part at four kinds of place:

- the invoke state `0x32` waits on the read of the cast's module: a fixed hold runs `8` passes on
  every cast, where the nine short modules' recordings run `7`
  ([state `0x32`](../../subsystems/battle-action.md#state-0x32---summon---invoke));
- the band's opening arms, which no table row prices, run sixteen passes at step `2` unpriced,
  where every recording runs step `1` (Gimard's arm 2 `49` passes for `64`, Theeder's
  `103` for `119`);
- an arm whose frames change cost partway runs one modal step on a one-row table (Gimard's arm 6 `150` passes
  for `99`, Ozma's arm 21 `64` for `78`, Nova's arm 16 `65` for `84`, Meta's arm 15 `80`
  for `102`, Terra's arm 3 `64` for `73`);
- a frame that overruns its step (`+N` under `slow frames`) is the
  [frame span](../../subsystems/battle-stage-camera/frame-step.md#a-frames-span)'s and moves no count.

The first three are carried: the hold reads the module's length, the opening arms cost
the band's own frame, and the arm table holds a row wherever a recording's frames change
rung ([the arm step table](../../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)).
A pass count is a draw count, so with them the plain film's stream stays on retail's
words for as long as the counts hold. Gimard's holds through the whole cast: every state
and arm of the `0x81` film ends on the recording's seed word, on no seat but the cast
begin's, and its late arms read `.982` / `.984` /
`.975` (`.869` / `.770` / `.946` without, on every seat). Ozma's holds through arm 15: its arms 5..7 read
`.969` / `.897` / `.894`, what they read on the recording's own steps, and arms 11..15
`.885` / `.900` / `.733` / `.957` / `.969`, what the rand track gives them. One draw
count there was a call, not a pass: arm 9 makes its eight ribbon calls and two rumble
words behind its countdown gate (`bgtz` at `0x801F772C`), so the pass that spends the
word draws neither, and a host that holds a pass on its first tick and passes it on
its last deals a thirteenth ring there unless it keeps the gate (`187` words on the first arm-10 row for
retail's `1`).

| Seat | Without | Engine | With the seek seats | Moved most |
|---|---|---|---|---|
| plain | `.9304` | `.9504` | `.9531` | `0x9C` `.873` to `.987`, `0x8C` `.936` to `.994`, `0x8F` `.921` to `.975`, `0x81` `.939` to `.985`, `0xA0` `.843` to `.891`, `0x85` `.943` to `.978`, `0x8A` `.903` to `.945` |
| `--retail-steps` | `.9572` | `.9564` | `.9587` | `0x81` `.946` to `.985`, `0x85` `.968` to `.992`, `0x84` `.973` to `.899`, `0x83` `.952` to `.934` |

The cue score holds `1.000` on all 29 films on both seats. The plain seat reads within `.006` of the step seat: what parts them is the pass count.

The step seat's falls are the invoke hold's. Those four recordings (`0x83`, `0x84`,
`0x87`, `0x89`) are short modules, and an extra invoke pass stands their
stream one word on, which a pass run short later in the band takes back:
Gizam's arm 5 at `65` passes for retail's `66` on the recording's own steps, Vera's
poll arm at `1` for `2`. With the invoke right the stream enters the band on retail's word
and parts at that arm instead (both are settled below).

The same holds at the module's drive poll, where the recording's drive takes `4` vsyncs
on most casts and the film's seek seat gives `2` ([the drive seek seat](clock-and-waits.md#the-drive-seek-seat)):
one pass, one word. Twelve film lines name their recording's own poll
(`LEGAIA_SEAT_DRIVE_SEEK`, `4` on ten, `5` and `8` on Terra's and Palma's), as Horn's
does. With it `0x88` holds retail's words through arm 6 and `0x89` through arm 9
where both part at arm 2 without, and the films read `.9911` for `.9385` (`0x99`), `.9809` for
`.9500` (`0x9A`), `.9449` for `.9361` (`0x8A`); `0x88`, `0x89` and `0x8B` read `.004` to
`.008` lower on a longer stretch of retail's words. Harness seats.

The driver reads that seat off the recording instead of a film line
(`settle_drive_seek`): it films on the default `2`, reads the poll's live shift from the
score, re-films once on `2 - shift` and keeps the seat only if the shift moved, cached
beside the film under the recording's id (`drive-seek.txt`). It settles the same seats
the lines name (`4` on `0x87`..`0x8D`, `0x90` and `0x99`, `8` on `0x9A`), and `4` on
Vera's `0x83` once its seek leaves on the arm's exit
([the module's voice](../../subsystems/cast-module/notes-seru.md#prot-0905-vera)). Harness.

Three more places part the stream, each a pass or a deal a frame off:

- Gizam's hole (arm 5) is not a 256-vsync clock: the module's own record
  drains its waits by the pass's step, and the clock reads `65` passes for retail's `66`. Run off the record's
  calls the arm runs retail's count ([PROT 0906](../../subsystems/cast-module/notes-seru.md#prot-0906-gizam)).
- Vera's poll arm runs `2` passes on retail and `1` where the seek is not issued at the seek arm's way out, which is where its call sits.
- Ozma's arm 15 seats its ring of `32` jittered columns on its passing pass and retail
  draws their `96` words on that same frame (callers `0x800289FC`, `0x80028A80`,
  `0x80028AAC` on a `--watch` recording); dealt before the part tick, a frame's draw words would leave parts seated by the tick drawing a frame late, so the summon parts' words are dealt behind the part tick
  (`deal_summon_draw_rands`; a part that halts on a pass draws none on it), and the plain
  stream holds retail's words through arm 22.

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9531` | `.9570` | `0x84` `.899` to `.965`, `0xA0` `.891` to `.917`, `0x83` `.934` to `.953` |
| `--retail-steps` | `.9587` | `.9625` | the same three films, by the same amounts |

No film falls on either seat and the cue score holds `1.000`. Ozma's arm 21 reads `.765`
for `.474`, what `--rand-track` reads: its deal is retail's.

Iota's film shows the arm table's first-row trap: `.860` plain against `.984` on retail's steps, its arms 5..8 near
`.75`. The plain stream holds retail's words through arm 3 and its state change and arm
end land a pass late: the arm runs `43` passes for retail's `42`, one more at step `1`
at its head. The arm's first frame overruns its vsync, so the cost rows can read it on the
frame before's entry ([the arm step table](../../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is));
read on its own, the arm opens on step `2` as retail's does. Barra's arm 3 opens on the
same kind of frame. Over the set, the plain seat:

| Film | Before | After |
|---|---|---|
| `0x93` Iota | `.8595` | `.9837` (arms 5..8 `.74`..`.79` to `.99`) |
| `0x8F` Barra | `.9743` | `.9751` |
| the 29 films | `.9567` | `.9610` |

No other lone film moves and the cue score holds `1.000`. Of the full-party films, the
Barra pair moves less than `.001` and the tower Iota `.8043` to `.8038`: its arm 3 runs
`65` step-`1` frames in that fight, which no lone row reads.

The Done band of every Seru film whose cast levels its spell carries the
magic-level banner. Its record glides down from
above the top edge over sixteen frames as every spawner element does
([battle HUD](../../subsystems/battle-hud.md#the-full-width-message-banner)); with the glide
the 22 films that raise it read `.0004` to `.0021` higher plain and on retail's steps
than with the banner drawn landed (`.9617` against `.9610` over the set), and the seven Ra-Seru films, which raise none, do not
move.

The full-party Gimard film's numeral reads `170` where retail's reads `181`. On
`--rand-track` it reads `181`: the roll draws retail's words once each pass is seated on
them, so the numeral follows the pass count ahead of it, not the roll.

What holds the band's last states (`0x37`, `0x38`, `0x50`, `.72` to `.90` over two to five
pairs a film) besides the banner is the summon return's camera. On Aluru's recording the
pitch opens at `108` on `0x37`'s first frame and eases to `0` (`81`, `54`, `39`, `27`, ..)
while TR z holds `4915` three more frames; the port's pitch stays `0` and its TR z eases
from the first. Mushura's and Viguro's part on yaw (`256` against `3008`, `3670` against
`18`). The pose `0x37` arms from is the done arm's: Aluru, Theeder and Viguro end on an
arm that frames the caster through case 8 and returns done on the same pass, and retail's
walker steps that tween before `0x37`'s case 6 rebuilds from it on the next pass
([summon-band camera](../../subsystems/cast-module/camera.md#summon-band-camera)). Dropping
the module's shot on the state change before stepping it loses that step. The band's exit is also easy to frame a
state early twice over: `0x37` stores the exit depth `0x800` behind its own case-6 call, so
that pass still frames on the route depth (Aluru's TR z endpoint holds `4915` through `0x38`),
and `0x38` calls no framing case at all. The walk law itself is retail's: case 6, 7 and 8
re-arm the builder every pass and the walker adds `ceil(gap / 12) * step`
(`Glide::chase`), which the recordings' step tables read. What is left of a slower ease is
the frame step, `3` where retail's runs `4` on Theeder's `0x37` pass, the cost model's. With
the exit timing in, Viguro's camera reads retail's to a unit or two from `0x37` to the end of
`0x51`, and the Seru set reads `.9622` plain and `.9635` on retail's
steps against `.9618` and `.9631` without, no film more than `.0003` lower; the full-party Gimard, Gizam and Iota films gain
about `.0016`. Mushura's
yaw is its arm-13 shot's, framed on where its chase left the creature.

<a id="where-a-plain-film-leaves-retails-words"></a>

### Where a plain film leaves retail's words

The engine's `meta.csv` carries the
stream's word each tick, the recording's each vsync, so the first pass whose word is not
retail's is a place to look, and the LCG distance of each side's next words from the last
shared one says how many draws the two frames made. A `--watch 0x80009010` recording of
the same cast names each draw's `ra`. Read that way, the plain films part at pool
spawns a tick body makes, at a selector stored behind the
installer, and at draws due on a pass the film makes them late or not at all
([the draws a recording names](../../subsystems/cast-module/damage-draws.md#the-draws-a-recording-names)).
With them, the plain seat over the 29 films:

| Film | Without | With | Stream holds to (without) |
|---|---|---|---|
| `0x86` Zenoir | `.9242` | `.9638` | arm 11 (arm 5) |
| `0x89` Orb | `.9483` | `.9530` | arm 9 (arm 3) |
| `0x9D` Jedo | `.9522` | `.9560` | - |
| `0x90` Kemaro | `.9780` | `.9787` | the end (arm 9) |
| `0x83` Vera | `.9556` | `.9556` | the end (arm 10) |
| `0x82` Theeder | `.9682` | `.9680` | arm 6 (arm 5) |
| `0x8D` Mushura | `.9330` | `.9313` | arm 6 (arm 1) |
| the 29 films | `.9622` | `.9638` | |

No cue moves. Mushura's stream holds through the creature's seat, and its arm-12 chase reads the same either way: the chase's residue is not the stream's. Iota's stager caller lives to late in arm 9, as retail's does (`0x93` `.995`, `.986` without), and the
arm cost rows read a stale first row at any step, not only at step `1`
([the arm step table](../../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)):
Gilium's `0x95` reads `.9864` for `.9639`, and the 29 films `.9649` for `.9641`. Open:
Viguro's first sparks land a frame after retail's (the creature takes its selector on the stager call's frame, as retail's does, but the engine's frame grid around the
call sits a vsync off the recording's); Orb's arm-9 pool effects fall on the arm's own pass and Juggernaut's row sweeps on the stager call's frame (`0x89` and `0x99` hold
retail's words to the end of the cast, `.9529` to `.9531` and `.9930` flat); and a pool
effect retail first walks on
the frame after its spawn the port walks on the spawn's own frame (Ozma's arm 11 draws
its `30` stager words and the effect's `64` seeding words on one tick where retail draws
them a frame apart; Meta's arm-7 mirror words land a frame early).

Six more places part from retail on a pass, each read off a film's frames and settled
in the module's disassembly ([cast module](../../subsystems/cast-module/notes-seru.md#prot-0905-vera)):
director fades that take a step on their spawn pass (Vera's rise and cut flashes, Gizam's
and Juggernaut's stager flashes), a director's camera nudge in the rest
of a handing-over pass, Vera's arm-10 rise, Swordie's and Theeder's readout flag kept down
past the fold ([battle HUD](../../subsystems/battle-hud.md#action-phase-records)), and Zenoir's
caption cleared on the slam. No cue moves:

| Film | Before | After |
|---|---|---|
| `0x83` Vera | `.9556` | `.9871` (arm 5 `.853` to `1.000`, arm 10 `.877` to `.955`) |
| `0x84` Gizam | `.9655` | `.9770` |
| `0x86` Zenoir | `.9627` | `.9654` |
| `0x82` Theeder | `.9680` | `.9695` |
| `0x88` Swordie | `.9654` | `.9663` |
| the 29 films | `.9742` | `.9759` |

The row readouts open two passes after the flag: the readout pass answers
the flag at the next pass's head and its records glide from the pass after
([battle HUD](../../subsystems/battle-hud.md#action-phase-records)). Two camera arms frame
a point that is easy to misread: Juggernaut's exit band leaves the body's yaw ladder, and Mushura's arm
`0xD` re-arms on the camera's own focus, not on the creature
([cast module](../../subsystems/cast-module/notes-summon-creatures.md)). Over the 29 films, no cue
moving, the image mean reads `.9762` for `.9759` (`0x8D` `.978` to `.984`, `0x86` `.965`
to `.967`) and the camera channel's sustained error `2.44` px for `4.77` (`0x99` `46.8`
to `0.1`, `0x8D` `21.0` to `0`).

Swordie's arm-10 blades are not late: a `--retail-parts` recording beside
`LEGAIA_DIAG_CAST_PARTS` seats every blade at retail's point on the pass retail does,
relative to each hit, with the same level walk. Open: Gimard's arm-12 case-8 ease takes
five sixths of its TR z gap on its first pass where retail takes a third (`13.4` px),
Kemaro's arm 4 drifts a part pass past retail's last (`7.3` px), and Theeder's first
sweep fan.

The summon band's exit camera (`0x37` arms case 6, `0x38` walks it, `0x50` re-arms) reads
retail's to the unit wherever the two sides run the same frame step through it (the
`0x8D`, `0x90` and `0x83` films, pitch, yaw, TR and focus on every row). Where it parts,
it parts on the step, not the law: on Jedo's `0x9D`, Gilium's `0x95` and `0x9F` retail's
pass that leaves `0x36` overruns its step-`1` frame to two vsyncs (`frame` counter `2527`
over vsyncs `3789..3790` on `0x9D`), so `0x37` runs one step-`2` pass and walks case 6's
fresh tween two vsyncs at once, where the port runs that pass at step `1` and walks one.
The `1.4x` first `0x38` pass is the second pass's re-arm off the walked pose. The
overrun is the handing pass's cost, which the band's tail keeps on its measured table
([`push_frame_cost`](../../subsystems/battle-stage-camera/frame-step.md#a-frames-span)); on `0x86` and
`0x9A` the same pass does not overrun.

Read arm by arm on retail's steps against a `--retail-parts` or a `--watch` recording,
the arms that stay low are each a store or a seat on the wrong word:
Theeder's creature colour, ring and packet view
([cast module](../../subsystems/cast-module/notes-seru.md#prot-0904-theeder)), the bank on Mushura's
trail discs, the depth and the handle copies of Barra's dive parts, the display trio
under Viguro's charge ball and the tint arm Nova's landing clears. No film of the set
falls on either seat, and no arm's `rand()` agreement moves:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9883` | `.9897` | `0x8F` `.930` to `.943`, `0x8D` `.987` to `.998`, `0x82` `.983` to `.994`, `0x87` `.990` to `.995` |
| `--retail-steps` | `.9950` | `.9966` | `0x8F` `.987` to `.999`, `0x82` `.986` to `.998`, `0x8D` `.987` to `.998`, `0x87` `.990` to `.995`, `0x8B` `.994` to `.995` |

A part-for-part read is the quick one for this class: `parts.csv` on both sides names
the record whose position, angle trio or level differs before any disassembly is open,
and the arm's spawn call or handle block then says which word retail reads.

## Evil Seru Magic

Cort's Evil Seru Magic (`0xAD`, PROT 0966) records from `chitei2_cort_pre_mystic_circle`
with the queued action rewritten (`--spell 0xAD --caster 3 --target 8`); the cast runs
`4713` vsyncs, so the recorder's frame cap goes up with it (`LEGAIA_MAX_SHOTS=2600`).
The recording's HP columns drop on three frames (vsyncs `865`, `1437` and `4218`: arm
11's last frame, arm 14's first and arm 26's pass) and its `rates.csv` walks the party's
knockdown through arm 27 at rate `2`. The engine landed one sweep, seated none of the
stager's records and held the struck party frozen through arm 27
([cast module](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)). With the stager's
calls run off its seated records and arm 27's rate store read off the disassembly, the
film reads `.672` to `.788` plain and `.705` to `.824` on `--retail-steps`, and the cue
score `.528` to `1.000` (`14` of retail's `33` cues to all `33`: the second sweep's hit
and knockdown cues, and arm 27's, which had played `250` ticks late in arm 28). What is
left is mostly the seats the port does not move: arms 0, 27 and 28 re-seat the party in
a row of half-size models, and arm 10 seats the creature.

The cast had no row in the capture band's step table, so its arms ran on the ordinary
cost: `97` passes of the gather arm 24 for retail's `117`, `43` a sweep arm for `32`.
Its recording clamps every arm to the sweeps' end but arm 24, whose cost changes class
three times as its parts gather, and arm 28 draws the party alone
(`CAPTURE_ARM_STEPS`, `CAPTURE_ARM_COST_TAILS`). With the row every arm of the band runs
retail's pass count and the plain seat reads the step seat's score (`.784` to `.818`;
arm 24 `.61` to `.74`, arms 25 and 26 `.36` to `.63`, arm 28 `.83` to `.998`). The
stager's sweep calls run inside the calling part's frame, as retail's `jal` does.

What parts the words after that is one word, and a `--watch 0x80009010` recording of the
cast names it. Each sweep's hit draws the damage path's rolls a target (`0x801DD508`,
`0x801DD510`, `0x801DD594`) and the evade roll at `0x801DD640` only for a target whose
defence term passes its test, then the effect pool's child spawns (`0x801E01D4`, one word a
child). In the arm behind a sweep (13, 15, 28) the recording draws three such children,
two on one frame and one nine frames on; the engine drew a fourth four passes later. It
is the left member's get-up (`+0x1F2`, clip `5`): `28` keyframes, effect records gated on
frames `25` and `29`. Retail's node cursor reads `400`, `416` and then `0` on the next
clip, all three members' get-ups ending a pass ahead of their natural end (`368` then `0`
over `25` keyframes, `216` then `0` over `15`), so the walk never reads the frame the
second record waits for. The anim tick is not the cause: its natural end is exact, and the
second sweep's get-ups end on it (`398`, `446`, `239`). Arms 12..15 cut the get-ups: each
opens on a walk that stages idle with the `+0x1DC` bump on a seat whose cursor has reached
`frames - 2`, and the same pass's anim tick advances once more and cuts
([PROT 0966](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)). A watch on the
seats' `+0x1DA` / `+0x1DC` names the stores (`0x801F765C`, `0x801F7674`) and the cut
(`0x80047A40`) on one pass. With the release the engine's get-ups end on retail's
cursors in both of sweep 1's passes. The film's image falls `.819` to `.803` (arms 15,
16 and 26): the members stand up where the battle seated them, near the lens, where
retail's stand small at arm 0's row. With arm 0's row, the arms 12..15 slide and arm 21's
caster seat in ([PROT 0966](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)) the
film reads `.8035` to `.8191` plain and `.8059` to `.8215` on retail's steps. Without the
release every word after arm 13 followed from the fourth child: the next sweep's evade
roll fell on another target, and arms 22, 23 and 27 (`.51`, `.76`, `.52`) stood on the
parted stream; the words behind arm 13 are not yet re-read against the watch recording.
A row's
`rand` column is sampled per vsync, so a burst inside a frame eight vsyncs long can read
as two rows (`82` and `3` for one frame's `85`); the recording's frames and the engine's
passes draw the same bursts.

From arm 10 the recording's frames hold Juggernaut, seat 7, and the arms from 11 on frame the creature. Seated and
driven through its clip, rate and walk stores, with the arms 12..15 slide and arm 19's
walk paced by the frame delta and the caster on arm 21's `z = 0x400`
([PROT 0966](../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)), the film reads
`.819` to `.864` plain. A recording with `LEGAIA_RAM_AT` dumps on arms 10, 12, 14, 19, 22
and 26 then read the seats the frames could not: the row stands at a sixth of the
formation column, not a third; arm 18 moves it to `z = -1024` in front of Juggernaut; its
radius is the halved `320` the separation pass reads; and arm 27 frames the caster after
it is put back, so arm 28's shot centres `z = 944`. Arm 26's pass spawns three fades, not
one: a white flash, a held blue grade parked in the part pool until arm 27's flush, and
the delayed white-in; the engine had the last alone, so arm 27 opened on the burst where
retail's opens white. With those the film reads `.899`: arms 11 to 21 `.94..1.00`, arm 23
`.86` to `.96`, arm 26 `.65` to `.80`, arm 27 `.50` to `.81`, arm 28 `.997`.

Arm 22's sphere is not the cast's. The state holds Cort's
[Mystic Shield](../../subsystems/cast-module/camera.md#the-mystic-shield-effect) from an earlier turn,
and the actor pass copies the seat's render scale onto it every frame; arm 21 halves the
caster, so retail's sphere stands at half size through arm 27, where the port's kept
`0x1000` and arm 22's dolly passed through it some forty ticks early (`.58`). With the
seat's scale arm 22 reads `.92..98`. A `--retail-parts` recording names it: the only
part whose words move across arms 21 and 22 is the sphere, kind `4` from arm 22's first
pass at scale `0x800`.

The film's cast-begin seat had not fired either. Retail's `ctx[+0x279]` still reads the
previous cast's phase on the cast begin (`0x28` under phase `5` here), where the replay
reads `0`, so the stream entered the band on the replay's own word. With the phase keyed
only inside the module bands (`0x35`, `0x36`, `0x70`) the stream holds retail's word for
word from arm 15 to the end; one pass of `0x6E`'s poll short, it runs a draw behind
until arm 14's evade roll, and the film reads `.917` before the shield's scale and
`.940` with it.

Arm 3 opened on arm 2's red flash a frame early: the tick body's fades went up unstepped, so
the engine drew the template's first level where retail's first frame already holds the
spawning frame's step ([a fade takes its spawning frame's step](../../subsystems/cast-module/port.md#a-fade-takes-its-spawning-frames-step)).
Stepped, arm 3 reads `.960` for `.857`; the rest is two pairs on a retail frame that ran past
its step. The shield page's scroller does not hold the page's last rows: its period is `2`
(`+0xC4`) and the step `3` or `4`, so it fires every pass whatever its countdown `+0xC6`
holds, and seating the state's countdown on the replay's scroller moves no pair.

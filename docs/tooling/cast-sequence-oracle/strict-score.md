# Cast-sequence oracle: the strict score and the step agreement table

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the strict film score, the rand ledger, the step agreement table and the cost model on retail's trajectory.

## The strict film score

`within` ranks what a player would notice in a still, and a film's mean of it hides
anything short. Kemaro's spear was missing for two passes: those pairs read `.977` and
`.988`, the film `.9997`. The strict score asks the two harder questions of the same
pairs, and leaves `within` and its baselines alone.

### Pixels

Each pair carries `exact` (pixels identical to retail's as 15-bit words) and
`step` (every channel within one 5-bit step), the
[stills' pixel scores](../retail-compare/image.md#the-pixel-scores), and `moved`: the pixels past
one step whose retail colour stands on a neighbouring engine pixel, an edge or a texel
out of place. Loss then splits three ways: `step - exact` is colour arithmetic, `moved`
is placement, and the rest is a colour the engine does not draw there.

### Moments

Consecutive passes under one state or arm with `step` below `.98` (two steps
off on more than `1433` pixels) group into one entry: the vsyncs and ticks it spans, its
weakest pass and that pass's scores. Its `rank` is `(1 - worst step) * sqrt(vsyncs)`.
Depth counts in full and length with diminishing return, so a short hole in the picture
is not buried under a long faint run, and a fault held four times as long ranks twice as
high. `moments.png` holds the weakest pass of each.

### Blank frames

White and dark pairs stay out of the means, as they do for `within`: two
blank frames agree and say nothing. They do enter the moments, where a flash only one side
shows is a fault, so a blank pair can add an entry and never hide one. Frames of a CD-seek
wait the engine's drive answered sooner (`DriveHold`) enter neither. A pair inside a screen
fade is a scene pair.

### Is it the same pass?

A pair one pass off looks like an engine fault, so each pair is checked two ways.

- The battle frame driver draws `rand()` at the head of every pass, so two passes that
  closed on one seed word are the same pass of the same fight (`same_word`). On a free run
  that is proof; on a forced one the opening words agree by construction and only the
  pass's own draws are tested.
- The engine's two passes either side are scored too (`near`). Where one beats the pair by
  `.02` of `exact`, the pair is marked `shift`: a clock offset, not a wrong drawing.

### The rand ledger

The generator is an LCG, so the steps between two words are the draws made between them.
The ledger aligns the two sides' passes as the frames are aligned and names each **split**:
a pass that opened on one word and closed on two, with both draw counts, or a key the sides
ran for different pass counts. Retail's word for a pass is the one on the row its `VSync`
wait ended on. The last row of a frame-counter value is not it: a pass longer than a vsync
has drawn by then. On a free run the first split is the one that matters, since every later
pass stands on another word. Each split is a fault to rank beside the moments, whatever the
picture looks like.

`--rand-force` opens every pass of a film on retail's word, in every state and not the
module bands alone (`--rand-track`). What is left in the picture is drawing and timing; free
less forced is what the stream costs. It does not replace the free run: forcing hides a
wrong draw count from every later pass.

A `--physical` film starts between two passes, and its recording's first row can already
read the phase that pass moves to. The state's own word therefore stands on an `opening`
line, which the first pass takes under any key. A sound track leaves a film whose free
stream already agrees exactly where it was: a forced score under the free one is a fault
of the track, not of the engine.

### The one configuration

The score holds only where both sides drew under these settings. The recorder writes what
the child really runs with (`engine/config.txt`, off the live renderer, options and world,
not its arguments), the recording's own logs name the emulator, and `StrictConfig` compares
them. Any other score is printed as `NOT STRICT` with the reason, and `film-strict.py`
leaves the film out.

| Setting | Required |
|---|---|
| Recording | PCSX-Redux, its software renderer, an unpatched disc; the CPU core is reported, not required |
| Session | `--retail`, every option at its retail pin, no enhancement on, no world toggle off retail |
| Raster | PSX mode on the native `320x240` target, the PCSX-Redux rule (`PsxTexelRule::PcsxRedux`) |
| CD timing | PCSX-Redux's |
| Environment | no `LEGAIA_*` variable inherited from the shell, no `--engine-env` |

The caller's environment reaches the child unfiltered, which is why it is listed. The
recordings do not name the emulator's build, and the child draws on whichever GPU adapter
the host offers (`adapter`); neither is pinned.

### Ranking a set

```bash
scripts/ci/film-strict.py captures/films/enemy --forced captures/films/enemy-forced --out moments.tsv
scripts/ci/film-strict.py captures/films/enemy-forced --check baseline.json
```

The tool prints each set's scores, one list of the worst moments over every film, and the
splits. `--check` holds films to a baseline `--bless` wrote: a film may lose `.002` of
`exact` or `step`, its worst moment may not rank `.05` higher, and it may not hold fewer
frames identical to retail's than it did. One binary scores a film
the same to the last digit on every run, so the margin buys no noise; it lets a change that
moves one polygon's rounding through. A film run on other words or steps than its baseline's
fails rather than compares.

`film-strict.py --gate --out DIR` is the full gate's step. It films the Seru and enemy sets
forced, on retail's steps, from the recordings on the machine, and holds them to
`scripts/ci/film-strict-baseline.json`, whose falls need a
[ledger entry](../ratchet-integrity.md#a-baseline-may-not-loosen-silently) as any baseline's do.
It keeps each film's report and `moments.png` and deletes its frames. `--propose JSON` writes
the run as a candidate baseline. `--only FILM,..` films some of the gate's films the same way
and holds them to their own rows; `--engine-env K=V` films them with a setting, the correction
run a [film claim](../pixel-reasons.md#adding-a-reason) is measured on, held to no baseline.

## The step agreement table

The image and cue channels say what a film looks and sounds like; neither says which
frame step each side ran. [`film-step-agreement.py`](../../../scripts/ci/film-step-agreement.py)
does, for every film of a run:

```bash
scripts/ci/film-step-agreement.py captures/films/arts captures/films/strike captures/films/seru captures/films/enemy
scripts/ci/film-step-agreement.py captures/films/enemy --films     # the bands that part, largest loss first
scripts/ci/film-step-agreement.py captures/films/strike --costs /tmp/costs.tsv
```

Both sides are read on the game clock (a retail frame counts its step however many
vsyncs it ran, an engine tick past its frame's step counts nothing), over the span
both recorded. A band is an action state or a group of them: the strike states, the
cast states, the capture band `0x70`, the Done band. Per film and band the two sides'
game time is spread over the steps, the agreement is the overlap of the two spreads,
and a set's figure weights each band by retail's game time in it. `--costs` writes
every unloaded retail frame's ring entry with the fight's living party and monsters,
the rows a cost term is fitted on. Report-only.

| Set | Films | All bands | Done band | Retail / engine mean step, Done band |
|---|---|---|---|---|
| arts | 20 | `.837` | `.937` | `2.89` / `2.96` |
| strike | 64 | `.955` | `.975` | `2.93` / `2.95` |
| seru | 29 | `.993` | `.977` | `2.21` / `2.19` |
| enemy | 109 | `.835` | `.783` | `2.82` / `3.02` |
| all four | 222 | `.908` | `.878` | `2.78` / `2.89` |

The bands that part furthest are the enemy set's: state `0x71` (`.485`, the engine on
`3.12` where retail runs `2.42`), the cast states `0x2B` to `0x2E` (`.55` to `.73`,
the engine under retail) and the capture band `0x70` (`.869`, the engine over). On
the party's side it is the arts' strike state `0x20` (`.786`, the engine over).

Three things the table and the recordings behind it say about the frame-cost model
(grade `capture`):

- **A voice line that has ended does not load the Done band.** The port's frames
  under a line run their step where retail's run six to nine vsyncs, so a line timed
  on vsyncs alone outlasts the cast and loads the HP-bar settle: left that way, the
  enemy set's Done band agrees on `.624` of its game time, the engine on a mean step
  of `3.24` against retail's `2.82`. Retail's settle is not loaded: `17` of the
  recordings' `2144` full-party `0x51` frames read the clamp, in a handful of films
  whose line starts late in the action. The port counts the line a second time on
  retail's frames and loads the Done band only with what that count has left, which
  is the table's `.783`
  ([the frame step](../../subsystems/battle-stage-camera/frame-cost-gpu.md#a-voice-line-loads-no-done-band-frame)).
- **A frame's cost follows the polygons it links, shot by shot.** Against the
  polygons the engine's window links on the paired tick (`LEGAIA_DIAG_GPU_COST`),
  retail's unloaded frames on the arts and strike films read `35 + .181` a polygon
  with rms `39` hblanks and the step right on `.93` of frames, held out by film; the
  action-state table reads rms `84` and `.76`. The Done band is the plainest case:
  eleven enemy films' settles cost `300` to `688` on a full party and track the linked
  count (`1481` to `3424`) at `.19` a polygon, where the table says `595` for all of
  them, and four in ten full-party settles cost under `0x1FF` (step `2`). The cue
  channel has its own case, `jou_gimard_v3_tail_flare`: retail runs every `0x2B` frame
  of the cast on step `4`, the table prices the band's first `54` ticks `570` to `708`
  (step `3`), and cue `0x17` lands seven ticks late against a six-tick window. Priced
  from the linked polygons (`LEGAIA_BATTLE_POLY_COST=1`) the band's agreement goes from
  `.17` to `.94`, the cue lands and the film reads `.986` against `.972`. No table row
  can stand for both stages: `bylon_gimard_v2_tail_fire`, the same cast with the same
  party on another stage, costs `440` to `464` on the frames the table prices `605`.
- **No proxy stands in for the linked count; a census of world state does.**
  `LEGAIA_DIAG_CAST_BODIES=1` writes `bodies.csv` beside the engine recording
  (every body a tick: drawn, triangles, position), and three world-side terms
  fitted to the window's linked count (the drawn bodies' triangles, those
  weighted by how much of each body the camera holds, the ground grid's drawn
  cells) explain half of it in-sample and none of it held out by film. The
  stage is the part they miss (its meshes link `900` to `2600` polygons from
  shot to shot in the window's count). What holds is counting the primitives
  themselves from world state through the dispatcher's rules, which
  `legaia_engine_scene_host::battle_link_census` does on every host
  ([the census](../../subsystems/battle-stage-camera/frame-cost-census.md#the-census)); with
  `LEGAIA_DIAG_GPU_COST=<path>` the window logs it by class beside its own count.

### How much of the image gap is the step

Filming the enemy set with
`--retail-steps` (each engine frame on the recording's own step, a harness seat)
reads an image mean of `.977` against `.962`, and the bottom rows close almost entirely: Zeto's Poisonous Bubbles `.989`
against `.883`, Ironman's Jagged Earth `.981` against `.893`, Orb's Jewel Beam `.963` against `.927`, Kemaro's strike `.970`
against `.897`. Each
loses on one slipped frame. Retail runs a `0x2B` (or `0x20`) frame one vsync longer
than the engine (Ironman's `730` and `766`-hblank frames take four vsyncs where the
engine prices `722` and `720`; Zeto's takes three at `535` where the engine's reads
`508`), and every later frame boundary then sits a vsync off retail's. On a
close-up shot that one vsync is the whole loss: the camera, the bodies and the
module's parts agree on the game clock, and the pairs that score `.45` are the
ones where the engine has flipped and retail has not. The rows that stay low under
the seat are where to look for drawn content (grade `capture`).

### The cost model on retail's trajectory

The table above reads two runs that part on their first differing step, so it cannot say
whether a part is the cost model's or the trajectory's. [`film-step-model.py`](../../../scripts/ci/film-step-model.py)
reads `--retail-steps` films instead: the engine runs every pass on the recording's step and
still prices each pass under both pricings (`p_leaf`, `p_derived`, the raw push `p_raw` and
what priced it, `p_kind`), so the step law can be replayed over the engine's prices on the one
trajectory both sides ran. Only census-priced passes take the engine's price; a pass a clip's
polls load, an arm table or a state table prices, and a frame retail's ring clamped keep
retail's own entry. Only an entry of exactly `0x2BC` is the clamp's: one of `701..0x2CF` is a raw
frame cost and is scored, and those are the frames on the `0x2D1` rung. The same row holds the leaves' opt-in terms of that census whether or
not their toggles are up (`p_hud`, the HUD's packets; `p_builds`, the effect nodes' ring
builds in hblanks; `p_trail`, a weapon trail's sweep over its fitted unit), so one set of
`--retail-steps` films prices every combination of them. The
[grounded table](../../subsystems/battle-stage-camera/frame-cost-grounded.md#the-grounded-table)'s price of the
census rides beside them whichever pricing the push takes: `p_grounded` in hblanks,
`g_terms` its fifteen terms in cycles (`grounded_cost::GroundedTerms::columns`) and
`g_world` the world's counts behind them (the seated actors, party seats, live parts, HUD
packets and walker branches), with the census's own (`g_census`: the leaves' path cycles,
the groups, the draws' and decodes' cycles) in `units.csv`. Paired with the retail
interpreter's parts of the same frame (`retail-exec battle-cost --mode parts` on the
film's library state, or on a state `LEGAIA_RAM_AT` writes inside it), each term is held
against retail's own routine.

```bash
scripts/ci/film-step-model.py captures/films-rs/arts captures/films-rs/strike captures/films-rs/enemy
scripts/ci/film-step-model.py captures/films-rs/enemy --edges   # each pass off retail's step, by its knife edge
scripts/ci/film-step-model.py captures/films/enemy --plain      # a plain run, frame by frame
```

Three pairing facts the tool holds to. A push row (where `pushes` changes) is the push of the
pass that opened on the push row before it: the scene host closes a pass at the head of the next
tick ([the census](../../subsystems/battle-stage-camera/frame-cost-census.md#the-census)). The step on the push row
(`cam.csv`) is already the next pass's, the one the push decided, so a pass's own step is the one
on the row it opened on. And a pass pairs with the retail frame that ran its step and left its
state (a frame's last row): engine pass `arm + i` runs the track's frame `i`, `arm` the offset
where both keys meet. Matched on the step alone, a run of equal steps left the offset free and it
settled a pass off, so each frame's cost stood against the price of the pass before (the camera
pose the pair drew agreed on `.44` of pairs, against `.80` on both keys). That read the strike
set's Done band as a body the engine draws one pass too long: on `chitei2_gilium_strike` the pass
whose camera stands at TR z `4300` links five bodies on both sides (retail `635`, the engine
`647`) and the next, at `3838`, four on both (`497` and `504`), where the pairing a pass off set
retail's `497` against the engine's `647`. The same law replayed over retail's own entries
(`retail_ring`) reads retail's step on `.999` of the arts, strike and enemy passes: the ceiling
the pairing allows.

Scored with the raw entries over `0x2BC` in, the strike and arts sets (`87` films, `6135` passes)
read retail's step on `.988` of passes on the census line, `.989` on the derived pricing and
`.992` on the [grounded table](../../subsystems/battle-stage-camera/frame-cost-grounded.md#the-grounded-table)
(`p_grounded`): the line misses `40` strike and `27` arts passes, the grounded table `29` and
`13`, most of its misses frames retail ran over `0x2D0` that it prices a few hblanks under.
Scored with those entries left out, as the tool once did, the sets below read
higher. On those sets (`27756` passes) the census line reads retail's step on `.995` of passes and the
derived pricing on `.996`, the Seru set's census-priced passes `.995` on both. Of the line's
`116` passes off retail's step, retail's own deciding entry stands within `10` hblanks of the
edge on `60` and within `20` on `75`; of the derived pricing's `88`, on `41` and `52`. Two
PCSX-Redux recordings of the same arts films agree on `.9993` of steps and their frame costs on
`1.3` hblanks rms, so a frame within a few hblanks of an edge is the cost model's to read, but
only to the interpreter's precision (`4.6` hblanks rms with the interrupts,
[the derived pricing](../../subsystems/battle-stage-camera/frame-cost-census.md#the-derived-pricing)). What the rest
miss by is larger. Zenoir's Fire Claw prices its first nineteen `0x2B` frames `15` to `22` over
retail's `495..510`, a level offset through the opening shot, and the step-`2` frames among them
read `3`; Caruban's Fire Breath carries the same offset over its `0x28..0x2B` opening (`+13` to
`+26`) and runs `15` to `58` under through the flame. Doomsday's Done band holds nine `0x51`
frames at `531..538` where the engine prices `484..493`, then both settle near `495`.

A plain run pairs by key instead, the `n`-th engine pass under an action state and arm with
retail's `n`-th frame under it, and the key is the state each side's **own pass left**. A
recording's row is sampled at the vblank, so a frame's first row holds the state from before its
SM ran: a `--cd-trace` recording places the SM's state store some `15` hblanks after the frame's
`VSync` return (`garmel_zeto_pre_call_wave__55`'s `0x0C` to `0x28`), behind the row. A frame is
therefore keyed on its last row. Keyed on its first, every engine pass paired with the retail frame
after it, so every step change read as a pass of disagreement and a clip's first loaded frame read
one pass late: on eight capture-band casts with `--cd-trace` recordings (Call Wave, Lapis Wave, Death
Game, Thunder Needle, Rogue Wind, Spore Gas, Neo Star Slash, Megaton Press) the module's
`CdlReadS` goes out `22` to `43` hblanks into the frame that runs the cueing arm, which the polls
load (`300` to `926` `GetlocL` / `GetStat` pairs), and the engine loads the same pass, the one its
cue is raised on.

Keyed that way, the first pass off retail's step on each of the enemy casts is an arm table's on
`41` films, a loaded frame's price on `27`, the census's on `19`, and `21` never part. The arm
tables' misses are of two kinds. A line-clamped arm runs `4` a few passes past retail's drop
(White Shield's arm 2 `54` passes against `50`, Mystic Shield's arm 5 `35` against `34`): the
engine's window holds the line's vsyncs (`500` against Call Wave's `497` from `CdlReadS` to
`Pause`) but its loaded frames run shorter than retail's, so more passes fit inside it (Megaton
Press `304` against `254`). And an arm that sits on the `0x2D1` edge splits by fight: Big Wave's
arm 8 costs `670..693` on Zeto's recording, step `3`, and the clamp on Slippery's, step `4` for
`39` frames; the census prices it near `900` on both, so neither a table step nor the census reads
it. No arm the recordings run off its table runs one step on every fight
that casts it: Scythe Wind's arm 5 runs `3` on Dohaty's and Tunnel B's Nova (`25` of `28`, `29`
of `32`) and `4` on Jou's (`20` of `34`), Cross Beam's arm 5 mostly `2` on Curry Devil's, `3` on
Verial's and `3` / `4` on Lucifer's, and the single-fight arms (Element Change's arm 1, Megaton
Press's arm 15, Void Accessories' arm 4) change step inside the arm. So no table entry moves. The battle frames do not carry the score's note-on bursts the field's do: on a
`--calc-clock` recording of Caruban's Fire Breath, `38` of `379` vsyncs key notes, and the `10`
frames whose work spans a vblank keying two to eight cost `-5` to `+20` hblanks against their
neighbours, `+1` on the mean, where the field term would add `5` to `18`.

So the census pricing is not where a plain film's step parts from retail's: a plain film reads
retail's step frame by frame on `.971` of the arts frames, `.991` of the strikes', `.942` of the
enemy casts' and `.983` of the Seru films', and those losses sit in what the census does not price (an arts shout's polled
frames, the capture band's and the summons' arm tables) and in the passes after one differing
step, which the sixteen-entry ring carries for sixteen frames and the trajectory carries after.

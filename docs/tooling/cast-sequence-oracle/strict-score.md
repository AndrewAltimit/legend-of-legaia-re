# Cast-sequence oracle: the strict score and the step agreement table

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the strict film score, the rand ledger, the step agreement table and the cost model on retail's trajectory.

## The strict film score

The image score `within` measures what a player would notice in a still. A film's mean of it
hides short faults: Kemaro's spear missing for two passes leaves the film at `.9997`. The
strict score compares the same pairs pixel by pixel and lists the worst moments. It does not
change `within` or its baselines.

### Pixels

Each pair carries `exact` (pixels identical to retail's as 15-bit words) and `step` (every
channel within one 5-bit step), the
[stills' pixel scores](../retail-compare/image.md#the-pixel-scores), and `moved`: the pixels past
one step whose retail colour is on a neighbouring engine pixel, which means an edge or a texel out
of place. The loss is therefore split into colour arithmetic (`step - exact`), placement (`moved`)
and colours that the engine does not draw there (the rest).

### Moments

Consecutive passes under one state or arm with `step` below `.98` (two steps off on more than
`1433` pixels) group into one entry: the vsyncs and ticks it spans, its weakest pass and that
pass's scores. Its `rank` is `(1 - worst step) * sqrt(vsyncs)`, so a short, large fault ranks above a long,
faint one.
`moments.png` holds the weakest pass of each.

### Blank frames

White and dark pairs stay out of the means, as they do for `within`. They do count in the moments,
because a flash that only one side shows is a fault. Frames of a CD-seek wait that the engine's
drive answered sooner (`DriveHold`) count in neither. A pair inside a screen fade is a scene pair.

### Pass check

A pair that is one pass off looks like an engine fault, so each pair is checked in two ways.

- The battle frame driver draws `rand()` at the start of every pass, so two passes that end
  with the same seed word are the same pass of the same fight (`same_word`). On a
  forced run the opening words always agree, and the check covers only the pass's own
  draws.
- The engine's two passes either side are scored too (`near`). Where one beats the pair by `.02`
  of `exact`, the pair is marked `shift`, which means a clock offset.

### The rand ledger

The generator is an LCG, so the number of steps between two words is the number of draws
made between them. The ledger aligns the two sides' passes as the frames are aligned
and lists each split: a pass that opened on one word and closed on two, with
both draw counts, or a key the sides ran for different pass counts. Retail's
word for a pass is the one on the row its `VSync` wait ended on, not the last
row of a frame-counter value (a pass longer than a vsync has drawn by then). On
a free run, look at the first split, because every later pass starts from another word. Each split
is a fault, even if the picture matches.

`--rand-force` opens every pass of a film on retail's word, in every state and not the module
bands alone (`--rand-track`). The differences that remain come from drawing and timing, and
the difference between the scores with and without it is the effect of the random stream. Make the free run as well, because forcing hides a
wrong draw count from every later pass.

A `--physical` film starts between two passes, and its recording's first row can already read the
phase that pass moves to, so the state's own word stands on an `opening` line, which the first
pass takes under any key. The pass that deals the next fighter's action opens under `0x5A` in
retail and under `0` in the port, so its word stands on a `turn` line. If the forced score is below the free one, the fault is in the track.

<a id="the-one-configuration"></a>

### Configuration

The score is valid only if both sides drew under these settings. The recorder writes the settings
that the child runs with (`engine/config.txt`, off the live renderer, options and world, not its
arguments), the recording's own logs name the emulator, and `StrictConfig` compares them. Any
other score is printed as `NOT STRICT` with the reason, and `film-strict.py` leaves the film out.

| Setting | Required |
|---|---|
| Recording | PCSX-Redux, its software renderer, an unpatched disc; the CPU core is reported, not required |
| Session | `--retail`, every option at its retail pin, no enhancement on, no world toggle off retail |
| Raster | PSX mode on the native `320x240` target, the PCSX-Redux rule (`PsxTexelRule::PcsxRedux`) |
| CD timing | PCSX-Redux's |
| Environment | no `LEGAIA_*` variable inherited from the shell, no `--engine-env` |

The environment is listed because the child inherits it unfiltered. Two things are not fixed: the
emulator's build, which the recordings do not name, and the GPU adapter that the child draws on
(`adapter`).

### Ranking a set

```bash
scripts/ci/film-strict.py captures/films/enemy --forced captures/films/enemy-forced --out moments.tsv
scripts/ci/film-strict.py captures/films/enemy-forced --check baseline.json
```

The tool prints each set's scores, one list of the worst moments over every film, and the splits.
`--check` holds films to a baseline `--bless` wrote: a film may lose `.002` of `exact` or `step`,
its worst moment may not rank `.05` higher, and it may not hold fewer frames identical to
retail's. One binary gives a film the same score on every run. The margin allows a change that moves one
polygon's rounding. A film run on other words or steps than its baseline's fails.

`film-strict.py --gate --out DIR` is the full gate's step. It films the Seru, enemy, arts, strike,
item, reaction and situations sets (`GATE_SETS`) forced, on retail's steps, from the recordings on the machine, and holds them to
`scripts/ci/film-strict-baseline.json`, whose falls need a
[ledger entry](../ratchet-integrity.md#a-baseline-may-not-loosen-silently) as any baseline's do. It
keeps each film's report and `moments.png` and deletes its frames. `--propose JSON` writes the run
as a candidate baseline. `--only FILM,..` films some of the gate's films the same way and holds them
to their own rows; `--engine-env K=V` films them with a setting, the correction run a
[film claim](../pixel-reasons.md#adding-a-reason) is measured on, held to no baseline.

Of the strike set the gate films `50` of `170` (`GATE_FILMS`): one fight for each battle stage,
and every fight that a rule shared by many was read from. `--sets SET,..` films whole batch files of
`scripts/ci/film-sets/` the same way, so `--gate --sets strike` is the run to make after a change
to a battle body, a reaction or a spark. A film with a baseline row is held to it, and one without
is scored. The baseline also holds the sets the gate leaves out: `seru-level`, `monster-reaction`,
`monster-death`, `enemy-gaps`, `enemy-seats` and the rest of `strike`. The gate prints how many of its films it did
not run.

### Reusing an earlier run

```bash
scripts/ci/film-strict.py --gate --out target/films-b --reuse target/films-a
```

Between two merges, `--reuse DIR` takes a film from an earlier `--out` directory when nothing the
film is made from has changed, and films the rest. Each film's directory has a `film-key.json` with
one digest per input ([`film_reuse.py`](../../../scripts/ci/film_reuse.py)):

| Input | How it is compared |
|---|---|
| `legaia-engine`, `pcsxr-state` | the binary's bytes |
| The driver and every script it imports | bytes, with the Python version |
| The film's line and `--engine-env` | text |
| `LEGAIA_*`, `WGPU_*` and the graphics driver's variables | text |
| `scenarios.toml`, the save states the film reads | bytes |
| The recording and the `--cast-ram` capture | bytes; the raw frames by size, inode, mtime and ctime |
| The disc image and the extracted tree | size, inode, mtime and ctime; `PROT.DAT`, `SCUS_942.54` and `CDNAME.TXT` by bytes |
| The graphics driver and the kernel | their version text |

For each film the run prints `taken over`, or `filmed` with the names of the inputs that changed.
The report has a digest too, so an edited report is not reused. `film-strict.py --self-test` changes
each input in turn, with its mtime restored, and checks that the film is refused.

A reused score says nothing new about the engine, so the full gate does not pass the flag, and
`film-strict.py` refuses it together with `--propose`, `--bless` and `--page`.

The engine's binary is the smallest unit the key can use. A list of the code each film ran would
allow finer reuse, but it would miss a change to a constant, a type's layout, a table or a branch
that starts to be taken, and each of those can change a film that never ran the edited line.

## The step agreement table

[`film-step-agreement.py`](../../../scripts/ci/film-step-agreement.py) compares the frame steps
that each side ran, for every film of a run:

```bash
scripts/ci/film-step-agreement.py captures/films/arts captures/films/strike captures/films/seru captures/films/enemy
scripts/ci/film-step-agreement.py captures/films/enemy --films     # the bands that differ, largest loss first
scripts/ci/film-step-agreement.py captures/films/strike --costs /tmp/costs.tsv
```

Both sides are read on the game clock (a retail frame counts its step however many vsyncs it ran,
an engine tick past its frame's step counts nothing), over the span both recorded. A band is an
action state or a group of them: the strike states, the cast states, the capture band `0x70`, the
Done band. Per film and band the two sides' game time is spread over the steps, the agreement is
the overlap of the two spreads, and a set's figure weights each band by retail's game time in it.
`--costs` writes every unloaded retail frame's ring entry with the fight's living party and
monsters, the rows a cost term is fitted on. The table does not fail a
commit. The bands that differ most are the enemy set's: state `0x71`, the cast states `0x2B` to `0x2E` and the capture band `0x70`; on the
party's side, the arts' strike state `0x20`.

### Findings on the frame-cost model

The table and its recordings show the following (grade `capture`):

- **Voice lines.** A voice line that has ended does not load the Done band. The port's frames
  under a line run their step where retail's run six to nine vsyncs, so a line
  timed on vsyncs alone outlasts the cast and loads the HP-bar settle. Retail's
  settle is not loaded (a handful of full-party `0x51` frames read the clamp, in
  films whose line starts late in the action). The port counts the line a second
  time on retail's frames and loads the Done band only with what that count has
  left ([the frame
  step](../../subsystems/battle-stage-camera/frame-cost-gpu.md#a-voice-line-loads-no-done-band-frame)).
- **Polygons.** A frame's cost follows the number of polygons it links, shot by shot. Against the
  polygons the engine's window links on the paired tick
  (`LEGAIA_DIAG_GPU_COST`), retail's unloaded frames on the arts and strike
  films read `35 + .181` hblanks a polygon with rms `39` hblanks, held out by
  film; the action-state table reads rms `84`. Eleven enemy films' Done-band
  settles cost `300` to `688` on a full party and track the linked count (`1481`
  to `3424`) at `.19` a polygon, where the table says `595` for all of them. One
  table row cannot represent both stages of a cast: `bylon_gimard_v2_tail_fire`,
  Tail Flare's cast with the same party on another stage, costs `440` to `464`
  on frames the table prices `605`, where `jou_gimard_v3_tail_flare` runs every
  `0x2B` frame on step `4`.
- **The linked count** has to be counted from world state, because no simpler quantity
  predicts it. `LEGAIA_DIAG_CAST_BODIES=1` writes `bodies.csv` beside the engine recording
  (every body a tick: drawn, triangles, position), and world-side terms fitted
  to the window's linked count (the drawn bodies' triangles, those weighted by
  how much of each body the camera holds, the ground grid's drawn cells) explain
  none of it held out by film. They miss the stage, whose meshes link
  `900` to `2600` polygons from shot to shot. The
  primitives are therefore counted from world state through the dispatcher's rules, which
  `legaia_engine_scene_host::battle_link_census` does on every host ([the census](../../subsystems/battle-stage-camera/frame-cost-census.md#the-census));
  with `LEGAIA_DIAG_GPU_COST=<path>` the window logs it by class beside its own
  count.

<a id="how-much-of-the-image-gap-is-the-step"></a>

### Share of the frame step in the image gap

Filming the enemy set with `--retail-steps` (each engine frame on the recording's own step, a
harness seat) removes almost all of the loss in the lowest rows (Zeto's Poisonous Bubbles, Ironman's Jagged
Earth, Orb's Jewel Beam, Kemaro's strike). Each of these loses its score to one frame: retail runs a `0x2B` (or
`0x20`) frame one vsync longer than the engine (Ironman's `730` and `766`-hblank frames take four
vsyncs where the engine prices `722` and `720`; Zeto's takes three at `535` where the engine's reads
`508`), and every later frame boundary is then a vsync off retail's. On a close-up shot that one
vsync accounts for the whole loss: the camera, the bodies and the module's parts agree on the game
clock, and the low pairs are the ones where the engine has flipped and retail has not. Look for a
difference in the drawing only in the rows that stay low with `--retail-steps` (grade `capture`).

### The cost model on retail's trajectory

In the table above, the two runs differ from their first differing step on, so it does not show
whether a later difference comes from the cost model or from the changed trajectory.
[`film-step-model.py`](../../../scripts/ci/film-step-model.py) reads `--retail-steps` films instead:
the engine runs every pass on the recording's step and still prices each pass under both pricings
(`p_leaf`, `p_derived`, the raw push `p_raw` and what priced it, `p_kind`), so the step rule can be
replayed over the engine's prices on the trajectory that both sides ran. Only census-priced passes
take the engine's price; a pass a clip's polls load, an arm table or a state table prices, and a
frame retail's ring clamped keep retail's own entry. Only an entry of exactly `0x2BC` is the clamp's:
one of `701..0x2CF` is a raw frame cost and is scored, and those are the frames on the `0x2D1` rung.

The same row holds the leaves' opt-in terms of that census whether or not their toggles are up
(`p_hud`, the HUD's packets; `p_builds`, the effect nodes' ring builds in hblanks; `p_trail`, a
weapon trail's sweep over its fitted unit), so one set of `--retail-steps` films prices every
combination of them. The
[grounded table](../../subsystems/battle-stage-camera/frame-cost-grounded.md#the-grounded-table)'s
price of the census rides beside them whichever pricing the push takes: `p_grounded` in hblanks,
`g_terms` its terms in cycles (`grounded_cost::GroundedTerms::columns`) and `g_world` the world's
counts behind them (the seated actors, party seats, live parts, HUD packets and walker branches,
and last the standing seats, the drawn ones and the parts the frame opened on),
with the census's own (`g_census`: the leaves' path cycles, the groups, the draws' and decodes'
cycles) in `units.csv`. Paired with the retail interpreter's parts of the same frame
(`retail-exec battle-cost --mode parts` on the film's library state, or on a state `LEGAIA_RAM_AT`
writes inside it), each term is held against retail's own routine.

```bash
scripts/ci/film-step-model.py captures/films-rs/arts captures/films-rs/strike captures/films-rs/enemy
scripts/ci/film-step-model.py captures/films-rs/enemy --edges   # each pass off retail's step, by its knife edge
scripts/ci/film-step-model.py captures/films/enemy --plain      # a plain run, frame by frame
```

#### Pairing of passes

The tool pairs by three rules. A push row (where `pushes` changes) is the push of the pass
that opened on the push row before it, because the scene host closes a pass at the head of the next tick
([the census](../../subsystems/battle-stage-camera/frame-cost-census.md#the-census)). The step on the
push row (`cam.csv`) is already the next pass's, the one the push decided, so a pass's own step is
the one on the row it opened on. And a pass pairs with the retail frame that ran its step and left
its state (a frame's last row): engine pass `arm + i` runs the track's frame `i`, `arm` the offset
where both keys meet. If frames were matched on the step alone, a run of equal steps would leave the offset undetermined, and
each frame's cost could be compared with the price of the pass before. The same
rule replayed over retail's own entries (`retail_ring`) gives retail's step on `.999` of passes, which is
the highest agreement that the pairing allows.

#### Precision

Two PCSX-Redux recordings of the same arts films agree on `.9993` of steps and their frame costs on
`1.3` hblanks rms, so the cost model can in principle place a frame within a few hblanks of an edge. Its limit is
the interpreter's precision (`4.6` hblanks rms with the interrupts,
[the derived pricing](../../subsystems/battle-stage-camera/frame-cost-census.md#the-derived-pricing)).
Most passes off retail's step have retail's own deciding entry within `20` hblanks of the edge. The
larger misses are level offsets: Zenoir's Fire Claw prices its first nineteen `0x2B` frames `15` to
`22` over retail's `495..510`; Caruban's Fire Breath carries the same offset over its `0x28..0x2B`
opening (`+13` to `+26`) and runs `15` to `58` under through the flame; Doomsday's Done band holds
nine `0x51` frames at `531..538` where the engine prices `484..493`.

#### Plain runs

A plain run pairs by key instead, the `n`-th engine pass under an action state
and arm with retail's `n`-th frame under it, and the key is the state each
side's own pass left. A recording's row is sampled at the vblank, so a frame's
first row holds the state from before its SM ran: a `--cd-trace` recording
places the SM's state store some `15` hblanks after the frame's `VSync` return
(`garmel_zeto_pre_call_wave__55`'s `0x0C` to `0x28`), behind the row. A frame is
therefore keyed on its last row. On capture-band casts with `--cd-trace`
recordings the module's `CdlReadS` goes out `22` to `43` hblanks into the frame
that runs the cueing arm, which the polls load (`300` to `926` `GetlocL` /
`GetStat` pairs), and the engine loads the same pass, the one its cue is raised
on.

Keyed that way, the first pass off retail's step on an enemy cast is most often an arm table's,
then a loaded frame's price, then the census's. The arm tables' misses are of two kinds:

- A line-clamped arm runs `4` a few passes past retail's drop (White Shield's arm 2, Mystic Shield's
  arm 5): the engine's window holds the line's vsyncs (`500` against Call Wave's `497` from
  `CdlReadS` to `Pause`) but its loaded frames run shorter than retail's, so more passes fit inside
  it.
- An arm on the `0x2D1` edge splits by fight: Big Wave's arm 8 costs `670..693` on Zeto's recording,
  step `3`, and the clamp on Slippery's, step `4`; the census prices it near `900` on both, so neither
  a table step nor the census gives the right step. No arm that the recordings run off its table has
  the same step in every fight that casts it (Scythe Wind's arm 5, Cross Beam's arm 5), and the single-fight arms
  (Element Change's arm 1, Megaton Press's arm 15, Void Accessories' arm 4) change step inside the
  arm, so the table entries are unchanged.

The battle frames do not carry the score's note-on bursts the field's do: on a `--calc-clock`
recording of Caruban's Fire Breath, `38` of `379` vsyncs key notes, and the frames whose work spans
a vblank keying two to eight cost `-5` to `+20` hblanks against their neighbours, `+1` on the mean.

The differences of a plain film therefore do not come from the census pricing. They come from what
the census does not price (an arts shout's polled frames, the capture band's and the summons' arm
tables) and in the passes after one differing step, which the sixteen-entry ring carries for sixteen
frames and the trajectory carries after.

# Frame step: the party arts' films

Part of [battle stage and camera](../battle-stage-camera.md). Case notes: what separates the films of the party's arts from their recordings.

On a plain run the port gives `.983` of the arts films' frames retail's length. The frames it misses cost within a few hblanks of a step threshold, and most come from the [per-fight offset](frame-cost-fight-offset.md) that the strikes show too. The measurements are on PCSX-Redux's timing, which the recordings were made on.

Terms: a *hblank* is the unit of cost, `263` to a vsync. A *pass* is one run of the battle's per-frame logic, and its *step* is the number of vsyncs it lasts. The step is set by the dearest of the last sixteen frame costs (the *ring*), at thresholds of `0xF1`, `0x1FF` and `0x2D1` hblanks. The rest are defined in [frame cost vocabulary](frame-cost-census.md#words-the-pricing-passages-use).

## What is left

The voice lines and banners of the arts are timed on vsyncs. If the port's frames are shorter than retail's, the voice and the banner outlast the action.

What is left of the arts films (`scripts/ci/film-sets/arts.txt`) is the frame step, and within the step a few passes whose price is within a few hblanks of `0x2D1`, the cost at which a frame takes one more vsync. On the recording's own steps (`--retail-steps`) the set reads `.9944` against `.9835` plain, so the step is worth about `.011` of the set's image. Every cue of the set lands, Tri-Somersault's `0x019` and Super Ironhead's `18` included.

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

## The passes that are off

Of the `45` plain passes off retail's step:

- `13` are frames retail runs over `0x2D0` that the census prices under it: Heaven's Drop, Tri-Somersault's one pass at `713`, the Chains' `0x1F` at `719`, and the first loaded pass of a seeking shout.
- `30` are frames retail runs at `676..719` that the census prices `721..750`: Heaven's Drop, the Flying Knees, the Chains' and Tri-Somersault's `0x20`, and Dragon Fangs' lone ghost. The cause is the HUD an arts frame shows and the fight's own offset.
- `2` are at the `0x1FF` threshold in the Done band.

Heaven's Drop accounts for `16` of them (`13` with the opt-ins). Its late `0x20` frames price `20` to `35` over retail's `687..716` through the dead target's sink. The counts and the walk's own cost match the interpreter's, and the excess is in the leaves' triangle prices ([compensating errors](frame-cost-leaves.md#what-the-fitted-prices-trade)).

The HUD an arts frame shows is two plaques, where the leaves' intercept holds a strike's. The HUD and list-walk terms stay opt-in because two strike films fall by more than `.01` with them ([HUD packets](frame-cost-hud.md#the-hud-a-frame-shows)). Neither fall comes from a wrong price in those terms. Frog's strike is at the `0x1FF` threshold under the second blank's interrupt and agrees with retail's step on more passes with the terms than without. Neo Grude's frames price over retail's before either term ([the interrupts at a vertical blank](frame-cost-leaves.md#the-second-blanks-gap)).

## Terms that price an arts frame

The census and the span law price these frames, both on by default (`WorldToggles::battle_poly_frame_cost`, `battle_frame_span_law`), with the arts shout's seek timing (`World::time_arts_voice_seek`). A *shout* is an art's voice clip, and a *polled* frame is one the clip's CD polling stretches.

| Term | What it adds |
|---|---|
| The polygons a shot links | Retail's unloaded frames on the arts and strike films read `35 + .181` a linked polygon (rms `39` hblanks, the step right on `.93` of frames held out by film) against the table's rms `84` and `.76`. The enemy casts' Done-band settles run from `300` to `688` on a full party along the same line. This is the [census](frame-cost-census.md#the-census), on by default on both hosts. |
| Ring builds | Frost Breath's eight `0x20` passes carry two texture-`1` ring builds at `38928` cycles each, `36` hblanks ([the ring builds](frame-cost-cd.md#the-ring-builds)). |
| Weapon trail | Tri-Somersault's slow-motion `0x1E` passes carry Vahn's sixteen-step sweep, sixteen keyframe decodes a frame, `81` to `106` hblanks where the unit priced `43` ([weapon trail sweep](frame-cost-hud.md#a-weapon-trails-sweep)). |
| A close shot's base | `battle_jou_party_gala_super_ironhead_super_open`, with one Theeder alive, costs `442` hblanks a bare `0x1E` frame, where the action-state table's full-party row is `622`. The census counts what the shot links, so the film is off retail's step on only `2` of `223` frames, both within `25` hblanks of a threshold. |

Grade `capture`.

## The Super Arts' return

The return state `0x20` of a Super Art opens in slow motion, with the ground grid's gate closed and the backdrop pair fading. The share charged for the backdrop follows the grid's gate, because what it pays for is the grid's walk ([the grid share](frame-cost-leaves.md#the-backdrop-share-is-the-grids-walk)). `--cd-trace` recordings read the return's frames at `2.78` times the leaves' work, and every frame that draws the grid at `3.11`. Charged on the backdrop pair's flag, those frames would pay for a walk they do not make.

With the share on the gate, Dragon Fangs' return runs its polled passes on retail's lengths (`.939` against `.923`), Heaven's Drop reads `.987` against `.973` and Super Ironhead `.996` against `.985`. Grade `disassembly` for the gate, `capture` for the ratios and films.

## The commit that issues a shout

The commit pass that issues a shout itself costs over `0x2D0` (Tri-Somersault's `--cd-trace` recording issues `SeekL` inside frames `1509` and `1539`), and the seek timing loads it ([an arts shout's seek](frame-cost-cd.md#an-arts-shouts-read)). On Slash Kick and Sonic Javelin the shout's first polled frame takes `6` and `7` vsyncs on both sides and the next `8`, but on step `3` where retail's runs `4`. Retail's commit frame there costs over `0x2D0` (Sonic Javelin's `737` on a `--cd-trace` recording, `8` hblanks of it its `CdlSetloc` / `CdlSeekL` interrupts) and the port's `714`. Grade `capture`.

## The length of a polled frame

On retail's trajectory (`--cd-trace` recordings, each engine pass on the recording's step) a fully polled frame that draws the grid costs `3.11` times the leaves' work at the median, `3.08` to `3.16` film by film, and `2.90` times its own cost less the CD interrupt spans on every film. Each loaded pass is close to a threshold at either ratio: Super Ironhead's first shout prices three frames `1565..1581` where `1558` separates six vsyncs from seven, and a frame a vsync long moves every later pass boundary under the line. The ratio is `frame_clock::ARTS_SHOUT_CENSUS_RATIO_MILLI`:

| Ratio | Frames on retail's vsync count, over `356` | Plain run |
|---|---|---|
| `3.1` | `.86` | set mean `.9821` at `3.11` (Tornado Flame `-.0196`, Dragon Fangs `-.0104`) |
| `3.2` (the default) | `.77` | reads better ([window of a shout](frame-cost-cd.md#an-arts-shouts-window)) |

A module line's polled frames take the same share of the CPU as a shout's. The lines differ in the census's work ([the share of the polls](frame-cost-cd.md#the-polls-share-is-one-law)). With the effect nodes' ring builds and the far-arm parts priced, `3.2` times the leaves' work reads the enemy lines' fully polled spans on retail's count for `.634` of `6200` frames against `.432` ([the ring builds](frame-cost-cd.md#the-ring-builds)). Grade `capture`.

## Where a shout's polls end

The stop watch pauses the drive `13.7` vsyncs plus `12` a thousand of the span after the clip's span, counted from its `CdlReadS` (twenty-six shouts of the arts films' `--cd-trace` recordings, spans `44` to `366`). On a seeking shout the read goes out `3.20` vsyncs after the seek. The port's window ends there, to the hblank, and the pass the `Pause` lands in runs its remaining work at full speed.

The image channel pairs on the game clock and does not move (`.9835` against `.9834`). Over the films' `65` strike-state segments the port's ticks are `52` vsyncs from retail's summed film by film, against `123`, and total `8936` against retail's `8938`. Grade `capture`.

## The length of a voice line in passes

A frame under the polls takes `6` to `9` vsyncs on the recordings and `5` with the span law off. Without the law, Tornado Flame's `357`-vsync line therefore covers about `50` of retail's passes and `70` of the port's. Its return state `0x20` runs on under the polls and reads `.795`, and the *HYPER ARTS!!* banner, timed on vsyncs, outlasts retail's against the action. The [span law](frame-step.md#a-frames-span) prices the span and is on by default.

Tri-Somersault's cue `0x019` falls between cursors `186` and `192` of the Somersault clip, a `6`-tick window. Retail reaches it one pass after the first lone ghost, because the frame after that ghost runs step `3` (cursor `+18`, not `+24`). The port runs that frame on step `3` and the film plays all `28` cues. Grade `capture`.

## Explanations ruled out

All graded `capture`.

- A missing draw term behind the lowest rows. On the recording's steps Dragon Fangs reads `.997` with its return state at `.995` or over, so neither a separation push (`FUN_80050BB8`) nor a missing effect separates its return from retail's. Its one plain pass off retail's step is the lone-ghost pass ([the knife edge](frame-cost-hud.md#the-knife-edge-on-retails-own-code)): `716` on retail, `745` on the leaves and `738` with the opt-in terms, on a stretch the fight prices `13` to `22` over retail on either side. The clip runs a game tick ahead from there to the Done band. The lowest parts left on those steps are the opening pairs of films that begin inside a shout (Flying Knee's `0x1F`, `.923` over `23` pairs).
- Charging the commit's three CD interrupts to the cue pass. It gives Sonic Javelin retail's step, and the film falls from `.9664` to `.9506`.
- Predicting the linked polygons from body triangles, their on-screen share and the ground grid's drawn cells, which are the counts the world holds. They do not predict the linked count held out by film ([the step agreement table](../../tooling/cast-sequence-oracle.md#the-step-agreement-table)).
- Counting a voice line's span in passes off the action-state table's work, each loaded pass draining the line by the vsyncs retail's frame would take. The enemy sample's step agreement reads `.860` against `.817` without it, and its films `.9388` against `.9417`. The table's work is too far from a frame's own, and Aluru Cannon's `0x2B`, loaded through all of retail's `317` vsyncs, runs out of line early. The same count holds in one narrower case, read only at the Done band ([spent voice lines in the Done band](frame-cost-gpu.md#a-voice-line-loads-no-done-band-frame)).
- The ring-build and far-arm terms on enemy lines as they are. Filmed, they move the four sets by `-.0056` summed over `226` films, and with the polled-leaf price Call Wave's arm 3 falls (`-.046` lone target), because its image follows the pass the line ends on. The terms need the line's end to be right to the pass first.

## Next step

Remove the strikes' [per-fight offset](frame-cost-fight-offset.md), which is what keeps the HUD and list-walk terms from being on by default. The passes left after that are within a few hblanks of a threshold and have no term of their own.

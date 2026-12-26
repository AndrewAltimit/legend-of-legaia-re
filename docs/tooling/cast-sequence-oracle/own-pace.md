# Cast-sequence oracle: films on the port's own pace

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): how far a battle action drifts from
its recording when the port paces it by its own frame prices.

The [strict films](strict-score.md) run the port on retail's frame steps and `rand()` words, so they
test drawing and state and say nothing about pace. `scripts/ci/film-pace.py` runs the same recordings
on the port's own steps and its own random stream. It scores the battle film sets and ranks the films.

## Running it

```bash
scripts/ci/film-pace.py --out DIR --jobs 8                      # every set, then the ranked table
scripts/ci/film-pace.py --out DIR --only FILM,FILM --pictures   # with the picture score
scripts/ci/film-pace.py --out DIR --engine-env LEGAIA_BATTLE_GROUNDED_FRAME_COST=1 --against OLD.json
scripts/ci/film-pace.py --out DIR --score-only --against OLD.json
```

A run writes `DIR/pace.json`, one row a film, and `--against` lists every film that moved between two
of them. The child writes its rows without drawing (`LEGAIA_DIAG_CAST_SEQ_EVERY=0`,
`LEGAIA_DIAG_PIPELINE_THREADS=0`), so a film costs a few seconds. `--pictures` draws, at several
times that. The tool is a report and has no ratchet.

A short summary of a full run is committed in `scripts/ci/film-timelines.json`, for the speed group
of the site's home page: the widest drift of each film with and without the vsyncs a frame ran past
its step, both lengths, and where in the film it drifts. `film-timelines.py --from pace=DIR` refreshes it ([timelines](../score-distribution.md#timelines)).

## Reading it

Both sides are laid over each other once, on the first frame the film pairs, and compared vsync
against vsync from there on.

| Column | Meaning |
|---|---|
| drift | Mean distance, in vsyncs, between the frames the two sides show at the same vsync. |
| worst | The widest distance. |
| game | The drift with the vsyncs a frame ran past its step left out on both sides. |
| over | Vsyncs the action's frames ran past their step, retail and port. |
| length | Vsyncs from the first frame to the Done band, retail and port. |
| steps | Share of vsyncs on which both sides run the same frame step. |
| camera | Share of vsyncs whose camera words differ. |
| cues | Widest offset of a matched sound cue in vsyncs, and the unmatched ones. |
| parts at | The state or arm whose length first moves the drift. |

`drift` and `game` part under a voice line. The CD stop watch polls the drive for as long as the line
plays, and on PCSX-Redux those polls take about two thirds of the frame, so a summon there runs far
past its steps. A console's polls take about a ninth. For a summon or an enemy cast, `game` is
therefore the figure that carries over to a player's session, and `drift` mostly measures the
emulator's drive.

A film marked `*` runs other states than retail's, because a hit or a reaction was rolled off another
random word. What follows the first such state is another turn and says nothing about a price.

The port runs on PCSX-Redux's timing here because the recordings are PCSX-Redux's. The timing of a
play session is measured by [the play-clock films](play-clock.md).

## Where the pace parts

A film's step is the highest of sixteen frame costs against three thresholds
([frame step](../../subsystems/battle-stage-camera/frame-step.md)), so one frame priced across a
threshold holds the wrong step for sixteen passes. The costs of the two sides can be compared pass by
pass: a pass draws `rand()` at its head, and two passes that hold one word are the same pass.

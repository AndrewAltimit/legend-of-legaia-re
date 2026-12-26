# Score distribution

The site's [score distribution page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/score-distribution.html)
lists how the port scores against the original game, measure by measure, with
the recordings that differ most first. The home page gives the count of
recordings that match in each measure; that page lists the ones that do not.

The page is generated every time the site is built, so this document has no
figures. In a checkout, `python3 site/_scores.py` prints the score tables as
Markdown and `python3 site/_measures.py` prints the counts.

## What it shows

| Section | Read from | Score |
|---|---|---|
| Retail-compare stills | `scripts/ci/retail-compare-baseline.json` (`pixels`, and the `image` channel of `states`) | Identical pixels per still, by score band and by class of state, and the lowest-scoring stills with their block score |
| Film block scores | `scripts/ci/film-image-table.tsv` | The block score per film of the four cast sets, on the engine's own frame timing ([image table](cast-sequence-oracle/image-table.md)) |
| Battle-end films | `scripts/ci/battle-end-baseline.json` | The block score of each battle-end film |
| One section per measure of the home page | The baseline of that measure, and `scripts/ci/film-timelines.json` | The count, the recordings by how much differs, and the list of those that differ |

Only the retail-disc states are read; the states made on a patched disc
(`patched_states`) are left out. The home page's figure leaves them out too.

## The home page's comparison

`site/_measures.py` builds the home page's comparison section and the measure
sections of the score page. Its groups are questions a player would ask, and
each measure counts the recordings that match, out of the recordings compared.

| Group | Measures | Clock and random numbers |
|---|---|---|
| Can I play it to the end? | [Full-game ladder](full-game-ladder.md) runs that stop early | The port's; nothing is compared with retail |
| Does it look the same? | [Still pictures](retail-compare.md) | One instant, set up from a save state |
| Does it move the same? | [Strict battle films](cast-sequence-oracle/strict-score.md#the-strict-film-score), [walk, menu and minigame films](walk-film.md) | Retail's frame steps and random words |
| | [Cutscene cameras](walk-film.md) | The port's |
| Does it sound the same? | [Played sound](../subsystems/audio/pcm.md#played-sound), and the starts of effects and music | The port's for played sound, music and cutscenes |
| Do people and enemies behave the same? | [Conversations](walk-film.md), [scene casts](npc-casts.md) | The port's |
| | Walking into the player | Retail's |
| Does it run at the same speed? | [Battle films on the port's own pace](cast-sequence-oracle/own-pace.md), cutscene lengths | The port's |

The same battle recordings appear twice on purpose. On retail's frame steps and
random numbers they test drawing, and most of them agree. On the port's own
they also test pace, and fewer do.

The speed group counts drift on the game's clock, which leaves out the vsyncs a
frame ran past its step on both sides (`game` in
[own pace](cast-sequence-oracle/own-pace.md#reading-it)). PCSX-Redux spends about
two thirds of a frame on disc polls under a voice line and a console about a
ninth, so with those vsyncs counted a summon's recording falls many seconds
behind the port. The page states that figure beside the count.

A battle film on the port's own random numbers can roll another hit or reaction
than its recording. Its drift then measures the roll, so it is counted as
differing and listed as not comparable.

Two parts of the section are written by hand, in `site/differences.toml`: plain
titles and known causes for single recordings, and the list "What still
differs". They have no figures. An entry shows only while its recording differs,
its measure has a miss or its row is in the
[open register](../reference/open-rev-eng-threads.md), and
`python3 site/_measures.py` names the entries that no longer apply.

## Timelines

A strip shows where in a recording the port differs. The recording is cut into
80 equal parts, and each part has a bar whose height gives how much differs
there. `scripts/ci/film-timelines.json` holds the strips as one character a
part, so it has no game data. The levels, from the `LEVELS` table in
`scripts/ci/film-timelines.py`:

| Strip | What one part gives | Levels 1 to 4 start above |
|---|---|---|
| Pictures | Largest share of differing pixels in a frame | 0, 0.1%, 1%, 5% |
| Camera | Share of vsyncs with another camera | 0, 25%, 50%, 75% |
| Sound | Largest difference of a second's level | 2.5, 4, 6, 10 dB |
| Pace | Largest distance from retail on the game's clock | 0, 3, 9, 30 vsyncs |

The baselines hold one score a film, so the strips come from the output of a
film run:

```bash
scripts/ci/film-timelines.py --from cutscene=DIR --from motion=DIR   # any of the sections
scripts/ci/film-timelines.py --list-battle                           # the battle films that need one
scripts/ci/film-timelines.py --check                                 # disc-free
```

`--check` compares the file with the baselines. A strip belongs to its row when
both have about the same number of differing samples and, for pictures, about
the same score. The site leaves out a strip that
does not, and the check fails when many films of a set have none. Run the
film tool of that set again and pass its output directory to `--from`.
The home page has no side-by-side clips, because recordings of the original
game are Sony's and are never committed.

## Reading the scores

- **Identical pixels** is the share of a frame's pixels whose colour equals
  retail's. Only 100% is a match ([pixel scores](retail-compare/image.md#the-pixel-scores)).
- **Block score** is the share of `8 x 8` blocks whose mean colour is within a
  tolerance of retail's. It flags visible faults and stays high when the
  differences are scattered single pixels.
- A still is set up from a save state, and values the save cannot replay are
  copied from the capture before the frame is drawn ([copied
  values](retail-compare/seeding-timing.md#list-of-seats)). A still's score
  measures the renderer and the game state at that instant, not free play.
- A baseline changes only when a run is accepted into it, so the page shows the
  last accepted measurement, not the latest run.

The [register of pixel reasons](pixel-reasons.md) lists the measured causes of
the remaining differences.

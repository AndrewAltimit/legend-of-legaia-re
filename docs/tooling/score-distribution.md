# Score distribution

The site's [score distribution page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/score-distribution.html)
publishes the spread of the port's picture scores against the original game,
with the lowest-scoring scenes listed by name. The home page and the
[verification ladder](verification-ladder.md#what-the-headline-numbers-show)
give averages; that page shows how the scores are distributed around them.

The page is generated every time the site is built, so this document has no
figures. `python3 site/_scores.py` prints the same tables as Markdown from a
checkout.

## What it shows

| Section | Read from | Score |
|---|---|---|
| Retail-compare stills | `scripts/ci/retail-compare-baseline.json` (`pixels`, and the `image` channel of `states`) | Identical pixels per still, by score band and by class of state, and the lowest-scoring stills with their block score |
| Strict films | `scripts/ci/film-strict-baseline.json` | Identical pixels over a film's paired frames, run on retail's frame lengths and random-number words ([strict score](cast-sequence-oracle/strict-score.md#the-strict-film-score)) |
| Film block scores | `scripts/ci/film-image-table.tsv` | The block score per film of the four cast sets, on the engine's own frame timing ([image table](cast-sequence-oracle/image-table.md)) |
| Battle-end films | `scripts/ci/battle-end-baseline.json` | The block score of each battle-end film |

Only the retail-disc states are read; the states made on a patched disc
(`patched_states`) are left out. The home page's figure leaves them out too.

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

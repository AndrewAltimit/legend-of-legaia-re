# Ratchet integrity

Most of the project's checks are *ratchets*: a measurement is compared with a
baseline committed in the repository, and the check fails when the measurement
gets worse. A ratchet stops working in two cases that it cannot detect itself:
someone edits the baseline, or the measurement does not run. This page describes
the checks for both cases, and for committed figures on the site that can go out
of date.

<a id="a-baseline-may-not-loosen-silently"></a>

## Edited baselines

A change that moves a measurement also updates the baseline in the same commit
(`--update-baseline`, `--bless`). Most ratchets read inputs that a CI runner
does not have (the disc, the function dumps, the save library), so in CI they
report `SKIPPED` and exit 0. The baseline files are plain text, so CI can still
check those.

[`scripts/ci/check-baseline-loosening.py`](../../scripts/ci/check-baseline-loosening.py)
reads each baseline at a base revision and in the working tree, and compares the
numbers. A number that moved the wrong way is a *loosening*:

| Rule | Loosening |
|---|---|
| `up` | the value fell (a score, a coverage percentage, a ladder tier) |
| `down` | the value rose (a worklist, a count of unparsed bytes) |
| `absdown` | the magnitude of a signed figure whose ideal is zero rose (an audio level in dB, on either side of zero) |
| `pin` | the value changed at all (a setting of the measurement) |
| `set` | an entry was added to a list of known-bad items |
| any | a baselined key, or the whole file, disappeared |

The `RULES` table in the script says which rule each key takes. A numeric key
that no rule covers is reported too, so every new figure needs a rule.

A loosening fails unless
[`scripts/ci/baseline-loosenings.toml`](../../scripts/ci/baseline-loosenings.toml)
records that exact `from -> to` step with a reason:

```bash
scripts/ci/check-baseline-loosening.py --propose >> scripts/ci/baseline-loosenings.toml
# then write each `reason`
```

An entry matches one transition only, so it cannot excuse a later fall, and it
is never removed. The file keeps a history of every loosening, which is hard to
find in a log of squash-merged commits.

The pre-commit hook compares the working tree against the merge-base with
`main`. The `gates` job compares a pull request's merge commit against the PR
base, and a push against the commit it replaced. It needs no disc and no build.

The retail-compare baseline is one ratchet kept in two lists: `states`, the
retail-disc states, and `patched_states`, the mod states the manifest tags
with a `resident_patch` ([`retail-compare.md`](retail-compare.md#the-ratchet)).
The gate reads a `patched_states/<state>/<channel>` leaf under its
`states/...` key (`FOLD` in the script), so moving a row from one list to the
other does not count as a loosening, and a fall on either list needs a ledger
entry.

The two audio baselines are read the same way. In
[`audio-pcm-baseline.json`](../subsystems/audio/pcm.md) a channel's `*_corr` takes `up`, the
core channel's `*_residual` `down` and every `*_level` `absdown`: the level is
the difference in dB between the engine and retail, so a move from `-0.10` to
`+0.08` tightens the baseline, and a move from `-0.10` to `-0.12` or `+0.11`
loosens it. Every `audio-sweep-baseline.json` channel score takes `up`.

<a id="a-build-input-may-not-go-stale"></a>

## Out-of-date site figures

The site builds without disc data, so it renders figures committed beside the
code: `scripts/ci/progress-metrics.json` (the home page's research line),
`scripts/ci/image-port-status.json` (the per-image port table) and
`scripts/ci/film-timelines.json` (where in a film the differences fall, and
battles on the port's own pace). They are not
ratchets, since a number may move either way. They describe one version of the code,
and an old file still looks correct: valid JSON with plausible numbers.

`python3 scripts/ci/update-progress-metrics.py --check` fails when a refresh
would change either of the first two. The figures that need no corpus are always compared.
These are the verification block, the port track's counts against the `// PORT:`
tags and `port-catalog-baseline.json`, and the per-image table's input digests.
With
the dump corpus and the extracted disc present it also recomputes the corpus
tracks and, without `--skip-catalog`, the catalog tracks and the per-image
table. The pre-commit hook and the `gates` job run `--check --skip-catalog`.
To clear a failure, refresh the files on a machine with the disc
(`update-progress-metrics.py`, no flags) and commit both; the check
never rewrites them. Details:
[`disc-coverage.md`](disc-coverage.md#refreshing-the-landing-page-tiles).

`python3 scripts/ci/film-timelines.py --check` covers the third, also without a
disc. It fails when many films of a set have no strip or a strip that does not
belong to the film's baseline row; the site leaves out such a strip
([score distribution](score-distribution.md#timelines)).

<a id="a-skipped-test-is-not-a-passed-test"></a>

## Skipped tests

A disc-gated test that finds its input missing prints a skip line and returns,
and libtest reports `ok`. On a machine with no disc, every gated test passes this
way. On a machine with the disc, a test whose other input is missing
(`extracted/`, the save library, a memory-card file) passes the same way.

[`scripts/ci/run-disc-tests.sh`](../../scripts/ci/run-disc-tests.sh) runs the
workspace tests with every test's captured output kept, and
[`scripts/ci/disc-test-tally.py`](../../scripts/ci/disc-test-tally.py) reads
the log. It runs the test programs side by side
([how](build-and-test-speed.md#where-a-test-run-goes)). A skip is counted by its
program and test name, because two programs can have a test of the same name.

- A test that skipped because the disc is missing fails the run. The image is
  present, so the test is looking in the wrong place.
- A test that skipped because of another input is counted, grouped by the line it
  printed, and written to the job summary. `LEGAIA_MAX_OTHER_SKIPS` sets a
  maximum.

The tally depends on the skip line. A test that returns early without printing
one is not counted, so a gated test prints `[skip] <what was missing>`
before it returns, and names every input it lacked. If a test that needs
`extracted/PROT.DAT` did not say so, a new runner checkout, which has the disc but
no extraction, would count as a disc skip. Only `LEGAIA_DISC_BIN` counts as the
disc. A variable that points at another disc (`LEGAIA_DISC_BIN_JP`,
`LEGAIA_FANPATCH_BASE_BIN`) counts as another input.

The suite runs through this script in two places: the `disc-test` job of
`main-ci.yml` (manual dispatch, or a `disc-test` label on a pull request) and
`disc-nightly.yml`, which runs it on a schedule and skips a night when `main`
has not moved since the last run that passed. The log holds output derived
from the disc and stays on the runner.

The nightly job extracts the disc first, because about 1,500 tests read
`extracted/` and a CI checkout has none.
[`scripts/ci/extract-for-tests.sh`](../../scripts/ci/extract-for-tests.sh) keeps
the tree in a cache folder on the runner and links the checkout's `extracted` to
it. The folder's name contains a hash of the image and a hash of the extractor's
binary, so a change to either makes a new tree and deletes the old one. The files
are never uploaded, and the extractor's own output, which lists files of the disc,
goes to a log in the cache folder. The save library, the captures and the function
dumps are not in the runner's checkout, so the tests that read those still skip
there, the ladder's parts B and C among them. The job allows 300 such skips,
which is above what those inputs account for and well below what a missing tree
would add.

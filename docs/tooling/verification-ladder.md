# The verification ladder

Nothing of the original executes in the port, so a claim that the port plays
like retail is only as good as the check behind it
([why](../porting-by-reimplementation.md#fidelity-is-measured-not-inherited)).
No single check covers the whole claim. The project stacks six, each answering
one question and each blind to something the next one sees. Read from the
bottom, every rung assumes the ones below it.

| Rung | Question | Retail's side | Gate |
|---|---|---|---|
| 1. Format docs | Is the data read right? | The disc's bytes, traced to the routine that reads them | `disc-coverage.py`, `byte-account-coverage.py` |
| 2. Port provenance | Does a `// PORT:` address name the routine the Rust implements? | The executable's and overlays' bytes at the tagged address | `check-port-provenance.py --check` |
| 3. Retail kernel differential | Does the Rust compute what the bytes compute? | The routine itself, run off the disc in an R3000 interpreter | `differential-coverage.py --check` |
| 4. Retail-compare stills | Does the engine stand where retail stood, at one instant? | A save state's RAM and VRAM | `retail-compare-baseline.json` ratchet; `pixel-reasons.py` on what still differs |
| 5. Films | Does it unfold the same over time? | An emulator recording, one row a vsync | `film-cues.py`, `film-strict.py`, `walk-film-rand.py`, `battle-end-films.py`, `field-sound-films.py` and `cutscene-films.py` ratchet the discrete channels; block scores are reported against `film-image-table.tsv` |
| 6. Full-game ladder | Does the whole game play, New Game to credits, on pad input? | Retail saves at each story milestone | `full_game_baseline.toml` ratchet |

## Contents

- [Rung 1: format docs](#rung-1-format-docs)
- [Rung 2: port provenance](#rung-2-port-provenance)
- [Rung 3: the retail kernel differential](#rung-3-the-retail-kernel-differential)
- [Rung 4: retail-compare stills](#rung-4-retail-compare-stills)
- [Rung 5: films](#rung-5-films)
- [Rung 6: the full-game ladder](#rung-6-the-full-game-ladder)
- [Beside the ladder](#beside-the-ladder)
- [Why the differential is the hinge](#why-the-differential-is-the-hinge)
- [What a gate does and does not mean](#what-a-gate-does-and-does-not-mean)

## Rung 1: format docs

Every format the engine reads has a byte-level page whose layout is traced to
the routine that reads it, with a confidence level (Confirmed, Inferred,
Unknown), and a parser that the extraction pipeline and the patcher share
([format overview](../formats/overview.md)). The denominators come from the
disc: [disc coverage](disc-coverage.md) counts code bytes inside dumped
functions and entries with a known format class, and
[byte accounting](byte-accounting.md) counts the bytes a parser actually
consumes. The patcher's disc-gated oracles re-decode a patched copy, so a
writer is held to its reader.

**Blind to:** what the code does with the data. A correctly parsed table can
still be indexed, clamped or summed differently.

## Rung 2: port provenance

A port is a Rust function tagged `// PORT: FUN_<addr>`. The
[port catalog](port-catalog.md) derives what is ported and what is reachable
from those tags, and [port provenance](port-provenance.md) asks whether the
address names the routine the code implements: it ranks suspicious pairings by
signals read from the disassembly, the docs and the disc images (a routine that
shares no data address, callee or call edge with the rest of its module; one
given a defining description on two unrelated pages; a tag citing evidence its
routine's dump does not carry; a tag on an address the repo elsewhere says
starts no routine). The ratchet
`check-port-provenance.py --check` fails a commit that adds an unwaived
finding; each waiver says what the bytes showed.

**Blind to:** the arithmetic. A tag can name exactly the right routine while
the Rust under it computes something else, and every signal here passes.

## Rung 3: the retail kernel differential

[The retail kernel differential](retail-kernel-differential.md) runs the
retail routine off the user's disc in `crates/retail-exec`, a user-mode R3000
interpreter with a GTE written from the hardware documentation, beside the
Rust kernel that ports it. Both sides take the same generated inputs (caps and
empty cases included) and one scripted `rand()` stream, and the whole regions
they write are compared rather than chosen fields. Each test opens with a
`differential!` declaration naming the routines it runs; the run records every
entry it executes with the bytes there, and fails the test unless each
declared routine was entered and its bytes are the named image's.

`differential-coverage.py --check` gates the declarations: a test with no
declaration fails, and the covered count, the routine count and the declared
test count may only rise. The share of `// PORT:`-tagged addresses a
differential runs is on the site's landing page, refreshed by
`update-progress-metrics.py`.

How much of each routine the tests drive is
[branch coverage](retail-kernel-differential.md#branch-coverage), a report
over the ported arms with every arm left out carrying a scope row and its
reason. Whether a test then compares what a taken arm did is
[checked arms](retail-kernel-differential.md#checked-arms), a mutation
measurement that flips one branch on retail's side and asks whether a test
fails; it is a measurement, not a gate. One form of the rung reaches further up: the shadow walks
([the summon band shadow](retail-kernel-differential/cast-walks.md#the-summon-band-shadow),
[the tick-body walk](retail-kernel-differential/frame-steps.md#the-tick-body-walk)) run a
whole cast module beside the engine's own `World` and compare every pass, which
sees the engine's call order inside that module.

**Blind to:** when and with what the engine calls the kernel, outside the
modules a shadow walks. A routine that
matches here can still be wired a frame late, fed the wrong record, or never
called; and a routine no test runs is not checked at all
(`port-catalog.py --no-differential --live` lists the live ones).

## Rung 4: retail-compare stills

The [retail comparison corpus](retail-compare.md) seats the engine where each
retail save state stood, through the engine's own load path, and scores the
frame and the observables the state's RAM holds: scene, camera, player,
placements, music, flags, party, enemies. Per-state, per-channel scores may
only rise, and a fall goes through the
[loosening ledger](ratchet-integrity.md#a-baseline-may-not-loosen-silently).
[Capture coverage](capture-coverage.md) takes its denominator from the disc,
so the corpus is widened where no state yet looks.

The frame is drawn the way the GPU draws it: PSX mode on the native `320 x 240`
target, compared with the crop of retail's displayed VRAM, under the console's
raster rules or, for a state made in PCSX-Redux, that emulator's
([the image channel](retail-compare.md#the-image-channel)). It carries two kinds
of score. `image` is the share of `8 x 8` blocks whose mean colour is within a
tolerance of retail's: `1.000` means nothing on the picture is visibly wrong, not
that the picture is identical, and it serves as an alarm. `exact` is the share of
[identical pixels](retail-compare/image.md#the-pixel-scores), and only a frame at `1.000`
on it is a match. Each frame's `exact` is ratcheted on its own: it may not fall
by more than a small cross-GPU margin, and a frame that was identical may not lose
a pixel.

A frame below that owes an explanation for each pixel it misses.
[The register of pixel reasons](pixel-reasons.md) holds the measured ones, for the stills
and for the strict films of the next rung: a cause counts for the pixels that become
retail's when it is corrected, or that its mask covers. `pixel-reasons.py --check` fails
when a claim no longer fits its pixels, or when a set's share with a reason falls while its
unexplained pixels rise.

**Blind to:** time. A state is one instant; a cast's order, length and timing
and a walk's path between two states are invisible to it.

## Rung 5: films

The [cast-sequence oracle](cast-sequence-oracle.md) records one cast on both
sides and pairs frames on the game's own clock (the action state, then the
cast module's phase), and the [walk film](walk-film.md) does the same for a
field walk under a fixed pad schedule. Recordings carry retail pixels and stay
out of the repository. A film's image score moves a little with every engine
change, so it is reported, not gated: `film-images.py --report` reads a fresh
run against the committed per-film table
([the image table](cast-sequence-oracle.md#the-image-table)).

Three channels of a film are ratcheted, because each is discrete. Under one
pinned configuration a pixel is retail's or it is not, so `film-strict.py
--gate` films the Seru and enemy sets on retail's random words and holds their
identical pixels, their identical frames and their worst moments to
`scripts/ci/film-strict-baseline.json`
([the strict film score](cast-sequence-oracle.md#the-strict-film-score)). A cast plays
the cue retail plays, on the same clock, or it does not, so `film-cues.py
--check` holds the sound cues of the committed film sets to
`scripts/ci/film-cue-baseline.json`
([the cue ratchet](cast-sequence-oracle.md#the-cue-ratchet)), and the full gate
films a fixed set of them on every run. A cue that stops playing fails there
while the picture's score barely moves. A walk film's `rand()` word agrees with
retail's draw for draw or parts from it, so `walk-film-rand.py --check` holds
how far each field state's idle film agrees
([the rand ratchet](walk-film.md#the-rand-ratchet)).

Three film sets are ratcheted whole. `battle-end-films.py --gate` films the
battle-end set against its cached recordings and holds each film's cues and
each battle-end state's reach, length gap and `rand()` word at open to
`scripts/ci/battle-end-baseline.json`, with the image mean held inside a small
tolerance ([the battle-end ratchet](cast-sequence-oracle/battle-end.md#the-battle-end-ratchet)).
`field-sound-films.py --check` holds the field sound set's paired cue and
music edges, their widest offset and the edges the engine makes alone to
`scripts/ci/field-sound-baseline.json`
([the field sound ratchet](walk-film.md#the-field-sound-ratchet)).
`cutscene-films.py --check` holds each cutscene film's stops of the record's
program counter, its lag on the last and the widest op, and the vsyncs its
camera is off to `scripts/ci/cutscene-baseline.json`
([cutscene films](walk-film.md#cutscene-films)). All three owe
every film of their set: a film that does not record, or never reaches the
scene or battle-end state its baseline row holds, fails rather than passing on
an empty measurement.

A film also separates a wrong routine from a different deal: it logs retail's
`rand()` seed word on every vsync and can seat the engine's stream on it at a
named phase ([the rand stream](cast-sequence-oracle.md#the-rand-stream)).

A film is read on up to three seats, and each takes one cause out of its score
([the probe's options](cast-sequence-oracle.md#running-it), [the Seru set on three seats](cast-sequence-oracle/seru-set.md#the-seru-set-on-three-seats)). A plain run
paces itself: the engine's own frame-cost model decides how many vsyncs each
frame takes. `--retail-steps` runs each engine frame on the recording's own frame
step, so what is left is the game's law with the frame's cost taken out.
`--rand-track` also seats the engine's `rand()` stream on retail's word, pass by
pass, so what is left is not the deal either. A part of a film that reads low on
the plain seat alone is pacing; one that reads low on every seat is a routine the
port has wrong. The two tracked seats are harness seats, which no play path sets.

Two report-only tables read a film's pace rather than its picture.
`film-step-agreement.py` says, band by band, on how many frames the engine ran
retail's frame step ([the step agreement table](cast-sequence-oracle.md#the-step-agreement-table)),
and a walk film records retail's frame time beside the engine's
[field frame-cost model](../subsystems/engine/field-frame-cost.md#the-field-frame-cost-model)
counts and price (`LEGAIA_RC_WALK_COST=1`), which is what that model is fitted
and held out on. The [minigame film](minigame-film.md) does for a minigame what
the walk film does for a field: the dance, the Muscle Dome hub, the fishing pond
and the Baka Fighter cabinet, paired on each one's game frames.

**Blind to:** everything outside the recorded stretch, and residuals smaller
than two retail recordings of one cast differ from each other.

## Rung 6: the full-game ladder

The [full-game ladder](full-game-ladder.md) plays New Game to credits with no
human, segment by segment from retail saves at each story milestone and as one
continuous run, on pad input. Its tiers are ratcheted, and a seed set repeats
the run on other random streams.

**Blind to:** fidelity. The ladder proves the game can be finished in the
port; it compares nothing with retail, which is what the rungs below it do.

## Beside the ladder

The six rungs are the checks that stand on one another. Others sit beside
them, each on its own question, and none is a rung because none rests on the
rung below it.

| Question | Instrument | Held against | Blind to |
|---|---|---|---|
| Is the engine playing the same sound? | [Audio state sweep](../subsystems/audio/state-sweep.md), [real retail PCM](../subsystems/audio/pcm.md) | libsnd's records in a state's RAM; the emulator's recorded output | States with no recording |
| Does a run stay with retail between two states? | [Gate replay](gate-replay.md), [recomp differential](recomp-differential.md) | The engine's pad on retail, beat by beat; a recomp's trace | Report only |
| Does the page draw what the window draws? | [Host drift](host-drift.md) gates, the [host pair run](host-drift.md#the-host-pair-run) | The other host, on the same pad script | Retail |
| Does the same input give the same run? | [Determinism replay](determinism-replay.md#determinism-gate), [frame hash](frame-hash.md) | The same run, twice | Whether the run is right |
| Does a talker lose a line, or speak one retail does not? | [Talker sweep](../subsystems/script-vm/dialogue.md#the-interaction-cursor-one-record-two-consecutive-scripts) (`field_talker_sweep_disc`) | Each silent record's own bytes, every scene from every standable tile | Talks gated on anything but position and story flags |
| Does an op land on the actor it names, whichever runner steps it? | [Routing census](../subsystems/script-vm/scheduling.md#which-context-an-op-runs-on) (`field_route_census_disc`) | The dispatcher's `s5` swap, op family by runner | Ops behind talks and touches the sweep does not reach |
| Which retail routines does play run, and does the differential drive them as play does? | [Execution census](execution-census.md) | Every retail state resumed in the interpreter: entries, hits, branch directions | Code behind a CD read; leaves reached by jumps |
| Does anything panic, stall or loop? | [Soak harness](soak-harness.md) | Its own detectors | Retail divergence |
| Did a frame get more expensive? | [Cost ratchet](frame-bench.md#cost-ratchet) | Committed counts of draws, allocations, bundle bytes | Time |
| Did a baseline loosen, or a check not run? | [Ratchet integrity](ratchet-integrity.md) | Baselines at the base revision; skips counted | A value wrong when blessed |

The full list, sorted by the gap each instrument closes, is
[the coverage map](../porting-by-reimplementation.md#what-is-tested-and-the-gap-each-test-closes).

## Why the differential is the hinge

The lower two rungs are about naming: what the bytes are, and which routine a
Rust function claims to be. The upper three are about behaviour as a player
sees it, sampled where a capture happened to stand. The differential is the
first rung that runs retail's own code, and the only one that reaches inputs no
capture holds. It also settles the rung below it: a differential-run address
is reported as verified by the provenance checker
([a differential is evidence](port-provenance.md#a-differential-is-evidence)),
because the declaration's run proves which bytes executed.

Its findings show the gap it closes. Ports that read right against their
dumps, carried a correct tag and passed their own unit tests still computed
something else: a level-up applier that drew none of retail's `rand()` calls,
an arctan table rounded where retail's truncates, a stat aggregator whose
grant scan had no port behind its heading, a status tick that read the
tracker where retail reads the word
([what it has found](retail-kernel-differential.md#what-it-has-found)).

## What a gate does and does not mean

Each gate fails on its own and is committed as a ratchet that may only improve
([ratchet integrity](ratchet-integrity.md)), and a green gate means only what
that gate measures. A disc-gated test that skips for want of its data is not a
pass, and an oracle whose retail side is the engine's own model cannot
disagree with it. The method, written engine-neutral for another project, is
[the retail-oracle method](retail-oracle-method.md); the seven porting steps
these gates sit under are in
[porting by reimplementation](../porting-by-reimplementation.md).

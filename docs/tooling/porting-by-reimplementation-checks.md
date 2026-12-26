# Table of checks

Every check this project runs on the port, sorted by the question it answers.
Each row names the problem the check finds, what it compares with, what it does
not cover, and how it fails. [Checking a port against the
original](retail-oracle-method.md) explains the method behind them, and [the
verification ladder](verification-ladder.md) puts the main ones in order.

The [site
page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/porting-by-reimplementation-checks.html)
covers the same material with diagrams.

## Main checks

These six give most of the evidence that the port behaves like the original.

| What | Check | Compares |
|---|---|---|
| Stills | [Retail comparison corpus](retail-compare.md) | The engine, put in the situation of each catalogued save state ([`scripts/scenarios.toml`](../../scripts/scenarios.toml)): frame, camera, player, placements, music, flags, party and enemies. Scores are in [`scripts/ci/retail-compare-baseline.json`](../../scripts/ci/retail-compare-baseline.json) |
| Films | [Cast-sequence oracle](cast-sequence-oracle.md), [walk film](walk-film.md) | A spell, summon or monster attack, or a field walk on fixed button presses, recorded on both sides and compared frame by frame on the game's own clock. The recordings contain retail pixels and are never committed, only numbers read from them |
| Sound | [Audio-state sweep and real retail PCM](../subsystems/audio/state-sweep.md), [cue ratchet](cast-sequence-oracle.md#the-cue-ratchet) | Music and cues against what the emulator played (`scripts/ci/audio-sweep-baseline.json`, `scripts/ci/audio-pcm-baseline.json`); a film's sound cues |
| Routines | [Retail kernel differential](retail-kernel-differential.md) | A retail routine, run from the user's disc in the `crates/retail-exec` R3000 interpreter, with the Rust function that ports it, on generated inputs. The count of covered routines is in `scripts/ci/differential-coverage-baseline.json` |
| Modules | [Shadow walks](retail-oracle-method.md#shadow-walks) | A whole retail module in the same interpreter with the engine's own state, after every pass from a cast's first to its last |
| The whole game | [Full-game ladder](full-game-ladder.md) | Nothing in retail. It plays New Game to the credits on pad input, segment by segment and as one continuous run |

## The five questions

Each check answers one of five questions, and each leaves something out that
another check covers.

| Question | Compared with | Does not cover |
|---|---|---|
| Is it read, ported and wired? (steps 1 to 3 of [the method](../porting-by-reimplementation.md)) | The disc's bytes and the hosts' call graph | What the code computes |
| Is it the right routine, computing the right result? (step 2) | Retail's own routine, run in an R3000 interpreter | When the engine calls it |
| Does it look, move and sound like retail? (step 6) | Save states, recordings and the emulator's audio output | What no capture shows |
| Does it work as a program? (steps 3, 5 and 7) | The port itself: another host, another seed, the same input twice, a phone beside the desktop | Retail |
| Are the measurements sound? (every step) | Baselines at the base revision, and a count of what was skipped | A value that was wrong when it was accepted |

What each row leaves out is covered by the next row. The exception is the
fourth, which compares the port with itself. Only the second row runs retail's
code.

Checks that run retail's own code can disagree with the port in ways their
author did not expect. Checks that compare the port with itself say nothing
about retail, however often they pass.

## All checks

The last column says how a check fails. A *ratchet* is a committed baseline that
may only improve, a *test* is a hard assertion, and a *report* is read by a
person and fails nothing. *Review* marks a rule that a person applies, with no
script behind it.

### Is everything read, ported and wired?

| Problem | Check | Compared with | Does not cover | Type |
|---|---|---|---|---|
| Bytes no parser reads, code nobody dumped | [Disc coverage](disc-coverage.md), [byte accounting](byte-accounting.md) | The disc's code images and archive entries | What the code does with the data | Ratchet |
| A writer that disagrees with its reader | The patcher's [round-trip and runtime oracles](randomizer-internals.md#tests) | The patched image re-decoded; the engine's grant kernels | Retail running the patched disc | Test |
| A routine nobody has ported | [Port catalog](port-catalog.md), worklist classification | Function entries in the dumped images | Code no dump has cut into functions | Ratchet |
| A port nothing calls | [`port-catalog.py --live`](port-catalog.md#reachability-the-live-axis), live-audit triage | A call graph from the hosts' entry points | Whether a reachable port ever runs | Ratchet |
| A port no run enters | [Runtime denominator](port-catalog.md#the-runtime-denominator-replay-port-coveragepy), reach triage | What the replays executed | Paths no replay walks | Report |
| Code retail runs that no page explains | [Playthrough coverage](playthrough-coverage.md) | Retail under breakpoints on a scripted segment | Anything off the segment | Report |
| An opcode arm that looks untested | [Field-op census](field-op-census.md) | Every script carrier on the disc | Whether the port's arm is right | Report |

### Is each routine the right one, computing the right thing?

| Problem | Check | Compared with | Does not cover | Type |
|---|---|---|---|---|
| A tag naming the wrong routine | [Port provenance](port-provenance.md) | The bytes at the tagged address | The arithmetic under a correct tag | Ratchet |
| A routine that computes something else | [Retail kernel differential](retail-kernel-differential.md) | The routine itself, run off the disc in an R3000 interpreter | When, and with what, the engine calls it | Test, ratchet |
| An arm of a routine that no test drives | [Branch coverage](retail-kernel-differential.md#branch-coverage) and its scope rows | The directions retail's branches take as the suite runs | Whether the test compares the arm; whether a scope row's reason is true | Report |
| A defect in the engine's call order, or in state carried between passes | [Shadow walks](retail-oracle-method.md#shadow-walks): the band shadow, the summon walk, the tick-body walk | A whole retail module run beside the engine's `World`, pass by pass | What the walk stubs or does not stage | Test |
| A reference GTE that shares the port's defect | The interpreter's [own GTE](retail-kernel-differential.md#what-it-can-run) | The hardware documentation, not the port | Hardware the documentation gets wrong | Test |

### Does it look, move and sound like retail?

| Problem | Check | Compared with | Does not cover | Type |
|---|---|---|---|---|
| A wrong frame, camera, placement or facing | [Retail-compare](retail-compare.md#channels) state and [image](retail-compare.md#the-image-channel) channels | A save state's RAM and displayed VRAM | Time; whatever the seed installed | Ratchet |
| A moment no capture shows | [Capture coverage](capture-coverage.md) | Every scene, monster, cast and screen the disc defines | Whether a covered moment matches | Report |
| A cast in the wrong order, length or timing | [Cast-sequence oracle](cast-sequence-oracle.md) | An emulator recording, a row a vsync, paired on the game's clock | The rest of the fight; differences smaller than retail's own variation | Report |
| A pixel a film draws differently | [Strict film score](cast-sequence-oracle.md#the-strict-film-score) | The Seru, enemy, party-arts, monster-strike and item films on retail's random words, pixel for pixel | Films outside the five sets | Ratchet |
| A missed pixel with no known cause | [Register of pixel reasons](pixel-reasons.md) | The pixels each claimed cause corrects or masks, on the stills and the strict films | A cause nobody has measured | Ratchet |
| A battle's end that differs from retail | [Battle-end ratchet](cast-sequence-oracle/battle-end.md#the-battle-end-ratchet) | The battle-end set's recordings: cues, reach, length, `rand()` at open | Fights outside the set | Ratchet |
| A random draw taken in another order | The film's [rand stream](cast-sequence-oracle.md#the-rand-stream) seat, the walk films' [rand ratchet](walk-film.md#the-rand-ratchet); the differential's scripted `rand()` | Retail's seed word, logged every vsync | Draws outside a recorded stretch | Ratchet |
| A walk or camera ease that unfolds differently | [Walk film](walk-film.md) | Retail on the same state and pad schedule | Any other state or schedule | Report |
| A cutscene or field sound at the wrong time | [Cutscene films](walk-film.md#cutscene-films), [field sound ratchet](walk-film.md#the-field-sound-ratchet) | Retail's record program counter, camera and sound edges, vsync by vsync | Beats and scenes outside the sets | Ratchet |
| A run that differs from retail between two states | [Gate replay](gate-replay.md) | The engine's button presses replayed on retail, stretch by stretch | What retail would have pressed instead | Report |
| A divergence on a continuous run | [Recomp differential](recomp-differential.md) | A static recompilation's state trace | The recomp's own hardware model | Report |
| A cue that stops playing or plays at the wrong time | [Film cue ratchet](cast-sequence-oracle.md#the-cue-ratchet), [cue differential](../subsystems/audio/differentials.md#the-cue-differential) | Retail's cue ring, sampled every vsync; its drainer run off a state | Cues outside the committed film sets | Ratchet |
| The wrong track, tempo or volume | [Audio state sweep](../subsystems/audio/state-sweep.md) | libsnd's records in every state's RAM | The waveform | Ratchet |
| Wrong notes or voices | [Audio trace](../subsystems/audio/trace-oracle.md), keying differential | SPU registers; retail's sequencer run in the interpreter | The mixed sound | Test |
| Audio output that sounds different | [Real retail PCM](../subsystems/audio/pcm.md) | The emulator's recorded output | States with no recording | Ratchet |

### Does it work as a program?

| Problem | Check | Compared with | Does not cover | Type |
|---|---|---|---|---|
| A game that cannot be finished | [Full-game ladder](full-game-ladder.md): segments, [continuous run](full-game-ladder.md#the-continuous-run) | Retail saves at each story milestone | Fidelity: it compares nothing with retail; whatever its scripted player writes past the pad | Ratchet |
| A state the harness reached that a player cannot | The hosts' own controller check, used by the test player; the [shortcut census](full-game-ladder.md#shortcuts) | The hosts' own pad path (`BootSession::claim_tick`) | A world write nobody has named as a shortcut | Report |
| A run won by luck on one random stream | The ladder's [seed set](full-game-ladder/running.md#the-seed-set) | The same run on other random streams | Streams outside the set | Ratchet |
| A panic, softlock or endless battle | [Soak harness](soak-harness.md) | Its own detectors; nothing in retail | Retail divergence, a wrong picture or sound | Test |
| A run that does not repeat | [Determinism replay](determinism-replay.md#determinism-gate) | The same input, run twice | Whether the repeated result is right | Test |
| A feature wired into one host | [Host drift](host-drift.md) gates, the `wasm32` type-check | The other host's source | What the page draws | Test |
| A page that draws differently from the window | [Host pair run](host-drift.md#the-host-pair-run) | The native window on the same pad script | Retail: both hosts can be wrong together | Report |
| A phone that draws differently from the desktop | [`phone.py compare`](retail-oracle-method.md#a-real-device) | The desktop game after the same commands | Retail; audio delay, touch feel | Report |
| A speedup that changed the picture | [Frame hash](frame-hash.md), stripped ladder trace | The same run on the previous build | Fidelity; hashes differ between drivers | Report |
| A frame that got more expensive | [Cost ratchet](frame-bench.md#cost-ratchet), [frame bench](frame-bench.md) | Committed counts of draws, allocations and bundle bytes | Time, which the benchmark only reports | Ratchet |
| A kernel crate reaching a host | The [layering gate](../subsystems/engine.md#the-layering-gate) | A committed table of crate edges | Behaviour | Test |

### Are the measurements sound?

| Problem | Check | Compared with | Does not cover | Type |
|---|---|---|---|---|
| A baseline lowered without a reason | [Loosening ledger](ratchet-integrity.md#edited-baselines) | Every baseline at the base revision | A value that was wrong when it was accepted | Test |
| A measurement that never ran | [Skip tally](ratchet-integrity.md#skipped-tests), the full gate's preflight | Skips counted by reason where the data is | A test that returns early without a skip line | Test |
| A tool that updates its own baseline | `--propose`, [the full gate](build-and-test-speed.md#the-full-gate) | A candidate file beside the committed baseline | Whether the reviewer read it | Test |
| A fix undone by a later merge | [`revert-scan.py`](../../scripts/ci/revert-scan.py), in the full gate | Each removed line's blame within the branch | Whether the removal was meant | Report |
| A claim based only on decompiled C | [Evidence grades](../porting-by-reimplementation.md#evidence-for-each-claim), the [falsified register](../reference/re-do-not-re-walk.md) | The instructions at stated addresses | A grade nobody checks again | Review |
| A test that could not have failed | [The fix reverted, the test watched to fail](retail-oracle-method.md#tests-that-could-not-have-failed) | The defect the test guards | Defects nobody has seen yet | Review |
| An arm left out of the count without cause | The scope row's verdict and reason, `--check-scope` | The disassembly the reason cites | A false reason in the right form | Review |

<a id="coverage-patterns"></a>

Two notes on the table:

- A check that only reports can still give important findings. A film's block
  score is only reported because its recordings contain retail data and the
  score moves with every change.
- The third group measures the game only where a capture exists. Capture
  coverage is in that group because it says how much of the game the captures
  reach.

## See also

- [Checking a port against the original](retail-oracle-method.md)
- [The porting method](../porting-by-reimplementation.md)
- [Measuring against
  retail](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/measuring-parity.html)

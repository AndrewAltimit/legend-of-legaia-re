# Tooling

The project's tools fall into two groups. Some are for players and modders: they
extract the disc's assets, randomize or patch the game, and translate its text.
The others are for reverse engineering: they read the original code in Ghidra,
record the game in an emulator, and measure how closely the port matches it.

The site's [tooling page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/index.html)
has the same list with the browser tools.

## Extraction and code

These read the disc and the original code.

| Page | Covers |
|---|---|
| [`extraction.md`](extraction.md) | One command unpacks the disc to PNG, OBJ and WAV files. Each step also has its own program. |
| [`static-overlay-pipeline.md`](static-overlay-pipeline.md) | Extracts each overlay from `PROT.DAT` at the load address found for it (`asset overlay`). The result can be reproduced from any copy of the disc. |
| [`ghidra.md`](ghidra.md) | Setup, how to run a query, the script catalogue, the workaround for LUI+ADDIU address pairs, and known errors in the decompiler output. |
| [`address-reference-scan.md`](address-reference-scan.md) | Finds what refers to an address in all five forms (pointer, address pair, call, jump and branch) across the executable, the overlays and the raw archive. |
| [`vrchat-world-export.md`](vrchat-world-export.md) | The files `export-glb` writes: scenes, characters, props, equipment and the party, the placement manifest, and the coordinate frame they share. The output contains game data and is never committed. |

## Recording the original game

These run the game in an emulator and record what it does.

| Page | Covers |
|---|---|
| [`mednafen-automation.md`](mednafen-automation.md) | Compares save states in pairs, narrows down when a value was written, and runs captures from a scenario file. |
| [`pcsx-redux-automation.md`](pcsx-redux-automation.md) | Lua probes for the PCSX-Redux debugger: load a save state, set breakpoints, run for a number of frames and write a CSV file or snapshot. |
| [`overlay-capture.md`](overlay-capture.md) | Cuts the overlays out of the RAM in a save state and imports them into Ghidra at the right address. |
| [`playthrough-coverage.md`](playthrough-coverage.md) | Plays a scripted opening segment with a breakpoint on every function that is not yet understood. The hits show what to document next. |
| [`spine-flag-writers-capture.md`](spine-flag-writers-capture.md) | A capture procedure, as a worked example: one session watches the chapter-1 story flags and logs the code that writes each one. |
| [`super-art-queue-capture.md`](super-art-queue-capture.md) | A capture procedure for the action queue that each Super and Miracle Art expands to. |
| [`emulator-timing.md`](emulator-timing.md) | The CPU, GTE, GPU and DMA timing rules of PCSX-Redux and Mednafen, from their source. |

## Comparing the port with the original

[The porting method](../porting-by-reimplementation.md) introduces the whole method, and
[`verification-ladder.md`](verification-ladder.md) lists the checks. The project's terms for
these checks are defined in the site's [glossary](https://andrewaltimit.github.io/legend-of-legaia-re/reference/glossary.html#project):
a *film* is a recorded sequence compared frame by frame, an *oracle* is a reference
measurement taken from retail, a *ratchet* is a regression threshold held in a
committed baseline, a *gate* is a check that fails a commit, to *seat* a value is to
copy it from a retail capture into the engine before comparing, and *the hand* is the
full-game ladder's automated player.

| Page | Covers |
|---|---|
| [`porting-by-reimplementation-checks.md`](porting-by-reimplementation-checks.md) | Table of every check on the port: the problem it finds, what it compares with, what it does not cover and how it fails. |
| [`verification-ladder.md`](verification-ladder.md) | Every check in order, from format docs to the full-game run, with the question each answers, its limits and the command that enforces it. |
| [`retail-compare.md`](retail-compare.md) | Starts the engine from every retail save state in the library and scores scene, camera, music, party, flags, battle and picture against that state. The hub explains what a score means; [`reference.md`](retail-compare/reference.md) covers running and the ratchet, [`case-notes.md`](retail-compare/case-notes.md) single-state findings, and the other topic pages in `docs/tooling/retail-compare/` each kind of state. |
| [`score-distribution.md`](score-distribution.md) | The spread of the stills' and films' picture scores, worst scenes first, generated from the committed baselines. |
| [`pixel-reasons.md`](pixel-reasons.md) | A register of why pixels differ from the original picture, with the number of pixels measured for each cause. |
| [`retail-kernel-differential.md`](retail-kernel-differential.md) | Runs a routine from your disc in an R3000 interpreter beside its Rust port, on generated inputs, and compares what each wrote. |
| [`cast-sequence-oracle.md`](cast-sequence-oracle.md) | Records one spell, summon or monster attack on both sides and scores it frame by frame. |
| [`walk-film.md`](walk-film.md) | Plays one field state with the same button presses on both sides and compares the player, camera, characters, frame time and music; also NPC talks, one press at a time. |
| [`minigame-film.md`](minigame-film.md) | Compares a minigame in the same way, timed by the minigame's own clock. Covers the dance, the Muscle Dome hub, fishing and Baka Fighter. |
| [`npc-casts.md`](npc-casts.md) | Enters every scene on every story the save library holds, on the original game and in the port, and compares where each NPC stands, which way it faces and what it plays. |
| [`gate-replay.md`](gate-replay.md) | Plays the port's button presses on the original game, realigned at each change of game state, and reports the differences in timing, position and random numbers. |
| [`free-run.md`](free-run.md) | Plays one pad stream on the original game and the port for minutes from a cold start, never realigned, and reports where they first differ and how their clocks drift apart. |
| [`recomp-differential.md`](recomp-differential.md) | Compares state traces from the port and from a static recompilation of the original, and reports the first frame where each value differs. The traces are never committed. |
| [`retail-frame-cost.md`](retail-frame-cost.md) | Estimates the CPU time of the original code in PCSX-Redux cycles (`retail-exec frame-cost`), checked against the emulator's profile. |
| [`retail-oracle-method.md`](retail-oracle-method.md) | How to check a port against the original, for any game: recording the original, setting up the same situation, scoring, films, baselines, running the original's routines, and common mistakes. |
| [`reusing-for-other-ps1-games.md`](reusing-for-other-ps1-games.md) | Which crates and scripts work for another PS1 game, which assume Legaia, and how to depend on them. |

## Checking the port alone

| Page | Covers |
|---|---|
| [`full-game-ladder.md`](full-game-ladder.md) | Plays from New Game to the credits in segments, using pad input only. When a segment stalls, the report names the script op, the door conditions and the flags that are not set. Baseline: `scripts/replays/full_game_baseline.toml`. |
| [`soak-harness.md`](soak-harness.md) | Random pad input over every playable scene and minigame, with detectors for panics, softlocks and stalled scripts. |
| [`determinism-replay.md`](determinism-replay.md) | `legaia-engine record` and `replay` save your inputs to a text file and play them back. The same inputs give a bit-identical state trace. |
| [`frame-hash.md`](frame-hash.md) | Hashes every frame of the play page on a scripted pad and compares two builds line by line. |
| [`host-drift.md`](host-drift.md) | Finds features that work in only one of the three hosts (native window, browser play page, browser minigames page). |
| [`widescreen-sweep.md`](widescreen-sweep.md) | Draws each frame at 4:3, 16:9 and wider, and looks for defects that only the wider view has. |
| [`frame-bench.md`](frame-bench.md) | Frame time, memory allocations and scene loading time on a fixed set of scenes, native and in the browser. It prints tables and has no pass or fail. |
| [`ratchet-integrity.md`](ratchet-integrity.md) | Two rules that keep the checks honest: a baseline that moved the wrong way needs a recorded reason, and a skipped disc test is counted as skipped. |
| [`lane-guards.md`](lane-guards.md) | Which gates a change needs (`affected-gates.py`), the drivers' refusals of unfiltered, patched-disc and non-`oracles` runs, and the tests that hold decided defaults and identical frames. |

## Coverage and audits

These count what is understood and ported, and check the dumps and tags that the counts use.

| Page | Covers |
|---|---|
| [`port-catalog.md`](port-catalog.md) | The status of every function (dumped, documented, ported or ignored), from `// PORT:` tags in the Rust code. Checker: `scripts/ci/check-port-tags.py`. |
| [`port-provenance.md`](port-provenance.md) | Checks that the address in a `// PORT:` tag is the routine the Rust code implements. |
| [`execution-census.md`](execution-census.md) | Which routines the original game runs, how often and from how many save states, compared with what is documented, ported and tested. |
| [`disc-coverage.md`](disc-coverage.md) | How much of each code image's bytes the dumped functions cover, and how much of the archive is in a recognised format. |
| [`byte-accounting.md`](byte-accounting.md) | For each archive entry, which bytes a parser reads and what the rest looks like (`asset account`). |
| [`field-op-census.md`](field-op-census.md) | Which opcodes of the field script language the disc uses, and in which scenes. It also shows which opcodes no scene uses. The code is `legaia_scene_formats::field_disasm::census`. |
| [`capture-coverage.md`](capture-coverage.md) | Which scenes, monsters, attacks, spells and screens appear in some retail save state, and a ranked list of what to capture next. |
| [`worklist-classification.md`](worklist-classification.md) | Whether each address on the missing-port list is a function that can be ported (`REAL`, `INTERIOR`, `SHARED_TAIL`, `DUPLICATE`, `VA_ALIASED` and others). |
| [`live-audit-triage.md`](live-audit-triage.md) | How each row in the "undisclosed inert port" audit is decided, with the verdict for each address. |
| [`stale-not-wired-triage.md`](stale-not-wired-triage.md) | Ports tagged `NOT WIRED` that the audit finds in use: whether the tag or the audit is wrong, and the fix. |
| [`reach-triage.md`](reach-triage.md) | Verdicts for ports that the code can reach but that no replayed playthrough has entered. |
| [`call-target-integrity.md`](call-target-integrity.md) | Why a decoded `jal` target does not depend on the load address, and the one dump whose targets cannot be trusted. |
| [`dump-corpus-integrity.md`](dump-corpus-integrity.md) | Why the addresses printed in a dump depend on its load address, which dumps have a wrong one, and the checker. |
| [`phantom-print-index.md`](phantom-print-index.md) | For each printed address in `0x801C****` and `0x801D****`: the image and address its bytes belong to, and whether a function starts there. |

## Patching, translation and packs

| Page | Covers |
|---|---|
| [`randomizer.md`](randomizer.md) | The command-line patcher, `legaia-patcher`: every randomizer, tuning slider and mod, with its flags. |
| [`randomizer-internals.md`](randomizer-internals.md) | How an edit becomes a rewritten disc sector, the techniques the features use, and where added MIPS code is placed. |
| [`patcher-modules.md`](patcher-modules.md) | The patcher's library, module by module: what each feature reads, writes and guarantees. |
| [`randomizer-delilas.md`](randomizer-delilas.md) | How the two Delilas mods work: the Muscle Dome course and its reward, and the swap that puts the Delilas siblings in the party. |
| [`translation/`](translation/index.md) | `legaia-patcher translate` exports a disc's text as a YAML pack and applies an edited pack as a patch. Exported packs contain game text and are never committed. Beginner guide: [`guides/translating.md`](../guides/translating.md). |
| [`pal-localizations.md`](pal-localizations.md) | How the official French, German and Italian discs line up with the USA disc, and how their text is copied onto it. |
| [`expansion-workbench.md`](expansion-workbench.md) | Make, check and export an expansion pack for the port in the browser: maps, battles, quests, dialogue, cards and game modes. |

## Building, releasing and the site

| Page | Covers |
|---|---|
| [`build-and-test-speed.md`](build-and-test-speed.md) | Which build profile to use for which job, what a test run costs, and `full-gate.py`, which runs every check with one command. |
| [`releases.md`](releases.md) | A `v*` tag builds the archive for each platform and attaches it, with `SHA256SUMS`, to the GitHub release. |
| [`release-notes.md`](release-notes.md) | How a release's notes are written: sections, wording for players, accuracy rules and an example. |
| [`android.md`](android.md) | The Android app: its structure, controller support, building and signing, and its tests on an emulator. |
| [`shipped-bundle-freshness.md`](shipped-bundle-freshness.md) | The site's WASM bundle is not committed. A content hash shows when a local one is out of date. |
| [`site-shell.md`](site-shell.md) | The static site's layout at each screen size, its checks for shadowed CSS and JavaScript, and how pages are delivered. |
| [`dependency-policy.md`](dependency-policy.md) | How third-party code is pinned: exact versions, a waiting period after each publication, and security advisories. |
| [`doc-density.md`](doc-density.md) | The checks on these docs: line and table-cell length, links and anchors, and module lists. |
| [`shell-observer-traps.md`](shell-observer-traps.md) | Three shell mistakes that a check looks for: a pipe hiding an exit status, `pkill -f` matching its own command line, and `grep` returning 1 for no match. |

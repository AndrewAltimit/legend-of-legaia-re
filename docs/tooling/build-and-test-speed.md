# Build and test speed

This page describes what a build and a test run spend their time on, and which command gives the shortest wait after an edit. None of the options change a result. The simulation runs on integers, so the optimiser does not affect it, and the ladder's trace is byte-identical under every profile below.

## Contents

- [Which profile](#which-profile)
- [What an edit costs](#what-an-edit-costs)
- [The wasm bundle](#the-wasm-bundle)
- [The linker](#the-linker)
- [Where a test run goes](#where-a-test-run-goes)
- [Page faults](#page-faults)
- [The commit-time gates](#the-commit-time-gates)
- [The full gate](#the-full-gate)
- [Profiling without perf](#profiling-without-perf)

## Which profile

| Profile | Use it for | What it is |
|---|---|---|
| `dev-fast` | The edit-build-test loop: one crate's tests, an oracle, a replay, a ladder run after an edit. | `release-test`'s optimisation level with rustc's incremental cache over the workspace crates. Dependencies are built as `release-test` builds them. |
| `release-test` | CI, and therefore your last run before a commit. The `scripts/ci/*.py` drivers also build it. | `release`'s optimisation level, no LTO, 16 codegen units. |
| `release` | Shipped binaries only. | Thin LTO, one codegen unit. |

```bash
cargo test -p legaia-engine-shell --profile dev-fast --test integration foo::
```

`dev-fast` binaries lose some inlining across codegen units, and run a few percent slower on the ladder. Every test in the suite gives the same result. Its output lands in `target/dev-fast/`, beside `target/release-test/`, and the first build under it costs a build of the dependencies (sccache holds those, when it is configured).

CI stays on `release-test`, and a change is not verified until it has run there. `dev-fast` is a local choice and no script or workflow names it.

The `scripts/ci/*.py` drivers build and run `legaia-engine` under `release-test` themselves, so `retail-compare.py` after an edit pays the non-incremental rebuild. Their long runs are what that profile is for.

## What an edit costs

A crate is compiled whole when it or anything under it changes, because cargo does not check whether the crate's interface changed. The cost of an edit is therefore the time to compile the crates above it: an edit in `engine-core` recompiles `engine-scene-host`, `engine-session`, `engine-netplay`, `web-play`, `parity`, `engine-shell` and the `integration` test binary, each from scratch under `release-test`. `dev-fast` recompiles the same crates, but each reuses the codegen units that the edit did not change. For an edit in the middle of the graph this is about ten times faster.

Under a non-incremental profile, by CPU:

- LLVM dominates. Type-checking and borrow-checking are a small part of nearly every crate.
- Of everything in the graph, `legaia-expansion-format` costs the most. Its TOML sections carry derived `Deserialize` and `Serialize` for hundreds of types, instantiated against each of `toml`'s deserializers, and that is most of its IR. It is low in the graph but changes rarely, so it slows a clean build but not an edit.
- `engine-shell`'s `integration` binary is the largest single unit an edit reaches, and it is recompiled for an edit in anything it links. An edit under `crates/engine-shell/tests/` rebuilds that unit alone.

Two things that look like costs and are not worth chasing: the test harness of each `[[bin]]` and the examples `cargo test` builds are a few percent together, and `cargo tree -d` finds only a handful of duplicated dependency versions, all under the windowing stack.

`cargo test -p <crate>` and `cargo test --workspace` resolve different feature sets, so switching between them rebuilds the shared dependencies the first time, not every time: cargo keeps both. `--test integration` is a third selection with its own set under `engine-shell`.

sccache cannot reuse workspace crates between checkouts, because the checkout path is in `-C metadata` and `CARGO_MANIFEST_DIR`. It does reuse dependencies. It passes incremental crates through uncached, so under `dev-fast` it covers the dependencies and rustc's own cache covers the workspace.

## The wasm bundle

The shipped bundles are `scripts/ci/build-wasm.sh`: `release` (one codegen unit) plus a `wasm-opt` pass that strips and folds identical functions (`--duplicate-function-elimination`: without LTO each crate instantiates the generics it uses, and the copies that compiled alike are merged). Both root crates are `cdylib` + `rlib`, and cargo runs LTO only when every crate type allows it, so the profile's `lto` does not reach them. Measured over the tool bundle with `CARGO_BUILD_JOBS=4` on the shared box, wall clock, sccache warm:

| What | Shipped | `--fast` |
|---|---|---|
| Clean target directory | about 6 min | about 5 min |
| Nothing changed | 35 s | 15 s |
| One line, `engine-core` | 4.5 min | 30 s |
| One line, `web-play` | 2 min | 30 s |
| One line, `xa` (low in the graph) | 4.5 min | 35 s |
| A function body, `engine-core` | - | 55 s |
| Tool `.wasm`, raw / gzip | 21.4 / 6.9 MB | 33.4 / 8.3 MB |
| Play `.wasm`, raw / gzip | 14.5 / 4.8 MB | 22.1 / 5.7 MB |

A one-line edit in `engine-core` costs three quarters of a clean build, because every crate above it is compiled whole and then linked: `engine-core` itself about 85 s, `web-play` 55 s, the final link 35 s, the rest of the stack 70 s, and `wasm-bindgen` plus the strip pass 33 s. The strip is fast only by comparison, about 25 s across a dozen threads, because Binaryen parses and rewrites the module to do it; a full `-O` pass is what takes twenty minutes.

The second bundle costs one more final link, `wasm-bindgen` and strip pass, not a second chain: the two builds share every rlib. That rests on two choices in its manifests. `web-play` lists the tool bundle's `web-sys` features, because each bundle is a cargo build of its own and features unify per build, and a shorter list compiles `web-sys` and everything above it twice. The play crate keeps the `rlib` type, because a lone `cdylib` turns LTO on for that bundle alone, which recompiles the whole graph with bitcode and came out larger, 5.18 against 4.77 MB gzip.

Shipped bundles keep one codegen unit. `codegen-units = 16` takes the `engine-core` edit to under 3 min and the bundle to 7.13 MB gzipped against 6.86, which every player downloads. A target directory reused across worktrees gains nothing either: workspace crates hash their path, and sccache already serves the dependencies, so a clean build only takes minutes.

For repeated edits, use the separate fast build:

```bash
scripts/ci/build-wasm.sh --fast   # both bundles from the wasm-fast profile, no wasm-opt
scripts/ci/build-wasm.sh --fast --only play   # one bundle; --strict refuses the mix
scripts/ci/check-pages.mjs        # the same page checks run on it
```

`wasm-fast` is `release-test` with the incremental cache over the workspace crates, the `dev-fast` recipe for the browser target. `opt-level = 1` is no faster to rebuild and runs slower, so it keeps `release-test`'s level. The bundles are written to `site/wasm/`, where the pages look for them, and the freshness stamp records the profile. `check-wasm-freshness.py --strict` rejects it, so a fast bundle cannot pass the full gate or be used to confirm that a fix is live. Run `build-wasm.sh` once before either.

`scripts/ci/check-wasm-target.sh` is the quickest check. It tests only whether the browser host compiles: about 90 s from clean, 30 to 60 s after an edit.

## The linker

The `aarch64-unknown-linux-gnu` toolchain links with the system `cc`, which runs GNU `ld`. `rust-lld`, which rustup ships, takes well under half the time on the test binaries. x86_64 Linux stable already defaults to it.

```bash
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-Clink-arg=-fuse-ld=lld -Clink-arg=-B$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld"
```

Set it per shell and not in `~/.cargo/config.toml`: on a machine that is also the CI runner, that file applies to the release builds as well, and only `release-build.sh` should decide how a shipped binary links. The flags enter cargo's fingerprint, so the first build in a shell with them rebuilds the tree.

## Where a test run goes

libtest's per-test timing works on a stable compiler when the flag is passed to the built binary with `RUSTC_BOOTSTRAP` set, without touching the build:

```bash
cargo test -p legaia-patcher --profile release-test --test integration --no-run
cd crates/patcher
RUSTC_BOOTSTRAP=1 <the program cargo named> -Zunstable-options --report-time
```

Run from the crate directory, as cargo does: tests read paths relative to it. `cargo test --no-run` prints each program's path on its `Executable` line.

`cargo test --workspace` runs its test programs one after another, and only the tests inside one program run in parallel. The workspace has about two hundred programs, so most of the cores wait for the slowest test of each. [`run-disc-tests.sh`](../../scripts/ci/run-disc-tests.sh) runs the programs side by side through [`run-test-programs.py`](../../scripts/ci/run-test-programs.py):

- Cargo builds everything and hands each program over through its `runner` setting, with the arguments, the environment and the working directory it would have used. Cargo runs the doc tests itself, at the same time.
- `LEGAIA_DISC_TEST_JOBS` is the number of test threads over all programs (default `RUST_TEST_THREADS`, else every core). A program gets at most half of them and at most eight, so that at least two run at once: a program keeps its threads until its last test ends.
- The longest program starts first, by the times of the last run, which are kept in the target directory as `disc-test-times.json`. Without that file, the largest starts first.
- libtest starts a program's tests in alphabetical order, so a long one late in the alphabet runs on alone. The tests that ran over a minute last time (libtest names them as they pass it) therefore run ahead, in a process of their own beside the rest of their program. The two processes are used only if their `--list` together is the whole program's; otherwise it runs as one.
- The log is in cargo's order, each program's output under its `Running` line, so the skip count and the full gate read it as before.
- The run fails if a program exits with an error, dies on a signal, does not start, or exits without a `test result:` line. It also fails if cargo names a program that it did not hand over.

With a disc and the extracted tree the longest program is `engine-shell`'s `integration`, whose length is part C of the [full-game ladder](full-game-ladder/running.md#what-the-time-goes-to). Without the ladder it is one test, the retail comparison corpus, which takes its threads from `LEGAIA_RC_JOBS`; those are not counted in the thread budget. `retail-exec`'s `integration` runs retail's own code through an interpreter. Its run loop looks for a hook only at addresses where one was set, because that lookup runs once for every instruction.

A test that reads an SPU's registers and envelopes over a long trace does not need the sound: `Spu::advance_silent` moves the voices on without mixing them, at a small part of the cost.

Under `cargo test` itself a long test late in the alphabet still runs on alone after the rest are done. A sweep over many scenes is better dealt over several tests, as `retail-exec`'s elevation sweep is, than left as one. Disc-gated tests that open a session read `PROT.DAT` out of the image each time, which is a real but small share next to those, and small enough that sharing one index across a test binary is not worth tests no longer starting from a fresh one.

## Page faults

A test that holds the disc image in a `Vec` has two costs: the copy, and a page fault for every 4 KiB of the allocation, in the kernel and contended between threads. On the patcher suite those faults use more CPU than the tests' own code, and it shows as system time rather than in a profile of the program.

The repo's [`.cargo/config.toml`](../../.cargo/config.toml) sets `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` for everything cargo spawns. glibc then asks for transparent huge pages behind its large allocations (`madvise`, so it works where the system setting is `madvise`, as well as `always`), and one fault covers 2 MiB. It is an allocation hint and does not change any result; peak memory stays about where it was, a clean build under it costs what one costs without it, and other libcs ignore the variable. An inherited `GLIBC_TUNABLES` wins, so `GLIBC_TUNABLES= cargo test ...` measures without it.

It applies only to programs that cargo runs. A binary started by hand, as in the profiling recipe below or by a `scripts/ci/*.py` driver, runs without it unless the shell sets it.

`DiscPatcher::open` reads the `PROT.DAT` TOC in place out of the image rather than through a flat copy of the archive, for the same reason. `crates/web-patcher`'s byte pin runs its cases side by side, each over its own copy of the image. Neither moved a pinned digest.

## The commit-time gates

[`scripts/git-hooks/pre-commit`](../../scripts/git-hooks/pre-commit) runs its checks in an order chosen to report a failure as early as possible. The order does not affect their results:

1. The sub-second gates, one after another.
2. `cargo fmt`, with its auto-fix, when Rust is staged: the later checks then read the source
   as it will be committed.
3. The gates that take seconds, side by side (`start_gate` / `finish_gates`): the dump-corpus ratchets, the port catalog, and on a Rust commit the host-drift gates. Each logs to its own file, the logs print in the hook's order, and every failure is reported, not only the first.
4. `cargo clippy` and the `wasm32` check, which are the longest and take cargo's build lock.

A gate added to step 3 has to read the tree only, and not read another gate's output. The port catalog owns `target/port-catalog/`.

In the Repo Gates job the one step that compiles is last for the same reason, and it builds into the per-toolchain target directory the other jobs use. Built into the cache root, `select-ci-target-dir.sh` in the next job pruned it as stale, and every run compiled `asset` from nothing.

A slow gate is usually doing the same work more than once. `check-css-cascade-order.py` keeps its parse of the shared stylesheet across pages, and the catalog's call graph resolves a name once per calling file. To show that a faster gate is correct, compare its output: `port-catalog.py --live-audit` must write `target/port-catalog/` byte for byte as before.

## The full gate

[`scripts/ci/full-gate.py`](../../scripts/ci/full-gate.py) runs every check with one command, at the end of a piece of work. It only reports. Nothing it runs updates a baseline, proposes one or pushes, and a command that carries such a flag is refused before the run starts.

```bash
scripts/ci/full-gate.py                       # everything
scripts/ci/full-gate.py --list                # the gates, their groups and commands
scripts/ci/full-gate.py --only repo,lint-*    # gate names, globs or groups; needs come along
scripts/ci/full-gate.py --skip 'ladder-seed-*'
scripts/ci/full-gate.py --resume              # rerun what did not pass, on the same tree
scripts/ci/full-gate.py --only checkpoint     # is the merged tree sound? (below)
scripts/ci/full-gate.py --ladder-round 2      # everything, with 4 of the 16 playthroughs (below)
```

| Group | What runs |
|---|---|
| `repo` | Every `run:` step of `main-ci.yml`'s Repo Gates job, in a clean `git worktree add HEAD`, with no disc in the environment and none of the gitignored data; and `git ls-files site \| git check-ignore --no-index --stdin`. |
| `tree` | `fmt`, both clippy passes and the wasm type-check, read from the PR Lint job; Repo Gates' ratchet steps again where the data is; `byte-sweep`, which writes the sweep the byte-accounting ratchet reads; `check-baseline-loosening.py --base`; [`revert-scan.py`](../../scripts/ci/revert-scan.py). |
| `build` | `graphics`, which fills the engine's [pipeline cache](#displays-and-the-graphics-driver). One build of `legaia-engine` (with `pcsxr-state`, which the film runner reads states with) and one of the ladder's test binary, each copied aside so the gates below it read one binary whatever cargo relinks later. |
| `tests` | The Disc-Gated Tests job's `run-disc-tests.sh`. `tests-no-disc`, PR Lint's disc-free suite in the clean tree, runs only when named: it is a second whole build. |
| `ladder` | Part B, part C on the default stream, and each seed `[continuous_seeds]` lists. |
| `retail` | `retail-compare.py --images --check --looks`, the two [smoke tiers](retail-compare/image.md#the-smoke-tier) read from its pictures, `looks-agree`, the audio sweep, the [cue and sequencer differentials](../subsystems/audio/differentials.md#the-cue-differential), the PCM check, the [film cue gate](cast-sequence-oracle/sound.md#the-gate-set), the [strict films](cast-sequence-oracle.md#the-strict-film-score), the [pixel reasons check](pixel-reasons.md), the [walk films' rand ratchet](walk-film.md#the-rand-ratchet), the [battle-end](cast-sequence-oracle/battle-end.md#the-battle-end-ratchet), [field sound](walk-film.md#the-field-sound-ratchet), [minigame sound](minigame-film.md#the-sound-set) and [cutscene](walk-film.md#cutscene-films) film sets, capture coverage. |
| `android` | The device test's `nodisc` tier, as the `android-e2e` job runs it: `android-apk` builds the test APK, and `android-e2e` boots the emulated device, runs [`e2e.py`](../../scripts/android/e2e.py) and takes the device down ([setup](android.md#in-the-full-gate)). |
| `wasm` | `build-wasm.sh`, `check-wasm-freshness.py --strict`, `play-disc-check.mjs --disc`, `play-loading-check.mjs`, [`check-pages.mjs`](../../scripts/ci/check-pages.mjs), `quality-ladder-web.mjs`, `pack-modes-web.mjs`, `site-flows-web.mjs`, the [cost ratchet](frame-bench.md#cost-ratchet). |

The workflow's steps are read from the file on every run, so a step added there is a gate here with no edit; the Repo Gates job runs `full-gate.py --selftest`, which fails on a step the reader cannot read or one carrying a forbidden command. An Actions expression has no value outside Actions, so a step's `${{ ... }}` variable is empty: `BASE_SHA`'s step takes its self-test branch, and `loosening-base` does the comparison, without the step's `git fetch --depth=1`, which would turn the shared repository shallow. The runner's `CARGO_TARGET_DIR` is replaced by a directory under `--out`, because `select-ci-target-dir.sh` prunes around whatever it is given.

Every failure is reported with its log, not the first: a gate whose prerequisite failed shows as `BLOCKED`, and the rest still run. A gate that only reads another's output (the smokes, the pixel reasons) waits for that gate and runs whatever its verdict. A driver's `[skip]` line reads as `SKIP` and the verdict as `PARTIAL`, since a skip is not a pass; only the `repo` group is exempt, where a ratchet skipping for want of the disc is what the runner does. `preflight` fails when the extracted disc, the save library, the captures, the dump corpus, the disc image or a display is missing, because each of those otherwise makes a gate pass without measuring. Its log names the displays the run will use. `tree-unchanged` runs last and fails if a tracked file moved during the run.

Output goes under `--out` (default `target/full-gate`): `logs/<gate>.log`, `timing.md` and `state.json`. `timing.md` gives each gate's start, length and CPU seconds, from which you can work out the critical path and each gate's real share of the budget. `--resume` refuses a tree that has changed since the run it would resume.

### Sharing the box

The machine is also the CI runner, so the defaults come from its core count and leave it room:

| Flag | What it sets | Default, on 20 cores |
|---|---|---|
| `--max-cpu` | The budget every gate but the ladder's is weighed against. | Nine tenths of the cores: 18 |
| `--ladder-cpu` | How many ladder runs go at once, beside that budget, at `nice 10`. | Four fifths: 16 |
| `--jobs` | The audio gates and libtest, and the weight of each heavy gate. | 6 |
| `--cargo-jobs` | `CARGO_BUILD_JOBS`. | 6 |
| `--memory-max` | The `systemd-run --user --scope` cap on each engine-looping gate, every ladder run among them. | 24G |

The two budgets add up to more than the cores on purpose. A heavy gate weighs `--jobs` and keeps three to five cores busy, because its processes wait on the disc and the graphics driver, so three of them leave cores over. The ladder is a different kind of load: one core and about 370 MB a run, nothing waiting on it. At `nice 10` its runs take the cores nobody else wants, so a CI job or a person at the desk gets those back at once and the ladder is what slows. A gate wider than its budget starts once nothing else draws on it.

At eighteen and six, three heavy gates run side by side. `retail-compare` and the smokes get five thirds of `--jobs` as their own count and still weigh `--jobs`, because an image child spends about half its life waiting on the Vulkan driver.

A gate that starts something outside its own processes, as `android-e2e` does with its container, has a teardown command. The scheduler runs it when the gate ends, whether it passed, failed, ran out of time or was interrupted.

### What sets the wall clock

The machine's cores set it: no chain of gates is as long as the CPU time of all of them divided by the cores. Below that, the shortest possible run is one ladder run, which cannot be split. So the binaries are built first and the long gates start ahead of the short ones, which then fill the gaps. The order is `START_FIRST` in the script; `timing.md` keeps plan order.

Two gates run only when nothing else on the main budget does: `pages`, which plays the game in a page and waits a fixed time for each answer, and `cost-ratchet`, which measures the cost of frames. The scheduler stops the ladder's processes (`SIGSTOP`) while one of them runs and lets them go on afterwards. The browser steps go one at a time, because each opens a graphics context of its own on the real display.

<a id="displays-and-the-graphics-driver"></a>

### Displays and the graphics driver

Each gate that opens a window says which display it needs:

| Display | Gates | Why |
|---|---|---|
| Its own `Xvfb`, `1920x1440x24`, started and stopped by the scheduler | The stills, the films, `audio-pcm`, `tests-disc` | The clean and enhanced frames are `960x720`, and a desktop whose free area is smaller shrinks the window and the picture with it. Several such gates can run at once, and nothing opens on the desk's screen. |
| The machine's own (`DISPLAY`, or `:0` when the gate itself was started under an `Xvfb`) | The browser steps | Chromium under an `Xvfb` draws several times slower. The steps take three to ten times as long, and those that wait for the page can fail. |

The engine keeps compiled pipelines in `~/.cache/legaia-engine/pipeline-cache/`. With a cold cache one mesh pipeline takes the driver many seconds, and a run of stills starts thousands of processes. `graphics` runs `legaia-engine prepare-graphics`, which builds all of them once before any gate draws. A capture process also saves a pipeline that was slow to build, since it exits without closing its window.

<a id="choosing-the-playthroughs"></a>

### Choosing the playthroughs

The ladder's 16 playthroughs are the two fixed routes (`ladder-b` and `ladder-c`) and one for each seed. All of them run by default. `--ladder-round N` runs every fourth one in plan order, starting at the Nth, so rounds 1 to 4 run each playthrough once and round 5 is round 1 again. The number alone decides the selection, and `--list --ladder-round N` shows it without running anything.

A run with a round says which playthroughs ran and which did not, at the start and in the report, and its verdict is `PARTIAL`. The rest of the gate does not change: `tests-disc` leaves out the ladder's tests, as it does in a full run. With `--only`, a round adds its playthroughs to the selection.

A round is for the runs between merges. A change to the game's rules can break one route and no other, so the last run before a merge to `main` takes all 16.

### A check between two pieces of work

`--only checkpoint` answers whether a merged tree is sound, and leaves the long measurements to the full gate. It runs the `repo` group, the lints, the ratchets, the wasm build and `site-flows`, the audio sweep, the cue films, two NPC sets, the minigame sound films, the cue differential, the cost ratchet, and every sixteenth still with both smoke tiers (`retail-compare.py --sample 16`). It leaves out the ladder, the disc-gated suite, the strict films and the PCM check. On 20 cores it takes about seven minutes when the crates and the wasm bundle are built, and several more when the bundle is stale. The cost ratchet is its last minute, because it runs alone. The preset is `PRESETS` in the script. Add gates that belong to the change: `--only checkpoint,tests-disc`.

### What runs once

- **A still** is seated once and drawn three times: retail's picture for the score, then the two smoke tiers' ([how](retail-compare/image.md#one-process-three-pictures)). `looks-agree` draws a sample of them in processes of their own and compares the files byte for byte.
- **The ladder** leaves the suite when `ladder-b` and `ladder-c` are both in the run. Inside `tests-disc` part C would run alone after every other test is done. The gate passes `run-disc-tests.sh` the module as `LEGAIA_DISC_TEST_SKIP`, and the two ladder gates run all of it between them. With either left out (`--only tests-disc`, `--skip ladder-c`) the suite keeps the whole module, and `--resume` reruns a suite whose left-out tests the new run does not hold. No workflow sets the variable, and `--selftest` fails if one does.
- **The ladder's binary** is shared by every run, which also skips cargo's lock. It is built with `-p legaia-engine-shell`, and `tests-build` compiles about 70 of the same libraries again. That is not waste to remove: `--workspace` turns on `oracles` in `engine-shell` and `test-drivers` in `engine-core`, so the ladder is the run that plays the game without them.
- **`wasm-build`** is answered by a freshness stamp that vouches for a shipped-profile bundle from this tree. The site's pages are generated again either way.
- **The engine** is read through `LEGAIA_ENGINE_BIN`, so the suite's relink of `target/release-test/legaia-engine` with other features cannot pull the binary out from under the drivers.
- **Shader pipelines** are compiled once per machine and read back from the engine's own cache file, including the ones built when an effect is first drawn. The graphics driver keeps a cache too, under each program's name, but it stops taking entries when it is full. A copied or renamed engine then compiled the same pipelines in every process, which cost over ten CPU seconds each time.

The gate measures everything fresh: it passes no `--reuse`, and `--check` reads no result cache without it. The drivers that take `--jobs` write the same report at any job count.

### Measuring again between two merges

Two drivers can take results over from an earlier run, for a check while work is going on:

| Command | What is taken over |
|---|---|
| `film-strict.py --gate --reuse DIR` | A film whose inputs are all the same ([list](cast-sequence-oracle/strict-score.md#reusing-an-earlier-run)) |
| `retail-compare.py --all --images --check --reuse` | A still whose inputs are all the same ([list](retail-compare/running.md#the-result-cache)) |

Both count the engine as the bytes of its binary. A commit that changes only documents, scripts or tests leaves the binary as it was. Every still is taken over, and so is every film unless the script is one the films run. A commit that changes any engine source measures everything again.

Films and stills use the program the player gets, and a smaller program with only the filming subcommands would not allow more reuse. Such a program was built and its bytes compared across edits to the launcher and the sound comparisons, which it cannot reach. They changed on every one: the compiler divides a crate into units and shares generic code between them, so an edit moves code far from the edited line. Only an edit to a test left the program alone, and that leaves `legaia-engine` alone too.

### What a film costs

A battle film starts the engine twice: once to get the replay's command from `retail-compare`, and once to record. A short film spends most of its time on those two starts, and a long one on simulating and drawing its frames. Scoring decodes each frame once and skips the arithmetic for a pair whose bytes are equal.

Each recorded frame is drawn and read back until two readbacks agree, so at least twice, and the second drawing cannot be saved. On a busy GPU, about one readback in ten thousand has the previous frame's pixels in its top rows. They are opaque and look like a picture, so a check for unwritten texels misses them, and the film loses an identical frame on one run and not on the next.

## Profiling without perf

On a machine that does not allow `perf` (`kernel.perf_event_paranoid` above 2, no root), use [`scripts/profile/sampler.c`](../../scripts/profile/sampler.c) instead. It needs no privileges and no rebuild. It is a preload library that takes a stack every 10 ms of CPU time, and [`scripts/profile/report.py`](../../scripts/profile/report.py) to read it.

```bash
gcc -O2 -shared -fPIC -o /tmp/sampler.so scripts/profile/sampler.c
cp <the program cargo named> /tmp/bin   # a later build relinks it in place
(cd crates/engine-shell && LD_PRELOAD=/tmp/sampler.so PROF_OUT=/tmp/run /tmp/bin full_game_ladder::continuous:: --test-threads 1)
scripts/profile/report.py /tmp/bin /tmp/run.<pid> --under 'plan_search$'
```

On a shared machine compare CPU seconds, not wall clock, and compare two binaries by running them side by side: a loaded box inflates even CPU time, through cache and memory contention.

To prove a speedup, show that the output has not changed. For part C of the ladder, compare the traces with their wall-clock fields removed: `LEGAIA_FGL_TRACE=1` before and after must match line for line, on any stream; the wall-clock fields are the `[run N]` and `[seg N]` durations and the test harness's own `finished in`. The trace is the same on every run of one binary, so any difference comes from the change ([what keeps it so](full-game-ladder/running.md#what-the-time-goes-to)). For a patcher feature, the `.ppf` from a fixed seed must hash the same.

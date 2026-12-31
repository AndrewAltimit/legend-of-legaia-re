# scripts/

Helper scripts for the two project tracks: developer/CI maintenance, Ghidra
overlay analysis, asset reverse-engineering, and emulator-driven runtime
capture. This is a **map** of the layout - each script carries its own usage
header (`--help` or a top-of-file comment block).

A map that omits things is worse than no map, because a reader treats absence
as evidence. Every gate and every committed data artifact is listed
below. One-off probes under `asset-investigation/` are grouped by subject
rather than enumerated, and that is the only place a name may be missing.

Three files stay at this top level because they are operational entry points,
not analysis one-offs:

| File | Role |
|---|---|
| `scenarios.toml` | The save-state / capture **scenario manifest** (`ScenarioManifest`). Hard-wired as a default path in `legaia-engine` and the disc-/library-gated oracle tests, so it lives at a stable location. |
| `manage-states.py` | Curates the save-state catalogue that `scenarios.toml` indexes (list / fingerprint / import mednafen + PCSX states). |
| `e2e-delilas-party.sh` | End-to-end check for the patcher's `--delilas-party` mod: patch a fresh image, verify it statically (`legaia-patcher delilas-verify`), then run a live PCSX-Redux encounter pass. |

## Layout

| Directory | Scope |
|---|---|
| [`ci/`](#ci) | Repo-maintenance gates and build/install helpers the pre-commit hook and CI run. |
| [`ghidra-analysis/`](#ghidra-analysis) | Static analysis: overlay extraction + import into Ghidra, MIPS/GTE disassembly, GPU-packet and call-graph tooling. |
| [`asset-investigation/`](#asset-investigation) | One-off RE probes over disc assets: TIM/TMD review + render, slot-4 / world-map decode, scene/font/CDNAME/save-format hunts. |
| `pcsx-redux/` | PCSX-Redux Lua probe library (`lib/probe`) + `autorun_*.lua` capture scripts + Python decoders, driven by `run_probe.sh` (`run_probe.ps1` on Windows). See [`docs/tooling/pcsx-redux-automation.md`](../docs/tooling/pcsx-redux-automation.md); [`COMMUNITY-CAPTURE.md`](pcsx-redux/COMMUNITY-CAPTURE.md) is the hand-out guide for volunteer playthrough captures. |
| [`vrc-diorama/`](#vrc-diorama) | From-scratch MIDI transport for the VRChat live battle-diorama: register schema + codegen, the Lua encoder/sink riding the battle-state probe, and the UdonSharp decoder scaffold. No Sony bytes. |
| [`vrchat-world/`](vrchat-world/README.md) | Unity/VRChat world kit for `legaia-engine export-glb` output: the manifest-driven scene builder (world + colliders + NPC/prop placement + looping clips), an UdonSharp NPC-wander behaviour, and the end-to-end private-world guide. See [`docs/tooling/vrchat-world-export.md`](../docs/tooling/vrchat-world-export.md). No Sony bytes. |
| `mednafen/` | Mednafen save-state automation: capture, diff, bisect, bulk-terrain resolve, plus `movies/` for optional `.mcm` input recordings. See [`docs/tooling/mednafen-automation.md`](../docs/tooling/mednafen-automation.md). |
| `recomp/` | Static-recomp differential-oracle tooling; see [`#recomp`](#recomp) below and [`docs/tooling/recomp-differential.md`](../docs/tooling/recomp-differential.md). |
| `git-hooks/` | The shipped `pre-commit` hook (installed via `ci/install-hooks.sh`). |
| [`lib/`](#lib) | Sourced bash helpers shared by the shell scripts: process control that cannot match the caller, and run-and-capture that reports the real exit code. |
| `models/` | Blender-side mesh generators for the custom monster-model track (`generate_twintail_duelist.py`, `lu_twintails_mod.py`) - authoring companions to `legaia-patcher monster-model`. |
| `packs/` | `example-covers.py`: draws the example mods' cover images (`packs/examples/*/assets/cover.png`), original art, reproducible; `--check` says whether the committed ones still match. |
| `profile/` | CPU sampling profiler for a machine where `perf` is refused: `sampler.c` (an `LD_PRELOAD` library) and `report.py` (self / inclusive by symbol). Usage in [`docs/tooling/build-and-test-speed.md`](../docs/tooling/build-and-test-speed.md#profiling-without-perf). `input-delay/` times a controller press until its frame is shown ([`frame-bench.md`](../docs/tooling/frame-bench.md#input-delay)). |
| `engine/` | Engine-side `scenarios.toml` for the determinism replay harness (distinct from the capture manifest above), and `session-growth.py` / `session-growth-web.mjs`, which play long sessions and print what grows ([soak harness](../docs/tooling/soak-harness.md#long-sessions)). |
| `site-media/` | `site-media.py` shoots the site's hero montage (`site/assets/hero-montage.*`, poster `hero.jpg`) and the game-screenshot tiles from the port (`play-window --screenshot-every`, `mdec decode-str` for the movie), clips and tiles listed in `media.toml`; frames stay under `captures/`. `teaser.py` builds the project teaser (`teaser.toml`): grids of engine runs with their own mix (`LEGAIA_CAPTURE_AUDIO_WAV`), site pages recorded by `teaser-browser.mjs` and the desktop apps on a private Xvfb display; the video stays under `captures/teaser/`. `guide-shots.py` shoots the user guides' pictures into `site/img/guides/` from `media.toml`'s `[[guide]]` rows: the desktop launcher on a scratch home, play-window frames, site and GitHub pages (`guide-browser.mjs`) and phone screens that `android-shots.py` takes from an emulator over adb. |
| `replays/` | `j-replay-v1` record/replay fixtures for the determinism tests, plus the committed ladder baselines the disc-gated replay tests ratchet (`*_baseline.toml`, e.g. `full_game_baseline.toml` for [`full-game-ladder.md`](../docs/tooling/full-game-ladder.md)) and the spine scripts they drive (`chapter1_spine.toml`, `full_game_spine.toml`). |

### ci/

Run from the repo root; the pre-commit hook (`git-hooks/pre-commit`) and CI
invoke them by `scripts/ci/<name>` path.

The five largest tools are an entry file over a package directory of the same
name with underscores - `check-ui-host-drift.py` over `ui_host_drift/`,
`port-catalog.py` over `port_catalog/`, `check-port-provenance.py` over
`port_provenance/`, `disc-coverage.py` over `disc_coverage/`,
`replay-port-coverage.py` over `replay_port_coverage/`. The entry file's
docstring maps the package; the command line is the entry file's. In each, the
tables a contributor edits sit apart from the analysis: `ui_host_drift/rows/`,
`port_provenance/rows.py`, `replay_port_coverage/ladders.py`. A package
directory is not a gate, and nothing discovers gates by listing this directory -
the hook and CI name each one.

Where each gate runs, and why a few are in only one place, is
[`docs/tooling/host-drift.md`](../docs/tooling/host-drift.md#where-the-gates-run).
The short version: hook and CI mirror each other, except that a gate whose
input is gitignored (the Ghidra dump corpus, `extracted/`) can only have teeth
in the hook, and must self-skip everywhere else.

- `install-hooks.sh` - point `core.hooksPath` at `git-hooks/` (run once per clone).
- `worktree-with-data.sh` - add a git worktree on a new branch and link the main checkout's gitignored data into it (`extracted`, `saves`, `captures`, `ghidra/scripts/funcs`), so disc-gated tests and the preflight gate see the same inputs as the main checkout.
- `install-tools.sh` - install the local toolchain (Ghidra container, capstone, emulators).
- `check-doc-density.py` - doc legibility-density gate (long lines / over-budget table cells).
- `check-plain-phrases.py` - plain-wording gate: a list of phrases readers found off-putting, over `docs/`, the READMEs, `site/_content/` and the site generator's strings. Tests in `test_check_plain_phrases.py`. See [`docs/tooling/doc-density.md`](../docs/tooling/doc-density.md#sibling-gate-plain-wording).
- `doc-paragraph-report.py` - report (never fails): site doc pages ranked by how much prose sits in long paragraphs, list items and cells; `--page` lists one page's long blocks.
- `doc-mirror-subheadings.py` - report (never fails): the `###` headings of each mirrored `docs/` page with no counterpart on its site mirror, by section and page (`--list`, `--page`). The mirror gate checks `##` only.
- `doc-anchor-report.py` - report (never fails): cross-page links whose `docs/` source names a heading (`page.md#slug`) while the site page links the bare page, split into headings the target site page has no element for and links that could already be pointed. Follows the docs' moved-heading stubs, `data-doc` / `data-doc-sub` claims and the register renderer's ids; a tour and the reference pages split off it are read as one page.
- `rom-patcher-options.py` - the ROM patcher's option reference (`site/_content/tooling/rom-patcher-options.html`) is rendered from the patcher form's own pop-over text and choice hints; without `--write` it reports whether the block is current (exit 1 when stale), and it fails on a form row it cannot render.
- `doc-overflow.mjs` - report (run by hand, needs a Chromium): every doc-page figure and table wider than its column at 1280, 768 and 390px, by kind; `--labels` adds small, overlapping and cropped SVG labels.
- `doc-capture.mjs` - report (never fails a build): headless screenshots of built doc pages at several widths and both themes, whole or cropped to named sections, with the top bar and sticky table headers made static; `--metrics` prints characters per line. See [`docs/tooling/site-shell.md`](../docs/tooling/site-shell.md).
- `check-crate-layering.py` (+ `crate-layering.toml`) - hard gate: each engine kernel crate's engine-layer dependencies equal its row in the table, kernel crates depend only on kernel crates, and no format / tool / patcher crate depends on an engine-layer crate. `--ranks` prints the derived stack. See [`engine.md`](../docs/subsystems/engine.md#the-layering-gate).
- `gen-crate-map.py` (+ `crate-map-layout.toml`) - hard gate with `--check`: regenerates the site's crate map data (`site/crate-map.json`), the README's crate and pipeline SVGs (`site/assets/crate-map-*.svg`, `pipeline-*.svg`) and its generated layer list from the manifests, `lib.rs` modules, `CLAUDE.md`'s crate tables and `crate-layering.toml`; fails on a stale output, a crate in no band, or an edge pointing up the stack. Only placement is hand-written, in the layout table. See [`engine.md`](../docs/subsystems/engine.md#crate-layering).
- `check-expansion-packs.py` - CI hard gate (Repo Gates job): every pack under `packs/` validates with `asset expansion validate`, bundles twice to byte-identical `.lxpack` files with `asset expansion bundle`, and the bundle reads back clean - the bundle `release-build.sh` ships. Builds the `asset` CLI unless `--asset` names one; self-tests on a broken pack first. See [`expansion-pack.md`](../docs/formats/expansion-pack.md).
- `check-integration-tests.py` - every `tests/*.rs` of a crate with `autotests = false` is declared in its `tests/integration.rs`; an undeclared file would never compile or run.
- `check-md-links.py` - Markdown intra-repo link + heading-anchor gate (the docs-side sibling of `check-site-links.py`).
- `check-doc-claims.py` - advisory, always exits 0: the names a doc cites in backticks (repo paths, `module::item` paths, calls, `LEGAIA_*` variables, `--flags`, binary subcommands) that the tree no longer holds; `--narration` lists port-history wording instead. A worklist for a staleness sweep, not a gate.
- `check-readme-modules.py` - a gate (CI's Repo Gates and the pre-commit hook; `--advisory` exits 0): the other direction for crate READMEs - a `pub mod` or `tests/*.rs` a README's module or test list never names (where the list names most of the others), and a module-table row naming nothing in the crate's sources.
- `check-site-links.py` - static-site internal-link + anchor gate.
- `check-site-generated-freshness.py` - generated `site/**/*.html` vs its `_content` fragment (subdirectories included): every asset the fragment references and every element `id` it declares must reach the generated page. Catches a `_content` edit that was never re-rendered, which the link gate cannot see because the defect is a *missing* reference, not a broken one - a page script reading `.checked` off an id the served page never grew is this shape.
- `check-site-doc-mirrors.py` - hard gate: a `site/_content/` page that restates a `docs/` page must claim every `##` heading of its source through a `data-doc` attribute. `_gen.py` never reads `docs/`, so a mirror drops whole areas of its source while still building and still passing the link gate. See [`docs/tooling/site-shell.md`](../docs/tooling/site-shell.md).
- `check-js-case-fold-chains.py` - hard gate over `site/**/*.js`: a `.toLowerCase()` / `.toUpperCase()` written on one literal of a `+` chain folds only that literal while reading as if it folds the pair. That is how the texture filter's search vocabulary shipped half-folded, making every disc-cased word unsearchable. Self-tests its detectors on every run. See [`docs/tooling/site-shell.md`](../docs/tooling/site-shell.md).
- `check-js-sticky-frame-state.py` - hard gate over the play page's frame loop: every `TmdRenderer` setter that only stores a value (NCLIP cull, colour grade, depth cue, palette grade, overworld curvature) must be staged in `_stageFrameState`, ahead of the field / battle / minigame draw branches, or be classified as branch-owned. Self-tests its classifier. See [`docs/tooling/host-drift.md`](../docs/tooling/host-drift/js-gates.md#sticky-renderer-state-staged-on-one-draw-branch).
- `check-js-depth-space.py` - hard gate over `site/js/`: every GLSL ES fragment shader drawn into the play page's log-depth buffer must write `gl_FragDepth` in the same space (or carry a reasoned waiver), since a shader keeping `gl_FragCoord.z` compiles, draws and silently fails the depth test. See [`docs/tooling/host-drift.md`](../docs/tooling/host-drift.md).
- `check-css-cascade-order.py` - hard gate over the site CSS: an `@media` declaration that a later unconditional rule of equal specificity shadows at every width. See [`docs/tooling/site-shell.md`](../docs/tooling/site-shell.md).
- `check-js-classic-module-syntax.py` - hard gate joining the committed page sources' script tags to `site/js/`: module-only syntax (`import.meta`, static import/export) in a file loaded without `type="module"` is a parse error that kills the whole script, visible only in a browser. That is how the world-overview viewer shipped dead. Self-tests its detectors on every run. See [`docs/tooling/site-shell.md`](../docs/tooling/site-shell.md).
- `check-site-shared-helpers.py` - hard gate: a function definition under one of `site/js/site-util.js`'s shared names (`escapeHtml`, `rgbaCanvas`, `downloadFile`, `poseClipInto`, or the old local names `triggerDownload` / `escHtml`) anywhere else in the site sources. Waive a line with `// shared-helper-ok: <reason>`. Self-tests its detector on every run. See [`docs/tooling/site-shell.md`](../docs/tooling/site-shell.md).
- `check-port-tags.py` - `// PORT:` / `// REF:` tag drift checker (warn-only in the hook).
- `host-default-noops.py` - list host-trait methods whose default body does nothing and that no real impl overrides: arms `--live-audit` calls live and the game skips. Prints only.
- `unset-state.py` - list state a live play-host path reads and no play-host path sets up: an unreached setter, a field with only unreached writers, a field nothing writes. Prints only; rows settle on [`live-audit-triage.md`](../docs/tooling/live-audit-triage.md#state-no-host-sets-up).
- `port_tag_reader.py` - the one `// PORT:` / `// REF:` marker reader shared by `port-catalog.py`, `check-port-tags.py` and `check-port-provenance.py`, so a wrapped address list reads the same in all three.
- `check-register-address-cites.py` - warn-only worklist of settled-register rows graded `disassembly` that cite no instruction address (the cell or its `[details]` section). See [`docs/tooling/port-provenance.md`](../docs/tooling/port-provenance.md#the-sibling-question-for-the-register-does-a-disassembly-row-cite-an-address).
- `check-port-provenance.py` - asks whether a `// PORT:` address names the right
  routine, which no other gate does. Ranked worklist off the disassembly; not in
  the hook. Reviewed findings live in `port-provenance-waivers.toml`, each with
  what was read and what it showed. Code in `port_provenance/`; the split-module
  list and the other declared rows in `port_provenance/rows.py`. See [`docs/tooling/port-provenance.md`](../docs/tooling/port-provenance.md).
- `disc-coverage.py` (+ `disc-coverage-baseline.json`) - **hard gate**: coverage measured against the disc's own bytes rather than against our citations, ratcheted against a committed baseline. Self-skips without `extracted/` and the dump corpus, so it also runs in CI as a SKIPPED step. Code in `disc_coverage/`. See [`docs/tooling/disc-coverage.md`](../docs/tooling/disc-coverage.md).
- `byte-account-coverage.py` (+ `byte-account-baseline.json`) - **hard gate** (`--check`): ratchets the disc-wide byte accounting (`asset account` swept by `asset-investigation/byte-account-sweep.py`), the third denominator beside the code and recognition figures. Self-skips without disc data. See [`docs/tooling/byte-accounting.md`](../docs/tooling/byte-accounting.md).
- `retail-compare.py` (+ `retail-compare-baseline.json`) - driver over `legaia-engine retail-compare`: resolves the save library and extracted disc (also from a worktree), builds the engine, writes the report; `--check` asserts the committed ratchet, `--bless` merges new values in. Skips without data. See [`docs/tooling/retail-compare.md`](../docs/tooling/retail-compare.md). `--jobs` runs states in parallel and a binary-, disc- and state-keyed cache under `target/` reuses unchanged results (`--fresh` ignores it; `--bless`, `--check` and a `--smoke` run's own frames never read it).
- `frame-bench.py`, `frame-bench-web.mjs` - frame time, allocations and startup per scene on the native window and the browser play page, plus the browser's GPU span, display cadence, main-thread account, memory, player paths and dry audio. Report only, not a gate. See [`docs/tooling/frame-bench.md`](../docs/tooling/frame-bench.md).
- `pack-bench-web.mjs` - what an expansion pack costs in the browser: a painted tile to its `map_preview` on the workbench's canvas, a first pack-map entry by wasm export. See [`docs/tooling/frame-bench.md`](../docs/tooling/frame-bench.md#expansion-packs).
- `machine-bench.py` - one machine's base against tip from release binaries and built sites, zipped for sending back; runs on Windows. See [`docs/tooling/frame-bench.md`](../docs/tooling/frame-bench.md#another-machine).
- `movie-timeline-web.mjs` - one movie start on the play page as a timeline (request, span resident, install, first decode, picture, sound, motion), one JSON line per run. See [`docs/tooling/frame-bench.md`](../docs/tooling/frame-bench.md#movie-start).
- `play-loading-check.mjs` - the play page's loading window when one start replaces another mid-load, and the music a first load queues.
- `start-stall.py`, `start-stall-web.mjs` - how long the native window and the play page stand still between the title and the game, how fast presses are answered and where the music stops; `--check` fails on a stall. See [`docs/tooling/frame-bench.md`](../docs/tooling/frame-bench.md#standing-still-at-the-start).
- `play-disc-check.mjs` - the play page's disc reader against whole reads of the same bytes: eviction, holds, late landings, failed reads; `--disc` runs every XA and movie file. No browser. See [`docs/subsystems/browser-host.md`](../docs/subsystems/browser-host.md#the-disc-image).
- `host-pair.mjs` - the native window and the built play page on one pad script: paired by world frame, pixels scored and `host_trace` diffed, over field, menus, shops, fights, minigames and retail card saves ([`host-drift.md`](../docs/tooling/host-drift.md#the-host-pair-run)). Prints; Sony-derived output, scratch only.
- `page-sound-web.mjs`, `page-sound-compare.py` - the play page running by itself: the audio blocks its engine hands over and what reaches the output, compared with each other and with the native mix ([`page-sound.md`](../docs/tooling/host-drift/page-sound.md)). Sony-derived output, scratch only.
- `frame-hash-web.mjs` - the browser frame-hash oracle: one hash line per stepped frame, compared line for line between two bundles. See [`docs/tooling/frame-hash.md`](../docs/tooling/frame-hash.md). `browser-session.mjs` is the launch and process walk both browser drivers share.
- `cost-ratchet.py`, `cost-baseline.json` - the ratchet on counts: bundle gzip size, browser GL draws and wasm bytes per frame, native allocations per frame. A `full-gate.py` gate. See [`docs/tooling/frame-bench.md`](../docs/tooling/frame-bench.md#cost-ratchet).
- `pixel-reasons.py` (+ `pixel-reasons.toml`, `pixel-reasons-baseline.json`) - the register of reasons for the pixels that differ from retail, over a `retail-compare --images` output and strict films: `--claim` measures what a cause accounts for, `--check` fails on a stale claim or a fallen share, `--check-files` is the disc-free gate. See [`docs/tooling/pixel-reasons.md`](../docs/tooling/pixel-reasons.md).
- `still-camera-fit.py` - whether a battle still's loss is its camera's: the still's image child run again under whole-unit nudges of the drawn pose ([`docs/tooling/retail-compare/displayed-frame-floor.md`](../docs/tooling/retail-compare/displayed-frame-floor.md#is-it-the-camera)).
- `retail-compare-buffers.py` - report over a `retail-compare --images` output: each engine frame against both of the state's framebuffers, naming the frames that drew retail's next pass ([`docs/tooling/retail-compare.md`](../docs/tooling/retail-compare/divergence.md#the-other-framebuffer)).
- `audio-pcm.py` - records mednafen's own output from library states and scores the engine's mix against it (`legaia-engine pcm-retail`): the SPU model alone and the whole track, by correlation and level; `--check` asserts `audio-pcm-baseline.json` once one is committed, `--propose PATH` writes a candidate. Skips without data. See [`docs/subsystems/audio.md`](../docs/subsystems/audio/pcm.md).
- `played-sound-films.py` - scores the whole mix while something happens (doors, walks, fights, minigames) against `mednafen/play-record.py` recordings, over `ci/film-sets/played-sound.txt`, and one battle action at a time over `ci/film-sets/played-battle.txt`; `--replay DIR` plays the fights on retail's recorded steps and rolls, `--propose PATH` writes a baseline, `--check` holds it. See [`docs/subsystems/audio/pcm.md`](../docs/subsystems/audio/pcm.md#played-sound).
- `audio-pcm-tracks.py` - `audio-pcm.py`'s `track` channel for every `music_01` track: stores the track word in a scratch copy of a mednafen field state, lets retail's own poller load and play it, saves a state there and scores it. Report only.
- `audio-note-fit.py` - splits `legaia-engine pcm-retail`'s render into one stem per note and fits each note's time offset and gain against a mednafen recording, so a residual reads as a line in pitch, in the flush's staged voices or as a vsync off (numbers only, gates nothing).
- `audio-sweep.py` - driver over `legaia-engine audio-sweep`: what libsnd is playing in every retail library state (track, play flag, sequence volume, tempo, cue voices, battle track) against the seeded engine; `--check` asserts `audio-sweep-baseline.json` once one is committed, `--propose PATH` writes a candidate. Skips without data. See [`docs/subsystems/audio.md`](../docs/subsystems/audio/state-sweep.md). `--jobs` seeds states in parallel.
- `cue-differential.py`, `cue-differential-baseline.json` - driver over `legaia-engine cue-differential` and `seq-differential --track all`: every static cue and runtime row keyed through retail's drainer and through the port's director (levels, pitch, ADSR, reverb bit, sample bytes), one state per scene and one battle state per formation, then every track's score through retail's libsnd and the port's sequencer; `--check` fails where a state's differing rows or a track's differing vsyncs rise, `--propose PATH` writes a candidate. Skips without data. See [`docs/subsystems/audio/differentials.md`](../docs/subsystems/audio/differentials.md#the-cue-differential).
- `capture-coverage.py` - report: the retail corpus's denominator taken from the disc (scenes, monsters, enemy attacks, player casts, cast modules, screens), each item held / scored by a retail state, plus the ranked worklist of the rest; runs `legaia-engine retail-compare --census`. Not a gate. See [`docs/tooling/capture-coverage.md`](../docs/tooling/capture-coverage.md).
- `cast-sequence-batch.py` - runs a file of casts through `cast-sequence.py`: retail recordings side by side (`--jobs`), then the engine runs and scores one at a time.
- `film-cues.py`, `film-cue-baseline.json`, `film-sets/` - the cue ratchet over the cast-sequence films: the committed film sets (batch files for `cast-sequence-batch.py`) and `--check` on a run of them, failing when a baselined film plays fewer of retail's cues; `--propose PATH` writes a candidate. Skips without reports. `--gate film-sets/gate.txt --out DIR` films the fixed gate set off its cached recordings and fails on a fallen or unmeasured film (a `full-gate.py` gate). See [`docs/tooling/cast-sequence-oracle.md`](../docs/tooling/cast-sequence-oracle.md#the-cue-ratchet).
- `battle-end-films.py` - runs `film-sets/battle-end.txt` (films through the battle's end and back to the field) and prints one table: each battle-end state's length on both sides, its image mean, camera gap, `rand()` agreement, pose and cues.
- `film-images.py`, `film-image-table.tsv` - the films' image channel against the committed per-film table of the four sets: `--report` prints set means, falls and rises for a run (film directories, or `--tsv` a summary table), `--write` takes the run as the table. Reports only, gates nothing. See [`docs/tooling/cast-sequence-oracle.md`](../docs/tooling/cast-sequence-oracle.md#the-image-table).
- `film-strict.py` - the films' strict pixel scores over whole sets: set means, one ranked list of worst moments, the `rand()` splits, free against forced, and `--check` against a baseline.
- `film-step-agreement.py` - the films' frame step, retail against engine, on the game clock and band by band (strike states, cast states, capture band, Done band); `--films` lists the bands that part, `--costs` writes retail's unloaded frame costs for fitting a cost term. Reports only. See [`docs/tooling/cast-sequence-oracle.md`](../docs/tooling/cast-sequence-oracle.md#the-step-agreement-table).
- `film-step-model.py` - the cost model's own step agreement on `--retail-steps` films: the step law replayed over the engine's census prices (line and derived) on retail's trajectory, other passes on retail's entries; `--edges` lists each pass off retail's step by its knife edge, `--plain` scores a plain run frame by frame. Reports only. See [`docs/tooling/cast-sequence-oracle.md`](../docs/tooling/cast-sequence-oracle/strict-score.md#the-cost-model-on-retails-trajectory).
- `film-pace.py` - the battle films on the port's own frame prices and random stream, ranked by how far they drift from retail (vsyncs, frame steps, camera, cues); `--against` lists what moved between two runs. Report only. See [`docs/tooling/cast-sequence-oracle/own-pace.md`](../docs/tooling/cast-sequence-oracle/own-pace.md).
- `play-clock-films.py` - the port's battles on a player's console timing against Mednafen recordings (`frame-cost-film.py`): step agreement, pass lengths, cue offsets and camera error a film. Report only. See [`docs/tooling/cast-sequence-oracle/play-clock.md`](../docs/tooling/cast-sequence-oracle/play-clock.md).
- `frame-cost-agreement.py` - scores the GPU-inclusive frame-cost model against the frame steps either emulator stored, through the frame driver's step law (`FUN_80016B6C`).
- `cd-poll-steps.py`, `field-cd-frames.py` - a battle frame's (field frame's) work priced apart from its CD interrupt time, off a `--cd-trace` recording's `cd.csv` ([`emulator-timing.md`](../docs/tooling/emulator-timing.md)).
- `field-sound-films.py` - the field sound film set: `walk-film.py --audio` over every film of `ci/film-sets/field-sound.txt`, the retail side cached under `captures/film-retail/field-sound/`; prints one row a film (cue pushes, then the heard and the script-side music edges, each paired against the engine's with its widest offset). Report only. See [`docs/tooling/walk-film.md`](../docs/tooling/walk-film.md#the-musics-columns).
- `cutscene-films.py` - the cutscene film set `ci/film-sets/cutscene.txt`: each beat opened from a library state by standing the player on its walk-on tile, scored op by op (timing, camera, cast, cues); `--check` ratchets the set against `ci/cutscene-baseline.json` (made stops, last and widest lag, camera-off vsyncs).
- `field-cost-films.py` - the field frame-cost model's gates: `record` films each state of `ci/film-sets/field-cost.txt` into `captures/film-retail/field-cost/` (a durable cache, never deleted), `score` runs the engine side and reports the film rung agreement, the unanchored step and the state rings. Report only. See [`docs/tooling/walk-film.md`](../docs/tooling/walk-film.md#the-frame-cost-gates).
- `npc-talks.py`, `npc-talks-baseline.json` - one talk with each placement of `ci/film-sets/npc-talks.txt`, retail beside the engine: the talker's, the player's and the bystanders' headings and clips, and the vsyncs the box opens and closes. `--record` fills `captures/film-retail/npc-talks/`; `--check` is a `full-gate.py` gate and skips without the cache. See [`docs/tooling/walk-film.md`](../docs/tooling/walk-film.md#npc-talks).
- `npc-idle.py` - every placement of the towns in `ci/film-sets/npc-idle.txt`, left alone for 45 seconds, retail beside the engine on every vsync. `--record` fills `captures/film-retail/npc-idle/`; `--check` skips without the cache or a baseline. See [`docs/tooling/walk-film.md`](../docs/tooling/walk-film.md#people-over-time).
- `npc-blocks.py` - the player stood in front of each walking placement of `ci/film-sets/npc-blocks.txt` and then pushed into it, retail beside the engine: every walker's path and the player's, pose by pose.
- `walk-film-rand.py`, `walk-film-rand-baseline.json` - the ratchet on how far each field state's idle walk film holds retail's `rand()` word: runs the engine side of every film cached under `captures/walk-film-retail/` and fails `--check` when a film's agreeing draws fall; `--propose PATH` writes a candidate. A `full-gate.py` gate; skips without the cache. See [`docs/tooling/walk-film.md`](../docs/tooling/walk-film.md#the-rand-ratchet).
- `cast-sequence.py` - driver for the cast-sequence oracle: records one spell / summon / monster cast under PCSX-Redux and in the retail-compare image child, then scores the two frame by frame. Report only, not a gate. See [`docs/tooling/cast-sequence-oracle.md`](../docs/tooling/cast-sequence-oracle.md). Each stage is cached under `--out`: `--recapture`, `--reseed` and `--rerecord` re-run one.
- `cast-camera-rank.py` - ranks cast-sequence films by camera error instead of image score, worst first, off each film's `camera.csv` ([`cast-sequence-oracle.md`](../docs/tooling/cast-sequence-oracle.md)).
- `cast-arm-cost-rows.py` - a cast film's per-frame cost read off its retail recording arm by arm; `--rust` prints the rows of `CAST_ARM_COST_TAILS` (`--capture`: `CAPTURE_ARM_COST_TAILS`).
- `battle-prim-diff.py` - report: a battle frame's primitives (`LEGAIA_DIAG_BATTLE_PRIMS`) against a state's ordering-table packets, missing / extra / moved per family. See [`docs/tooling/retail-compare.md`](../docs/tooling/retail-compare/image.md#a-battle-frame-primitive-by-primitive).
- `draw-family-diff.py` - report: a retail frame's display list against the engine's `LEGAIA_DIAG_DRAWS` draw census, texture family by texture family. See [`docs/tooling/retail-compare.md`](../docs/tooling/retail-compare/image.md#comparing-a-frame-draw-by-draw).
- `replay-port-coverage.py` - joins `cargo llvm-cov` output for the replay ladders against the port catalog's anchors: what a pad-driven run actually executes, against what the static graph calls live. Code in `replay_port_coverage/`; the ladder list is `ladders.py` there. See [`docs/tooling/reach-triage.md`](../docs/tooling/reach-triage.md).
- `branch-coverage.py` - report, disc-gated: how much of each retail routine the kernel differential exercises. `--record` runs the suite with the `branch-cov` feature and `PSX_RETAIL_EXEC_BRANCHES` on; the report folds which way each conditional branch went, per routine image (`--worst N`, `--addr VA`, `--worksheet VA`), over all branches and over the ported arms that the `branch-coverage-scope/*.toml` rows leave in scope (one file per area, so parallel branches do not conflict; `--check-scope` validates the rows and flags duplicates). Not a gate. See [`docs/tooling/retail-kernel-differential.md`](../docs/tooling/retail-kernel-differential.md#branch-coverage).
- `differential-coverage.py` (+ `differential_map.py`, `differential-coverage-baseline.json`) - disc-free: how many `// PORT:` routines the retail kernel differential runs, read off the `differential!` declarations in `crates/retail-exec/tests/`; `--check` gates on the baseline.
- `checked-arms.py` - report, disc-gated: of the directions branch coverage counts, which ones a test's comparison sees. Builds the `branch-flip` interpreter, flips one branch on retail's side per mutant and reruns the tests that took it; a failure is a checked arm, a pass an unchecked one (`--sample N --seed S`, `--addr VA`, `--all`, `--recheck K`, `--cost`). Results under `target/checked-arms/`, addresses and hashes only. Not a gate. See [`docs/tooling/retail-kernel-differential.md`](../docs/tooling/retail-kernel-differential.md#checked-arms).
- `export-replay-coverage.sh` - writes the per-ladder `target/cov-<test>.json` exports that `replay-port-coverage.py` joins (instrumented, never `--release`); with ladder names it exports only those.
- `update-progress-metrics.py` - refresh `progress-metrics.json` from `disc-coverage.py` + `port-catalog.py`. Run locally on a machine with disc data and commit the result; the site build has none and can only render what is committed.
- `check-progress-metrics-freshness.py` - **warn-only** in the hook: compares the committed `progress-metrics.json` the home page's research line renders against `port-catalog-baseline.json` beside it. Both files are committed, so it needs no disc, no corpus and no catalog pass; `--live` adds the expensive comparison and `--strict` exits 1. It never rewrites the JSON - that is a deliberate, reviewed commit. See [`docs/tooling/disc-coverage.md`](../docs/tooling/disc-coverage.md).
- `progress-metrics.json` - that committed output, read by the site for the home page's research line.
- `film-timelines.py` (+ `film-timelines.json`) - where in each film the port differs from retail, as short strips for the site, and the battle films on the port's own pace; `--from SECTION=DIR` reads finished film runs, `--check` is a disc-free gate. See [`docs/tooling/score-distribution.md`](../docs/tooling/score-distribution.md#timelines).
- `test_site_measures.py` - disc-free tests of the home page's comparison section (`site/_measures.py`): zero misses, a missing file, a strip that no longer fits its baseline.
- `image-port-status.json` (+ `image-scoped-verdicts.toml`) - the per-image port table `update-progress-metrics.py` also writes for `site/_gen.py`, and the per-image verdicts for VA-aliased addresses it reads (the ignore list keys by bare VA, so it cannot say what the routine is in one image). See [`docs/tooling/disc-coverage.md`](../docs/tooling/disc-coverage.md#per-image-port-status).
- `check-baseline-loosening.py` (+ `baseline-loosenings.toml`) - hard gate, disc-free: a ratchet baseline value that moved the wrong way against the base revision needs a ledger entry naming the step and the reason. `--propose` prints the entries. See [`docs/tooling/ratchet-integrity.md`](../docs/tooling/ratchet-integrity.md).
- `run-disc-tests.sh` + `disc-test-tally.py` - the disc-gated suite with a count of what ran: fails on a test that skipped for want of the disc, reports skips on other inputs. Used by the `disc-test` job and `disc-nightly.yml`.
- `run-test-programs.py` - runs a workspace's test programs side by side as `cargo test` would run each one, longest first within a thread budget; `run-disc-tests.sh` uses it. `--self-test` needs no build. See [`docs/tooling/build-and-test-speed.md`](../docs/tooling/build-and-test-speed.md#where-a-test-run-goes).
- `extract-for-tests.sh` - extracts the disc into a cache folder outside the checkout and links `extracted` to it, for `disc-nightly.yml`. See [`docs/tooling/ratchet-integrity.md`](../docs/tooling/ratchet-integrity.md#skipped-tests).
- `play-depth.py` - report, disc-free: the continuous-run reach (full-game ladder part C) and the retail-compare image floor, read off the committed baselines. The two figures with room left once the catalog and the segmented ladder sit at their ceilings.
- `check-shell-observer-traps.py` - hard gate over the shell corpus for the three "observer inside the observed" defects (pipe exit status, self-matching `pkill`/`pgrep`, `grep`'s no-match exit 1). Self-tests its detectors on every run. See [`docs/tooling/shell-observer-traps.md`](../docs/tooling/shell-observer-traps.md).
- `check-ui-host-drift.py` (+ `ui-host-drift-waivers.toml`) - hard gate: every `engine-ui` draw builder must reach both hosts, paired host geometry constants must carry equal values, and paired simulation injection sites must name the same kernels. Code in `ui_host_drift/`: declared rows under `rows/` (host source paths in `rows/host_files.py`), analysis under `tiers/`. See [`docs/tooling/host-drift.md`](../docs/tooling/host-drift.md).
- `check-page-export-reach.py` (+ `page-export-reach-waivers.toml`) - hard gate: every `LegaiaRuntime` wasm export is named by a `site/` source or waived with a kind and a reason; stale waivers fail. See [`docs/tooling/host-drift.md`](../docs/tooling/host-drift.md#page-export-reach).
- `check-trait-override-symmetry.py` (+ `trait-override-waivers.toml`) - hard gate: an `engine-core` trait whose methods all carry default bodies lets a host forget a hook with no compile error, so every host implementing one must override the same set. Same page.
- `port-catalog.py` (+ `port-catalog-ignore.toml`, `features.toml`, `port-catalog-baseline.json`) - per-function port worklist, `--dashboard`, and a `--check` ratchet over the worklist / ported counts. Hard gate in the hook; a SKIPPED step in CI, since the `dumped` column reads the gitignored dump corpus. Code in `port_catalog/`. The live pass keeps parsed sources in a content-keyed cache under `target/port-catalog/`.
- `proposed-ignore-additions.toml` - generated by `ghidra-analysis/classify-worklist.py`, consumed by no gate. **Review row by row before merging any of it into `port-catalog-ignore.toml`** - the file's own header says why.
- `function-coverage.py` - Ghidra-dump citation coverage report.
- `full-gate.py` - the end-of-work gate as one command: every Repo Gates step in a clean worktree, fmt, clippy, the disc tests, the ladder and its seeds, retail-compare, audio, the bundle and its page checks, with a timing table, `--only` / `--skip` / `--list` / `--resume`, and `--ladder-round N` for 4 of the 16 playthroughs. Reads its run lines out of `main-ci.yml`. Never blesses or pushes. See [`docs/tooling/build-and-test-speed.md`](../docs/tooling/build-and-test-speed.md#the-full-gate).
- `revert-scan.py` - lines a commit on a branch deleted that another commit on the same branch wrote: how a lane committing a stale copy of a file shows up. For reading, not a verdict.
- `pack-modes-web.mjs` - the custom game modes page: presses *Play in 3D* on every game of the sample pack with a disc loaded, and fails when one leaves the player on the map without its game.
- `site-flows-web.mjs` - what a visitor in a hurry does on the interactive pages: a scene picked over the naming prompt, a second pick while the first loads, a wrong file, Back after a framed game, three tracks at once, the sound switch off, coins won in the engine, a disc patch, a disc of another release picked during a game, a European disc on the asset pages, pack maps entered with no loading window, two players in a room (needs a built `legaia-relay`). One line per flow; a flow that cannot run says why.
- `workbench-work-web.mjs` - the expansion workbench's 3D preview on the sample pack's heaviest map, by counts: draws and bytes a frame, vertices left once merged, blend orders and skipped frames of a turning camera, what a first and a second opening send, meshes sent for one repainted tile, rebuilds for moved props, slices a map opens in. Fails past a limit; skips without the disc. See [`docs/tooling/expansion-workbench.md`](../docs/tooling/expansion-workbench.md#cost-on-a-big-map).
- `quality-ladder-web.mjs` - the play page's automatic quality step-down: its decision on synthetic frame gaps, and with a disc its wiring on the page (retail exempt, player's choice, `localStorage` byte-identical).
- `semi-order-web.mjs` - the play page's blend-pass order predicates under node, no browser or disc: which ABR mode pairs `semiCommute` leaves unordered, checked against the blend equations themselves, which meshes `mixedSemiOrder` keys, and which frames run the battle stage's key pass. See [`docs/tooling/host-drift.md`](../docs/tooling/host-drift/host-pair-findings.md#the-cross-mesh-blend-merge).
- `check-pages.mjs` - headless page checks over a built site: every generated page loads with no error, the bundle instantiates, the modes page lists its cards, and with a disc the play page enters a scene and draws.
- `build-wasm.sh` - builds both WASM bundles, the tool bundle into `site/wasm/` and the play bundle into `site/wasm/play/`; the deploy job runs it too. Neither is **committed**; run this once to browse `site/` locally. `--fast` builds the iteration bundles ([what it costs](../docs/tooling/build-and-test-speed.md#the-wasm-bundle)) and `--only play` one of them. It bakes in the release of a tagged HEAD (`release-version.sh`) and stamps a `SOURCE_STAMP.json` beside each (untracked).
- `check-wasm.sh` - local WASM build smoke; `--full` verifies the stamp. **Not wired into anything** - CI builds both bundles' crates for `wasm32-unknown-unknown` inline instead. Run it by hand.
- `check-wasm-target.sh` - `cargo check` for the wasm32 target, the only gate that compiles the browser host's `#[cfg(target_arch = "wasm32")]` code. Every other cargo gate builds for the host triple and cannot see it. **Hook tier**, spent when a staged file belongs to a crate carrying such a block; CI's own wasm build runs after merge, not on the PR. See [`docs/tooling/host-drift.md`](../docs/tooling/host-drift/gates.md#the-browser-host-is-also-the-one-nothing-here-compiles).
- `check-wasm-freshness.py` - does your locally built `site/wasm/` bundle still match this tree's sources? Content-addressed, because mtime and `git log` reasoning both return false "in sync" answers. **Advisory**, in CI and in the hook alike: it never fails a build, because the bundle is untracked output the deploy job rebuilds. See [`docs/tooling/shipped-bundle-freshness.md`](../docs/tooling/shipped-bundle-freshness.md).
- `setup-cross-toolchain.sh` - provision one release target's cross toolchain (rustup std, zig + `cargo-zigbuild`, the amd64 ALSA sysroot); idempotent, root-free except mingw-w64, which it only checks for. See [`docs/tooling/releases.md`](../docs/tooling/releases.md).
- `release-build.sh` - build + package one release target into `target/dist` (archive + `.sha256`). Driven per target by `.github/workflows/release.yml`.
- `release-version.sh` - the release version a build bakes in as `LEGAIA_RELEASE_VERSION`: from a tag (`release.yml`), or from the `v*` tag on HEAD (`build-wasm.sh`, `--remote` in the deploy job); nothing for an untagged commit, a development build. See [the engine build id](../docs/subsystems/netplay.md#the-engine-build-id).
- `third-party-licenses.py` - write `THIRD-PARTY-LICENSES.txt` for one release target from the crates the binaries link (`cargo tree` set, each crate's own license files); `release-build.sh` stages it into every archive.
- `select-ci-target-dir.sh` - narrows `main-ci.yml`'s persistent `CARGO_TARGET_DIR` cache to a subdirectory keyed on the exact `rustc` build and prunes every other key, so a toolchain bump on the runner starts cold instead of handing the new compiler the old one's rlibs (`E0514` in the doctest pass). Also fails fast when `rustc` and `rustdoc` versions disagree.

### lib/

Sourced, not executed:

```bash
source "$(git rev-parse --show-toplevel)/scripts/lib/proc.sh"
```

- `proc.sh` - `proc_kill_tree` / `proc_spawn_group` / `proc_group_alive` /
  `proc_kill_group` / `proc_wait_pid` replace `pkill -f` and `pgrep -f`, which
  match the caller's own command line; `run_capture` replaces
  `cmd | tail && echo OK`, which reports the tail's exit status rather than the
  command's; `grep_count` / `grep_found` keep `grep`'s no-match exit 1 from
  aborting a script under `set -e`. Rationale and the failure history:
  [`docs/tooling/shell-observer-traps.md`](../docs/tooling/shell-observer-traps.md).

### ghidra-analysis/

Static-overlay and code-analysis tooling. Some scripts import siblings as
modules (`disasm-overlay-fn.py` → `mips_gte`; `find-addprim-emitters.py` /
`analyze-walk-ground-tiles.py` → `gpu_packets`), which is why they share this
directory.

- `extract-mednafen-overlay.py` / `extract-duckstation-overlay.py` - slice a runtime overlay out of a save state.
- `analyze-overlay.sh` / `import-overlay-named.sh` / `bulk-import-overlays.sh` / `sweep-overlays.sh` - extract → import-into-Ghidra pipelines (`overlays*.spec` drive the sweep).
- `auto-name-overlay.py` - auto-label an imported overlay.
- `disasm-overlay-fn.py` + `mips_gte.py` - capstone MIPS disassembly with COP2/GTE annotation.
- `gpu_packets.py` + `find-addprim-emitters.py` + `analyze-walk-ground-tiles.py` - PSX GPU-primitive decode + emitter/ground-tile analysis.
- `split-tail-call-band.py` - cuts a frameless tail-call band (leaves sharing one epilogue, no frame and no `jr ra`) into its leaves at the `j` sites that leave the band.
- `find-gte-light-consumers.py` - disc-wide census of the GTE commands that read the light matrix (`NCS` / `NCT` / `NCDS` / `NCDT` / `NCCS` / `NCCT`, `MVMVA` with matrix 1) over SCUS and every based overlay image.
- `call-graph.py` / `scan_funcs_for_addr_range.py` - call-graph + address-range scans over the Ghidra dumps.
- `dump_header.py` - the ONE parser for a dump's `size=` / `entry=` header, imported by every instrument over the corpus. Each used to carry its own regex, and since the corpus spells each field several ways, each silently rejected a different subset of real dumps.
- `check-dump-stat-drift.py` - **hard gate**: committed prose quoting a dump statistic the dump no longer reports. A stale caveat ("the dump is empty, do not port this") suppresses work with no trace that it did.
- `check-dump-base-integrity.py` (+ `dump-base-baseline.json`) - **hard gate** (`--check`): a dump whose printed addresses are a constant delta from where its bytes actually live. `--shape` is the second axis (truncation / headerless), `--audit-dumpers` the third (which dump scripts still carry the defect).
- `check-jal-target-integrity.py` (+ `jal-target-baseline.json`) - **hard gate** (`--check`): a decoded call target landing on no function entry, which localises a byte window whose link base is unrecovered.
- `attribute-dump-extents.py` -> `dump-extent-attribution.csv` - which extracted image really holds each VA-ambiguous dump extent, decided by bytes. Committed, and consumed by `ci/disc-coverage.py`; without it every overlay extent stays ambiguous by address.
- `slot_b_band.py` - the slot-B module band's own structure (frame partition, spawn records, the move-VM width walk that bounds the highest one, and each image's structural content end). Imported by `ci/disc-coverage.py`, `attribute-dump-extents.py` and `inherited_tail.py`, so the three answer identically; mirrors the authority `legaia_overlay_images::slot_b_module`.
- `classify-worklist.py` -> `worklist-classification.csv` + `ci/proposed-ignore-additions.toml` - is a worklist address a portable function entry at all (`REAL` / `INTERIOR` / `DUPLICATE` / `VA_ALIASED` / ...). Both outputs are committed and neither is gated, so an empty one means "unrun" just as readily as "clean" - re-run before citing it.
- `resolve-phantom-va.py` - byte-level owner resolution for a printed VA against named candidate readings; picks up the short bodies and data regions the base-integrity sweep declines to judge.
- `locate-entry-image.py` - which based overlay image actually holds a worklist address's function entry, from disc bytes (stack-frame prologue + in-image `jal` sites). Disambiguates the VA aliasing at the shared `0x801CE818` / `0x801F69D8` bases; prints both signals rather than a verdict, because leaf entries have no frame and jump-table / SCUS-called entries have no in-overlay `jal`.
- `find-address-word-refs.py` - who references an address, in five forms at once: literal LE word (function-pointer table / actor-template slot), `lui` pair (`addiu`/`ori` materialisation or a load / store carrying the low half), `jal`, `j`, PC-relative branch. Sweeps SCUS, the based overlay images and (`--prot`) the raw bytes of every extracted PROT entry, so "no caller" becomes a statement about the disc rather than about one tool's blind spot. `--range` answers "who references this table", `--home` marks the branch hits a slot sibling contributes at the shared base. See [`docs/tooling/address-reference-scan.md`](../docs/tooling/address-reference-scan.md).
- `audit-code-caves.py` - every region a patcher feature writes over retail bytes, swept in one pass for a word, jump, branch or `lui` pair landing anywhere inside it from outside; the Point Card strike's jump-table word is its control, and the leads already ruled out are named with their reason. See [`docs/tooling/address-reference-scan.md`](../docs/tooling/address-reference-scan.md#auditing-the-code-caves).
- `find-gp-relative-refs.py` - the sibling for the forms that scan cannot see: `disp($gp)` small-data access and a materialised base plus a displacement (it reports `lui`+load/store pairs too) (every scratchpad access). Same page.
- `export-splat-symbols.py` - the project's SCUS_942.54 function names as a splat `symbol_addrs.txt`, for a matching decompilation: hand-pinned names, the function directory's named rows, optionally PsyQ names guessed off the ignore list (`--lib-guesses`) and sizes from a local dump corpus (`--dumps`). Executable only; overlay addresses alias across images.
- `mips_walk.py` - the register walk both reference scans share (copies, indexed bases, delay slots, branch forks), so their precision is defined once.

See [`docs/tooling/ghidra.md`](../docs/tooling/ghidra.md) and
[`docs/tooling/static-overlay-pipeline.md`](../docs/tooling/static-overlay-pipeline.md).

### asset-investigation/

Disc-asset RE probes. `decode_slot4_subbodies.py`, `slot4_to_obj.py`, and
`slot4_topdown_png.py` borrow disc helpers from `pcsx-redux/` via `sys.path`.

**Run these from the repo, not from a scratch directory.** `sys.path[0]` is the
running script's own directory, so any `.py` sitting beside a script shadows a
module of that name for every import beneath it - including imports a dependency
makes internally. A stray helper dropped next to a script has already presented
as `capstone` failing with a circular-import "partially initialized module",
reproducible only from that directory. Same shape as the self-matching observers
in [`shell-observer-traps.md`](../docs/tooling/shell-observer-traps.md): the tool
is inside what it is measuring.

- `walk-film.py` - driver for the field walk film: one retail state and one pad schedule on both sides, paired pass by pass. Report only, not a gate. See [`docs/tooling/walk-film.md`](../docs/tooling/walk-film.md).
- `minigame-film.py` - driver for the minigame film: one retail minigame state and one pad schedule on both sides, paired game frame by game frame. See [`docs/tooling/minigame-film.md`](../docs/tooling/minigame-film.md).
- `minigame-sound-films.py` - the minigame sound film set `ci/film-sets/minigame-sound.txt`: cue stores, direct voices and CD-XA clip starts over the five minigames, paired call by call; `--check` ratchets it against `ci/minigame-sound-baseline.json`. See [`docs/tooling/minigame-film.md`](../docs/tooling/minigame-film.md#the-sound-set).
- `widescreen-sweep.py` - draws every scene, cutscene record, battle cast and screen at 4:3, 16:9 and wider on one tick and ranks what the widening cannot explain. See [`docs/tooling/widescreen-sweep.md`](../docs/tooling/widescreen-sweep.md).
- `tick-digest-diff.py` - pairs a retail-compare run's image children with its headless seeds tick by tick, off one `LEGAIA_DIAG_TICK_DIGEST` file, and names where each pair parts.
- `gate-replay.py` - driver for the gate replay: one engine run's pad on a retail state, cut into beats at state gates and resynchronised at each. Report only, not a gate. See [`docs/tooling/gate-replay.md`](../docs/tooling/gate-replay.md).
- `cue_by_clip.py` - per seat and clip, the sound cues of a `cast-sequence.py --physical` recording on both sides, with each cue's offset from its clip's commit; reads a strike past the rolls the two streams dealt apart.
- TIM/TMD: `build_tim_review.py` / `apply_tim_review.py`, `montage_tims.py`, `scan_tims_and_match_prot.py`, `find_large_tmd_packs.py`, `render_battle_char_true.py`, `render-unplaced-tmds.py`, `verify_battle_char_pack.py`.
- World-map / slot-4: `decode_slot4_subbodies.py`, `slot4_to_obj.py`, `slot4_topdown_png.py`, `classify_dat_8007c018.py`, `extract-world-placements.py`, `analyze_world_map_vm_log.py` (the live-RAM GPU-tile variant `analyze-walk-ground-tiles.py` lives in `ghidra-analysis/`).
- Scene / font / naming / save: `scene-asset-detect.py`, `find-font-carrier.py`, `cdname_shift_analysis.py`, `match_title_staging_to_prot.py`, `find_save_offsets.py`.
- Battle / story-flag sweeps: `audit_module_hp_stores.py` (stores to the battle-actor HP triple across the capture-class spell modules), `flag_helper_call_sweep.py` (every disc-wide `jal`/`j` into the story-flag SET/CLEAR/TEST helpers, with the `a0` operand classified constant vs computed), `battle-heap-walk.py` (walks the custom 2-pool heap's free + allocated rings offline in a main-RAM extract from either emulator's save state; see the heap-budget section of `docs/subsystems/battle.md`), `battle-heap-ledger.py` (nets an `autorun_battle_heap_ledger.lua` allocator trace into the attributed ledger).
- Whole-TOC byte accounting: `byte-account-sweep.py` runs `asset account` over every PROT entry and rolls the residue up by entry class and by shape, so the worklist is ordered by the disc rather than by what anybody sampled. Emits a numbers-only CSV under `target/` (gitignored; the per-run `head` hex `--json` prints is disc bytes and is dropped). See [`docs/tooling/byte-accounting.md`](../docs/tooling/byte-accounting.md).
- Overlay disasm: `overlay_disasm.py <overlay.bin> <base_va_hex> [start_va_hex [n]]` - linear MIPS32-LE disassembler over an as-loaded overlay `.bin` (from `asset overlay extract`); decodes per-word so embedded data emits `.word` instead of halting the sweep. Whole-file dump (grep target) or a windowed function view.

### recomp/

Static-recomp differential-oracle tooling. Traces are Sony-derived and are
never committed. Pairs with `legaia-engine sim-trace`; the reference is
[`docs/tooling/recomp-differential.md`](../docs/tooling/recomp-differential.md).

- `probe.py` - TCP debug-server client + CLI, with the protocol's traps baked in.
- `preflight.py` - tells a self-wiping runtime, a stale build and a stale snapshot apart *before* a capture runs, so a capture failure is not silently read as a divergence.
- `apply_boot_state_fix.py` - reapplies the savestate-resume fix to a fresh runtime checkout.
- `trace_capture.py` / `trace_diff.py` - frame-tagged canonical JSONL capture, and the per-channel first-divergence report over two of them.
- `audio_note_capture.py` / `note_diff.py` - the same pair one level down, over note events read off the recomp's SPU rather than over frame state: key-on with ADPCM address, pitch, per-voice volume and ADSR, key-off, loop edges.
- `xa_cue_capture.py` - per-art CD-XA voice-shout cues, captured through the arts-voice selector and the XA clip starter.
- `minigame_warp.py` - warp a live instance into a mode-24 minigame through the field VM's op-`0x3E` door-warp arm (which names no scene and makes no call - it writes SCUS globals and lets the mode dispatcher do the rest).
- `test_*.py` - synthetic-fixture unit tests for the diff/preflight/warp/capture logic; no runtime and no disc needed.

### vrc-diorama/

The transport layer that carries live battle state into a VRChat world for the
diorama feature. It rides on the battle-state probe (`pcsx-redux/lib/probe/battle_state.lua`)
and is otherwise self-contained; its own [`README.md`](vrc-diorama/README.md) is the
reference. No Sony bytes - wire-protocol structure only.

- `register_schema.toml` - single source of truth for the MIDI register protocol.
- `codegen.py` - emits `generated/registers.lua` (encoder) + the UdonSharp
  `Registers.cs` (decoder); `--check` is a pre-commit drift gate.
- `midi_encoder.lua` / `midi_sink.lua` - `BattleState` -> CC messages (MSB-first,
  commit-latched) -> ALSA `snd-virmidi` device. Driven by
  `pcsx-redux/autorun_battle_midi_stream.lua`.
- `setup-virmidi.sh` / `verify-virmidi.sh` - one-time virtual-port setup + a
  no-VRChat end-to-end loopback check.
- `test_*.lua` - offline encoder/sink/round-trip validation (run with `luajit`).
- `world-project/` - drop-in VRChat world assets (UdonSharp decoder + `.meta` +
  Windows VCC setup guide).

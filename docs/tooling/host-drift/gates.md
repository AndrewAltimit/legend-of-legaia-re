# Host drift: where the rows live and where the gates run

Part of [host drift](../host-drift.md): the row files each tier reads and the hooks and CI jobs that run them.

## Where the rows live

`scripts/ci/check-ui-host-drift.py` is an entry point: it calls the
[`ui_host_drift`](../../../scripts/ci/ui_host_drift/__init__.py) package, whose
docstring is the text `--help` prints. The package keeps three things apart: the
rows a contributor edits, the analysis that reads them, and the report.

| File | Holds |
|---|---|
| [`roots.py`](../../../scripts/ci/ui_host_drift/roots.py) | `REPO`, `UI_SRC` / `UI_SRCS`, `HOSTS` (each host's source roots), `SHARED_COMPOSERS`, `WAIVERS` |
| [`rows/host_files.py`](../../../scripts/ci/ui_host_drift/rows/host_files.py) | every `NATIVE_*` / `WEB_*` host source path the tier 2 and tier 3 rows cite |
| [`rows/constant_pairs.py`](../../../scripts/ci/ui_host_drift/rows/constant_pairs.py) | `CONSTANT_PAIRS` |
| [`rows/sim_pairs.py`](../../../scripts/ci/ui_host_drift/rows/sim_pairs.py) | `SIM_PAIRS`, `NATIVE_REDRAW_STEP_FILES` |
| [`rows/page_keys.py`](../../../scripts/ci/ui_host_drift/rows/page_keys.py) | `SITE_ROOT`, `PAD_HOST_MARKERS`, `NON_PAD_CODES` |
| [`rows/diag_gates.py`](../../../scripts/ci/ui_host_drift/rows/diag_gates.py) | `DIAG_GATES`, `DIAG_ROOTS` |
| [`rows/render_kernels.py`](../../../scripts/ci/ui_host_drift/rows/render_kernels.py) | `RENDER_ROOTS`, `RENDER_SURFACE_GROUPS`, `RENDER_KERNEL_RULES` |
| [`rows/owned_types.py`](../../../scripts/ci/ui_host_drift/rows/owned_types.py) | `OWNED_TYPES`, `SESSION_TYPE`, `SESSION_SRC` |
| [`rows/enum_coverage.py`](../../../scripts/ci/ui_host_drift/rows/enum_coverage.py) | `ENUM_COVERAGE` |
| [`rows/entry_symmetry.py`](../../../scripts/ci/ui_host_drift/rows/entry_symmetry.py) | `HOTKEY_SOURCES`, `SHARED_CALLER_ROOTS`, `HOTKEY_ONLY_WAIVERS`, `HOTKEY_ONLY_BLOCKED` |
| [`rows/frame_paths.py`](../../../scripts/ci/ui_host_drift/rows/frame_paths.py) | `FRAME_PATHS`, `FRAME_PATH_NON_KERNELS`, `WEB_PAGE_FRAME` and its three call names |
| [`rows/frame_content.py`](../../../scripts/ci/ui_host_drift/rows/frame_content.py) | `ENGINE_API_CRATES`, `STD_METHOD_NAMES`, `CONTENT_WALK_STOPS` |
| [`rows/boot_installs.py`](../../../scripts/ci/ui_host_drift/rows/boot_installs.py) | `BOOT_NATIVE`, `BOOT_WEB_ROOT` |
| [`rows/save_io.py`](../../../scripts/ci/ui_host_drift/rows/save_io.py) | `SAVE_IO_ROUTES`, `PAGE_CARD_RACK`, `PAGE_CARD_RACK_RULES` |
| [`rows/env_reads.py`](../../../scripts/ci/ui_host_drift/rows/env_reads.py) | `ENV_KERNEL_ROOTS`, `ENV_NATIVE_HOST_PATHS`, `ENV_ALLOWED_PREFIXES`, `ENV_ALLOWED_NAMES` |
| [`rows/page_cues.py`](../../../scripts/ci/ui_host_drift/rows/page_cues.py) | `MINIGAME_PAGE_SOURCES`, `BGM_BUFFER_HOST` |
| [`rows/page_state.py`](../../../scripts/ci/ui_host_drift/rows/page_state.py) | `PAGE_STATE_RULES` |
| [`tiers/`](../../../scripts/ci/ui_host_drift/tiers/__init__.py) | the analysis, one module per tier, named as its rows module is (`tiers/screens.py` is tier 1, which has no table) |
| [`rust_text.py`](../../../scripts/ci/ui_host_drift/rust_text.py) | comment stripping, signature and body extraction, whole-word sets |
| [`controls.py`](../../../scripts/ci/ui_host_drift/controls.py), [`selftest.py`](../../../scripts/ci/ui_host_drift/selftest.py) | the detector controls and `--selftest` |
| [`path_check.py`](../../../scripts/ci/ui_host_drift/path_check.py) | the row self-check below |
| [`report.py`](../../../scripts/ci/ui_host_drift/report.py) | command line and report |

A Rust file that moves or splits is one edit: its path constant in
`rows/host_files.py`, or the row of the one table that names it directly.

<a id="a-row-that-names-a-missing-file-checks-nothing"></a>

### Rows that name a missing file

Most tiers read a file that is not there as a file with nothing in it, so a
rule whose surface was moved away reports that surface clean and no line of
output changes. `path_check.py` is the floor under all of them: it walks
`roots.py` and every `rows/` module, collects each value that is a path (a
`pathlib.Path`, or a string that starts at `crates/`, `site/`, `scripts/` or
`docs/` and holds only path characters), and fails the gate with
`MISSING PATH` when one is not on disk. A new table joins the walk by existing.
Regex sources, function names and prose do not have that shape and are not
read; a rule that names a module by pattern rather than by path is outside it.

## Where the gates run

The host-drift tiers below all run in the `gates` job of
[`.github/workflows/main-ci.yml`](../../../.github/workflows/main-ci.yml) and from
[`scripts/git-hooks/pre-commit`](../../../scripts/git-hooks/pre-commit) as a fast
local mirror. CI is the authority: a gate that lives only in a hook is one
`LEGAIA_SKIP_PRECOMMIT=1`, or one clone that never ran
`scripts/ci/install-hooks.sh`, away from being fiction, and neither leaves a
trace in the repository.

That job is disc-independent by construction - every gate in it reads the
repo's own sources, docs and site fragments - so it stays green on a runner
that has no `extracted/`.

One gate in that job runs in CI only, the reverse of the exemption below:
`cargo deny check advisories` reads `Cargo.lock` against the RustSec
database, which it fetches over the network, and a new advisory is news about
the world rather than about the commit being made. It and its `deny.toml` are
described in [`dependency-policy.md`](../dependency-policy.md).

<a id="the-one-class-of-gate-allowed-to-be-hook-only"></a>

### Gates that run only in the hook

"Every gate runs in both places" is the rule, not a description of the whole
gate corpus, and the exception has to be stated or it becomes an excuse. A
gate may be hook-only when its input is gitignored - the Ghidra dump
corpus under `ghidra/scripts/funcs/`, or `extracted/`. Such a gate cannot
measure anything on a runner, and the hook is the only place the bytes exist,
so "it cannot run in CI" argues for wiring it into the hook rather than for
wiring it nowhere.

Two obligations come with that exemption. The gate must self-skip where
its inputs are absent, so a clone without disc data passes rather than fails.
And where skipping is free it should appear in CI anyway - a step that reports
`SKIPPED` is a step whose deletion someone would notice, which a hook-only
gate is not. The disc-coverage ratchet is wired that way.

Currently hook-only under this exemption: the three dump-corpus integrity
checks (`check-dump-stat-drift.py`, `check-dump-base-integrity.py`,
`check-jal-target-integrity.py`) - see
[`dump-corpus-integrity.md`](../dump-corpus-integrity.md) and
[`call-target-integrity.md`](../call-target-integrity.md).

<a id="the-browser-host-is-also-the-one-nothing-here-compiles"></a>

### Compiling the browser host

Every tier below reads sources. Every cargo gate beside them - `cargo fmt`,
`cargo clippy --all-targets --workspace`, `cargo test`, `cargo build` - builds
for the host triple, so the `#[cfg(target_arch = "wasm32")]` blocks that run
through much of `crates/web-play/` and `crates/web-viewer/` are code none of
those four ever sees. A page feature written inside one can name a private
field, a moved method or a deleted type and stay green through the whole ladder;
the first thing that compiles it is a wasm build, which is where one was found.

[`scripts/ci/check-wasm-target.sh`](../../../scripts/ci/check-wasm-target.sh)
closes that: `cargo check --release --target wasm32-unknown-unknown -p
legaia-web-viewer`, run from the pre-commit hook whenever a staged file
belongs to a crate carrying such a block. It is a type-check rather than a
build and shares the profile `build-wasm.sh` and the CI wasm step use, so a
warm run costs about a second.

It runs in two places. The pre-commit hook runs it on a staged file in such a
crate, and the `pr-lint` job of `.github/workflows/main-ci.yml` runs it on
every push to a pull request, beside `cargo fmt` and `cargo clippy`, so the
browser host is compiled before a merge rather than only after one.

<a id="a-wasm-export-is-a-property-of-its-impl-block-and-no-compiler-reads-that"></a>

### Methods exported to JavaScript

Compiling the browser host is still not the same as exporting from it. A
method the page calls through `wasm-bindgen` exists in JavaScript only if it
sits in the `#[wasm_bindgen] impl` block; the same method in a plain
`impl LegaiaRuntime` compiles, type-checks for `wasm32`, passes clippy and the
drift tiers, and is `not a function` in the browser. That is how the play
page's save-select backdrop accessor shipped undrawn - the page's call sat
behind a `try` that fell back to `null`, so nothing reported it. The only
instrument that sees this is a headless run of the built bundle, which is
therefore the check a new page export owes before it counts as wired.

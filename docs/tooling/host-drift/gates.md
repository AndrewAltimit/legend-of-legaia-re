# Host drift: where the rows live and where the gates run

Part of [host drift](../host-drift.md): the row files each tier reads and the hooks and CI jobs that run them.

## Where the rows live

`scripts/ci/check-ui-host-drift.py` is an entry point for the
[`ui_host_drift`](../../../scripts/ci/ui_host_drift/__init__.py) package, whose docstring is the
text that `--help` prints. The package separates the rows that a contributor edits, the analysis
that reads them, and the report.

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

When a Rust file moves or splits, only one line changes: its path constant in
`rows/host_files.py`, or the row of the one table that names it directly.

<a id="a-row-that-names-a-missing-file-checks-nothing"></a>

### Rows that name a missing file

A tier that reads a missing file sees an empty one, so a rule whose file was moved away would pass
without any message. `path_check.py` prevents this for all tiers. It walks `roots.py` and every
`rows/` module, collects each value that is a path (a `pathlib.Path`, or a string that starts at
`crates/`, `site/`, `scripts/` or `docs/` and holds only path characters), and fails with
`MISSING PATH` when one is not on disk. New tables are included automatically. Regex sources,
function names and prose are not read, so a rule that names a module by pattern is not covered.

## Where the gates run

The host-drift tiers all run in the `gates` job of
[`.github/workflows/main-ci.yml`](../../../.github/workflows/main-ci.yml), and
[`scripts/git-hooks/pre-commit`](../../../scripts/git-hooks/pre-commit) runs them locally as a
faster copy. CI is the authority, because a hook can be skipped with `LEGAIA_SKIP_PRECOMMIT=1` or
never installed (`scripts/ci/install-hooks.sh`), and neither leaves a trace in the repository.

The job does not need a disc. Every gate in it reads the repository's own sources, docs and site
fragments, so it passes on a runner without `extracted/`.

One gate in that job runs in CI only: `cargo deny check advisories` compares `Cargo.lock` with the
RustSec database, which it fetches over the network. A new advisory does not depend on the commit
being made. It and its `deny.toml` are described in
[`dependency-policy.md`](../dependency-policy.md).

<a id="the-one-class-of-gate-allowed-to-be-hook-only"></a>

### Gates that run only in the hook

A gate may run in the hook only when its input is gitignored: the Ghidra dump corpus under
`ghidra/scripts/funcs/`, or `extracted/`. It cannot measure anything on a runner, and the
developer's machine is the only place that has the data.

Such a gate must skip itself where its inputs are missing, so a clone without disc data passes.
Where skipping costs nothing, it should run in CI as well and report `SKIPPED`, so that someone
would notice if it were removed. The disc-coverage ratchet does this.

The gates that run only in the hook are the three dump-corpus integrity checks
(`check-dump-stat-drift.py`, `check-dump-base-integrity.py`, `check-jal-target-integrity.py`); see
[`dump-corpus-integrity.md`](../dump-corpus-integrity.md) and
[`call-target-integrity.md`](../call-target-integrity.md).

<a id="the-browser-host-is-also-the-one-nothing-here-compiles"></a>

### Compiling the browser host

The drift tiers read sources, and the cargo gates (`cargo fmt`,
`cargo clippy --all-targets --workspace`, `cargo test`, `cargo build`) build for the host's own
target. None of them compiles the `#[cfg(target_arch = "wasm32")]` blocks in `crates/web-play/`
and `crates/web-viewer/`, so a page feature inside one could name a private field, a moved method
or a deleted type without any gate failing.

[`scripts/ci/check-wasm-target.sh`](../../../scripts/ci/check-wasm-target.sh) covers this with
`cargo check --release --target wasm32-unknown-unknown -p legaia-web-viewer`. It only type-checks,
and it shares the profile of `build-wasm.sh` and the CI wasm step, so a run with a warm cache
takes about a second.

The pre-commit hook runs it when a staged file belongs to a crate with such a block, and the
`pr-lint` job of `.github/workflows/main-ci.yml` runs it on every push to a pull request, beside
`cargo fmt` and `cargo clippy`.

<a id="a-wasm-export-is-a-property-of-its-impl-block-and-no-compiler-reads-that"></a>

### Methods exported to JavaScript

A method that the page calls through `wasm-bindgen` exists in JavaScript only if it is in a
`#[wasm_bindgen] impl` block. The same method in a plain `impl LegaiaRuntime` compiles,
type-checks for `wasm32`, passes clippy and the drift tiers, and is `not a function` in the
browser. Only a headless run of the built bundle shows this, so every new page export needs one.
The play page's save-select backdrop accessor was shipped this way; the page's call was inside a
`try` that fell back to `null`, so nothing reported it.

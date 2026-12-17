# Run guards and affected gates

The measurement drivers refuse runs that would measure the wrong thing, and one script lists the gates a change needs. Each guard enforces a rule that was previously only written down for contributors. This page lists the guards, the script and the two tests that hold decided values in place.

## Which gates a change needs

`scripts/ci/affected-gates.py` prints the gates and tests for the paths and lines a change touches. By default it compares the working tree with its merge-base with `main`, and includes staged, unstaged and untracked files:

```bash
python3 scripts/ci/affected-gates.py                   # this branch
python3 scripts/ci/affected-gates.py --base HEAD~1     # the last commit
python3 scripts/ci/affected-gates.py --files crates/engine-field/src/dialog_state.rs
python3 scripts/ci/affected-gates.py --selftest
```

The rules are data, in [`affected-gates.toml`](../../scripts/ci/affected-gates.toml). Each rule names the paths it covers, optionally a pattern on the changed lines, the reason, and the commands to run. The script runs nothing itself. The rules cover these cases:

| Change | Gates |
|---|---|
| Any crate | That crate's tests (`tests/` included), clippy, `cargo fmt --check` |
| Field VM, script order, narration | `engine-scene-host` and `engine-session` tests, retail-compare on the touched field states |
| Walk-on, follow pass, spawn timing | The cutscene films, the ladder's default seed |
| Browser shader (`site/js` GLSL) | `engine-render` tests, which evaluate the page GLSL |
| A `PORT:` tag in Rust | `port-catalog.py --check --live` |
| A crate the browser hosts depend on | `web-play` and `web-viewer` tests |
| Battle timing | The PCM check, the film sets, the battle-end films, retail-compare battle states |
| A `WorldToggles` default | The decided-defaults test |
| A new `LEGAIA_` variable in Rust | `check-ui-host-drift.py` |
| Docs, site | The doc gates, the site build and its mirror check |
| A script under `scripts/ci/` | Its own self-test |

## Guards in the drivers

The shared checks are in [`lane_guards.py`](../../scripts/ci/lane_guards.py) and the shell library [`scripts/lib/target-dir.sh`](../../scripts/lib/target-dir.sh). Both have a self-test (`python3 scripts/ci/lane_guards.py --selftest`, which also runs the shell function).

- **Whole-corpus runs.** `retail-compare.py` refuses a run with neither `--filter` nor `--all`. The whole corpus is the end gate's run and holds the machine for a long time; `full-gate.py` passes `--all`.
- **Patched-disc states.** A save state made on a patched disc keeps the mod's executable in RAM, so a comparison from it measures the mod ([the save-state trap](pcsx-redux-automation.md)). The manifest marks such a state with `resident_patch`. `retail-compare.py --filter` leaves those states out and refuses a filter that selects only them. `walk-film.py`, `minigame-film.py` and `cast-sequence.py --state` refuse them. A patched state that a committed film set names (`scripts/ci/film-sets/*.txt`) is part of a gate on purpose and runs; `--allow-patched` admits any other.
- **The `oracles` feature.** The comparison and film subcommands exist only in a `--features oracles` build of `legaia-engine`, and a ladder `cargo test` rebuilds the binary without them. `retail-compare.py`, `walk-film.py`, `minigame-film.py`, `cutscene-films.py`, `field-cost-films.py`, `walk-film-rand.py` and `cast-sequence.py` run `legaia-engine retail-compare --help` first and stop with the build command when it fails.
- **A target directory in another worktree.** Cargo keys a workspace member's artefacts by its path relative to the workspace root. A `CARGO_TARGET_DIR` inside another worktree therefore makes this checkout's build reuse that tree's compiled crates. The pre-commit hook (even when skipped), `worktree-with-data.sh`, `select-ci-target-dir.sh` and the drivers that build warn and name the other worktree.

## Values held by tests

- **Decided defaults.** [Decided defaults](../subsystems/engine/decided-defaults.md) lists the toggles whose default was chosen by measurement. `integration::decided_defaults` in `legaia-engine-core` fails when `WorldToggles::new()` disagrees with a row, and the failure names the row and its reason.
- **Identical frames stay identical.** A pixel match means every pixel is identical, in PSX mode, in the comparison tests. Any other score is reported as a percentage. The retail-compare ratchet fails a still whose identical-pixel share was `1` and is now lower. A margin of `0.002` applies only to stills below `1` (`PIXEL_RATCHET_MARGIN`, `the_pixel_ratchet_sees_what_the_block_score_cannot`). `film-strict.py --check` fails a film that holds fewer identical frames than its baseline. A baseline blessed with `identical_at` (the retail vsync of each identical frame) also fails a film that loses any one of them, even when another frame became identical in its place.

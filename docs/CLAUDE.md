# docs/ - working notes

Loaded when you work under `docs/`. Public-facing technical reference, topic-first; no progress tracker, session log or status tables.

## Where a page is indexed

| Section | Index page |
|---|---|
| Formats | [`formats/overview.md`](formats/overview.md) |
| Subsystems | [`subsystems/README.md`](subsystems/README.md) |
| Tooling | [`tooling/README.md`](tooling/README.md) |
| Reference | [`reference/README.md`](reference/README.md) |
| Guides | [`guides/`](guides/) (also mirrored on the site's guides section) |

A new page gets a row in its section's index page, not in the root `CLAUDE.md`: that file keeps only the rules, the commands and the cross-cutting traps every session needs.

## Overview pages and case notes

A subsystem's overview page (`subsystems/<x>.md`, `site/_content/subsystems/<x>.html`) is read by someone meeting the subsystem for the first time. In order: what it does and why it matters, the mental model, the parts and how they interact, the general rules, where to go next.

- **Case notes hold what one scene, clip, cast, frame, film or save state showed**: measured vsyncs, scores, what the port drew before a fix. They go on the `-internals` page or a `-case-notes` page (`subsystems/<x>/case-notes.md`), grouped under the rule each one shows, and the overview links to them.
- **The test:** take the scene names and measured numbers out of the passage. If a rule is left, the rule stays on the overview and the measurement moves. If nothing is left, all of it moves.
- One short example may stay beside a rule, introduced as an example of that rule.
- Moving is not deleting: every address, citation and evidence grade has to land on a page the overview links to.

## Gates that bite here

- `scripts/ci/check-doc-density.py` (>800-char lines, >150-word cells) and `scripts/ci/check-md-links.py` (relative links + `#anchors`): [`tooling/doc-density.md`](tooling/doc-density.md).
- `scripts/ci/check-site-doc-mirrors.py`: some pages (the open / settled / falsified registers among them) have `site/_content/` mirrors that must claim every `##` heading and live row. Renaming a heading there breaks the mirror.
- `scripts/ci/check-register-address-cites.py` on the reference registers.
- `scripts/ci/check-readme-modules.py`: a crate README that lists its modules must name every `pub mod` of its `src/lib.rs` (and every `tests/*.rs` if it lists those).

The writing rules (present tense, no dates or session markers, provenance citations, no prose in cells) are in the root `CLAUDE.md`, since they also cover crate READMEs.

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

A subsystem's overview page (`subsystems/<x>.md`, `site/_content/subsystems/<x>.html`) is written for a reader who does not know the subsystem. It covers, in order: what the subsystem does, how it works, its parts and how they interact, the general rules, and where to read next.

- **Case notes** hold what one scene, animation, cast, frame, film or save state showed: measured vsyncs, scores, earlier behaviour of the port. They go on the `-internals` page or a `-case-notes` page (`subsystems/<x>/case-notes.md`), grouped by topic, and the overview links to them.
- **Test:** remove the scene names and measured numbers from the passage. If a general rule is left, it belongs on the overview and the measurement belongs in the case notes. If nothing is left, the whole passage belongs in the case notes.
- One short example may stay next to a rule on the overview, labelled as an example.
- When moving text, every address, citation and evidence grade must end up on a page the overview links to.

## Style

Write like a technical report by a senior engineer.

- **Headings** name the topic in a few plain words. The finding goes in the first sentence under the heading.
- **Bold** is for a term being defined or a label in a list of parallel items. Do not use it to introduce an event.
- Name the function, field or behaviour and say what happens, when and by how much. Avoid drama, personification, riddles, nicknames, "not X but Y" contrasts used for effect, and closing one-liners.
- Define project vocabulary (pass, record, glide, arc) on first use in a page, or use the ordinary word.
- The same applies to figure captions and labels.
- `scripts/ci/check-plain-phrases.py` fails on a list of phrases such as `, which is why`, `, whatever the` and `by construction` ([the list](tooling/doc-density.md#sibling-gate-plain-wording)). A page can pass and still read badly: read the sentence aloud, and write what you would tell a colleague who has not seen the code.

| Instead of | Write |
|---|---|
| Vahn's walk-out: one clip bound three times | Walk-out animation |
| **The pop.** | The restart has to be applied before the pose is drawn. |
| A glide's wait ends a pass late | Heading "Glide wait"; text "The wait completes one frame after the mover's final step." |

## Gates that bite here

- `scripts/ci/check-doc-density.py` (>800-char lines, >150-word cells) and `scripts/ci/check-md-links.py` (relative links + `#anchors`): [`tooling/doc-density.md`](tooling/doc-density.md).
- `scripts/ci/check-plain-phrases.py`: wording to avoid, also in `site/_content/` and the strings of `site/_gen.py`: [`tooling/doc-density.md`](tooling/doc-density.md#sibling-gate-plain-wording).
- `scripts/ci/check-site-doc-mirrors.py`: some pages (the open / settled / falsified registers among them) have `site/_content/` mirrors that must claim every `##` heading and live row. Renaming a heading there breaks the mirror.
- `scripts/ci/check-register-address-cites.py` on the reference registers.
- `scripts/ci/check-readme-modules.py`: a crate README that lists its modules must name every `pub mod` of its `src/lib.rs` (and every `tests/*.rs` if it lists those).

The writing rules (present tense, no dates or session markers, provenance citations, no prose in cells) are in the root `CLAUDE.md`, since they also cover crate READMEs.

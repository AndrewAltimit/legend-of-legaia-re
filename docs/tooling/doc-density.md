# Doc legibility-density checker

`scripts/ci/check-doc-density.py` keeps the committed documentation read-optimized
by flagging the two patterns that make long-lived docs hard to skim:

- **Over-long lines** - any line wider than `--max-line` characters (default
  `800`). Usually a run-on sentence or an over-stuffed table row.
- **Over-budget table cells** - any single markdown table cell holding more than
  `--max-cell-words` words (default `150`). The fix is to move the cell body into
  a dedicated section (same page) or a sub-page and leave a one-line summary +
  link in the cell.

It is the durable guard behind the one-fact-per-cell / no-wall-of-prose
convention: same information, more navigable structure.

## Scope

- Every `docs/**/*.md`.
- Every top-level `crates/<name>/README.md`.
- Every top-level `*.md` - `CLAUDE.md`, `README.md`, `CONTRIBUTING.md`.
- The generated `crates/web-viewer/pkg/README.md` is skipped.
- Lines inside fenced code blocks (```` ``` ````) are skipped - CLI examples and
  code are allowed to be wide.

The top-level files are in scope deliberately. They were exempt for a long time,
and `CLAUDE.md` - the map every contributor and agent reads first - decayed the
furthest of any file in the repo, reaching a single 5,814-character line and
table cells holding whole specifications. An unlinted doc is where density goes
to hide.

## What a passing run does and does not mean

This checker is a floor, not a definition of legibility. A line under the cap can
still be an unreadable run-on; a lookup table's rows are *supposed* to be dense,
and breaking them up would destroy the grep-ability that is the point of a
reference table (see [`reference/functions.md`](../reference/functions.md)).
Read a green run as "nothing here is egregious", not as "this reads well".

The corollary matters more: **do not write up to the cap.** Prose that lands at
799 characters was written to satisfy this script rather than a reader. The cap
exists to catch the extreme; the target is a paragraph that carries one idea.

Cells are split naively on `|`; a pipe inside an inline code span only ever
splits a cell into smaller fragments, so the word count can under-report but
never false-positive - the safe direction for a commit gate (it never wrongly
blocks a within-budget cell).

## Usage

```bash
scripts/ci/check-doc-density.py                 # scan the whole corpus
scripts/ci/check-doc-density.py --staged        # only staged md files (hook mode)
scripts/ci/check-doc-density.py --quiet         # suppress the success summary line
scripts/ci/check-doc-density.py --max-cell-words 120 --max-line 700
```

Output is one `path:line: message` per violation. The checker **exits non-zero
when it finds violations**, so it can gate CI if wanted.

## Pre-commit wiring (hard gate)

The pre-commit hook (`scripts/git-hooks/pre-commit`, installed once per clone by
`scripts/ci/install-hooks.sh`) runs it on the staged doc set and aborts the commit
on a violation:

```bash
python3 scripts/ci/check-doc-density.py --staged --quiet || exit 1
```

Unlike the warn-only [`check-port-tags.py`](port-catalog.md), a density
violation blocks the commit. The check runs before the hook's Rust-only
early-exit so docs-only commits are covered too. Set `LEGAIA_SKIP_PRECOMMIT=1`
to bypass the whole hook in an emergency.

Pure standard library; ASCII-only; no external dependencies.

## Sibling gate: Markdown link + anchor checker

`scripts/ci/check-md-links.py` covers the same corpus as this checker and asks a
different question: does every relative link and `#anchor` actually resolve? It
slugs headings the way GitHub does (inline markup stripped, lowercased,
non-alphanumerics dropped, spaces to hyphens, duplicates suffixed `-1`, `-2`)
and matches link fragments against that set, plus explicit `<a name>` / `id`
anchors. External URLs are out of scope - checking them needs the network and
makes a gate flaky.

It exists because of a failure mode that review cannot catch: **a dead fragment
is not an error.** `page.md#no-such-heading` renders as a jump to the top of the
page, so a broken anchor looks like a working link and survives indefinitely.
The overwhelmingly common cause is one slug rule: a heading's `" - "` becomes
three hyphens (`---`), and links get written with two.

When a link and a heading disagree, **fix the link**. A heading is an anchor
target that other pages, and the site's hand-mirrored HTML, may already point at;
renaming it to satisfy one link breaks every other inbound reference.

```bash
python3 scripts/ci/check-md-links.py            # whole corpus
python3 scripts/ci/check-md-links.py --staged   # what the hook runs
```

## Sibling gate: site internal-link checker

`scripts/ci/check-site-links.py` is the same idea aimed at the static site:
it scans every generated page under `site/` (skipping the `_content/`
fragments) and fails on a relative `href`/`src` whose target file doesn't
exist or a fragment link (`page.html#anchor`, bare `#anchor`) whose element
id is absent from the target page. External URLs are out of scope.

It runs in two places:

- `python3 site/_gen.py` invokes it after regenerating, so a deploy with a
  broken internal link fails the build;
- the pre-commit hook runs it when staged changes touch `site/`.

Both exit non-zero on violations; fix the `_content/` fragment hrefs (the
generated pages mirror them) and regenerate. Pure standard library,
ASCII-only.

### The guides are mirrored by hand, not converted

`site/_content/guides/*.html` is a **hand-authored parallel copy** of
`docs/guides/*.md`, not a rendering of it. `_gen.py`'s "mirrored from
docs/guides/" comment reads as though it converts the markdown; it does not, so a
section added to a guide does not reach the site until it is written into the
fragment too. Nothing fails when it is skipped except `check-site-links.py`, and
only if something links to the new anchor - so the omission is silent by default.
Edit both, then regenerate.

## Sibling gate: crate README module lists

`scripts/ci/check-readme-modules.py` asks whether a crate README's list of its
modules (or its tests) has fallen behind the code. For every
`crates/*/README.md` that already names most of its crate's `pub mod`s
(`--share`, default 0.6), each `pub mod` of `src/lib.rs` the page never names is
a hit; the same holds for `tests/*.rs`, and a module-table row whose name
matches nothing in the crate's sources is a hit the other way. A README that
names only a few of its modules is a pointer page and is skipped.

It catches the rot a name checker cannot: a module added without its row
leaves every name on the page still valid. It runs in the Repo Gates job and
the pre-commit hook, and exits non-zero on any hit; `--advisory` reports
without failing.

```bash
python3 scripts/ci/check-readme-modules.py              # the gate
python3 scripts/ci/check-readme-modules.py --advisory   # report, exit 0
```

## Sibling gate: plain wording

`scripts/ci/check-plain-phrases.py` fails on a short list of phrases that
readers of the docs found off-putting. It reads `docs/`, `README.md`, the crate
READMEs, `site/_content/` and the string literals of the site generator
(`site/_gen.py`, `site/_registers.py`, `site/_scores.py`). The case registers
(`docs/reference/re-*`) are not in its scope.

| Phrase | Write instead |
|---|---|
| `load-bearing` | why it matters, or what depends on it |
| `is the worked case` | "is an example" |
| `end to end` in a heading | the topic of the section |
| `is the register of` | what the page or table lists |
| `the game as it shipped` | the retail disc, the original game, no pack loaded |
| `, whatever the ...` | "for any ...", "regardless of ..." |
| `and nothing else` at the end of a clause | "only", earlier in the sentence |
| `, which is why` / `how` / `what` / `where` | "so ...", or a new sentence with the consequence |
| `answers nothing` | what does not happen: returns `None`, draws nothing |
| `held or not` | "including held passes" |
| `fails soft` | what happens when it fails |
| `by construction` | the reason, or "always" / "cannot" |
| `never asks` / `sees` / `knows`, said of code | what the code does not read, test or receive |
| `half a turn round` | "from the opposite side", or the angle |
| `is what makes` / `carries` / `picks` | "X makes Y" |
| `sits out` | "does not run during", "skips" |

Rewrite the sentence instead of exchanging the words. The phrase usually marks a
clause that was added for effect, and often the clause can go.

Code blocks, code spans, quoted text, comments and link targets are exempt. A
phrase that wraps over a line break is found. "And nothing else runs" and "a
player never sees" are plain statements and pass.

A sentence that needs a listed phrase takes a waiver with a reason, on its own
line or the line above. A waiver without a reason, or one that matches nothing,
is an error. In the generator the waiver is a `#` comment.

```html
<!-- plain-phrases: allow <id> - <reason> -->
```

```bash
python3 scripts/ci/check-plain-phrases.py            # every page
python3 scripts/ci/check-plain-phrases.py --staged   # what the hook runs
python3 scripts/ci/check-plain-phrases.py --counts   # hits per phrase
```

To add a phrase, add a `Phrase` with its replacement to the script and a sample
sentence to `test_check_plain_phrases.py`, then fix the existing hits. There is
no baseline of old offenders. A phrase with many good uses can have the level
`warn`, which prints and does not fail. The check runs in the Repo Gates job and
in the pre-commit hook.

## Advisory: cited names that no longer exist

`scripts/ci/check-doc-claims.py` lists the cheap, mechanical class of doc rot: a
name a page cites in backticks (or a site fragment in `<code>`) that the tree no
longer holds. It checks repo paths against `git ls-files` and the disk, a
`module::item` path's last segment and a `snake_case()` call against the
identifiers in the code, `LEGAIA_*` / `PSX_*` variables against the code that
reads them, `--flags` against every clap definition and option string, and a
`<binary> <subcommand>` command line against that binary's subcommand enum.
Gitignored and generated paths (`site/wasm/`, `ghidra/projects/`, bundled
`packs/<id>.lxpack`) are skipped.

It is not a gate and always exits `0`: its output is a worklist of candidates,
and some are deliberate (a FAQ naming a flag that does not exist, an example
file name). What it cannot see is the costlier class - a default that flipped,
a "not ported" sentence about a routine that now carries a `// PORT:` tag, an
open register row a later finding closed - which still needs a reader with the
code beside the page.

```bash
python3 scripts/ci/check-doc-claims.py                 # docs, READMEs, CLAUDE.md, skills
python3 scripts/ci/check-doc-claims.py --site          # also site/_content fragments
python3 scripts/ci/check-doc-claims.py docs/guides --kinds PATH,FLAG
```

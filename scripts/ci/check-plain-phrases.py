#!/usr/bin/env python3
"""Fail on wording that readers of the docs and the site have found off-putting.

Each entry of PHRASES is a pattern that is nearly always a slogan, a riddle or
code described as a person. The fix is to rewrite the sentence, not to swap one
word: `docs/CLAUDE.md` has the style rules, `docs/tooling/doc-density.md` the
list with the usual replacement.

Scope: `site/_content/**`, `docs/**/*.md` except `docs/reference/re-*`,
`README.md`, `crates/README.md`, `crates/*/README.md`, and the string literals of the site generator
(`site/_gen.py`, `site/_registers.py`, `site/_scores.py`).

Not read: fenced code, code spans, `<pre>` / `<code>` / `<kbd>` / `<script>` /
`<style>`, HTML attributes other than the visible ones (`alt`, `title`,
`aria-label`, `placeholder`, `content`), comments, link targets, and quoted text
inside one paragraph. A phrase that wraps over a line break is still found.

A sentence that needs a listed phrase takes a waiver with a reason, on its own
line or the line above it:

    <!-- plain-phrases: allow fails-soft - quotes the tool's own message -->
    # plain-phrases: allow fails-soft - ...        (in the generator)

A waiver without a reason, for an unknown phrase, or that no longer matches
anything is an error.

Usage:
    scripts/ci/check-plain-phrases.py              # the whole tree
    scripts/ci/check-plain-phrases.py --staged     # only staged files (hook)
    scripts/ci/check-plain-phrases.py --counts     # also hits per phrase
    scripts/ci/check-plain-phrases.py docs/x.md    # named files

Exit status: 0 clean, 1 a "fail" phrase or a bad waiver, 2 the check could not
run. A "warn" phrase is printed and does not change the status.
"""

import argparse
import ast
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
# The case registers are edited on their own schedule; delete this line to add them.
NOT_YET = "docs/reference/re-"
GENERATORS = ("site/_gen.py", "site/_registers.py", "site/_scores.py")

BREAK = "\x02"  # stands for a paragraph or block boundary; no pattern crosses it
SPAN = "\x03"  # stands for a character of exempt text


@dataclass(frozen=True)
class Phrase:
    id: str
    pattern: str  # a space matches any run of white space, including a line break
    level: str  # "fail" or "warn"
    instead: str
    headings_only: bool = False


PHRASES = (
    Phrase("load-bearing", r"\bload-bearing\b", "fail",
           "say why it matters, or what depends on it"),
    Phrase("worked-case", r"\bis the worked case\b", "fail",
           "write \"is an example\", or start with \"For example\""),
    Phrase("end-to-end", r"\bend to end\b", "fail",
           "name the topic of the section", headings_only=True),
    Phrase("register-of", r"\bis the register of\b", "fail",
           "say what the page or table lists"),
    Phrase("as-it-shipped", r"\bthe game as it shipped\b", "fail",
           "say which version is meant: the retail disc, the original game, no pack loaded"),
    Phrase("whatever", r", whatever (?:the|its|her|his|their|an?|he|she|it)\b", "fail",
           "say that it does not depend on X, or \"for any X\""),
    # "and nothing else runs" is a plain statement; only the closing form is a slogan.
    Phrase("nothing-else", r"\band nothing else\b(?!\s*[a-z])", "fail",
           "use \"only\" in the sentence, or drop it"),
    Phrase("which-is-what", r", which is (?:what|how|why|where)\b", "fail",
           "start a sentence with the consequence, or use \"so\""),
    Phrase("answers-nothing", r"\banswer(?:s|ed)? nothing\b", "fail",
           "say what does not happen: returns None, draws nothing, does not respond"),
    Phrase("held-or-not", r"\bheld or not\b", "fail",
           "write \"including held passes\", or name both cases"),
    Phrase("fails-soft", r"\bfail(?:s|ed|ing)?(?:-| )soft\b", "fail",
           "say what happens when it fails"),
    Phrase("by-construction", r"\bby construction\b", "fail",
           "say why it is always so, or write \"always\" or \"cannot\""),
    # A player or a reader does see and know things.
    Phrase("never-asks", r"(?<!player\s)(?<!player\swould\s)(?<!reader\s)(?<!you\s)\bnever (?:asks?|sees?|knows?)\b", "fail",
           "code does not see or know things: say what it does not read, test or receive"),
    Phrase("half-a-turn", r"\bhalf a turn round\b", "fail",
           "write \"from the opposite side\" or give the angle"),
    Phrase("is-what-makes", r"\bis what (?:makes|carries|picks)\b", "fail",
           "write \"X makes Y\", or \"Y because X\""),
    Phrase("sits-out", r"\bsits? out\b", "fail",
           "write \"does not run during\" or \"skips\""),
)


def compile_phrase(p):
    return re.compile(p.pattern.replace(" ", r"\s+"))


def compile_probe(p):
    """A looser pattern for the raw, lower-cased text of a page: reading a page properly is slow,
    and most pages have no phrase at all. It lets markup stand between the words, and has no
    lookbehind or leading `\\b` so that the search can use the literal start of the phrase."""
    words = re.sub(r"\(\?<![^)]*\)", "", p.pattern).removeprefix(r"\b").replace(" ", r"(?:[\s*_]|<[^<>]*>)+")
    if p.headings_only:
        words = r"(?:\n#|<h[1-6]|<title|<summary)[^\n]*?" + words
    return re.compile(words)


COMPILED = tuple((p, compile_phrase(p)) for p in PHRASES)
PROBES = tuple(compile_probe(p) for p in PHRASES)
BY_ID = {p.id: p for p in PHRASES}

WAIVER = re.compile(r"plain-phrases:\s*allow\s+([\w-]+)[ \t]*(?:[-:][ \t]*)?([^\n]*)")


def blank(text, fill=" "):
    """`text` with every character but the line breaks replaced by `fill`."""
    return "\n".join(fill * len(line) for line in text.split("\n"))


# Quoted text stays inside one paragraph and is short; an unpaired quote mark
# must not exempt the rest of a page.
QUOTED = re.compile(
    r'&ldquo;[^\x02]{0,400}?&rdquo;|\u201c[^\x02]{0,400}?\u201d'
    r'|(?<![\w=])"(?=\S)[^"\x02]{0,400}?(?<=\S)"(?!\w)'
)


def drop_quotes(text):
    return QUOTED.sub(lambda m: blank(m.group(), SPAN), text)


MD_FENCE = re.compile(r"^[ \t>]*(`{3,}|~{3,})[^\n]*\n.*?(?:^[ \t>]*\1[`~]*[ \t]*$|\Z)", re.M | re.S)
MD_COMMENT = re.compile(r"<!--.*?-->", re.S)
MD_CODE = re.compile(r"(?<!`)(`+)(?!`)((?:(?!\n[ \t]*\n).)+?)(?<!`)\1(?!`)", re.S)
MD_TARGET = re.compile(r"\]\([^)\s]*(?:\s+\"[^\"]*\")?\)|^\s*\[[^\]]+\]:\s+\S+|<https?://[^>]*>|https?://\S+", re.M)
MD_HEADING = re.compile(r"^#{1,6}[ \t]+[^\n]*", re.M)
# A blank line, a table cell border, or the start of a heading, item or row.
MD_BOUNDARY = re.compile(r"\n(?=[ \t]*(?:\n|[-*+][ \t]|\d+\.[ \t]|\||#))|\|")
MD_AFTER_HEADING = re.compile(r"(?m)(^#[^\n]*)\n")


def read_markdown(text):
    text = MD_FENCE.sub(lambda m: blank(m.group(), BREAK), text)
    text = MD_COMMENT.sub(lambda m: blank(m.group()), text)
    text = MD_CODE.sub(lambda m: blank(m.group(), SPAN), text)
    text = MD_TARGET.sub(lambda m: blank(m.group(), SPAN), text)
    headings = [m.span() for m in MD_HEADING.finditer(text)]
    text = MD_AFTER_HEADING.sub(lambda m: m.group(1) + BREAK, text)
    text = MD_BOUNDARY.sub(BREAK, text)
    # Emphasis marks inside a phrase do not hide it.
    text = re.sub(r"\*+|(?<!\w)_+|_+(?!\w)", lambda m: " " * len(m.group()), text)
    return drop_quotes(text), headings


HTML_SKIP = re.compile(r"<!--.*?-->|<(pre|code|kbd|script|style|samp)\b[^>]*>.*?</\1\s*>", re.S | re.I)
HTML_TAG = re.compile(r"</?([a-zA-Z][\w-]*)((?:\"[^\"]*\"|'[^']*'|[^>\"'])*)>")
HTML_VISIBLE = re.compile(r"\b(?:alt|title|aria-label|placeholder|content)\s*=\s*(\"[^\"]*\"|'[^']*')", re.I)
HTML_HEADING = re.compile(r"<(h[1-6]|title|summary)\b[^>]*>.*?</\1\s*>", re.S | re.I)
HTML_INLINE = {"a", "abbr", "b", "cite", "dfn", "em", "i", "mark", "q", "s", "small", "span", "strong", "sub", "sup",
               "u", "var", "wbr", "tspan"}


def html_tag(m):
    fill = " " if m.group(1).lower() in HTML_INLINE else BREAK
    out = blank(m.group(), fill)
    for a in HTML_VISIBLE.finditer(m.group()):
        s, e = a.start(1), a.end(1)
        out = out[:s] + BREAK + a.group(1)[1:-1] + BREAK + out[e:]
    return out


def read_html(text):
    headings = [m.span() for m in HTML_HEADING.finditer(text)]
    text = HTML_SKIP.sub(lambda m: blank(m.group(), " " if m.group().startswith("<!--") else SPAN), text)
    text = HTML_TAG.sub(html_tag, text)
    return drop_quotes(text), headings


def read_python(text):
    """The string literals of the site generator, at their lines. Docstrings are not output."""
    tree = ast.parse(text)
    docs = set()
    for node in ast.walk(tree):
        if isinstance(node, (ast.Module, ast.FunctionDef, ast.ClassDef)) and node.body:
            first = node.body[0]
            if isinstance(first, ast.Expr) and isinstance(first.value, ast.Constant):
                docs.add(first.value)
    for node in ast.walk(tree):
        if isinstance(node, ast.Constant) and isinstance(node.value, str) and node not in docs and " " in node.value:
            yield node.lineno, node.value


def hits_in(clean, headings):
    """(offset, phrase, matched text). `clean` has the length of the text it was made from."""
    for p, rx in COMPILED:
        for m in rx.finditer(clean.lower()):
            if not p.headings_only or any(s <= m.start() < e for s, e in headings):
                yield m.start(), p, " ".join(m.group().split())


def scan(name, text):
    """(line, phrase, matched text) for every hit in one file, in line order."""
    if not name.endswith(".py"):
        raw = "\n" + text.lower()
        if not any(rx.search(raw) for rx in PROBES):
            return []
    if name.endswith(".py"):
        parts = [(line, s, read_html) for line, s in read_python(text)]
    else:
        parts = [(1, text, read_markdown if name.endswith(".md") else read_html)]
    found = []
    for first, part, reader in parts:
        for at, p, words in hits_in(*reader(part)):
            found.append((first + part.count("\n", 0, at), p, words))
    return sorted(found, key=lambda h: h[0])


def check(name, text):
    """(fails, warns, problems with waivers) of one file, as printable lines."""
    waivers = {}
    problems = []
    for m in WAIVER.finditer(text):
        line = text.count("\n", 0, m.start()) + 1
        reason = m.group(2).split("-->")[0].strip()
        if m.group(1) not in BY_ID:
            problems.append(f"{name}:{line}: waiver for an unknown phrase `{m.group(1)}`")
        elif len(reason) < 8:
            problems.append(f"{name}:{line}: waiver for `{m.group(1)}` gives no reason")
        else:
            waivers[(line, m.group(1))] = False
    fails, warns = [], []
    for line, p, found in scan(name, text):
        key = next((k for k in ((line, p.id), (line - 1, p.id)) if k in waivers), None)
        if key:
            waivers[key] = True
            continue
        (fails if p.level == "fail" else warns).append((name, line, p, found))
    problems += [f"{name}:{line}: waiver for `{i}` matches nothing; remove it"
                 for (line, i), used in waivers.items() if not used]
    return fails, warns, problems


def in_scope(path):
    if path in GENERATORS or path in ("README.md", "crates/README.md"):
        return True
    if path.startswith("site/_content/"):
        return path.endswith((".html", ".toml"))
    if path.startswith("docs/"):
        return path.endswith(".md") and not path.startswith(NOT_YET)
    return bool(re.fullmatch(r"crates/[^/]+/README\.md", path))


def git_files(*args):
    proc = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
    if proc.returncode != 0:
        # An empty list here would read as a clean tree.
        sys.stderr.write(f"check-plain-phrases: `git {args[0]}` failed: {proc.stderr.strip()}\n")
        sys.exit(2)
    return sorted(p for p in proc.stdout.splitlines() if in_scope(p) and (ROOT / p).is_file())


def main():
    ap = argparse.ArgumentParser(description="Fail on wording that readers find off-putting.")
    ap.add_argument("files", nargs="*", help="files to check (default: every page in scope)")
    ap.add_argument("--staged", action="store_true", help="only the staged files in scope")
    ap.add_argument("--counts", action="store_true", help="also print the number of hits per phrase")
    ap.add_argument("--quiet", action="store_true", help="print nothing when the check passes")
    args = ap.parse_args()

    if args.staged:
        files = git_files("diff", "--cached", "--name-only", "--diff-filter=ACMR")
    elif args.files:
        files = [str(Path(f).resolve().relative_to(ROOT)) for f in args.files]
    else:
        files = git_files("ls-files", "--cached", "--others", "--exclude-standard")
        if not files:
            sys.stderr.write("check-plain-phrases: no page found\n")
            return 2

    fails, warns, problems = [], [], []
    for f in files:
        got = check(f, (ROOT / f).read_text(encoding="utf-8"))
        fails += got[0]
        warns += got[1]
        problems += got[2]

    for level, rows in (("warn", warns), ("fail", fails)):
        for name, line, p, words in rows:
            print(f"{name}:{line}: {level}: \"{words}\" [{p.id}] - {p.instead}")
    for p in problems:
        print(p)
    if args.counts:
        for p in PHRASES:
            print(f"{sum(1 for r in fails + warns if r[2] is p):5}  {p.level}  {p.id}")
    if fails or problems:
        sys.stderr.write(
            f"[check-plain-phrases] {len(fails)} phrase(s) to rewrite, {len(problems)} bad waiver(s); "
            "see docs/tooling/doc-density.md\n"
        )
        return 1
    if not args.quiet:
        print(f"[check-plain-phrases] OK -- {len(files)} file(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Which names a doc cites no longer exist in the tree? (advisory, not a gate)

A page goes stale one renamed identifier at a time: a function is renamed, a
flag is dropped, a script moves to a bucket directory, and the sentence citing
the old name keeps reading as true. History cannot flag it when the history is
squashed; only the content can. This lists the cheap, mechanical class of that
rot - every *name* a page cites in backticks (markdown) or `<code>` (site
fragments) that the tree no longer holds:

  PATH  a repo path (`crates/...`, `docs/...`, `scripts/...`, `site/...`, ...)
        that is neither tracked nor on disk
  RUST  a `module::item` path whose last segment is no identifier in the code
  FN    a `snake_case()` call that names no identifier in the code
  ENV   a `LEGAIA_*` / `PSX_*` variable no code reads
  FLAG  a `--flag` that no code spells, or, after a workspace binary on the
        same span, one that no clap definition in the workspace declares
  SUB   `<binary> <word>` at the head of a shell span where the binary has a
        clap subcommand enum and `<word>` is none of its subcommands

It prints candidates, not verdicts. Generated or gitignored paths (`site/wasm/`,
`ghidra/projects/`, `packs/*.lxpack`) and placeholders (`<addr>`, `*`, `NNNN`)
show up or are skipped by design; read each hit by hand. What it cannot see is
the costlier class - a default that flipped, a "not yet ported" that now is, a
register row a later finding closed - which still needs a reader with the code.

    python3 scripts/ci/check-doc-claims.py                 # docs, READMEs, CLAUDE.md, skills
    python3 scripts/ci/check-doc-claims.py docs/guides     # one subtree (or files)
    python3 scripts/ci/check-doc-claims.py --site          # also site/_content/**/*.html
    python3 scripts/ci/check-doc-claims.py --kinds PATH,FLAG
    python3 scripts/ci/check-doc-claims.py --narration     # port-history wording instead

`--narration` lists instead the wording that narrates the port's history
("the port had", "used to", "now runs", "no longer", "rose from", a `.NNN to
.NNN` score pair): committed docs state what the port does, in the present
tense. A hit can be a plain present-tense "no longer" or a comparison that is
the point; read each. The two case-study pages, whose subject is that history,
and the falsified / settled registers' record of a superseded reading are
left out.

Exit status is always 0: it is a worklist for a staleness sweep, not a gate.
"""

import argparse
import glob
import html
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CODE_EXT = ('.rs', '.py', '.sh', '.mjs', '.js', '.toml', '.lua', '.yml', '.yaml', '.ts', '.java')
PATH_HEADS = r'(?:crates|docs|scripts|site|ghidra|data|packs|\.claude|\.github|docker)/'
PLACEHOLDER = re.compile(r'[<>{}*]|\.\.\.|NNNN|XXXX|\bN\b')
# Cargo / git / test-harness flags a doc may spell next to a binary.
GENERIC_FLAGS = set(
    'help version release profile workspace features no-default-features bin package '
    'all-targets lib test target-dir target nocapture ignored exact list test-threads'.split())
PROSE = set(
    'help and or the with is to binary cli subcommand command run on from in for via reads '
    'writes crate has which can also then as at tool it that over a an of its by into'.split())


# Cited names known not to be stale, as (kind, name) with the reason. Each is
# matched wherever it appears, so a page and its site mirror share one row.
KNOWN = {
    ('FLAG', '--datafile'): "cdrdao's own option, in the disc-dumping recipe",
    ('FLAG', '--relocate-names'): 'cited to say the flag does not exist',
    ('FLAG', '--report-time'): "libtest's unstable option, not a workspace flag",
    ('FLAG', '--keep-debug'): "wasm-bindgen's option, not a workspace flag",
    ('SUB', 'asset-viewer legaia-extract'): 'a listing of binary names, not a command line',
    ('RUST', 'soak_harness::soak_smoke'): 'a test-name filter prefix, matching soak_smoke_no_panics',
}


NARRATION = re.compile(
    r"\b(port had|(?:ports?|engine|hosts?) used to|used to (?:be|hold|run|draw|step|read|play|treat|skip|keep|jump"
    r"|drop|seat|take|spread|walk|leave|open|fire|stand|count|cause|land|stop|apply)"
    r"|the (?:port|engine|hosts?|oracle|harness|film|channel|seed|scorer|ladder) now"
    r"|now (?:runs|holds|reads|draws|takes|seats|counts|matches|turns|lands|plays|steps|opens|sits|stands)"
    r"|no longer|previously|was fixed|before the fix|after the fix|where it now reads|rose from|fell from"
    r"|went from|from `?\.\d{2,3}`? to `?\.\d{2,3})", re.I)
NARRATION_SKIP = ('docs/decomp-recomp-reimplementation.md', 'docs/porting-by-reimplementation.md',
                  'site/_content/tooling/decomp-recomp-reimplementation.html',
                  'site/_content/tooling/porting-by-reimplementation.html',
                  'docs/porting-by-reimplementation-example.md',
                  'site/_content/tooling/porting-by-reimplementation-example.html')
NARRATION_REGISTERS = ('docs/reference/re-falsified-threads', 'docs/reference/re-settled-threads',
                       'docs/reference/re-do-not-re-walk')


def narration(targets):
    """Print every port-history phrase; registers are listed apart, since their rows record what was believed."""
    hits = 0
    for doc in sorted(targets):
        if doc in NARRATION_SKIP or '/_content/lang/' in doc:
            continue
        tag = '\tREGISTER' if doc.startswith(NARRATION_REGISTERS) else ''
        for ln, line in enumerate(open(doc, encoding='utf-8', errors='ignore'), 1):
            if doc.endswith('.html'):
                line = html.unescape(re.sub(r'<[^>]+>', '', line))
            for m in NARRATION.finditer(line):
                hits += 1
                print(f'{doc}:{ln}\t{m.group(0)}{tag}\t{line[max(0, m.start() - 60):m.end() + 60].strip()}')
    print(f'check-doc-claims --narration: {hits} phrase(s) over {len(targets)} file(s)', file=sys.stderr)
    return 0


def tracked():
    out = subprocess.run(['git', 'ls-files'], capture_output=True, text=True, cwd=ROOT).stdout
    files = set(f for f in out.split('\n') if f)
    dirs = set()
    for f in files:
        while '/' in f:
            f = f.rsplit('/', 1)[0]
            dirs.add(f)
    return files, dirs


_IGNORED = {}


def ignored(path):
    """True when the path is generated output or local-only data: .gitignore
    covers it (as a file or a directory), it sits under a symlinked data
    directory (`ghidra/scripts/funcs` in a worktree), or it is a bundled
    expansion pack (`packs/<id>.lxpack`, written by `asset expansion bundle`)."""
    if path not in _IGNORED:
        parts = path.split('/')
        if any(os.path.islink('/'.join(parts[:i])) for i in range(1, len(parts))):
            _IGNORED[path] = True
        elif re.fullmatch(r'packs/[a-z0-9_-]+\.(?:lxpack|json)', path):
            _IGNORED[path] = True
        else:
            _IGNORED[path] = any(
                subprocess.run(['git', 'check-ignore', '-q', '--no-index', p], cwd=ROOT,
                               stderr=subprocess.DEVNULL).returncode == 0
                for p in (path, path + '/'))
    return _IGNORED[path]


def code_corpus(files):
    texts = []
    for f in files:
        if f.endswith(CODE_EXT) and not f.startswith('site/wasm'):
            try:
                texts.append(open(os.path.join(ROOT, f), encoding='utf-8', errors='ignore').read())
            except OSError:
                pass
    code = '\n'.join(texts)
    words = set(re.findall(r'[A-Za-z_][A-Za-z0-9_]*', code))
    flags = set(re.findall(r'--[a-z][a-z0-9-]*', code))
    strs = set(re.findall(r'["\']([a-z][a-z0-9-]*)["\']', code))
    return words, flags, strs


def kebab(s):
    return re.sub(r'(?<=[a-z0-9])(?=[A-Z])', '-', s).lower()


def binaries():
    """Workspace binary name -> its crate's src directory."""
    bins = {}
    for toml in glob.glob(os.path.join(ROOT, 'crates/*/Cargo.toml')):
        crate = os.path.dirname(toml)
        t = open(toml).read()
        for m in re.finditer(r'\[\[bin\]\]\s*\nname\s*=\s*"([^"]+)"', t):
            bins[m.group(1)] = crate + '/src'
        for f in glob.glob(crate + '/src/bin/*.rs'):
            bins.setdefault(os.path.basename(f)[:-3], crate + '/src')
        for f in glob.glob(crate + '/src/bin/*/main.rs'):
            bins.setdefault(f.split('/')[-2], crate + '/src')
    return bins


def rust_sources(src):
    for p in glob.glob(src + '/**/*.rs', recursive=True):
        yield open(p, errors='ignore').read()


def crate_subcommands(src):
    names = set()
    for s in rust_sources(src):
        for em in re.finditer(r'#\[derive\([^)]*Subcommand[^)]*\)\][^{]*?enum\s+\w+\s*\{', s):
            i = j = em.end()
            depth = 1
            while depth and j < len(s):
                depth += {'{': 1, '}': -1}.get(s[j], 0)
                j += 1
            d, pending = 0, None
            for line in s[i:j].split('\n'):
                st = line.strip()
                if d == 0:
                    nm = re.search(r'#\[command\([^\]]*name\s*=\s*"([^"]+)"', st)
                    if nm:
                        pending = nm.group(1)
                    names.update(re.findall(r'alias\s*=\s*"([^"]+)"', st))
                    vm = re.match(r'([A-Z][A-Za-z0-9]*)\s*[({,]?', st)
                    if vm and not st.startswith(('#', '//')):
                        names.add(pending or kebab(vm.group(1)))
                        pending = None
                d += line.count('{') + line.count('(') - line.count('}') - line.count(')')
    return names


def crate_flags(src):
    fl = set()
    for s in rust_sources(src):
        for m in re.finditer(
                r'#\[(?:arg|clap)\(((?:[^"\]]|"[^"]*")*)\)\]((?:\s*(?:///[^\n]*|#\[[^\n]*\]))*)'
                r'\s*(?:pub(?:\([^)]*\))?\s+)?([a-z_0-9]+)\s*:', s):
            attrs, name = m.group(1), m.group(3)
            if re.search(r'\blong\b', attrs):
                lm = re.search(r'long\s*=\s*"([^"]+)"', attrs)
                fl.add(lm.group(1) if lm else name.replace('_', '-'))
            for a in re.findall(r'(?:visible_)?alias(?:es)?\s*=\s*\[?([^\]\)]*)', attrs):
                fl.update(re.findall(r'"([^"]+)"', a))
        fl.update(re.findall(r'"--([a-z][a-z0-9-]+)', s))
    return fl


def spans_of(path):
    """(line number, code span, is_shell) for each code span in a doc."""
    text = open(path, encoding='utf-8', errors='ignore').read()
    if path.endswith('.html'):
        # One span per line of a <code> block, as a fenced block reads.
        text = re.sub(r'<code[^>]*>(.*?)</code>',
                      lambda m: '\n'.join('`' + ln.replace('`', "'") + '`' for ln in
                                          html.unescape(re.sub(r'<[^>]+>', '', m.group(1))).split('\n')),
                      text, flags=re.S)
    fence = None
    for ln, line in enumerate(text.split('\n'), 1):
        st = line.strip()
        if st.startswith('```'):
            fence = None if fence is not None else st[3:].strip()
            continue
        if fence is not None:
            yield ln, line, fence in ('', 'bash', 'sh', 'shell', 'console')
        else:
            for t in re.findall(r'`([^`\n]+)`', line):
                yield ln, t, True


def default_targets(site):
    files = glob.glob('docs/**/*.md', recursive=True) + glob.glob('*.md')
    files += glob.glob('crates/*/README.md') + ['crates/README.md']
    files += glob.glob('*/CLAUDE.md') + glob.glob('.claude/skills/*/SKILL.md')
    if site:
        files += glob.glob('site/_content/**/*.html', recursive=True)
    return sorted(set(f for f in files if os.path.isfile(f)))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('targets', nargs='*', help='files or directories (default: the doc corpus)')
    ap.add_argument('--site', action='store_true', help='also scan site/_content fragments')
    ap.add_argument('--kinds', default='PATH,RUST,FN,ENV,FLAG,SUB')
    ap.add_argument('--narration', action='store_true', help='list port-history wording instead')
    args = ap.parse_args()
    os.chdir(ROOT)
    kinds = set(args.kinds.split(','))

    targets = []
    for t in args.targets or default_targets(args.site):
        if os.path.isdir(t):
            targets += glob.glob(t + '/**/*.md', recursive=True) + glob.glob(t + '/**/*.html', recursive=True)
        else:
            targets.append(t)

    if args.narration:
        return narration(targets)

    files, dirs = tracked()
    words, flags, strs = code_corpus(files)
    bins = binaries()
    bin_re = re.compile(r'(?:^|[\s`/(])(' + '|'.join(sorted(map(re.escape, bins), key=len, reverse=True))
                        + r')(?=\s|$)')
    # A binary's flags may be declared in a library crate it links (the
    # engine's `retail-compare` arguments live in `parity`), so a flag any
    # crate's clap declares passes.
    all_flags = set()
    flag_cache, sub_cache = {}, {}
    for toml in glob.glob(os.path.join(ROOT, 'crates/*/Cargo.toml')):
        src = os.path.dirname(toml) + '/src'
        flag_cache[src] = crate_flags(src)
        all_flags |= flag_cache[src]

    hits = 0
    for doc in sorted(targets):
        seen = set()

        def report(ln, kind, what):
            nonlocal hits
            if kind in kinds and (kind, what) not in KNOWN and (ln, kind, what) not in seen:
                seen.add((ln, kind, what))
                hits += 1
                print(f'{doc}:{ln}\t{kind}\t{what}')

        for ln, t, shell in spans_of(doc):
            for cand in re.findall(r'(?:^|[\s(\'"])((?:\./)?' + PATH_HEADS + r'[A-Za-z0-9_./\-]+)', ' ' + t):
                c = cand[2:] if cand.startswith('./') else cand
                c = c.rstrip('.,:;)').split('#')[0].split(':')[0].rstrip('/')
                if PLACEHOLDER.search(c) or c.endswith(('-', '_')):
                    continue  # a placeholder or a name prefix (`crates/engine-`)
                # A crate README or subtree CLAUDE.md may cite a path from its own directory.
                rel = os.path.normpath(os.path.join(os.path.dirname(doc), c))
                if any(x in files or x in dirs or os.path.exists(x) for x in (c, rel)) or glob.glob(c):
                    continue
                if c.startswith('site/') and os.path.exists('site/_content/' + c[len('site/'):]):
                    continue  # a page site/_gen.py writes from its fragment
                if ignored(c):
                    continue  # generated or local-only (site/wasm/, ghidra/projects/, dumps)
                report(ln, 'PATH', c)
            for rp in re.findall(r'\b([a-z_][a-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)+)', t):
                last = rp.split('::')[-1]
                if len(last) >= 4 and last not in words and not last.endswith('_'):
                    report(ln, 'RUST', rp)
            for fn in re.findall(r'\b([a-z][a-z0-9]*_[a-z0-9_]+)\(\)', t):
                if fn not in words and not fn.startswith(('func_0x', 'fun_')):
                    report(ln, 'FN', fn)
            for ev in re.findall(r'\b((?:LEGAIA|PSX)_[A-Z0-9_]*[A-Z0-9])\b', t):
                if ev not in words:
                    report(ln, 'ENV', ev)
            m = bin_re.search(' ' + t) if shell else None
            if m and 'cargo ' not in t:
                src = bins[m.group(1)]
                rest = (' ' + t)[m.end():].split('|')[0].split('&&')[0].split(';')[0]
                for f in re.findall(r'(?<![\w-])--([a-z][a-z0-9-]+)', rest):
                    if f.endswith('-') or (f in flag_cache[src] or f in all_flags or f in GENERIC_FLAGS):
                        continue
                    if True:
                        report(ln, 'FLAG', f'{m.group(1)} --{f}')
                head = re.match(r'\s*([a-z][a-z0-9-]+)(?=\s|$)', rest)
                at_start = re.match(r'\s*(?:\./|target/release/|\S*/)?' + re.escape(m.group(1)), t)
                # A two-word span (`art cost`) or a list of names (`tim tmd vab`)
                # is prose; a command line has a path, a flag or a ./ prefix.
                toks = t.split()
                looks_like_command = re.match(r'\s*(?:\./|target/)', t) or (
                    len(toks) >= 3 and re.search(r'[-/.<"$]', toks[2][:1] + toks[2]))
                if head and at_start and looks_like_command:
                    if src not in sub_cache:
                        sub_cache[src] = crate_subcommands(src)
                    subs = sub_cache[src]
                    if subs and head.group(1) not in subs and head.group(1) not in PROSE:
                        report(ln, 'SUB', f'{m.group(1)} {head.group(1)}')
            else:
                for f in re.findall(r'(?<![\w-])(--[a-z][a-z0-9-]+)', t):
                    n = f[2:]
                    if f.endswith('-') or f in flags or n in strs or n.replace('-', '_') in words or n in GENERIC_FLAGS:
                        continue
                    report(ln, 'FLAG', f)
    print(f'check-doc-claims: {hits} candidate(s) over {len(targets)} file(s)', file=sys.stderr)
    return 0


if __name__ == '__main__':
    sys.exit(main())

#!/usr/bin/env python3
"""Which public modules and tests has a crate README's list fallen behind on?

A crate README that lists its modules goes stale the quiet way: a module is
added, the list is not, and every name still in the list still exists, so a
name checker (`check-doc-claims.py`) sees nothing wrong. This reports the other
direction, for every `crates/*/README.md`:

  MOD   a `pub mod` of the crate's `src/lib.rs` the README never names, in a
        README that names most of the others (its list is meant to be whole)
  GONE  a module-table row (first cell a backticked snake_case name) naming no
        module, file or directory under the crate's `src/`, nor any identifier
        in its sources
  TEST  a `tests/*.rs` of the crate the README never names, in a README that
        names most of the others

"Most" is `--share` of them (default 0.6): a README that names two modules out
of forty is a pointer page, not a list, and is skipped. A hit is a candidate,
not a verdict - a module can be named on the page under a family heading, or be
private plumbing a README rightly leaves out. Read each by hand, and name the
module on the README in the place its kind of module is listed.

    python3 scripts/ci/check-readme-modules.py
    python3 scripts/ci/check-readme-modules.py --share 0.4 crates/engine-field
    python3 scripts/ci/check-readme-modules.py --advisory   # report, exit 0

A gate in CI's Repo Gates job and the pre-commit hook: the exit status is 1
when there is any candidate (0 with `--advisory`).
"""

import argparse
import glob
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
TEST_HELPERS = {'integration', 'common', 'mod', 'helpers', 'util', 'support'}


def named(text, name):
    return re.search(r'(?<![A-Za-z0-9_])' + re.escape(name) + r'(?![A-Za-z0-9_])', text) is not None


def check(crate_dir, share):
    out = []
    readme = os.path.join(crate_dir, 'README.md')
    if not os.path.exists(readme):
        return out
    text = open(readme, encoding='utf-8').read()
    rel = os.path.relpath(readme, ROOT)
    lib = os.path.join(crate_dir, 'src', 'lib.rs')
    if os.path.exists(lib):
        src = open(lib, encoding='utf-8').read()
        pub = re.findall(r'^\s*pub\s+mod\s+(\w+)\s*;', src, re.M)
        allmods = set(re.findall(r'^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*[;{]', src, re.M))
        missing = [m for m in pub if not named(text, m)]
        if pub and (len(pub) - len(missing)) / len(pub) >= share:
            out += [(rel, 'MOD', m) for m in missing]
        for cell in re.findall(r'^\|\s*((?:`[a-z_0-9]+`(?:,\s*)?)+)\s*\|', text, re.M):
            for m in re.findall(r'`([a-z_][a-z_0-9]*)`', cell):
                if m in allmods or os.path.exists(os.path.join(crate_dir, 'src', m + '.rs')) \
                        or os.path.isdir(os.path.join(crate_dir, 'src', m)):
                    continue
                if any(named(open(f, encoding='utf-8', errors='replace').read(), m)
                       for f in glob.glob(os.path.join(crate_dir, 'src', '**', '*.rs'), recursive=True)):
                    continue
                out.append((rel, 'GONE', m))
    tests = [os.path.basename(t)[:-3] for t in glob.glob(os.path.join(crate_dir, 'tests', '*.rs'))]
    tests = [t for t in tests if t not in TEST_HELPERS]
    tmiss = [t for t in sorted(tests) if not named(text, t)]
    if tests and (len(tests) - len(tmiss)) / len(tests) >= share:
        out += [(rel, 'TEST', t) for t in tmiss]
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ap.add_argument('crates', nargs='*', help='crate directories (default: every crates/*)')
    ap.add_argument('--share', type=float, default=0.6,
                    help='fraction a README must already name to count as a whole list')
    ap.add_argument('--advisory', action='store_true',
                    help='report only: exit 0 whatever is found')
    ap.add_argument('--quiet', action='store_true',
                    help='print nothing when there is nothing to report')
    a = ap.parse_args()
    dirs = a.crates or sorted(glob.glob(os.path.join(ROOT, 'crates', '*')))
    hits = []
    for d in dirs:
        d = os.path.join(ROOT, d) if not os.path.isabs(d) else d
        if os.path.isdir(d):
            hits += check(d, a.share)
    for rel, kind, name in hits:
        print('%s\t%s\t%s' % (rel, kind, name))
    if hits or not a.quiet:
        print('check-readme-modules: %d candidate(s)' % len(hits), file=sys.stderr)
    if hits and not a.advisory:
        print('check-readme-modules: name each module or test above on its crate README',
              file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())

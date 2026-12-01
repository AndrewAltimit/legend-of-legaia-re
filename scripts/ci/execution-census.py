#!/usr/bin/env python3
"""Execution census: which retail routines play runs, joined against the port catalog.

`port-catalog.py` lists the addresses someone has cited and
`differential-coverage.py` which ported ones a differential runs. This lists
what retail actually executes. `retail-exec census` resumes each retail save
state in the R3000 interpreter for a stretch of vsyncs (vblank interrupt taken,
pad scripted by the scenario's phase) and records every `jal` / `jalr` target
with its call count, keyed by entry and image hash (so two overlays at one
address never merge). Built with `branch-cov`, it also writes which way each
conditional branch of those routines went, in the table format the
differential's `branch-coverage.py --record` writes.

    execution-census.py --record                 # run the census over the corpus (disc + states)
    execution-census.py --record --limit 5       # the first five states only
    execution-census.py                          # the three lists, from the committed summary
    execution-census.py --write-summary          # fold the raw tables into the committed summary
    execution-census.py --worklist OUT.md        # the ranked lists with branch detail, as markdown
    execution-census.py --addr 8001822C          # one routine's census rows and branch directions
    execution-census.py --merge OUT A B          # B's states replace A's (a longer pass over some phases)

The lists:

  (a) executed, never cited: no doc, no code mention, no PORT tag, no ignore row
  (a3) dispatch arms (`jr` targets) executed, never cited, outside ported and library code
  (a4) arms of ported dispatchers whose branches play takes and no differential does
  (b) executed and ported: the directions play takes that no differential takes
  (c) cited or ported, never executed in the corpus, grouped by where they live

With a disc the census runs a CD-ROM drive stand-in, so loads complete; `--no-cd`
runs without it.

The raw tables (`census.tsv`, `play-branches.tsv`) stay under `--data`
(gitignored); the committed summary holds addresses, image hashes, counts and
labels only. See docs/tooling/execution-census.md.
"""

from __future__ import annotations

import argparse
import importlib.util
import os
import re
import subprocess
import sys
import tomllib
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from port_catalog import paths as pc_paths  # noqa: E402
from port_catalog.citations import (  # noqa: E402
    collect_differential,
    collect_doc_citations,
    collect_dumped,
    collect_ports,
)
from port_catalog.rows import ignore_kind, load_ignore  # noqa: E402

REPO = Path(__file__).resolve().parents[2]
DATA = REPO / "target" / "execution-census"
SUMMARY = REPO / "scripts" / "ci" / "execution-census.tsv"
RUNS = REPO / "scripts" / "ci" / "execution-census-runs.tsv"
ARMS = REPO / "scripts" / "ci" / "execution-census-arms.tsv"
CALLERS = REPO / "scripts" / "ci" / "execution-census-callers.tsv"
SCENARIOS = REPO / "scripts" / "scenarios.toml"
OVERLAYS = REPO / "crates" / "asset" / "data" / "static-overlays.toml"
EXTRACTED = REPO / "extracted"
TEST_BRANCHES = REPO / "target" / "branch-coverage" / "branches.tsv"
BIN = REPO / "target" / "release-test" / "retail-exec"

# Never census a mod state: the brief's markers plus the manifest's own.
MOD_PREFIXES = ("delilas_", "shiny_refactor_")
MOD_LABELS = ("cort_evolved_pre_battle",)


def load_bc():
    spec = importlib.util.spec_from_file_location("branch_coverage", Path(__file__).with_name("branch-coverage.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


# --- the corpus ----------------------------------------------------------------


def corpus(include_poked: bool) -> list[dict]:
    """Every retail scenario with a PCSX-Redux state on disk."""
    m = tomllib.loads(SCENARIOS.read_text())
    out = []
    for s in m["scenarios"]:
        lab = s["label"]
        if lab.startswith(MOD_PREFIXES) or any(x in lab for x in MOD_LABELS):
            continue
        if s.get("resident_patch") or s.get("resident_disc"):
            continue
        if s.get("ram_poked") and not include_poked:
            continue
        fp = s.get("backup_fingerprint")
        p = REPO / "saves" / "library" / "pcsx-redux" / f"{fp}.sstate" if fp else None
        if not (p and p.exists()):
            live = s.get("pcsx_redux_sstate")
            if not (live and Path(os.path.expanduser(live)).exists()):
                continue
        out.append({"label": lab, "phase": s.get("phase", "-")})
    return out


def record(args) -> int:
    if not os.environ.get("LEGAIA_DISC_BIN"):
        print("execution-census --record: LEGAIA_DISC_BIN is unset")
        return 2
    data = Path(args.data)
    data.mkdir(parents=True, exist_ok=True)
    states = corpus(args.include_poked)
    if args.phase:
        states = [s for s in states if s["phase"] in args.phase.split(",")]
    if args.limit:
        states = states[: args.limit]
    done = set()
    census = data / "census.tsv"
    if census.exists() and not args.fresh:
        done = {ln.split("\t")[1] for ln in census.read_text().splitlines() if ln.startswith("S\t")}
    todo = [s for s in states if s["label"] not in done]
    print(f"execution-census: {len(states)} retail state(s), {len(todo)} to run, {args.vsyncs} vsyncs each")
    if args.fresh:
        for f in data.glob("*.tsv"):
            f.unlink()
    if not args.no_build:
        cmd = ["cargo", "build", "-p", "psx-retail-exec", "--profile", "release-test", "--features", "branch-cov"]
        print("+", " ".join(cmd))
        if subprocess.run(cmd, cwd=REPO).returncode:
            return 1
    jobs = max(1, args.jobs)
    chunks = [todo[i::jobs] for i in range(jobs)]
    procs = []
    for i, chunk in enumerate(chunks):
        if not chunk:
            continue
        lst = data / f"list.{i}.txt"
        lst.write_text("".join(f"{s['label']}\n" for s in chunk))
        env = dict(os.environ, PSX_RETAIL_EXEC_BRANCHES=str(data / f"play-branches.{i}.tsv"))
        cmd = [str(BIN), "census", "--list", str(lst), "--vsyncs", str(args.vsyncs), "--pad", args.pad,
               "--out", str(data / f"census.{i}.tsv")] + (["--no-cd"] if args.no_cd else [])
        procs.append(subprocess.Popen(cmd, cwd=REPO, env=env))
    rc = 0
    for p in procs:
        rc |= p.wait()
    # Fold the per-job tables into the two the report reads.
    for stem in ("census", "play-branches"):
        with (data / f"{stem}.tsv").open("a") as out:
            for f in sorted(data.glob(f"{stem}.*.tsv")):
                out.write(f.read_text())
                f.unlink()
    for f in data.glob("list.*.txt"):
        f.unlink()
    return rc


def merge(out: Path, base: Path, over: Path) -> int:
    """Write `out`'s two tables from `base`'s, with every state `over` ran
    taken from `over` instead (a longer pass over some phases)."""
    out.mkdir(parents=True, exist_ok=True)
    labels = {ln.split("\t")[1] for ln in (over / "census.tsv").read_text().splitlines() if ln.startswith("S\t")}
    for stem in ("census", "play-branches"):
        with (out / f"{stem}.tsv").open("w") as o:
            src = base / f"{stem}.tsv"
            if src.exists():
                with src.open() as f:
                    for ln in f:
                        parts = ln.split("\t", 2)
                        if len(parts) > 1 and parts[1] in labels:
                            continue
                        o.write(ln)
            add = over / f"{stem}.tsv"
            if add.exists():
                o.write(add.read_text())
    print(f"execution-census --merge: {len(labels)} state(s) from {over} over {base} -> {out}")
    return 0


# --- reading -------------------------------------------------------------------


def read_census(path: Path):
    """The runs, the routine entries `(entry, image) -> {label: calls}`, the
    register jumps `(site, target, image) -> {label: n}` and the pointer
    calls `(site, target) -> {label: n}`."""
    runs, hits = [], defaultdict(Counter)
    jumps, ptr = defaultdict(Counter), defaultdict(Counter)
    with path.open() as fh:
        for ln in fh:
            f = ln.rstrip("\n").split("\t")
            if f[0] == "F":
                hits[(f[2], f[3])][f[1]] += int(f[4])
            elif f[0] == "J":
                jumps[(f[2], f[3], f[4])][f[1]] += int(f[5])
            elif f[0] == "C":
                ptr[(f[2], f[3])][f[1]] += int(f[4])
            elif f[0] == "S":
                runs.append({"label": f[1], "fingerprint": f[2], "phase": f[3], "pad": f[4], "asked": int(f[5]),
                             "vsyncs": int(f[6]), "frames": int(f[7]), "instructions": int(f[8]), "end": f[9],
                             "sectors": int(f[11]) if len(f) > 11 else -1})
    return runs, hits, jumps, ptr


def region(entry: str) -> str:
    a = int(entry, 16)
    if a >= 0xBFC00000 or (0x1FC00000 <= a < 0x1FC80000):
        return "bios"
    a &= 0x1FFFFFFF
    if a < 0x10000:
        return "kernel"
    if a < 0x70000:
        return "scus"
    if a >= 0x1C0000:
        return "overlay"
    return "ram"


def fnv(b: bytes) -> str:
    h = 0xCBF29CE484222325
    for x in b:
        h = ((h ^ x) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def overlay_index():
    """`[(label, prot, base, bytes)]` for every overlay image extracted locally."""
    out = []
    if not OVERLAYS.exists():
        return out
    rows = tomllib.loads(OVERLAYS.read_text()).get("overlays", [])
    files = {}
    for f in (EXTRACTED / "overlays").glob("overlay_*.bin") if (EXTRACTED / "overlays").exists() else []:
        m = re.search(r"_(\d{4})\.bin$", f.name)
        if m:
            files.setdefault(int(m.group(1)), f)
    for r in rows:
        f = files.get(r["prot_index"])
        if f:
            out.append((r["label"], r["prot_index"], r["base_va"], f.read_bytes()))
    return out


def scus_image():
    p = EXTRACTED / "SCUS_942.54"
    if not p.exists():
        return None
    b = p.read_bytes()
    base = int.from_bytes(b[0x18:0x1C], "little")
    return base, b[0x800:]


def identify(entries, ovl, scus):
    """`(entry, image) -> where`: the overlay (`label:prot`) or `scus` whose
    bytes hash to the image, `scus?` / `overlay?` when none does."""
    out = {}
    for e, h in entries:
        a = int(e, 16)
        reg = region(e)
        where = reg
        if reg == "scus" and scus:
            base, img = scus
            off = a - base
            if not (0 <= off and fnv(img[off:off + 32]) == h):
                where = "scus?"
        elif reg == "overlay":
            where = "overlay?"
            for label, prot, base, img in ovl:
                off = a - base
                if 0 <= off < len(img) - 32 and fnv(img[off:off + 32]) == h:
                    where = f"{label}:{prot:04d}"
                    break
        out[(e, h)] = where
    return out


ADDR_RE = re.compile(r"(?<![0-9A-Za-z])(?:0x|FUN_|func_0x|_)?(80[0-2][0-9a-fA-F]{5})(?![0-9a-fA-F])")


def collect_code_mentions() -> dict[str, set[str]]:
    """Addresses mentioned anywhere in committed code and scripts (not docs,
    not this tool's own tables)."""
    out: dict[str, set[str]] = defaultdict(set)
    skip = {SUMMARY.resolve(), RUNS.resolve(), ARMS.resolve(), CALLERS.resolve()}
    roots = [REPO / "crates", REPO / "scripts", REPO / "ghidra" / "scripts", REPO / "site" / "_content"]
    exts = {".rs", ".py", ".lua", ".toml", ".sh", ".json", ".tsv", ".md", ".js", ".ts"}
    for root in roots:
        if not root.exists():
            continue
        for p in root.rglob("*"):
            if p.suffix not in exts or not p.is_file() or p.resolve() in skip:
                continue
            if "funcs" in p.parts and "ghidra" in p.parts:
                continue  # the gitignored dumps are `dumped`, not cited
            try:
                text = p.read_text(errors="ignore")
            except OSError:
                continue
            rel = str(p.relative_to(REPO))
            for m in ADDR_RE.finditer(text):
                out[m.group(1).lower()].add(rel)
    return out


# --- branch directions -----------------------------------------------------------


def directions(m: int) -> int:
    return (m & 1) + ((m >> 1) & 1)


def branch_join(bc, play_path: Path, test_path: Path):
    """`(entry, image) -> dict` of branch figures: the play table's directions
    against the differential's on the same image, scope rows and divide guards
    out."""
    out = {}
    if not play_path.exists():
        return out, {}
    play = bc.read(play_path)
    test = bc.read(test_path) if test_path.exists() else {}
    rows = bc.load_scope()
    bc.apply_scope(play, rows)
    bc.apply_scope(test, rows)
    tested_entries = defaultdict(set)
    for (e, h) in test:
        tested_entries[e].add(h)
    detail = {}
    for key, r in play.items():
        t = test.get(key)
        pd = td = only = 0
        pcs = []
        for pc, m in r.masks.items():
            if pc in r.scoped:
                continue
            tm = t.masks.get(pc, 0) if t else 0
            pd += directions(m)
            td += directions(tm)
            miss = m & ~tm
            if miss:
                only += directions(miss)
                pcs.append((pc, miss))
        out[key] = {
            "branches": len(r.masks) - len(r.scoped),
            "play_dirs": pd,
            "test_dirs": td,
            "play_only": only,
            "tested": "same" if t else ("other" if tested_entries.get(key[0]) else "none"),
        }
        detail[key] = sorted(pcs)
    return out, detail


# --- the summary ---------------------------------------------------------------

COLS = ["entry", "image", "where", "hits", "states", "phases", "branches", "play_dirs", "test_dirs", "play_only",
        "tested"]


def write_summary(runs, hits, phase_of, where, br) -> None:
    lines = ["# Execution census: one row per routine image retail ran in the corpus "
             "(scripts/ci/execution-census.py; docs/tooling/execution-census.md).",
             "# Addresses, image hashes (FNV-1a over 32 bytes), counts and labels only.",
             "\t".join(COLS)]
    for key in sorted(hits):
        by = hits[key]
        ph = Counter()
        for lab in by:
            ph[phase_of.get(lab, "-")] += 1
        b = br.get(key, {})
        lines.append("\t".join([
            key[0], key[1], where.get(key, region(key[0])), str(sum(by.values())), str(len(by)),
            ",".join(f"{p}:{n}" for p, n in sorted(ph.items())),
            str(b.get("branches", "")), str(b.get("play_dirs", "")), str(b.get("test_dirs", "")),
            str(b.get("play_only", "")), b.get("tested", ""),
        ]))
    SUMMARY.write_text("\n".join(lines) + "\n")
    rl = ["# Execution census corpus: one row per state run (scripts/ci/execution-census.py).",
          "label\tfingerprint\tphase\tpad\tvsyncs_asked\tvsyncs_run\tframes\tinstructions\tend\tcd_sectors"]
    for r in runs:
        rl.append("\t".join(str(r[k]) for k in ("label", "fingerprint", "phase", "pad", "asked", "vsyncs", "frames",
                                                "instructions", "end", "sectors")))
    RUNS.write_text("\n".join(rl) + "\n")


def game(a: str) -> bool:
    return region(a) in ("scus", "overlay", "ram")


def write_jump_summaries(jumps, ptr, phase_of, hits) -> None:
    """The dispatch arms (`jr` through a register, game code to game code)
    and the pointer call sites (`jalr`), one row each with counts."""
    entries = {e for e, _ in hits}
    where = identify({(t, h) for _, t, h in jumps}, overlay_index(), scus_image())
    lines = ["# Execution census, register jumps: one row per (site, target image) a `jr` through a register "
             "other than ra took (scripts/ci/execution-census.py).",
             "# kind: arm (a jump-table or computed target), tail (the target is a routine entry the census "
             "saw called). Addresses, image hashes, counts and labels only.",
             "site\ttarget\timage\twhere\tkind\thits\tstates\tphases"]
    for (site, t, h) in sorted(jumps):
        if not (game(site) and game(t)):
            continue
        by = jumps[(site, t, h)]
        ph = Counter(phase_of.get(lab, "-") for lab in by)
        lines.append("\t".join([site, t, h, where.get((t, h), region(t)), "tail" if t in entries else "arm",
                                 str(sum(by.values())), str(len(by)),
                                 ",".join(f"{p}:{n}" for p, n in sorted(ph.items()))]))
    ARMS.write_text("\n".join(lines) + "\n")
    lines = ["# Execution census, pointer calls: one row per `jalr` site and target "
             "(scripts/ci/execution-census.py). Addresses, counts and labels only.",
             "site\ttarget\thits\tstates"]
    for (site, t) in sorted(ptr):
        if not game(t):
            continue
        by = ptr[(site, t)]
        lines.append("\t".join([site, t, str(sum(by.values())), str(len(by))]))
    CALLERS.write_text("\n".join(lines) + "\n")


def read_jump_summaries():
    arms, callers = [], defaultdict(list)
    if ARMS.exists():
        cols = None
        for ln in ARMS.read_text().splitlines():
            if ln.startswith("#"):
                continue
            f = ln.split("\t")
            if cols is None:
                cols = f
                continue
            r = dict(zip(cols, f))
            r["hits"], r["states"] = int(r["hits"]), int(r["states"])
            arms.append(r)
    if CALLERS.exists():
        for ln in CALLERS.read_text().splitlines()[2:]:
            site, t, n, st = ln.split("\t")
            callers[t].append((site, int(n), int(st)))
    for t in callers:
        callers[t].sort(key=lambda x: -x[1])
    return arms, callers


RANGE_RE = re.compile(r"(?:0x)?(80[0-2][0-9A-Fa-f]{5})`?\s*\.\.=?\s*`?(?:0x)?(80[0-2][0-9A-Fa-f]{5})")


def collect_cited_ranges() -> list[tuple[int, int, str]]:
    """Address ranges `lo..hi` cited in committed docs, code and scripts (a
    PORT tag's arm range, a doc's instruction span), up to 16 KiB each."""
    out = []
    roots = [REPO / "docs", REPO / "crates", REPO / "scripts"]
    skip = {SUMMARY.resolve(), RUNS.resolve(), ARMS.resolve(), CALLERS.resolve()}
    for root in roots:
        for p in root.rglob("*"):
            if p.suffix not in (".md", ".rs", ".toml", ".py") or not p.is_file() or p.resolve() in skip:
                continue
            try:
                text = p.read_text(errors="ignore")
            except OSError:
                continue
            rel = str(p.relative_to(REPO))
            for m in RANGE_RE.finditer(text):
                lo, hi = int(m.group(1), 16), int(m.group(2), 16)
                if lo <= hi < lo + 0x4000:
                    out.append((lo, hi, rel))
    out.sort()
    return out


def in_ranges(a: int, ranges) -> str | None:
    import bisect
    i = bisect.bisect_right(ranges, (a, 0xFFFFFFFF, "~"))
    j = i - 1
    while j >= 0 and j > i - 400:
        lo, hi, rel = ranges[j]
        if lo <= a <= hi:
            return rel
        j -= 1
    return None


def read_summary():
    rows = []
    for ln in SUMMARY.read_text().splitlines():
        if ln.startswith("#") or ln.startswith("entry\t"):
            continue
        f = ln.split("\t")
        r = dict(zip(COLS, f))
        r["hits"], r["states"] = int(r["hits"]), int(r["states"])
        for k in ("branches", "play_dirs", "test_dirs", "play_only"):
            r[k] = int(r[k]) if r.get(k) else None
        rows.append(r)
    runs = []
    for ln in RUNS.read_text().splitlines()[2:]:
        f = ln.split("\t")
        runs.append({"label": f[0], "phase": f[2], "vsyncs": int(f[5]), "end": f[8]})
    return rows, runs


# --- the report ----------------------------------------------------------------


def classify(rows):
    pc_paths.FUNCS_DIR = pc_paths.DEFAULT_FUNCS
    docs = collect_doc_citations()
    ports = collect_ports()
    diff = collect_differential()
    ignore = load_ignore()
    code = collect_code_mentions()
    dumped = collect_dumped()
    for r in rows:
        a = r["entry"]
        r["documented"] = a in docs
        r["ported"] = a in ports
        r["differential"] = a in diff
        r["code"] = bool(code.get(a, set()) - {"scripts/ci/execution-census.tsv"})
        ig = ignore.get(a)
        r["ignored"] = ignore_kind(ig[0]) if ig else ""
        r["dumped"] = a in dumped
        r["cited"] = r["documented"] or r["ported"] or r["code"] or bool(ig)
    return docs, ports, diff, ignore, dumped


def flags(r) -> str:
    return ("d" if r["documented"] else ".") + ("c" if r["code"] else ".") + ("P" if r["ported"] else ".") + \
        ("X" if r["differential"] else ".") + ("D" if r["dumped"] else ".") + ("I" if r["ignored"] else ".")


# Ignore sections whose rows say no routine begins at the address.
CONTRADICTED = frozenset({"ghidra_phantoms", "worklist_phantom", "worklist_interior", "worklist_shared_tail"})


def class_of(addr: str, ports, docs, dumped, prot_label) -> str:
    """Where a catalog address belongs, for grouping list (c): the overlay
    its dump names, else the crate its PORT tag lives in, else its first
    subsystem page."""
    stem = dumped.get(addr, "")
    m = re.match(r"overlay_(.+)_[0-9a-f]{8}$", stem)
    if m:
        x = m.group(1)
        n = re.match(r"^(\d{4})", x)
        if n and int(n.group(1)) in prot_label:
            return prot_label[int(n.group(1))]
        return re.sub(r"_\d{4}.*$", "", x)
    if addr in ports:
        return "crate " + sorted(ports[addr])[0]
    pages = sorted(docs.get(addr, ()))
    sub = [p for p in pages if p.startswith("docs/subsystems/")]
    if sub:
        return "doc " + Path(sub[0]).stem
    return "scus" if int(addr, 16) < 0x801C0000 else "overlay (unlabelled)"


def dispatcher_of(site: str, where: str, by_where) -> str:
    """The routine entry a dispatch site sits in: the census entry of the
    same image closest below it."""
    import bisect
    es = by_where.get(where, [])
    a = int(site, 16)
    i = bisect.bisect_right(es, a) - 1
    return f"{es[i]:08x}" if i >= 0 and a - es[i] < 0x8000 else "?"


def arm_spans(arms):
    """Each arm's span: from its address to the next arm the same `jr` site
    reaches (or 0x200 bytes), where its own conditional branches lie."""
    by_site = defaultdict(set)
    for a in arms:
        by_site[a["site"]].add(int(a["target"], 16))
    out = {}
    for site, ts in by_site.items():
        ts = sorted(ts)
        for i, t in enumerate(ts):
            out[(site, t)] = (t, min(ts[i + 1] if i + 1 < len(ts) else t + 0x200, t + 0x200))
    return out


def arm_tested(arms, test_path: Path, images=None):
    """For each arm of a ported dispatcher: `yes` when a differential takes a
    conditional branch inside its span, `no` when none does, `-` when the
    span holds no branch the walk knows."""
    if not test_path.exists():
        return {}
    spans = arm_spans(arms)
    want = defaultdict(list)
    for a in arms:
        want[a["dispatcher"]].append(a)
    img = images or {}
    pcs = defaultdict(set)   # dispatcher -> branch pcs a test reached
    known = defaultdict(set)  # dispatcher -> branch pcs the walk found
    with test_path.open() as fh:
        for ln in fh:
            if not ln.startswith("B\t"):
                continue
            f = ln.split("\t")
            if f[2] in want and f[3] in img.get(f[2], {f[3]}):
                known[f[2]].add(int(f[4], 16))
                if int(f[5]):
                    pcs[f[2]].add(int(f[4], 16))
    scope = defaultdict(list)
    for row in load_bc().load_scope():
        if not row["image"] or row["image"] in img.get(row["entry"], {row["image"]}):
            scope[row["entry"]].append((row["lo"], row["hi"]))
    out = {}
    for d, xs in want.items():
        for a in xs:
            lo, hi = spans[(a["site"], int(a["target"], 16))]
            inside = [pc for pc in known[d] if lo <= pc < hi]
            live = [pc for pc in inside if not any(a0 <= pc <= b0 for a0, b0 in scope[d])]
            out[(a["site"], a["target"])] = ("-" if not inside else "scoped" if not live else
                                             "yes" if any(pc in pcs[d] for pc in live) else "no")
    return out


def arm_report(L, rows, arms, docs, ports, ignore, code, ranges, top):
    """Dispatch arms: executed `jr` targets, joined against the citations."""
    by_where = defaultdict(list)
    for r in rows:
        by_where[r["where"]].append(int(r["entry"], 16))
    for w in by_where:
        by_where[w].sort()
    cited_entries = {r["entry"] for r in rows if r["cited"]}
    out = []
    for a in arms:
        t = a["target"]
        if a["kind"] == "tail":
            a["cite"] = "entry" if t in cited_entries else ""
        elif t in ports:
            a["cite"] = "port"
        elif t in docs:
            a["cite"] = "doc"
        elif t in ignore:
            a["cite"] = "ignore"
        elif code.get(t):
            a["cite"] = "code"
        else:
            a["cite"] = (lambda rel: f"range {rel}" if rel else "")(in_ranges(int(t, 16), ranges))
        a["dispatcher"] = dispatcher_of(a["site"], a["where"], by_where)
        out.append(a)
    table = [a for a in out if a["kind"] == "arm"]
    for a in table:
        d = a["dispatcher"]
        ig = ignore.get(d)
        a["home"] = ("ported" if d in ports else "library" if ig and ignore_kind(ig[0]) == "library"
                     else "ignored" if ig else "cited" if (d in docs or code.get(d)) else "none")
    images = defaultdict(set)
    disp = {(a["dispatcher"], a["where"]) for a in table}
    for r in rows:
        if (r["entry"], r["where"]) in disp:
            images[r["entry"]].add(r["image"])
    tested = arm_tested([a for a in table if a["home"] == "ported"], TEST_BRANCHES, images)
    for a in table:
        a["tested"] = tested.get((a["site"], a["target"]), "")
    unc_all = [a for a in table if not a["cite"]]
    unc = [a for a in unc_all if a["home"] not in ("ported", "library")]
    by = Counter(a["home"] for a in unc_all)
    L.append(f"  dispatch arms executed (game-code `jr` targets that are no call's entry): {len(table)} at "
             f"{len({a['dispatcher'] for a in table})} dispatcher(s); arm address cited {len(table) - len(unc_all)}; "
             f"uncited {len(unc_all)}: in a ported dispatcher {by['ported']}, in library code {by['library']}, "
             f"elsewhere (list a3) {len(unc)} ({sum(a['hits'] for a in unc)} of {sum(a['hits'] for a in table)} "
             f"arm hits)")
    pt = [a for a in table if a["home"] == "ported"]
    tn = Counter(a["tested"] for a in pt)
    L.append(f"  arms of ported dispatchers: {len(pt)}; a differential takes a branch inside {tn['yes']}, "
             f"none inside {tn['no']} (list a4), every branch inside a scope row {tn['scoped']}, "
             f"no branch to tell {tn['-']}")
    return table, unc


def report(rows, runs, docs, ports, diff, ignore, dumped, top: int, out_md: Path | None, detail=None, callers=None,
           arms=None, code=None, ranges=None):
    game = [r for r in rows if r["where"] not in ("kernel", "bios")]
    total = sum(r["hits"] for r in rows)
    game_hits = sum(r["hits"] for r in game)
    addrs = {r["entry"] for r in rows}
    vs = sum(r["vsyncs"] for r in runs)
    ends = Counter(r["end"].split("@")[0].split("{")[0] for r in runs)
    pd = Counter(r["phase"] for r in runs)
    L = []
    L.append(f"corpus: {len(runs)} state(s), {vs} vsyncs run ({', '.join(f'{k} {v}' for k, v in sorted(pd.items()))}); "
             f"ends: {', '.join(f'{k} {v}' for k, v in sorted(ends.items()))}")
    L.append(f"routine images executed: {len(rows)} at {len(addrs)} address(es); game code (SCUS + overlays + RAM) "
             f"{len(game)}, kernel/BIOS {len(rows) - len(game)}")
    unc = [r for r in game if not r["cited"]]
    por = [r for r in game if r["ported"]]
    cmp_ = [r for r in por if r["differential"]]
    lib = [r for r in game if r["ignored"] == "library"]
    L.append(f"  never cited (list a): {len(unc)} images, {sum(r['hits'] for r in unc) / max(game_hits, 1):.1%} of game hits")
    L.append(f"  ignore-listed library code: {len(lib)} images, {sum(r['hits'] for r in lib) / max(game_hits, 1):.1%} of game hits")
    L.append(f"  ported: {len(por)} images, {sum(r['hits'] for r in por) / max(game_hits, 1):.1%} of game hits; "
             f"ported and compared by a differential: {len(cmp_)}, "
             f"{sum(r['hits'] for r in cmp_) / max(game_hits, 1):.1%} of game hits "
             f"({sum(r['hits'] for r in cmp_) / max(total, 1):.1%} of all hits)")
    withb = [r for r in cmp_ if r["play_dirs"]]
    if withb:
        pdirs = sum(r["play_dirs"] for r in withb)
        only = sum(r["play_only"] for r in withb)
        L.append(f"  branch directions play takes in ported+compared routines: {pdirs}, of which no differential "
                 f"takes {only} ({only / pdirs:.1%})")
    sect = [r.get("sectors", -1) for r in runs if r.get("sectors", -1) >= 0]
    if sect:
        L.append(f"  CD-ROM stand-in: {sum(sect)} sectors read over {sum(1 for x in sect if x)} run(s)")
    arm_rows = unc_arms = None
    if arms is not None:
        arm_rows, unc_arms = arm_report(L, rows, arms, docs, ports, ignore, code or {}, ranges or [], top)

    def table(title, rs, key, extra):
        L.append("")
        L.append(f"## {title}")
        L.append("")
        L.append("| entry | image | where | hits | states | phases | flags | " + extra[0] + " |")
        L.append("|---|---|---|---:|---:|---|---|---|")
        for r in sorted(rs, key=key)[:top]:
            L.append(f"| `{r['entry']}` | `{r['image'][:8]}` | {r['where']} | {r['hits']} | {r['states']} | "
                     f"{r['phases']} | `{flags(r)}` | {extra[1](r)} |")

    def callers_of(r):
        if not callers:
            return ""
        c = callers.get(r["entry"], [])
        return ", ".join(f"`{site}` ({n} in {st})" for site, n, st in c[:3])

    L.append("")
    L.append("flags: d documented, c mentioned in code/scripts, P PORT tag, X differential, D dumped, I ignore row")
    table("(a) executed, never cited - by hits", unc, lambda r: -r["hits"],
          ("dumped", lambda r: "yes" if r["dumped"] else "no"))
    table("(a) executed, never cited - by distinct states", unc, lambda r: (-r["states"], -r["hits"]),
          ("dumped", lambda r: "yes" if r["dumped"] else "no"))
    # Executed game code with no port: the ignore rows play reaches. A row
    # that says no routine begins at the address is contradicted by a
    # `jal` / `jalr` landing there.
    unported = [r for r in game if not r["ported"] and r["ignored"] != "library"]
    table("(a2) executed, not ported, not library - by hits", unported, lambda r: -r["hits"],
          ("ignore row", lambda r: f"{r['ignored'] or '-'} `{ignore.get(r['entry'], ('-',))[0]}`"
           + (" CONTRADICTED: a call lands here" if ignore.get(r["entry"], ("",))[0] in CONTRADICTED else "")))

    if unc_arms is not None:
        L.append("")
        L.append("## (a3) dispatch arms executed, never cited, outside ported and library code - by hits")
        L.append("")
        L.append("A `jr` through a register landing on an address no call enters: a jump-table arm (a field-VM op, "
                 "a state-machine case). Cited means the address, or a range holding it, appears in a doc, code "
                 "or script. An arm of a ported dispatcher is the port's (branch coverage measures it), an arm of "
                 "ignore-listed library code is the library's; this list is the rest. `home` is the dispatcher's: "
                 "`ignored` (a scope or address row), `cited` (documented, unported), `none`.")
        L.append("")
        L.append("| arm | where | dispatcher | home | jr site | hits | states | phases |")
        L.append("|---|---|---|---|---|---:|---:|---|")
        for a in sorted(unc_arms, key=lambda a: -a["hits"])[:top]:
            L.append(f"| `{a['target']}` | {a['where']} | `{a['dispatcher']}` | {a['home']} | `{a['site']}` | "
                     f"{a['hits']} | {a['states']} | {a['phases']} |")
        L.append("")
        L.append("## (a4) arms of ported dispatchers that play runs and no differential enters - by hits")
        L.append("")
        L.append("The arm's span (to the next arm the same `jr` reaches) holds conditional branches the walk "
                 "found, and no test takes any of them: the dispatcher's port covers the arm, no comparison does.")
        L.append("")
        L.append("| arm | where | dispatcher | jr site | cited | hits | states | phases |")
        L.append("|---|---|---|---|---|---:|---:|---|")
        a4 = [a for a in arm_rows if a["home"] == "ported" and a["tested"] == "no"]
        for a in sorted(a4, key=lambda a: -a["hits"])[:top]:
            L.append(f"| `{a['target']}` | {a['where']} | `{a['dispatcher']}` | `{a['site']}` | {a['cite'] or '-'} | "
                     f"{a['hits']} | {a['states']} | {a['phases']} |")
        per = defaultdict(lambda: [0, 0, 0])
        for a in arm_rows:
            k = (a["dispatcher"], a["where"], a["site"])
            per[k][0] += 1
            per[k][1] += 0 if a["cite"] else 1
            per[k][2] += a["hits"]
        L.append("")
        L.append("### dispatch sites by arms executed")
        L.append("")
        L.append("| dispatcher | home | where | jr site | arms run | uncited | hits |")
        L.append("|---|---|---|---|---:|---:|---:|")
        home = {a["dispatcher"]: a["home"] for a in arm_rows}
        for (dsp, w, site), (n, u, h) in sorted(per.items(), key=lambda kv: (-kv[1][1], -kv[1][0]))[:top]:
            L.append(f"| `{dsp}` | {home.get(dsp, '?')} | {w} | `{site}` | {n} | {u} | {h} |")

    def bext(r):
        if not r["differential"]:
            return "no differential"
        if r["tested"] == "none":
            return f"no recorded image; play takes {r['play_dirs']} direction(s)"
        if r["tested"] == "other":
            return f"differential runs another image; play takes {r['play_dirs']}"
        return f"play {r['play_dirs']} / tests {r['test_dirs']} of {2 * (r['branches'] or 0)}; play-only {r['play_only']}"

    work = [r for r in por if (not r["differential"]) or (r["play_only"] or 0) > 0 or r["tested"] != "same"]
    table("(b) executed and ported, driven narrowly - by hits", work, lambda r: -r["hits"],
          ("play vs differential", bext))
    table("(b) executed and ported, driven narrowly - by distinct states", work,
          lambda r: (-r["states"], -r["hits"]), ("play vs differential", bext))
    if detail:
        L.append("")
        L.append("### (b) play-only branch directions, top routines by hits")
        L.append("")
        for r in sorted([r for r in work if r["differential"] and r["play_only"]], key=lambda r: -r["hits"])[:50]:
            d = detail.get((r["entry"], r["image"]), [])
            ds = ", ".join(f"{pc}{'T' if m & 1 else ''}{'F' if m & 2 else ''}" for pc, m in d[:12])
            L.append(f"- `{r['entry']}` ({r['hits']} hits, {r['states']} states): {ds}{' ...' if len(d) > 12 else ''}"
                     + (f"; pointer callers {callers_of(r)}" if callers_of(r) else ""))

    # (c): ported, or dumped and documented, never executed. Addresses an
    # ignore row says are no routine entry are left out.
    prot_label = {}
    if OVERLAYS.exists():
        for o in tomllib.loads(OVERLAYS.read_text()).get("overlays", []):
            prot_label.setdefault(o["prot_index"], o["label"])
    pop = {a for a in set(ports) | (set(docs) & set(dumped))
           if not (a in ignore and ignore_kind(ignore[a][0]) == "address")}
    never = sorted(a for a in pop if a not in addrs)
    ran = Counter(r["where"].split(":")[0] for r in rows if ":" in r["where"])
    ran_crate = Counter()
    for r in rows:
        for c in ports.get(r["entry"], ()):
            ran_crate[c] += 1
    groups = defaultdict(list)
    for a in never:
        groups[class_of(a, ports, docs, dumped, prot_label)].append(a)
    # A class named after a capture dump (`overlay_<capture>_<addr>`) is not
    # an image label the census names, so whether "its image ran" is asked
    # of the images that hold its addresses: any extracted overlay whose
    # window covers one of them and which ran.
    windows = [(label, base, base + len(img)) for label, _, base, img in overlay_index()]

    def image_at_ran(xs) -> bool:
        return any(lo <= int(a, 16) < hi and ran.get(label, 0)
                   for a in xs for label, lo, hi in windows)
    L.append("")
    L.append("## (c) ported, or dumped and documented, never executed in the corpus")
    L.append("")
    L.append(f"{len(never)} of {len(pop)} addresses never ran ({sum(1 for a in never if a in ports)} of "
             f"{sum(1 for a in pop if a in ports)} ported).")
    L.append("")
    L.append("| class | never ran | ported | library rows | class ran in corpus | reading |")
    L.append("|---|---:|---:|---:|---|---|")
    for g, xs in sorted(groups.items(), key=lambda kv: (-sum(1 for a in kv[1] if a in ports), -len(kv[1]))):
        np_ = sum(1 for a in xs if a in ports)
        ni = sum(1 for a in xs if a in ignore and ignore_kind(ignore[a][0]) == "library")
        if g.startswith("crate "):
            seen = ran_crate.get(g[6:], 0)
        elif g.startswith(("doc ", "scus")):
            seen = 1
        elif g in prot_label.values() or not windows:
            seen = ran.get(g, 0)
        else:
            seen = image_at_ran(xs)
            reading = ("capture label: an image at its addresses ran" if seen
                       else "capture label: no image at its addresses ran")
        if g in prot_label.values() or g.startswith(("crate ", "doc ", "scus")) or not windows:
            reading = "rare path or dead: its image ran" if seen else "corpus hole: its image never ran"
        L.append(f"| {g} | {len(xs)} | {np_} | {ni} | {'yes' if seen else 'no'} | {reading} |")
        if len(L) > 2000:
            break
    text = "\n".join(L) + "\n"
    if out_md:
        out_md.write_text(text)
    return text


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--record", action="store_true", help="run the census over the corpus (needs disc + states)")
    ap.add_argument("--data", default=str(DATA), help="raw table directory (gitignored)")
    ap.add_argument("--vsyncs", type=int, default=300)
    ap.add_argument("--pad", default="auto", help="auto (by phase) / none / field / battle / menu / advance")
    ap.add_argument("--limit", type=int, default=0, help="--record: the first N states only")
    ap.add_argument("--phase", default="", help="--record: only these phases (comma separated)")
    ap.add_argument("--jobs", type=int, default=4, help="--record: census processes at once")
    ap.add_argument("--fresh", action="store_true", help="--record: discard the tables already recorded")
    ap.add_argument("--no-build", action="store_true", help="--record: use the built binary as it stands")
    ap.add_argument("--no-cd", action="store_true",
                    help="--record: no CD-ROM drive (a load stalls the run, as before the drive)")
    ap.add_argument("--include-poked", action="store_true", help="--record: also states with `ram_poked` rows")
    ap.add_argument("--write-summary", action="store_true", help="fold the raw tables into the committed summary")
    ap.add_argument("--test-branches", default=str(TEST_BRANCHES), help="branch-coverage.py --record's table")
    ap.add_argument("--top", type=int, default=40)
    ap.add_argument("--worklist", type=Path, help="write the lists as markdown here")
    ap.add_argument("--addr", help="one routine's rows")
    ap.add_argument("--merge", nargs=3, type=Path, metavar=("OUT", "BASE", "OVER"),
                    help="write OUT's tables from BASE's, every state OVER ran taken from OVER")
    args = ap.parse_args()
    if args.record:
        return record(args)
    if args.merge:
        return merge(*args.merge)
    data = Path(args.data)
    detail = None
    if args.write_summary or args.worklist or args.addr:
        cpath = data / "census.tsv"
        if args.write_summary and not cpath.exists():
            print(f"execution-census: no raw table at {cpath}; run --record first")
            return 2
    if args.write_summary:
        runs, hits, jumps, ptr = read_census(data / "census.tsv")
        phase_of = {r["label"]: r["phase"] for r in runs}
        where = identify(hits.keys(), overlay_index(), scus_image())
        br, detail = branch_join(load_bc(), data / "play-branches.tsv", Path(args.test_branches))
        write_summary(runs, hits, phase_of, where, br)
        write_jump_summaries(jumps, ptr, phase_of, hits)
        print(f"wrote {SUMMARY.relative_to(REPO)} ({len(hits)} images), {RUNS.relative_to(REPO)} ({len(runs)} runs), "
              f"{ARMS.relative_to(REPO)} and {CALLERS.relative_to(REPO)}")
    if not SUMMARY.exists():
        print(f"execution-census: no summary at {SUMMARY}; run --record and --write-summary")
        return 2
    rows, runs = read_summary()
    if args.addr:
        a = args.addr.lower().removeprefix("0x").removeprefix("fun_")
        for r in rows:
            if r["entry"] == a:
                print(r)
        if (data / "census.tsv").exists():
            _, hits, _, _ = read_census(data / "census.tsv")
            for k, by in hits.items():
                if k[0] == a:
                    print(k, dict(by.most_common(10)))
        if detail is None and (data / "play-branches.tsv").exists():
            _, detail = branch_join(load_bc(), data / "play-branches.tsv", Path(args.test_branches))
        for k, d in (detail or {}).items():
            if k[0] == a:
                print("play-only directions:", ", ".join(f"{pc}{'T' if m & 1 else ''}{'F' if m & 2 else ''}"
                                                          for pc, m in d))
        return 0
    if args.worklist and detail is None and (data / "play-branches.tsv").exists():
        _, detail = branch_join(load_bc(), data / "play-branches.tsv", Path(args.test_branches))
    docs, ports, diff, ignore, dumped = classify(rows)
    arms, callers = read_jump_summaries()
    code = collect_code_mentions()
    ranges = collect_cited_ranges() if arms else []
    text = report(rows, runs, docs, ports, diff, ignore, dumped, args.top, args.worklist, detail, callers,
                  arms if ARMS.exists() else None, code, ranges)
    if args.worklist:
        print(f"wrote {args.worklist}")
        print("\n".join(text.splitlines()[:12]))
    else:
        print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())

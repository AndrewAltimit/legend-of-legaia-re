#!/usr/bin/env python3
"""Which field situations a scored recording shows, and which none does.

Every instruction of every scene's scripts (`asset field-op-census --sites`) is joined with the record cursors
(`+0x9E`) that the recordings under captures/film-retail/ log for each placement and event on every vsync. An
instruction counts as run when it lies on the shortest way through the record from one logged cursor to the next: a
pass runs many instructions and only its last cursor is logged. Where a record rests (the cursor it starts with, and
one that follows its `21` yield) is not run by standing there.

    python3 scripts/ci/field-situations.py                  # the situations of film-sets/situations.toml
    python3 scripts/ci/field-situations.py --ops            # ... and every op, by the scenes that use and show it
    python3 scripts/ci/field-situations.py --without field-situations   # as if a set were not there
    python3 scripts/ci/field-situations.py --records SCENE  # one scene's records, run or not
    python3 scripts/ci/field-situations.py --selftest

The site table holds game text and goes to target/. See docs/tooling/capture-coverage.md, "Field situations".
"""

import argparse
import csv
import re
import subprocess
import sys
import tomllib
from collections import defaultdict, deque
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
FILMS = REPO / "captures/film-retail"
SITUATIONS = REPO / "scripts/ci/film-sets/situations.toml"
SITES = REPO / "target/field-sites.csv"
# The recordings a committed baseline scores. Any other directory there is a probe's leftover.
SCORED = ("motion", "uncompared", "cutscene", "cutscene-story", "_w69-field-sound", "door-sound", "field-cost",
          "npc-talks", "npc-idle", "field-situations")
# A pass that runs more instructions than this between two logged cursors is not followed.
REACH = 400
# One line per change of a placement's cursor: `vsync flat cursor`.
AWK = ('FNR==1{for(i=1;i<=NF;i++)if($i=="record")c=i; next} '
       '!($2 in p)||p[$2]!=$c{print $1,$2,$c; p[$2]=$c}')


def sites(path):
    """{scene: {flat: {pc: (op, [next pcs], text, partition)}}}, off each scene's bundle MAN or, for the scenes that
    have none, its stream's."""
    with open(path) as f:
        rows = [r for r in csv.DictReader(f) if r["carrier"] in ("bundle", "stream")]
    owner = {}
    for r in sorted(rows, key=lambda r: r["carrier"]):
        owner.setdefault(r["scene"], (r["entry"], r["carrier"]))
    out = defaultdict(dict)
    for r in rows:
        if owner[r["scene"]] != (r["entry"], r["carrier"]):
            continue
        pc = int(r["pc"])
        jumps = [int(t) for t in r["targets"].split(";") if t]
        # An unconditional jump has no next instruction.
        ahead = jumps if r["op"] == "26" else [pc + int(r["size"]), *jumps]
        out[r["scene"]].setdefault(int(r["flat"]), {})[pc] = (r["op"], ahead, r["text"], int(r["partition"]))
    return out


def path_between(record, a, b):
    """The instructions from cursor `a` to cursor `b` by the shortest way, `b` included; just `b` when none is."""
    came, todo = {a: None}, deque([a])
    while todo and len(came) < REACH:
        at = todo.popleft()
        for n in record[at][1] if at in record else ():
            if n in came:
                continue
            came[n] = at
            if n == b:
                way = [n]
                while came[way[-1]] is not None:
                    way.append(came[way[-1]])
                return way
            todo.append(n)
    return [b]


def recordings(without=()):
    for top in SCORED:
        if top in without:
            continue
        for p in sorted((FILMS / top).glob("*/walk_film_actors.csv")):
            yield p.parent.name, p, None
        if top == "npc-talks":
            for p in sorted((FILMS / top).glob("*/*.a.csv")):
                yield f"{p.parent.name}:{p.name[:-6]}", p, p.parent.name


def state_scenes():
    with open(REPO / "scripts/scenarios.toml", "rb") as f:
        return {s["label"]: s.get("expected_active_scene") for s in tomllib.load(f)["scenarios"]}


def scenes_by_vsync(path):
    """[(vsync, scene)] at each change, off the walk film beside an actor log."""
    out = []
    film = path.with_name(path.name.replace(".a.csv", ".p.csv") if path.name.endswith(".a.csv") else "walk_film.csv")
    if film.exists():
        with open(film) as f:
            for r in csv.DictReader(f):
                if "scene" not in r:
                    break
                # Mode 2 loads the next scene under its name already; its placements come with mode 3.
                if r["mode"] == "3" and (not out or out[-1][1] != r["scene"]):
                    out.append((int(r["vsync"]), r["scene"]))
    return out


def run_by(table, without=()):
    """{(scene, flat, pc): {recording names}} over every scored recording."""
    fallback = state_scenes()

    def one(item):
        name, path, state = item
        text = subprocess.run(["awk", "-F,", AWK, str(path)], capture_output=True, text=True, check=True).stdout
        spans = scenes_by_vsync(path)
        if not spans:
            scene = fallback.get(state or name) or name.split("_")[0]
            spans = [(0, scene)]
        seen, last, at = set(), {}, 0
        for line in text.splitlines():
            v, flat, pc = (int(x) for x in line.split())
            while at + 1 < len(spans) and spans[at + 1][0] <= v:
                at, last = at + 1, {}
            scene = spans[at][1]
            record = table.get(scene, {}).get(flat)
            if record:
                way = path_between(record, last[flat], pc) if flat in last else []
                if len(way) > 1 and record[way[1]][0] == "21":
                    way = way[1:]
                seen.update((scene, flat, p) for p in way if p in record)
                last[flat] = pc
        return name, seen

    out = defaultdict(set)
    with ThreadPoolExecutor(6) as pool:
        for name, seen in pool.map(one, recordings(without)):
            for key in seen:
                out[key].add(name)
    return out


def build_sites(path):
    if path.exists():
        return
    exe = REPO / "target/release-test/asset"
    subprocess.run([str(exe), "field-op-census", str(REPO / "extracted/PROT"), "--cdname",
                    str(REPO / "extracted/CDNAME.TXT"), "--sites", str(path)], check=True, stdout=subprocess.DEVNULL)


def op_table(table, run):
    """(op, sites, scenes, sites run, scenes run) per op."""
    n, sc, rn, rs = defaultdict(int), defaultdict(set), defaultdict(int), defaultdict(set)
    for scene, records in table.items():
        for flat, record in records.items():
            for pc, (op, *_) in record.items():
                n[op] += 1
                sc[op].add(scene)
                if (scene, flat, pc) in run:
                    rn[op] += 1
                    rs[op].add(scene)
    return sorted(((op, n[op], len(sc[op]), rn[op], len(rs[op])) for op in n), key=lambda r: (r[3] > 0, -r[2], r[0]))


def shows(sel, table, run, names=frozenset()):
    """The recordings one selector finds: those that ran `scene:flat`, `scene:flat@pc` or `op:HEX[@scene]`, and the one
    `film:NAME` names (a screen a talk opens from the cursor it rests on leaves no trace in the log)."""
    if sel.startswith("film:"):
        return {sel[5:]} & names
    if sel.startswith("op:"):
        want, _, only = sel[3:].partition("@")
        return {n for (scene, flat, pc), names in run.items()
                if table[scene][flat][pc][0].startswith(want) and (not only or scene == only) for n in names}
    scene, rest = sel.split(":")
    flat, _, pc = rest.partition("@")
    return {n for (s, f, p), names in run.items() if s == scene and f == int(flat)
            and (not pc or p == int(pc)) for n in names}


def selftest():
    record = {0: ("70", [4, 9], "", 1), 4: ("26", [12], "", 1), 9: ("39", [11], "", 1), 11: ("21", [12], "", 1),
              12: ("21", [13], "", 1)}
    assert path_between(record, 0, 12) == [12, 4, 0]
    assert path_between(record, 9, 11) == [11, 9]
    assert path_between(record, 12, 0) == [0]
    table, run = {"s": {3: record}}, {("s", 3, 9): {"film"}}
    assert shows("op:39", table, run) == shows("s:3", table, run) == shows("s:3@9", table, run) == {"film"}
    assert not shows("s:3@4", table, run)
    assert shows("film:a", table, run, {"a"}) == {"a"} and not shows("film:b", table, run, {"a"})
    assert op_table(table, run)[-1][0] == "39"
    print("field-situations selftest: ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--sites", type=Path, default=SITES, help="the site table; built when it is missing")
    ap.add_argument("--ops", action="store_true")
    ap.add_argument("--records", default="")
    ap.add_argument("--without", default="", help="recording folders to leave out, comma separated")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if not FILMS.exists() or not (REPO / "extracted/PROT").exists():
        print("[skip] field-situations: no recordings or no extracted disc on this machine")
        return 0
    build_sites(a.sites)
    table = sites(a.sites)
    without = tuple(a.without.split(","))
    run = run_by(table, without)
    if a.records:
        for flat, record in sorted(table[a.records].items()):
            hit = [pc for pc in record if (a.records, flat, pc) in run]
            films = sorted({n for pc in hit for n in run[a.records, flat, pc]})
            text = " / ".join(t.strip() for op, _, t, _ in record.values() if op in ("1F", "3F"))
            part = next(iter(record.values()))[3]
            print(f"{flat:>4} p{part} {len(hit):>4}/{len(record):<4} {','.join(films[:3])[:60]:<60} {text[:200]}")
        return 0
    if a.ops:
        print(f"{'op':<6} {'sites':>7} {'scenes':>6} {'run':>6} {'in':>5}")
        for op, n, sc, rn, rs in op_table(table, run):
            print(f"{op:<6} {n:>7} {sc:>6} {rn:>6} {rs:>5}")
    if not SITUATIONS.exists():
        return 0
    rows = tomllib.loads(SITUATIONS.read_text())["situation"]
    names = {d.name for top in SCORED if top not in without for d in (FILMS / top).glob("*/")}
    open_rows = 0
    for r in rows:
        films = set().union(*(shows(s, table, run, names) for s in r["shown_by"]))
        open_rows += not films
        print(f"{'film' if films else 'none':<5} {r['name']:<34} {len(films):>4}  {' '.join(sorted(films)[:3])}")
    print(f"[field-situations] {len(rows)} situations, {open_rows} in no scored recording")
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""battle-prim-diff.py - compare a battle frame's primitives with retail's
ordering-table packets, primitive by primitive.

    scripts/ci/battle-prim-diff.py STATE ENGINE.jsonl [--record 0|1|auto]
        [--radius PX] [--offset DX,DY] [--clut 0x770D,...] [--list]

STATE is a PCSX-Redux `.sstate`, a mednafen `.mc0..9` or a raw main-RAM image
(`0x80000000..0x80200000`). ENGINE.jsonl is what `play-window` writes under
`LEGAIA_DIAG_BATTLE_PRIMS=<path>` (`legaia_engine_system::prim_census`): a
`{"tick": N}` line, then one line per primitive the frame links, mesh draws
(`src` `tex` / `color`, `class` `stage` / `scene` / `fx`) and screen
primitives (`src` `screen`), each with its packet kind, CLUT, tpage, screen
corners, colour and table entry.

The retail side walks one of the two double-buffer records at `0x8007BF30`
(the walk `scripts/mednafen/ot-raster.py` rasterises), far bucket first, and
reads every polygon packet's kind, CLUT, tpage, corners, first colour and
bucket. `--record auto` (the default) scores both records and reports the one
more of whose packets the engine matches, since which of the two the display
shows depends on the frame the state was saved in.

Packets are grouped into families, `(CLUT, tpage & 0x1FF)` for a textured one
(`tpage & 0x19F` when it is opaque, whose blend bits draw nothing)
and `(kind, ABR)` for an untextured one, and paired inside a family by nearest
corners (greedy, centroids within `--radius`; kind and colour break ties). The frame's global offset is the median
of the pairs' centroid offsets (the engine stage is `320 x 240`, retail's draw
area `320 x 224`; `--offset` pins it). Per family the report gives the counts,
how many pair, the pairs' median offset from the global one and their median
bucket difference, and the packets one side has and the other does not
(missing: retail only; extra: engine only), with their centroids, bucket and
kind. A pair whose offset strays past `--moved` pixels from the global one is
listed as moved.

Nothing here is game data: the report prints numbers only.
"""

from __future__ import annotations

import argparse
import json
import shutil
import statistics
import struct
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
KSEG0 = 0x8000_0000
DOUBLE_BUFFER = 0x8007_BF30
DOUBLE_BUFFER_STRIDE = 0x74
DOUBLE_BUFFER_OT = 0x70
OT_BUCKETS = 4096


def tool(name: str) -> str:
    for prof in ("release", "release-test"):
        p = REPO / "target" / prof / name
        if p.is_file():
            return str(p)
    found = shutil.which(name)
    if not found:
        raise SystemExit(f"{name} not found: cargo build --release -p psx-mednafen -p psx-pcsx-redux")
    return found


def load_ram(path: Path) -> bytes:
    if path.suffix == ".bin" and path.stat().st_size == 0x20_0000:
        return path.read_bytes()
    with tempfile.TemporaryDirectory() as td:
        out = Path(td) / "ram.bin"
        if ".sstate" in path.name:
            cmd = [tool("pcsxr-state"), "extract", str(path)]
        else:
            cmd = [tool("mednafen-state"), "extract", str(path)]
        cmd += ["--start", "0x80000000", "--end", "0x80200000", "--out", str(out)]
        subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL)
        return out.read_bytes()


def s11(v: int) -> int:
    return ((v & 0x7FF) ^ 0x400) - 0x400


def retail_packets(ram: bytes, record: int) -> list[dict]:
    """Every polygon packet the record's table links, in chain order."""

    def u32(a: int) -> int:
        return struct.unpack_from("<I", ram, (a - KSEG0) & 0x1F_FFFF)[0]

    base = DOUBLE_BUFFER + record * DOUBLE_BUFFER_STRIDE
    ot = u32(base + DOUBLE_BUFFER_OT)
    a = ot + (OT_BUCKETS - 1) * 4
    bucket = OT_BUCKETS - 1
    out: list[dict] = []
    for _ in range(200_000):
        if ot <= a < ot + OT_BUCKETS * 4:
            bucket = (a - ot) // 4
        tag = u32(a)
        p, end = a + 4, a + 4 + (tag >> 24) * 4
        while p < end:
            c = u32(p)
            cmd = c >> 24
            if 0x20 <= cmd < 0x40:
                gour, quad, tex, semi = bool(cmd & 0x10), bool(cmd & 8), bool(cmd & 4), bool(cmd & 2)
                q, vs, clut, tpage = p + 4, [], 0, 0
                for k in range(4 if quad else 3):
                    if gour and k > 0:
                        q += 4
                    w = u32(q)
                    vs.append((s11(w & 0xFFFF), s11(w >> 16)))
                    q += 4
                    if tex:
                        t = u32(q)
                        q += 4
                        if k == 0:
                            clut = t >> 16
                        elif k == 1:
                            tpage = t >> 16
                kind = ("G" if gour else "F") + ("T" if tex else "") + ("4" if quad else "3") + ("s" if semi else "")
                out.append({
                    "kind": kind, "tex": tex, "clut": clut,
                    "tpage": tpage & 0x1FF if tex else 0, "semi": semi,
                    "color": [c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF],
                    "ot": bucket, "xy": vs, "cmd": cmd,
                })
                p = q
            elif 0x40 <= cmd < 0x60:
                if cmd & 8:
                    q = p + 4
                    while q < end and (u32(q) & 0xF000_F000) != 0x5000_5000:
                        q += 4
                    p = q + 4
                else:
                    p += 4 * (4 if cmd & 0x10 else 3)
            elif 0x60 <= cmd < 0x80:
                size = (cmd >> 3) & 3
                p += 8 + (4 if cmd & 4 else 0) + (4 if size == 0 else 0)
            elif cmd == 0x02:
                p += 12
            else:
                p += 4
        if (tag & 0xFF_FFFF) == 0xFF_FFFF:
            break
        a = (tag & 0xFF_FFFF) | KSEG0
    return out


def engine_packets(path: Path) -> tuple[int | None, list[dict]]:
    tick, out = None, []
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        row = json.loads(line)
        if "tick" in row and "xy" not in row:
            tick = row["tick"]
            continue
        row["tex"] = "T" in row["kind"]
        if not row["tex"]:
            row["clut"] = 0
        out.append(row)
    return tick, out


def family(p: dict) -> tuple:
    if p["tex"]:
        # The tpage's blend bits (5..6) only act on a semi-transparent packet:
        # an opaque one is grouped without them, so a body the census lists
        # under its TMD's ABR pairs with retail's packet of another ABR.
        mask = 0x1FF if p.get("semi") else 0x19F
        return ("tex", p["clut"], p["tpage"] & mask)
    abr = (p["tpage"] >> 5) & 3 if p.get("semi") else -1
    return ("flat", p["kind"].rstrip("s").replace("3", "").replace("4", ""), abr)


def centroid(p: dict) -> tuple[float, float]:
    xs = [v[0] for v in p["xy"]]
    ys = [v[1] for v in p["xy"]]
    return sum(xs) / len(xs), sum(ys) / len(ys)


def on_stage(p: dict, w: float = 320, h: float = 240) -> bool:
    return any(-8 <= x < w + 8 and -8 <= y < h + 8 for x, y in p["xy"])


def corner_distance(r: dict, e: dict, off) -> float:
    """Mean distance from each corner to the other packet's nearest, both ways."""
    rv = r["xy"]
    ev = [(x - off[0], y - off[1]) for x, y in e["xy"]]
    one = lambda a, b: sum(min(((p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2) ** 0.5 for q in b) for p in a) / len(a)
    return (one(rv, ev) + one(ev, rv)) / 2


def pair(ret: list[dict], eng: list[dict], off: tuple[float, float], radius: float):
    """Greedy nearest-centroid pairs inside each family."""
    by_r, by_e = defaultdict(list), defaultdict(list)
    for i, p in enumerate(ret):
        by_r[family(p)].append(i)
    for i, p in enumerate(eng):
        by_e[family(p)].append(i)
    pairs: dict[tuple, list] = {}
    for fam in set(by_r) | set(by_e):
        rs, es = by_r.get(fam, []), by_e.get(fam, [])
        rc = {i: centroid(ret[i]) for i in rs}
        ec = {j: centroid(eng[j]) for j in es}
        cands = []
        for i in rs:
            for j in es:
                dx = ec[j][0] - off[0] - rc[i][0]
                dy = ec[j][1] - off[1] - rc[i][1]
                if (dx * dx + dy * dy) ** 0.5 > radius:
                    continue
                # Corners first (a ring of quads shares its centroids), then
                # kind and colour to break ties.
                d = corner_distance(ret[i], eng[j], off)
                d += 0 if ret[i]["kind"] == eng[j]["kind"] else 4
                d += abs(ret[i]["color"][0] - eng[j]["color"][0]) / 16
                cands.append((d, i, j))
        cands.sort()
        ur, ue, got = set(rs), set(es), []
        for _, i, j in cands:
            if i in ur and j in ue:
                ur.discard(i)
                ue.discard(j)
                got.append((i, j))
        pairs[fam] = (got, sorted(ur), sorted(ue))
    return pairs


def fam_name(f: tuple) -> str:
    if f[0] == "tex":
        return f"clut {f[1]:#06x} tpage {f[2]:#05x}"
    return f"untex {f[1]} abr {f[2]}"


def report(ret, eng, args, record) -> int:
    ret = [p for p in ret if on_stage(p, 320, 224)]
    eng = [p for p in eng if on_stage(p)]
    if args.clut:
        want = {int(v, 16) for v in args.clut.split(",")}
        ret = [p for p in ret if p["clut"] in want]
        eng = [p for p in eng if p["clut"] in want]
    if args.offset:
        off = tuple(float(v) for v in args.offset.split(","))
    else:
        # A first pass at no offset, then the median of its pairs.
        first = pair(ret, eng, (0.0, 0.0), args.radius)
        dxs, dys = [], []
        for got, _, _ in first.values():
            for i, j in got:
                (rx, ry), (ex, ey) = centroid(ret[i]), centroid(eng[j])
                dxs.append(ex - rx)
                dys.append(ey - ry)
        off = (statistics.median(dxs), statistics.median(dys)) if dxs else (0.0, 0.0)
    pairs = pair(ret, eng, off, args.radius)
    n_pair = sum(len(g) for g, _, _ in pairs.values())
    print(f"record {record}: retail {len(ret)} packets, engine {len(eng)}, paired {n_pair}; "
          f"global offset engine-retail ({off[0]:+.1f}, {off[1]:+.1f})")
    rows = []
    for fam, (got, miss, extra) in pairs.items():
        nr = len(got) + len(miss)
        ne = len(got) + len(extra)
        dx = [centroid(eng[j])[0] - off[0] - centroid(ret[i])[0] for i, j in got]
        dy = [centroid(eng[j])[1] - off[1] - centroid(ret[i])[1] for i, j in got]
        dot = [eng[j]["ot"] - ret[i]["ot"] for i, j in got]
        moved = [(i, j) for (i, j), x, y in zip(got, dx, dy) if (x * x + y * y) ** 0.5 > args.moved]
        rows.append((fam, nr, ne, got, miss, extra, dx, dy, dot, moved))
    rows.sort(key=lambda r: -(len(r[4]) + len(r[5]) + len(r[9])))
    print(f"{'family':28} {'ret':>5} {'eng':>5} {'pair':>5} {'miss':>5} {'extra':>5} {'moved':>5}"
          f"  {'med dx':>7} {'med dy':>7} {'med dOT':>7}  classes")
    for fam, nr, ne, got, miss, extra, dx, dy, dot, moved in rows:
        if not args.all and not (miss or extra or moved):
            continue
        med = lambda v: f"{statistics.median(v):+7.1f}" if v else f"{'-':>7}"
        classes = sorted({eng[j]["class"] for j in list(extra) + [j for _, j in got]})
        print(f"{fam_name(fam):28} {nr:5} {ne:5} {len(got):5} {len(miss):5} {len(extra):5} {len(moved):5}"
              f"  {med(dx)} {med(dy)} {med(dot)}  {','.join(classes)}")
        if args.list:
            for i in miss[: args.top]:
                c = centroid(ret[i])
                print(f"    missing  {ret[i]['kind']:5} ot {ret[i]['ot']:4}  at ({c[0]:6.1f},{c[1]:6.1f})  col {ret[i]['color']}")
            for j in extra[: args.top]:
                c = centroid(eng[j])
                print(f"    extra    {eng[j]['kind']:5} ot {eng[j]['ot']:4}  at ({c[0]-off[0]:6.1f},{c[1]-off[1]:6.1f})"
                      f"  col {eng[j]['color']}  {eng[j]['src']}/{eng[j]['class']} draw {eng[j]['draw']} prim {eng[j]['prim']}")
            for i, j in moved[: args.top]:
                rc, ec = centroid(ret[i]), centroid(eng[j])
                print(f"    moved    {ret[i]['kind']:5} ot {ret[i]['ot']:4}->{eng[j]['ot']:4}  "
                      f"({rc[0]:6.1f},{rc[1]:6.1f}) -> ({ec[0]-off[0]:6.1f},{ec[1]-off[1]:6.1f})"
                      f"  {eng[j]['src']}/{eng[j]['class']} draw {eng[j]['draw']} prim {eng[j]['prim']}")
    return n_pair


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("state", type=Path)
    ap.add_argument("engine", type=Path)
    ap.add_argument("--record", default="auto", choices=("0", "1", "auto"))
    ap.add_argument("--radius", type=float, default=48.0, help="pairing radius in pixels")
    ap.add_argument("--moved", type=float, default=3.0, help="a pair further than this from the global offset is moved")
    ap.add_argument("--offset", help="DX,DY engine minus retail; default: measured")
    ap.add_argument("--clut", help="only these CLUT words (hex, comma separated)")
    ap.add_argument("--all", action="store_true", help="print families that agree too")
    ap.add_argument("--list", action="store_true", help="list each family's missing / extra / moved packets")
    ap.add_argument("--top", type=int, default=12, help="packets listed per family and class")
    args = ap.parse_args()

    ram = load_ram(args.state)
    tick, eng = engine_packets(args.engine)
    if tick is not None:
        print(f"engine frame at tick {tick}")
    records = [0, 1] if args.record == "auto" else [int(args.record)]
    if len(records) > 1:
        import contextlib
        import io

        scores = {}
        for rec in records:
            with contextlib.redirect_stdout(io.StringIO()):
                scores[rec] = report(retail_packets(ram, rec), eng, args, rec)
        best = max(records, key=lambda r: scores[r])
        print("paired per record: " + ", ".join(f"{r}: {scores[r]}" for r in records))
        records = [best]
    report(retail_packets(ram, records[0]), eng, args, records[0])
    return 0


if __name__ == "__main__":
    sys.exit(main())

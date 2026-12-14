#!/usr/bin/env python3
"""Pair a retail table's packets with the engine's primitive census of the same frame.

    ot-census-diff.py OT.pk CENSUS.txt [--all] [-v]

OT.pk is `ot-soft`'s packet list, CENSUS.txt one tick of `LEGAIA_DIAG_BATTLE_PRIMS`.
A textured packet pairs with the unpaired census row of its page, CLUT and corner
count whose corners lie nearest, within three pixels. By default only the
semi-transparent Gouraud packets are paired; `--all` pairs every textured one.
Prints how many packets found no row, then the pairs by corner distance and by
the census colour less the packet's first-corner colour. `-v` lists each pair
whose colour differs.

The census carries a mesh's baked colour, so a draw the renderer cues or tints
at its vertices shows that word, not the one drawn. A screen primitive's row
carries the colour drawn.
"""
import collections
import json
import sys


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("-")]
    if len(args) < 2:
        print(__doc__, file=sys.stderr)
        return 2
    every, verbose = "--all" in sys.argv, "-v" in sys.argv
    packets = []
    for line in open(args[0]):
        f = line.split()
        if len(f) < 6 or not f[0].isdigit() or not f[3][1:].isdigit():
            continue
        cmd, n = int(f[2][1:], 16), int(f[3][1:])
        if not cmd & 4 or len(f) < 6 + n:
            continue
        corners = [c.split(",") for c in f[4:4 + n]]
        packets.append({
            "i": int(f[0]), "cmd": cmd,
            "xy": [(int(c[0]), int(c[1])) for c in corners],
            "col": [int(c[4], 16) for c in corners],
            "clut": int(f[4 + n][4:], 16), "tp": int(f[5 + n][2:], 16) & 0x1FF,
        })
    rows = [j for j in map(json.loads, open(args[1])) if "kind" in j]
    used, tally, pairs = set(), collections.Counter(), []
    for p in packets:
        if not every and p["cmd"] & 0x12 != 0x12:
            continue
        best = None
        for k, e in enumerate(rows):
            xy = e.get("sxy") or e.get("xy")
            if k in used or e.get("tpage") != p["tp"] or e.get("clut") != p["clut"] or len(xy) != len(p["xy"]):
                continue
            d = max(max(abs(a[0] - b[0]), abs(a[1] - b[1])) for a, b in zip(p["xy"], xy))
            if best is None or d < best[0]:
                best = (d, k)
        if best is None or best[0] > 3:
            tally["no census row"] += 1
            continue
        used.add(best[1])
        e = rows[best[1]]
        c = p["col"][0]
        delta = tuple(a - b for a, b in zip(e["color"], (c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF)))
        tally[f"corners within {best[0]}, colour {delta}"] += 1
        pairs.append((p, e, delta))
    for key, n in tally.most_common(40):
        print(f"{n:5d}  {key}")
    if verbose:
        for p, e, delta in pairs:
            if any(delta):
                print(p["i"], f"{p['cmd']:02x} tp{p['tp']:03x} clut{p['clut']:04x}", p["xy"],
                      [f"{c:06x}" for c in p["col"]], "engine", e["color"], e.get("sxy") or e.get("xy"))
    return 0


if __name__ == "__main__":
    sys.exit(main())

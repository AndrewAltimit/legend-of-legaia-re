#!/usr/bin/env python3
"""Read a retail table's link order off its packets' addresses, per engine draw.

    ot-link-order.py RAM.bin RECORD OT.pk CENSUS.txt

A packet's address in the frame's arena is its place in the link order: the
primitive buffer fills front to back as the frame's passes link, whatever
entry each packet lands on. RAM.bin is the state's main RAM, RECORD the
double-buffer record `ot-soft` drew OT.pk from, CENSUS.txt the engine's
primitive census of the same frame (`LEGAIA_DIAG_BATTLE_PRIMS`, with
`LEGAIA_DIAG_PRIMS_ANY_MODE=1` on a field frame, whose header then names each
field layer's draw watermark).

Each polygon packet pairs with the unpaired census row of its page, CLUT and
corner count whose corners lie nearest (within two pixels textured, one
untextured). Prints one line per engine draw in retail's link order: the
draw, its layer, the packets paired, their address range, and how many
consecutive pairs ascend in the mesh's own primitive order. So the lines read
top to bottom as the frame's passes ran, and a draw whose range another's
overlaps links interleaved with it (a body's textured and untextured halves).

Reads retail RAM; keep its inputs out of the repository.
"""
import collections
import json
import statistics
import struct
import sys

DOUBLE_BUFFER, STRIDE = 0x8007BF30, 0x74


def packet_addresses(ram: bytes, record: int) -> dict[int, int]:
    """`ot-soft`'s packet index -> the packet's address, in the same walk."""
    u32 = lambda a: struct.unpack_from("<I", ram, a & 0x1FFFFF)[0]
    a1 = u32(DOUBLE_BUFFER + record * STRIDE + 0x70)
    a2 = u32(DOUBLE_BUFFER + (1 - record) * STRIDE + 0x70)
    buckets = 4096 if abs(a1 - a2) >= 0x4000 else 2048
    a, addr, idx = a1 + (buckets - 1) * 4, {}, 0
    for _ in range(400000):
        tag = u32(a)
        p, end = a + 4, a + 4 + (tag >> 24) * 4
        while p < end:
            cmd = u32(p) >> 24
            if 0x20 <= cmd < 0x40:
                n = 4 if cmd & 8 else 3
                words = 1 + n * (2 if cmd & 4 else 1) + ((n - 1) if cmd & 0x10 else 0)
            elif 0x60 <= cmd < 0x80:
                words = 2 + (1 if cmd & 4 else 0) + (1 if cmd & 0x18 == 0 else 0)
            elif 0x40 <= cmd < 0x60:
                if cmd & 8:
                    q = p + 4
                    while q < end and u32(q) & 0xF000F000 != 0x50005000:
                        q += 4
                    words = (q + 4 - p) // 4
                else:
                    words = 4 if cmd & 0x10 else 3
            elif cmd == 0x02:
                words = 3
            else:
                p += 4
                continue
            addr[idx] = p
            idx += 1
            p += words * 4
        if tag & 0xFFFFFF == 0xFFFFFF:
            break
        a = (tag & 0xFFFFFF) | 0x80000000
    return addr


def main() -> int:
    if len(sys.argv) < 5:
        print(__doc__, file=sys.stderr)
        return 2
    addr = packet_addresses(open(sys.argv[1], "rb").read(), int(sys.argv[2]))
    packets = []
    for line in open(sys.argv[3]):
        f = line.split()
        if len(f) < 6 or not f[0].isdigit() or not f[3][1:].isdigit():
            continue
        cmd, n = int(f[2][1:], 16), int(f[3][1:])
        tex = bool(cmd & 4)
        packets.append({
            "i": int(f[0]), "n": n, "tex": tex,
            "xy": sorted(tuple(map(int, c.split(",")[:2])) for c in f[4:4 + n]),
            "clut": int(f[4 + n][4:], 16) if tex else 0,
            "tp": int(f[5 + n][2:], 16) & 0x1FF if tex else 0,
        })
    lines = list(map(json.loads, open(sys.argv[4])))
    rows = [j for j in lines if "kind" in j]
    layers = [(j["layer"], j["tex"], j["color"]) for j in lines if "layer" in j]

    def layer(src: str, draw: int) -> str:
        if src == "screen" or not layers:
            return ""
        for name, t, c in layers[1:]:
            if draw < (t if src == "tex" else c):
                return name
        return "after"

    index = collections.defaultdict(list)
    for k, e in enumerate(rows):
        xy = e.get("sxy") or e["xy"]
        tex = "T" in e["kind"]
        index[(tex, e["clut"] if tex else 0, e["tpage"] if tex else 0, len(xy))].append(k)
    used, by = set(), collections.defaultdict(list)
    for p in packets:
        best = None
        for k in index[(p["tex"], p["clut"], p["tp"], p["n"])]:
            if k in used:
                continue
            xy = sorted(tuple(map(int, c)) for c in (rows[k].get("sxy") or rows[k]["xy"]))
            d = max(max(abs(a[0] - b[0]), abs(a[1] - b[1])) for a, b in zip(p["xy"], xy))
            if best is None or d < best[0]:
                best = (d, k)
        if best and best[0] <= (2 if p["tex"] else 1) and p["i"] in addr:
            used.add(best[1])
            e = rows[best[1]]
            by[(e["src"], e["draw"])].append((addr[p["i"]], e["prim"]))
    out = []
    for key, v in by.items():
        v.sort()
        prims = [x[1] for x in v]
        rising = sum(1 for a, b in zip(prims, prims[1:]) if b > a)
        out.append((statistics.median(x[0] for x in v), key, len(v), v[0][0], v[-1][0], rising))
    for _, key, n, lo, hi, rising in sorted(out):
        print(f"{key[0]:<6} {key[1]:4d} {layer(*key):<10} {n:4d} packets  "
              f"{lo & 0xFFFFFF:06x}..{hi & 0xFFFFFF:06x}  ascending {rising}/{max(n - 1, 0)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

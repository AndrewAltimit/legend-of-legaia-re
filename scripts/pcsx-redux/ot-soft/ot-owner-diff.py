#!/usr/bin/env python3
"""Group an engine frame's differing pixels by the retail packet that drew each.

    ot-owner-diff.py OT_PREFIX ENGINE.png

OT_PREFIX names an `ot-soft` drawing of the retail table that made the frame
(`OT_PREFIX.fb`, `.own`, `.pk`); ENGINE.png is the engine's frame of the same
moment, 320 wide, its rows matched to the 224 drawn ones by the offset that
differs least. Prints the differing pixels (one 5-bit step, more than one,
darker and brighter), then one line per packet family (command, CLUT, page):
the pixels it drew last and how many of them differ. A packet that owns a pixel
is the last one to change it, so a family under a full-screen blended layer
shows as that layer's.

Reads pictures of retail's frame; keep its inputs out of the repository.
"""
import collections
import sys

import numpy as np
from PIL import Image


def main() -> int:
    if len(sys.argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    pre = sys.argv[1]
    fb = np.fromfile(pre + ".fb", dtype="<u2").reshape(224, -1)
    own = np.fromfile(pre + ".own", dtype="<i4").reshape(224, -1)
    retail = np.stack([fb & 31, (fb >> 5) & 31, (fb >> 10) & 31], -1).astype(int)
    im = np.asarray(Image.open(sys.argv[2]).convert("RGB")).astype(int) >> 3
    width = retail.shape[1]
    off = min(range(im.shape[0] - 224 + 1), key=lambda o: (im[o:o + 224, :width] != retail).any(-1).sum())
    d = im[off:off + 224, :width] - retail
    mx = np.abs(d).max(-1)
    one = mx == 1
    print(f"engine rows from {off}: {int((mx > 0).sum())} differ, {int(one.sum())} by one step "
          f"({int((one & (d.sum(-1) < 0)).sum())} darker, {int((one & (d.sum(-1) > 0)).sum())} brighter), "
          f"{int((mx > 1).sum())} by more")
    packets = {}
    for line in open(pre + ".pk"):
        f = line.split()
        if len(f) > 3 and f[0].isdigit():
            packets[int(f[0])] = f
    total, step, more = collections.Counter(), collections.Counter(), collections.Counter()
    for o in np.unique(own):
        m = own == o
        f = packets.get(int(o))
        key = "none" if f is None else " ".join([f[2]] + [x for x in f[-2:] if x.startswith(("clut", "tp"))])
        total[key] += int(m.sum())
        step[key] += int((m & one).sum())
        more[key] += int((m & (mx > 1)).sum())
    for key in sorted(total, key=lambda k: -(step[k] + more[k]))[:16]:
        print(f"{key:<32} drew {total[key]:6d}  one step {step[key]:5d}  more {more[key]:5d}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

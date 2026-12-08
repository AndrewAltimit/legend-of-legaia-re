"""Compare an Android screenshot with a desktop capture of the same screen.

The phone shows the 4:3 picture centred in a wider window (pillarboxed or
widened); the desktop capture is the picture alone. Both are cut to the
picture, reduced to 64x48 by area averaging, and compared by the mean
absolute difference per channel (0-255). Pure Python, so it runs where the
harness runs.

    python3 frame_compare.py android.png desktop.png [desktop2.png ...]

prints the best-matching desktop frame and its difference.
"""

import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from e2e import decode_png  # noqa: E402

W, H = 64, 48


def reduce(img, x0, y0, x1, y1):
    w, h, bpp, rows = img
    out = []
    for gy in range(H):
        for gx in range(W):
            ax, bx = x0 + (x1 - x0) * gx // W, x0 + (x1 - x0) * (gx + 1) // W
            ay, by = y0 + (y1 - y0) * gy // H, y0 + (y1 - y0) * (gy + 1) // H
            s = [0, 0, 0]
            n = 0
            for y in range(ay, by, 2):
                row = rows[y]
                for x in range(ax, bx, 2):
                    o = x * bpp
                    s[0] += row[o]
                    s[1] += row[o + 1]
                    s[2] += row[o + 2]
                    n += 1
            out.append(tuple(c / max(n, 1) for c in s))
    return out


def picture(img, scale=1.0):
    """The 4:3 picture inside a screenshot: centred, `scale` of its height."""
    w, h = img[0], img[1]
    ph = int(min(h, w * 3 / 4) * scale)
    pw = ph * 4 // 3
    x0, y0 = (w - pw) // 2, (h - ph) // 2
    return reduce(img, x0, y0, x0 + pw, y0 + ph)


def diff(a, b):
    return sum(abs(p[i] - q[i]) for p, q in zip(a, b) for i in range(3)) / (len(a) * 3)


SCALES = [0.80 + 0.02 * i for i in range(11)]


def best(android_png, desktop_pngs):
    """(difference, desktop frame, scale) of the closest match. The phone's
    picture is searched over a few sizes: its 2D screens may sit inside a
    margin the desktop capture does not have."""
    phone = decode_png(pathlib.Path(android_png).read_bytes())
    crops = [(s, picture(phone, s)) for s in SCALES]
    scored = []
    for p in desktop_pngs:
        dk = picture(decode_png(pathlib.Path(p).read_bytes()))
        scored += [(diff(a, dk), str(p), s) for s, a in crops]
    return min(scored)


if __name__ == "__main__":
    d, p, s = best(sys.argv[1], sys.argv[2:])
    print(f"{d:.1f} {p} at scale {s:.2f}")

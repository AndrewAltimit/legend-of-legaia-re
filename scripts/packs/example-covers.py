#!/usr/bin/env python3
"""Draw the cover images of the example mods under packs/examples/.

Original flat-silhouette art in the sample pack's style (480x270 PNG): no
game bytes are read. Each cover is fully determined by this script (seeded
stars), so running it again rewrites the same images.

    python3 scripts/packs/example-covers.py            # write all three
    python3 scripts/packs/example-covers.py --check    # exit 1 if any differ
"""

import argparse
import io
import random
import sys
from pathlib import Path

from PIL import Image, ImageDraw

W, H = 480, 270
ROOT = Path(__file__).resolve().parents[2] / "packs" / "examples"


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def sky(img, top, bottom, stars=0, seed=0):
    d = ImageDraw.Draw(img)
    for y in range(H):
        d.line([(0, y), (W, y)], fill=lerp(top, bottom, y / (H - 1)))
    rng = random.Random(seed)
    for _ in range(stars):
        x, y = rng.randrange(W), rng.randrange(H * 2 // 3)
        c = 150 + rng.randrange(100)
        d.point((x, y), fill=(c, c, min(255, c + 20)))
    return d


def harbor():
    img = Image.new("RGB", (W, H))
    d = sky(img, (34, 24, 58), (236, 140, 92), stars=60, seed=1)
    d.ellipse([300, 120, 380, 200], fill=(255, 196, 120))
    # The sea, with the sun's path on it.
    sea_top = 178
    for y in range(sea_top, H):
        t = (y - sea_top) / (H - sea_top)
        d.line([(0, y), (W, y)], fill=lerp((70, 52, 92), (24, 20, 44), t))
    for i, y in enumerate(range(sea_top + 4, H, 7)):
        half = 40 - i * 2
        if half > 4:
            d.line([(340 - half, y), (340 + half, y)], fill=(250, 176, 110), width=2)
    # The dock: planks on posts, a bollard, and a lamp.
    dark = (22, 16, 34)
    d.rectangle([0, 170, 210, 180], fill=dark)
    for x in range(12, 210, 36):
        d.rectangle([x, 180, x + 6, H], fill=dark)
    d.rectangle([150, 156, 164, 170], fill=dark)
    d.rectangle([40, 96, 44, 170], fill=dark)
    d.rectangle([32, 90, 52, 100], fill=dark)
    d.ellipse([36, 100, 48, 112], fill=(255, 210, 140))
    # The boat: hull, mast and a furled sail.
    d.polygon([(232, 196), (318, 196), (304, 214), (244, 214)], fill=dark)
    d.rectangle([270, 132, 274, 196], fill=dark)
    d.polygon([(276, 138), (306, 186), (276, 186)], fill=(46, 34, 62))
    return img


def road():
    img = Image.new("RGB", (W, H))
    d = sky(img, (20, 30, 64), (214, 120, 110), stars=90, seed=2)
    d.ellipse([86, 40, 120, 74], fill=(240, 236, 220))
    d.ellipse([96, 36, 128, 68], fill=lerp((20, 30, 64), (214, 120, 110), 0.2))
    # Two ranges of mountains.
    d.polygon([(0, 190), (70, 120), (130, 170), (210, 96), (300, 176), (380, 112),
               (480, 180), (480, H), (0, H)], fill=(74, 52, 92))
    d.polygon([(0, 214), (110, 168), (220, 206), (330, 160), (480, 210),
               (480, H), (0, H)], fill=(44, 30, 60))
    # The road, narrowing to the pass.
    d.polygon([(150, H), (330, H), (250, 186), (236, 186)], fill=(96, 70, 96))
    # Three walkers: one large, one slight, one broad.
    dark = (16, 12, 26)
    for x, y, h, w in [(212, 214, 40, 12), (246, 210, 32, 9), (274, 216, 36, 16)]:
        d.ellipse([x - w // 2 + 2, y - h - 10, x + w // 2 - 2, y - h + 2], fill=dark)
        d.rectangle([x - w // 2, y - h, x + w // 2, y], fill=dark)
    return img


def hard():
    img = Image.new("RGB", (W, H))
    d = sky(img, (30, 6, 14), (150, 40, 36), stars=30, seed=3)
    # A steep, jagged peak with a lone climber near the top.
    d.polygon([(0, H), (60, 220), (120, 236), (190, 150), (230, 170), (268, 60),
               (300, 110), (340, 92), (420, 210), (480, 190), (480, H)],
              fill=(26, 8, 16))
    d.polygon([(268, 60), (284, 84), (276, 82), (268, 96), (258, 80)], fill=(220, 200, 200))
    d.ellipse([228, 132, 236, 140], fill=(255, 196, 120))
    d.rectangle([229, 140, 235, 154], fill=(255, 196, 120))
    # Rising sparks off the ridge.
    rng = random.Random(30)
    for _ in range(40):
        x, y = rng.randrange(120, 420), rng.randrange(40, 200)
        d.point((x, y), fill=(255, 140 + rng.randrange(80), 80))
    return img


COVERS = {"harbor-quest": harbor, "delilas-road": road, "hard-mode": hard}


def png(img):
    buf = io.BytesIO()
    img.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", action="store_true", help="exit 1 if a cover differs")
    args = ap.parse_args()
    differ = []
    for name, draw in COVERS.items():
        out = ROOT / name / "assets" / "cover.png"
        data = png(draw())
        if args.check:
            if not out.exists() or out.read_bytes() != data:
                differ.append(str(out))
            continue
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(data)
        print(f"{out}: {len(data)} bytes")
    if differ:
        print("covers differ:", *differ, sep="\n  ")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Write a cast step track off a frame-stepped recording's RAM images, each frame timed by libetc's `VSync` return.

`scripts/mednafen/frame-cost-film.py --ram-out DIR` keeps one main-RAM + scratchpad image per
emulated vsync. This reads them back and cuts the recording into game frames on the word
`VSync(n)` (`FUN_8005FB84`) stores as it returns, the vsync count it returned on
(`sw v0,-0x682c(at)` at `0x8005FCA0`, `0x800797D4`): a game frame opens on the vsync that word
changes to, and its length is the distance to the next one. The frame counter `gp+0x480` is no
such edge: `FUN_80016B6C` bumps it at its head, after the frame's logic, so a frame read off the
counter's rows straddles two real frames and its length is uncertain by one either side.

One `LEGAIA_CAST_STEP_TRACK` line per frame, `state phase step cost over=n`:

- `state` / `phase`: the action state `ctx[+0x07]` (and the module phase `ctx[+0x279]` inside
  the module bands) on the last image of the frame before, the state the frame's pass opens on
  (an image is taken a vsync into its frame, past the pass's first state change);
- `step`: the step the frame's pass drains by and its `VSync` waits on, `0x1F800392`
  (`FUN_80016B6C` passes it at `0x800171B0` and only then copies the new step `0x1F800393` over it);
- `cost`: the frame's own time in hblanks, `gp+0x3AC` (the raw word the ring entry is clamped from),
  as the next frame's first image shows it;
- `over=n`: vsyncs the frame ran past its step (written when non-zero). A frame whose work is not
  done by its step's last blank runs on to the first blank after it, and the step a frame waits on
  is the one the frame before it stored, so the first frame of a costlier run overruns.

Frames that ran between the state and the first stepped image (the emulator plays while it is
being paused) have no image of their own: they take the state image's state and step, as
`drive-timeline.py`'s track does, the gap's remainder going to the last as its overrun.
A trailing frame with no next edge is left out. Numbers only: it changes nothing and gates nothing.

    scripts/mednafen/vsync-step-track.py captures/film-retail/_w76-s4b/rage_medfilm/img --out rage.steps
"""

import argparse
import gzip
import struct
import sys
from pathlib import Path

VCOUNT = 0x7A894  # libetc's VSync(-1) counter
VSYNC_RETURN = 0x797D4  # 0x800797D4, the count the last VSync(n) returned on
CTX_PTR = 0x7BD24  # the battle context pointer
FRAME_TIME = 0x7B6C4  # gp+0x3AC, the frame's time after DrawSync (hblanks)
SCRATCH = 0x200000  # the scratchpad follows main RAM in each image
WAIT_STEP = 0x392  # 0x1F800392, the step the frame's VSync waits on
ACTION_BANDS = (0x35, 0x36, 0x70)  # the module bands, where a step track keys the phase


def image_rows(folder: Path) -> list[dict]:
    rows = []
    for path in sorted(folder.glob("*.bin.gz")):
        b = gzip.decompress(path.read_bytes())
        ctx = struct.unpack_from("<I", b, CTX_PTR)[0] & 0x1FFFFF
        state = b[ctx + 7]
        rows.append(dict(
            vsync=struct.unpack_from("<I", b, VCOUNT)[0],
            start=struct.unpack_from("<I", b, VSYNC_RETURN)[0],
            state=state,
            phase=b[ctx + 0x279] if state in ACTION_BANDS else 0,
            step=b[SCRATCH + WAIT_STEP],
            cost=struct.unpack_from("<I", b, FRAME_TIME)[0]))
    return rows


def frames(rows: list[dict]) -> list[dict]:
    """One entry per frame: its opening vsync, its first image and its last."""
    out = []
    for r in rows:
        if out and out[-1]["start"] == r["start"]:
            out[-1]["last"] = r
            continue
        out.append(dict(start=r["start"], first=r, last=r))
    return out


def track(rows: list[dict]) -> str:
    fr = frames(rows)
    lines = []
    for n_frame, (f, nxt) in enumerate(zip(fr, fr[1:])):
        r = f["first"]
        # An image is taken a vsync into the frame it stands in, after the
        # pass may have moved the state: the state the pass opens on is the
        # one the frame before it ended on.
        opened = fr[n_frame - 1]["last"] if n_frame else r
        step = max(r["step"], 1)
        length = nxt["start"] - f["start"]
        cost = nxt["first"]["cost"]
        # A gap no image saw: frames of the state's step, the remainder
        # the last one's overrun. Only the opening image can stand ahead of
        # such a gap; every later edge is seen on its own vsync.
        n = max(1, length // step) if not lines else 1
        for k in range(n):
            over = length - step * n if k == n - 1 else 0
            word = f" over={over}" if over > 0 else ""
            c = cost if k == n - 1 else r["cost"]
            lines.append(f"{opened['state']} {opened['phase']} {r['step']} {c}{word}\n")
    return "".join(lines)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("images", type=Path, help="a frame-cost-film.py --ram-out folder")
    ap.add_argument("--out", type=Path, required=True)
    a = ap.parse_args()
    rows = image_rows(a.images)
    if len(rows) < 2:
        print(f"no images in {a.images}")
        return 1
    text = track(rows)
    a.out.write_text(text)
    over = sum(int(w[5:]) for line in text.splitlines() for w in line.split() if w.startswith("over="))
    print(f"{len(text.splitlines())} frames, {over} vsyncs over their steps -> {a.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

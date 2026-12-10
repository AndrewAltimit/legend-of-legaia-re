#!/usr/bin/env python3
"""The register of reasons: what share of the pixels that differ from retail has a known cause.

    scripts/ci/pixel-reasons.py --run captures/retail-compare --films target/film-strict/seru
    scripts/ci/pixel-reasons.py --run RUN --check            # the full gate's step
    scripts/ci/pixel-reasons.py --check-files                # disc-free: the committed files agree
    scripts/ci/pixel-reasons.py --run RUN --claim ID --corrected RUN2
    scripts/ci/pixel-reasons.py --run RUN --claim ID --mask 'label=x,y,w,h;x,y,w,h'
    scripts/ci/pixel-reasons.py --run RUN --claim ID --mask 'label=@region.npy'
    scripts/ci/pixel-reasons.py --films DIR --claim ID --corrected-films DIR2 [--moment FILM:LO..HI]
    scripts/ci/pixel-reasons.py --films DIR --claim ID --frames DIR3 --mask-film 'FILM:LO..HI=x,y,w,h;...'
    scripts/ci/pixel-reasons.py --run RUN --films DIR --bless
    scripts/ci/pixel-reasons.py --self-test

`scripts/ci/pixel-reasons.toml` holds one hand-written row per cause: its kind, what it
is, how it was corrected or masked, and the evidence. `pixel-reasons-baseline.json` holds
what this tool measured: each still's and film's loss in three parts (colour arithmetic,
placement, the rest), the **claims** (which pixels of which still, or which stretch of
which film, a cause accounts for) and each set's share.

A claim is measured, never typed. `--claim` takes a run whose frames carry the cause and
one where it is corrected, and credits the pixels that differ in the first and are
retail's in the second, less the ones the correction broke; or it takes the differing
pixels inside a region a mask names. A pixel has one reason: one that another claim holds
is not credited twice.

A claim is pinned to its pixels by a digest over their places and both sides' colours.
`--check` reads it against a fresh run. If the digest holds, the pixels have a reason. If
they are all retail's now, the claim is `[resolved]`. Anything else is `[stale]` and
fails: whatever draws those pixels now is not what was measured.

`--check` also fails when a set's share falls and its unexplained pixels rose. The share
alone would punish fixing a cause that was already in the register.

`RUN` is a `retail-compare.py --images` output (the side-by-side PNGs are read, so it
needs numpy and Pillow), a film directory is one `film-strict.py` reads. What a run left
out keeps its committed figures. See docs/tooling/pixel-reasons.md.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import importlib.util
import json
import sys
import tomllib
import zlib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
CI = REPO / "scripts" / "ci"
REGISTER = CI / "pixel-reasons.toml"
BASELINE = CI / "pixel-reasons-baseline.json"
STILLS_RATCHET = CI / "retail-compare-baseline.json"
FILMS_RATCHET = CI / "film-strict-baseline.json"
W, H = 320, 224
PIXELS = W * H
KINDS = {
    "engine-gap": "the engine draws it wrong",
    "test-setup": "the harness stands the engine elsewhere than the capture",
    "other-emulator": "the capture's emulator draws what the rule in use does not",
    "unrecoverable": "the capture does not hold what decides it",
}
TEXT = ("what", "how", "evidence")
PARTS = ("colour", "moved", "rest")
# A share may move this much before a fall is one; a loss may stand this far over its
# ratchet's (both ratchets let `.002` of a frame through, and round to four digits).
SHARE_SLACK = 0.0005
RATCHET_SLACK = 0.00205


# -- the files -----------------------------------------------------------------


def read_files() -> tuple[dict[str, dict], dict]:
    causes: dict[str, dict] = {}
    for row in tomllib.loads(REGISTER.read_text()).get("cause", []):
        if row.get("id") in causes:
            sys.exit(f"{REGISTER.name}: two rows are called {row['id']!r}")
        causes[row.get("id", "")] = row
    base = json.loads(BASELINE.read_text()) if BASELINE.is_file() else {}
    for k in ("floors", "stills", "films", "claims"):
        base.setdefault(k, {})
    return causes, base


def write_baseline(base: dict) -> None:
    """One entry a line, so two lanes' claims merge."""
    row = lambda v: json.dumps(v, sort_keys=True)  # noqa: E731
    out = []
    for section in ("floors", "stills", "films", "claims"):
        lines = []
        for k, v in sorted(base[section].items()):
            if section == "claims":
                inner = ",\n".join(f"   {json.dumps(t)}: {row(c)}" for t, c in sorted(v.items()))
                lines.append(f"  {json.dumps(k)}: {{\n{inner}\n  }}")
            else:
                lines.append(f"  {json.dumps(k)}: {row(v)}")
        body = ",\n".join(lines)
        out.append(f" {json.dumps(section)}: {{\n{body}\n }}" if lines else f" {json.dumps(section)}: {{}}")
    BASELINE.write_text("{\n" + ",\n".join(out) + "\n}\n")


def loss(row: dict) -> int:
    return sum(row[p] for p in PARTS)


def credit(claim: dict) -> int:
    return max(0, claim["explained"] - claim.get("broken", 0))


def is_film(claim: dict) -> bool:
    return "film" in claim


def shares(stills: dict, films: dict, claims: dict[str, dict]) -> dict[str, dict]:
    """Per set, and over all stills and all films: the differing pixels and those with a reason."""
    out: dict[str, dict] = {}
    def add(name, key, n):
        for s in (name, name.split("/")[0]):
            out.setdefault(s, {"differing": 0, "explained": 0, **dict.fromkeys(PARTS, 0)})[key] += n
    for kind, rows in (("stills", stills), ("films", films)):
        for r in rows.values():
            for p in PARTS:
                add(f"{kind}/{r['set']}", p, r[p])
            add(f"{kind}/{r['set']}", "differing", loss(r))
    for held in claims.values():
        for target, c in held.items():
            row = films.get(c["film"]) if is_film(c) else stills.get(target)
            if row:
                add(f"{'films' if is_film(c) else 'stills'}/{row['set']}", "explained", credit(c))
    for s in out.values():
        s["unexplained"] = s["differing"] - s["explained"]
        s["share"] = round(s["explained"] / s["differing"], 5) if s["differing"] else 1.0
    return out


def floors(sh: dict[str, dict], old: dict | None = None) -> dict:
    """The sets' floors. A set that `--check` passes keeps its old floor where its
    unexplained pixels rose: a rise the check lets through moves no committed figure,
    so the loosening gate sees only the rises it failed."""
    new = {s: {"share": v["share"], "unexplained": v["unexplained"]} for s, v in sh.items()}
    for s, f in (old or {}).items():
        n = new.get(s)
        if n and n["unexplained"] > f["unexplained"] and not falls({s: f}, sh):
            new[s] = f
    return new


def falls(want: dict, sh: dict[str, dict]) -> list[str]:
    """The sets with a smaller share whose unexplained pixels are not fewer."""
    bad = []
    for s, f in sorted(want.items()):
        n = sh.get(s)
        if n is None:
            bad.append(f"{s}: no row of this set is left")
        elif n["share"] < f["share"] - SHARE_SLACK and n["unexplained"] > f["unexplained"]:
            bad.append(f"{s}: share with a reason {f['share']:.4f} -> {n['share']:.4f}, unexplained pixels "
                       f"{f['unexplained']} -> {n['unexplained']}")
    return bad


# -- pixel sets ----------------------------------------------------------------


def pack(mask) -> str:
    import numpy as np
    return base64.b64encode(zlib.compress(np.packbits(mask.ravel()).tobytes(), 9)).decode()


def unpack_bits(text: str) -> bytes:
    return zlib.decompress(base64.b64decode(text))


def digest(mask, retail, engine) -> str:
    """Over the places of `mask` and both sides' 5-bit colours there. A digest, because
    retail's pixels may not be committed."""
    import numpy as np
    at = np.flatnonzero(mask.ravel()).astype("<u4")
    r, e = retail.reshape(-1, 3)[at], engine.reshape(-1, 3)[at]
    return hashlib.sha256(at.tobytes() + r.tobytes() + e.tobytes()).hexdigest()[:16]


class Still:
    """One state's two frames at the framebuffer's five bits, off the side-by-side PNG.

    A panel is as wide as the display compared: 320, or 640 for the slot machine's hi-res
    mode, whose pixels are compared one for one (`retail_compare_image::pixel_view`), and
    as tall: 224 rows, or 480 for the boot logo pass's 640x480 display."""

    def __init__(self, png: Path):
        import numpy as np
        from PIL import Image
        a = np.asarray(Image.open(png).convert("RGB")) >> 3
        self.w = a.shape[1] // 3
        self.h = a.shape[0]
        self.pixels = self.h * self.w
        self.retail, self.engine = a[:, :self.w].copy(), a[:, self.w:2 * self.w].copy()
        self.off = np.abs(self.retail.astype(int) - self.engine.astype(int)).max(-1)
        self.differs = self.off > 0

    def split(self) -> dict[str, int]:
        """The films' three parts (`retail_compare_image::moved_share` is the same test)."""
        import numpy as np
        far = self.off > 1
        near = np.zeros_like(far)
        r, e = self.retail.astype(int), np.pad(self.engine.astype(int), ((1, 1), (1, 1), (0, 0)), constant_values=99)
        for dy in range(3):
            for dx in range(3):
                near |= np.abs(r - e[dy:dy + self.h, dx:dx + self.w]).max(-1) <= 1
        moved = int((far & near).sum())
        out = {"colour": int((self.off == 1).sum()), "moved": moved, "rest": int(far.sum()) - moved}
        return out if self.pixels == PIXELS else {**out, "pixels": self.pixels}

    def claimed(self, claim: dict):
        import numpy as np
        if claim["px"] == "all":
            return self.differs
        return np.unpackbits(np.frombuffer(unpack_bits(claim["px"]), np.uint8)).astype(bool).reshape(self.h, self.w)


def verdict(still: Still, claim: dict) -> str:
    mask = still.claimed(claim)
    if not (mask & still.differs).any():
        return "resolved"
    return "held" if digest(mask, still.retail, still.engine) == claim["digest"] else "stale"


class Run:
    """The scored retail-disc stills of a `retail-compare.py --images` output."""

    def __init__(self, root: Path):
        self.root = root
        report = json.loads((root / "report.json").read_text())
        # `ratcheted_pixels`: a frame that failed or was not scored is no measurement.
        self.sets = {r["label"]: r["class"] for r in report["states"]
                     if r.get("image") and "image" in r["channels"] and not r["resident_patch"]
                     and (root / f"{r['label']}.png").is_file()}
        self.exact = {r["label"]: r["image"]["exact"] for r in report["states"] if r["label"] in self.sets}
        self.pixels = {r["label"]: r["image"].get("pixels") or PIXELS for r in report["states"] if r["label"] in self.sets}
        self._stills: dict[str, Still] = {}

    def still(self, label: str) -> Still:
        s = Still(self.root / f"{label}.png")
        want = round((1 - self.exact[label]) * self.pixels[label])
        if int(s.differs.sum()) != want:
            sys.exit(f"{label}: the picture has {int(s.differs.sum())} differing pixels, the report {want}: "
                     f"the PNG and report.json of {self.root} are not one run's")
        return s


# -- films ---------------------------------------------------------------------


def film_strict():
    spec = importlib.util.spec_from_file_location("film_strict", CI / "film-strict.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def load_films(roots: list[Path], corrected: bool = False) -> dict[str, dict]:
    """The strict films under each root. `corrected`: a correction run's, strict but for the
    `--engine-env` setting that corrected the cause (`film-strict.py --gate --engine-env`)."""
    out = {}
    for root in roots:
        films, refused = film_strict().load(root, corrected)
        for f, why in refused.items():
            print(f"  [not strict] {f}: {'; '.join(why)}")
        for f, r in films.items():
            out[f] = {"set": root.name, "report": r}
    return out


def px(share: float) -> int:
    return round(share * PIXELS)


def scene(report: dict) -> list[dict]:
    return [p for p in report["pairs"] if p["class"] == "Scene"]


def film_loss(entry: dict) -> dict:
    pairs = scene(entry["report"])
    out = {"set": entry["set"], "pairs": len(pairs), "colour": sum(px(p["step"] - p["exact"]) for p in pairs),
           "moved": sum(px(p["moved"]) for p in pairs)}
    out["rest"] = sum(px(1 - p["exact"]) for p in pairs) - out["colour"] - out["moved"]
    return out


def stretch(report: dict, lo: int, hi: int) -> list[tuple[int, int]]:
    return [(p["retail_vsync"], px(1 - p["exact"])) for p in scene(report) if lo <= p["retail_vsync"] <= hi]


def film_digest(rows: list[tuple[int, int]]) -> str:
    return hashlib.sha256(repr(rows).encode()).hexdigest()[:16]


def film_verdict(report: dict, claim: dict) -> str:
    rows = stretch(report, *claim["vsyncs"])
    if rows and not any(n for _, n in rows):
        return "resolved"
    return "held" if film_digest(rows) == claim["digest"] else "stale"


def film_frames(root: Path, report: dict, lo: int, hi: int):
    """Each scene pair of a film run that kept its frames (`root`, a film directory whose
    `engine/` still holds the `e_*.png` the gate's run deletes): its retail vsync and the
    pixels that differ, as the strict score counts them (`retail_compare_image::pixel_scores`)."""
    import numpy as np
    from PIL import Image
    geom = {}
    with open(root / "retail" / "meta.csv") as f:
        head = f.readline().strip().split(",")
        for line in f:
            row = dict(zip(head, line.strip().split(",")))
            if row.get("shot"):
                geom[int(row["vsync"])] = (int(row["w"]), int(row["h"]), int(row["bpp"]))
    shots = sorted(geom)
    for p in scene(report):
        v = p["retail_vsync"]
        if not lo <= v <= hi:
            continue
        # The retail row a pair reads is the last one at or before it that holds a frame.
        at = max((s for s in shots if s <= v), default=None)
        if at is None:
            sys.exit(f"{root}: no retail frame at or before vsync {v}")
        w, h, bpp = geom[at]
        data = (root / "retail" / f"r_{at:05d}.raw").read_bytes()
        if bpp == 24:
            rgb = np.frombuffer(data, np.uint8)[:w * h * 3].reshape(h, w, 3)[:H, :W, ::-1] >> 3
        else:
            px16 = np.frombuffer(data, "<u2")[:w * h].reshape(h, w)[:H, :W].astype(np.int32)
            rgb = np.stack([px16 & 31, (px16 >> 5) & 31, (px16 >> 10) & 31], -1)
        eng = np.asarray(Image.open(root / "engine" / f"e_{p['engine_tick']:05d}.png").convert("RGB"))[:H, :W] >> 3
        yield v, p["engine_tick"], (rgb.astype(np.int32) != eng.astype(np.int32)).any(-1)


def engine_frame(root: Path, tick: int):
    import numpy as np
    from PIL import Image
    return np.asarray(Image.open(root / "engine" / f"e_{tick:05d}.png").convert("RGB"))[:H, :W] >> 3


def census_region(path: Path, select: dict[str, int]):
    """The pixels a battle frame's primitive census (`LEGAIA_DIAG_BATTLE_PRIMS`, one packet
    a line) covers with the packets whose fields equal `select` (`tpage`, `clut`, `draw`):
    each packet's polygon filled, as the screen holds it."""
    import numpy as np
    from PIL import Image, ImageDraw
    im = Image.new("1", (W, H), 0)
    pen = ImageDraw.Draw(im)
    for line in path.read_text().splitlines():
        if '"src"' not in line:
            continue
        r = json.loads(line)
        if all(r.get(k) == v for k, v in select.items()):
            pts = [tuple(q) for q in r["xy"]]
            pen.polygon([pts[0], pts[1], pts[3], pts[2]] if len(pts) == 4 else pts, fill=1)
    return np.array(im, bool)


def claim_films_masked(base: dict, cause: str, films: dict, frames: Path, specs: list[str]) -> None:
    """A film stretch whose differing pixels lie in a region: counted on a run of the same
    films that kept its frames, which must lose what the gate's run loses pair for pair."""
    import numpy as np
    for spec in specs:
        target, _, rects = spec.partition("=")
        f, _, span = target.rpartition(":")
        lo, hi = (int(x) for x in span.split(".."))
        if f not in films:
            sys.exit(f"{f}: not a strict film of --films")
        kept = frames / f
        report = json.loads((kept / "report.json").read_text())
        rows = stretch(films[f]["report"], lo, hi)
        if stretch(report, lo, hi) != rows:
            sys.exit(f"{f}: the run in {kept} does not lose what --films loses over {lo}..{hi}")
        # `@parts:DIR`: each pair's region is where the engine's frame changes when the
        # cause's parts are hidden (`DIR`, the same film run with them left out of the draw,
        # `LEGAIA_DIAG_CAST_HIDE`): the footprint of what draws there.
        hidden = Path(rects[len("@parts:"):]) / f if rects.startswith("@parts:") else None
        # `@prims:DIR:tpage=T,clut=C`: each pair's region is what the census the engine
        # wrote of that frame (`DIR/<tick:05>.txt`) covers with the packets so selected.
        census = None
        if rects.startswith("@prims:"):
            where, _, sel = rects[len("@prims:"):].rpartition(":")
            census = (Path(where), {k: int(v) for k, v in (x.split("=") for x in sel.split(","))})
        region = None
        if census is not None:
            rects = f"@prims:{census[0].name}:{sel}"
        elif hidden is not None:
            rects = f"@parts:{hidden.parent.name}"
        elif rects.startswith("@"):
            region = np.load(rects[1:]).astype(bool).reshape(H, W)
            rects = f"@{Path(rects[1:]).name}"
        else:
            region = np.zeros((H, W), bool)
            for r in rects.split(";"):
                x, y, w, h = (int(v) for v in r.split(","))
                region[y:y + h, x:x + w] = True
        inside = left = area = 0
        for v, tick, differs in film_frames(kept, report, lo, hi):
            n = dict(rows).get(v)
            if n is not None and int(differs.sum()) != n:
                sys.exit(f"{f}: vsync {v} differs at {int(differs.sum())} pixels in {kept}, the score says {n}")
            if census is not None:
                here = census_region(census[0] / f"{tick:05}.txt", census[1])
            elif hidden is not None:
                here = (engine_frame(kept, tick) != engine_frame(hidden, tick)).any(-1)
            else:
                here = region
            area = max(area, int(here.sum()))
            inside += int((differs & here).sum())
            left += int((differs & ~here).sum())
        lost = sum(n for _, n in rows)
        held = base["claims"].setdefault(cause, {})
        held.pop(target, None)
        taken = sum(c["explained"] for x in base["claims"].values() for c in x.values()
                    if is_film(c) and c["film"] == f and c["vsyncs"][0] <= hi and lo <= c["vsyncs"][1])
        n = min(inside, lost - taken)
        if n <= 0:
            print(f"  [no claim] {target}: {inside} of {lost} in the region, {taken} already claimed")
            continue
        held[target] = {"film": f, "vsyncs": [lo, hi], "explained": n, "differing": lost, "left": left,
                        "digest": film_digest(rows), "mask": rects, "area": area}
        print(f"  [claim] {target}: {n} of {lost} differing pixels in the region, {left} outside it")


# -- claiming ------------------------------------------------------------------


def others(base: dict, cause: str, target: str) -> list[dict]:
    return [held[target] for c, held in base["claims"].items() if c != cause and target in held]


def claim_still(base: dict, cause: str, label: str, still: Still, fixed, broken: int, left: int, extra: dict) -> str:
    """File the pixels of `fixed` no other cause holds. The line to print."""
    mine = fixed & still.differs
    for c in others(base, cause, label):
        mine = mine & ~still.claimed(c)
    n, total = int(mine.sum()), int(still.differs.sum())
    held = base["claims"].setdefault(cause, {})
    held.pop(label, None)
    if n <= broken:
        return f"  [no claim] {label}: accounts for {n} of {total}, breaks {broken}"
    held[label] = {"explained": n, "broken": broken, "differing": total, "left": left,
                   "digest": digest(mine, still.retail, still.engine),
                   "px": "all" if n == total else pack(mine), **extra}
    return f"  [claim] {label}: {n} of {total} differing pixels, {broken} broken, {left} left when corrected"


def claim_corrected(base: dict, cause: str, run: Run, corrected: Run, only: set[str]) -> None:
    for label in sorted(run.sets.keys() & corrected.sets.keys()):
        if only and label not in only:
            continue
        a, b = run.still(label), corrected.still(label)
        if (a.retail != b.retail).any():
            sys.exit(f"{label}: the two runs do not show one retail frame")
        if (a.engine == b.engine).all():
            continue
        print(claim_still(base, cause, label, a, a.differs & ~b.differs, int((b.differs & ~a.differs).sum()),
                          int(b.differs.sum()), {}))


def claim_masked(base: dict, cause: str, run: Run, specs: list[str]) -> None:
    import numpy as np
    for spec in specs:
        label, _, rects = spec.partition("=")
        if label not in run.sets:
            sys.exit(f"{label}: not a scored still of {run.root}")
        s = run.still(label)
        if rects.startswith("@"):
            # A region computed elsewhere: a `.npy` of `H x width` booleans, the still's width.
            region = np.load(rects[1:]).astype(bool).reshape(s.h, s.w)
            rects = f"@{Path(rects[1:]).name}"
        else:
            region = np.zeros((s.h, s.w), bool)
            for r in rects.split(";"):
                x, y, w, h = (int(v) for v in r.split(","))
                region[y:y + h, x:x + w] = True
        print(claim_still(base, cause, label, s, region, 0, int((s.differs & ~region).sum()),
                          {"mask": rects, "area": int(region.sum())}))


def claim_films(base: dict, cause: str, films: dict, corrected: dict, moments: list[str]) -> None:
    named: dict[str, list[tuple[int, int]]] = {}
    for m in moments:
        f, _, span = m.rpartition(":")
        lo, hi = span.split("..")
        named.setdefault(f, []).append((int(lo), int(hi)))
    for f in sorted(films.keys() & corrected.keys()):
        if moments and f not in named:
            continue
        a, b = films[f]["report"], corrected[f]["report"]
        spans = named.get(f) or [tuple(m["retail_vsync"]) for m in a["strict"]["moments"]]
        for lo, hi in spans:
            rows, after = stretch(a, lo, hi), dict(stretch(b, lo, hi))
            lost = sum(n for _, n in rows)
            left = sum(after.get(v, n) for v, n in rows)
            target = f"{f}:{lo}..{hi}"
            held = base["claims"].setdefault(cause, {})
            held.pop(target, None)
            # Pairs carry counts and no places, so claims on one stretch add up in order:
            # this one's run has the earlier ones corrected too.
            taken = sum(c["explained"] for x in base["claims"].values() for c in x.values()
                        if is_film(c) and c["film"] == f and c["vsyncs"][0] <= hi and lo <= c["vsyncs"][1])
            n = lost - left - taken
            if n <= 0:
                print(f"  [no claim] {target}: loses {lost}, {left} when corrected, {taken} already claimed")
                continue
            held[target] = {"film": f, "vsyncs": [lo, hi], "explained": n, "differing": lost, "left": left,
                            "digest": film_digest(rows)}
            print(f"  [claim] {target}: {n} of {lost} differing pixels, {left} left when corrected")


# -- checks --------------------------------------------------------------------


def file_problems(causes: dict, base: dict, stills_ratchet: dict, films_ratchet: dict) -> list[str]:
    """What the committed files say against each other. No disc, no numpy."""
    bad = []
    for i, c in causes.items():
        if c.get("kind") not in KINDS:
            bad.append(f"cause {i}: kind {c.get('kind')!r} is none of {', '.join(KINDS)}")
        if c.get("method") not in ("correct", "mask"):
            bad.append(f"cause {i}: method is `correct` or `mask`")
        bad += [f"cause {i}: `{k}` is empty" for k in TEXT if not str(c.get(k, "")).strip()]
        if not base["claims"].get(i):
            bad.append(f"cause {i}: no claim. A cause nobody measured is not a reason: measure it or take the row out")
    by_still: dict[str, list[tuple[str, dict]]] = {}
    film_taken: dict[str, int] = {}
    for i, held in base["claims"].items():
        if i not in causes:
            bad.append(f"claims of {i!r}: no such row in {REGISTER.name}")
        for target, c in held.items():
            if is_film(c):
                film_taken[c["film"]] = film_taken.get(c["film"], 0) + c["explained"]
                if c["film"] not in base["films"]:
                    bad.append(f"{i} / {target}: no such film in the baseline")
                continue
            by_still.setdefault(target, []).append((i, c))
            if causes.get(i, {}).get("method") == "mask" and "mask" not in c:
                bad.append(f"{i} / {target}: a masked cause whose claim names no mask")
    bad += [f"{f}: its claims hold {n} pixels, it loses {loss(base['films'][f])}"
            for f, n in film_taken.items() if f in base["films"] and n > loss(base["films"][f])]
    for label, held in by_still.items():
        row = base["stills"].get(label)
        if row is None:
            bad.append(f"{label}: claimed, and no still of the baseline")
            continue
        if sum(c["explained"] for _, c in held) > loss(row):
            bad.append(f"{label}: its claims hold more pixels than the {loss(row)} that differ")
        if len(held) > 1:
            if any(c["px"] == "all" for _, c in held):
                bad.append(f"{label}: one cause holds every pixel and another holds some")
                continue
            seen = bytes(row.get("pixels", PIXELS) // 8)
            for i, c in held:
                bits = unpack_bits(c["px"])
                if any(a & b for a, b in zip(seen, bits)):
                    bad.append(f"{label}: {i} holds pixels another cause holds")
                seen = bytes(a | b for a, b in zip(seen, bits))
    # A loss above its ratchet's is a figure the ratchet has moved past.
    slack = RATCHET_SLACK * PIXELS
    for label, exact in stills_ratchet.items():
        row = base["stills"].get(label)
        n = (row or {}).get("pixels", PIXELS)
        if row is None:
            bad.append(f"{label}: ratcheted, and not in {BASELINE.name}")
        elif loss(row) > ((1 - exact) * n + RATCHET_SLACK * n if exact < 1 else 0):
            bad.append(f"{label}: {loss(row)} differing pixels here, {round((1 - exact) * n)} by the stills' ratchet")
    for f, b in films_ratchet.items():
        row = base["films"].get(f)
        if row is None:
            bad.append(f"{f}: ratcheted, and not in {BASELINE.name}")
        elif loss(row) > ((1 - b["exact"]) * PIXELS + slack) * row["pairs"]:
            bad.append(f"{f}: {loss(row)} differing pixels here, more than the film ratchet's {b['exact']:.4f} leaves")
    sh = shares(base["stills"], base["films"], base["claims"])
    if set(base["floors"]) != set(sh):
        bad.append("the sets' floors name other sets than the stills and films do: --bless writes them")
    bad += [f"floor of {b}: the committed rows already fail it" for b in falls(base["floors"], sh)]
    return bad


def measure(base: dict, run: Run | None, films: dict) -> tuple[dict, dict, dict, dict[str, list[str]]]:
    """The committed figures with what was run laid over them, the claims that hold, and
    every claim's verdict."""
    stills, film_rows = dict(base["stills"]), dict(base["films"])
    marks: dict[str, list[str]] = {"stale": [], "resolved": []}
    held: dict[str, dict] = {i: dict(c) for i, c in base["claims"].items()}
    for label in sorted(run.sets) if run else ():
        s = run.still(label)
        stills[label] = {"set": run.sets[label], **s.split()}
        for i, c in held.items():
            if label in c and (v := verdict(s, c[label])) != "held":
                now = int((s.claimed(c[label]) & s.differs).sum())
                marks[v].append(f"{i} / {label}: {now} of its {c[label]['explained']} pixels still differ")
                del c[label]
    for f, entry in films.items():
        film_rows[f] = film_loss(entry)
        for i, c in held.items():
            for target in [t for t, x in c.items() if is_film(x) and x["film"] == f]:
                if (v := film_verdict(entry["report"], c[target])) != "held":
                    now = sum(n for _, n in stretch(entry["report"], *c[target]["vsyncs"]))
                    marks[v].append(f"{i} / {target}: loses {now}, {c[target]['differing']} when measured")
                    del c[target]
    return stills, film_rows, held, marks


def print_shares(sh: dict[str, dict]) -> None:
    print(f"{'set':<18}{'differing':>12}{'with reason':>13}{'share':>9}{'unexplained':>13}   colour / placement / rest")
    for s in sorted(sh, key=lambda s: (s.split("/")[0] != "stills", s)):
        v = sh[s]
        print(f"{s:<18}{v['differing']:>12}{v['explained']:>13}{v['share']:>9.2%}{v['unexplained']:>13}   "
              f"{v['colour']} / {v['moved']} / {v['rest']}")


def print_ranking(causes: dict, stills: dict, films: dict, held: dict, top: int) -> None:
    by_kind: dict[str, int] = {}
    # A film and a still may share a name.
    left = {(k, t): loss(r) for k, rows in (("stills", stills), ("films", films)) for t, r in rows.items()}
    print("\ncauses, by the pixels they account for:")
    rows = []
    for i, c in held.items():
        n = sum(credit(x) for x in c.values())
        kind = causes.get(i, {}).get("kind", "?")
        by_kind[kind] = by_kind.get(kind, 0) + n
        rows.append((n, i, kind, len(c)))
        for t, x in c.items():
            key = ("films", x["film"]) if is_film(x) else ("stills", t)
            left[key] = left.get(key, 0) - credit(x)
    for n, i, kind, k in sorted(rows, reverse=True)[:top]:
        print(f"  {n:>9}  {i} ({kind}), {k} still(s) or moment(s)")
    print("  by kind: " + (", ".join(f"{k} {n}" for k, n in sorted(by_kind.items())) or "none"))
    for name, pool in (("stills", stills), ("films", films)):
        worst = sorted(((left[(name, t)], t) for t in pool if left[(name, t)] > 0), reverse=True)
        print(f"\n{len(worst)} {name} with unexplained pixels; the most:")
        for n, t in worst[:top]:
            r = pool[t]
            print(f"  {n:>9}  {t} ({r['set']}; colour {r['colour']}, placement {r['moved']}, rest {r['rest']})")


# -- self-test -----------------------------------------------------------------


def self_test() -> int:
    import numpy as np

    def frame(edits=()):
        s = Still.__new__(Still)
        s.w, s.h, s.pixels = W, H, PIXELS
        s.retail = np.full((H, W, 3), 10, np.uint8)
        s.engine = s.retail.copy()
        for (x, y), v in edits:
            s.engine[y, x] = v
        s.off = np.abs(s.retail.astype(int) - s.engine.astype(int)).max(-1)
        s.differs = s.off > 0
        return s

    ok = []
    a = frame([((3, 3), 11), ((50, 50), 20), *[((90 + i % 3, 90 + i // 3), 25) for i in range(9)]])
    ok.append(a.split() == {"colour": 1, "moved": 9, "rest": 1})
    base = {"floors": {}, "films": {}, "claims": {}, "stills": {"s": {"set": "battle", **a.split()}}}
    region = np.zeros((H, W), bool)
    region[90:93, 90:93] = True
    claim_still(base, "patch", "s", a, region, 0, 2, {})
    ok.append(base["claims"]["patch"]["s"]["explained"] == 9)
    # A second cause over the whole frame is credited with what is left only.
    claim_still(base, "all", "s", a, np.ones((H, W), bool), 0, 0, {})
    ok.append(base["claims"]["all"]["s"]["explained"] == 2)
    c = base["claims"]["patch"]["s"]
    other = frame([((3, 3), 12), *[((90 + i % 3, 90 + i // 3), 25) for i in range(9)]])
    ok.append((verdict(a, c), verdict(other, c)) == ("held", "held"))  # another pixel moved
    ok.append(verdict(frame([((90 + i % 3, 90 + i // 3), 24) for i in range(9)]), c) == "stale")
    ok.append(verdict(frame([((90 + i % 3, 90 + i // 3), 25) for i in range(8)]), c) == "stale")
    ok.append(verdict(frame([((3, 3), 11)]), c) == "resolved")
    # A correction that breaks as much as it mends is no claim.
    claim_still(base, "noise", "s", a, np.ones((H, W), bool), 11, 0, {})
    ok.append(not base["claims"].pop("noise"))
    sh = shares(base["stills"], {}, base["claims"])
    base["floors"] = floors(sh)
    ok.append(sh["stills/battle"]["share"] == 1.0)
    want = {"a": {"share": 0.5, "unexplained": 100}}
    rows = {i: {"kind": "engine-gap", "method": "correct", "what": "w", "how": "h", "evidence": "e"} for i in base["claims"]}
    ok.append(file_problems(rows, base, {"s": 0.9998}, {}) == [])
    ok.append(len(file_problems({**rows, "x": {**rows["all"]}}, base, {}, {})) == 1)  # unmeasured
    ok.append(len(file_problems({**rows, "all": {**rows["all"], "kind": "label"}}, base, {}, {})) == 1)
    ok.append(len(file_problems(rows, base, {"s": 1.0}, {})) == 1)  # the ratchet has moved past it
    ok.append(len(file_problems(rows, {**base, "floors": {}}, {}, {})) == 1)
    # A rise the check lets through keeps the floor; one it fails moves it.
    sh = {"a": {"share": 0.5, "unexplained": 101}}
    ok.append(floors(sh, want)["a"]["unexplained"] == 100)
    ok.append(floors({"a": {"share": 0.4, "unexplained": 120}}, want)["a"]["unexplained"] == 120)
    # A fixed cause lowers the share and is no fall; a lost reason is.
    ok.append(falls(want, {"a": {"share": 0.0, "unexplained": 100}}) == [])
    ok.append(len(falls(want, {"a": {"share": 0.4, "unexplained": 120}})) == 1)
    film = lambda lost: {"pairs": [{"class": "Scene", "retail_vsync": 2 * i, "exact": 1 - n / PIXELS, "step": 1.0,  # noqa: E731
                                    "moved": 0.0} for i, n in enumerate(lost)], "strict": {"moments": [{"retail_vsync": [2, 4]}]}}
    entry = lambda lost: {"f": {"set": "seru", "report": film(lost)}}  # noqa: E731
    claim_films(base, "patch", entry([5, 100, 80]), entry([5, 10, 0]), [])
    c = base["claims"]["patch"]["f:2..4"]
    ok.append((c["explained"], c["left"]) == (170, 10))
    ok.append([film_verdict(film(x), c) for x in ([9, 100, 80], [5, 100, 79], [5, 0, 0])] == ["held", "stale", "resolved"])
    print("self-test ok" if all(ok) else f"self-test FAILED: {[i for i, v in enumerate(ok) if not v]}")
    return 0 if all(ok) else 1


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--run", type=Path, help="a retail-compare --images output")
    ap.add_argument("--films", type=Path, action="append", default=[], help="a directory of film directories; its name is the set's")
    ap.add_argument("--check", action="store_true", help="fail on a stale claim or a set whose share fell")
    ap.add_argument("--check-files", action="store_true", help="disc-free: check the committed files against each other")
    ap.add_argument("--claim", metavar="ID", help="measure a cause of the register and file its claims")
    ap.add_argument("--corrected", type=Path, help="--claim: the stills with the cause corrected")
    ap.add_argument("--mask", action="append", default=[], metavar="LABEL=X,Y,W,H;...", help="--claim: the region of the cause, rectangles or @ a .npy of 224 x the still's width (320, or 640 for a hi-res display) booleans")
    ap.add_argument("--corrected-films", type=Path, action="append", default=[], help="--claim: the films with the cause corrected")
    ap.add_argument("--moment", action="append", default=[], metavar="FILM:LO..HI", help="--claim: these vsyncs, not the film's ranked moments")
    ap.add_argument("--mask-film", action="append", default=[], metavar="FILM:LO..HI=X,Y,W,H;...",
                    help="--claim: the region of the cause over these vsyncs, counted on --frames")
    ap.add_argument("--frames", type=Path, help="--mask-film: the same films run with their engine frames kept")
    ap.add_argument("--only", default="", help="--claim: only these stills, by comma")
    ap.add_argument("--bless", action="store_true", help="write the run's losses and the sets' floors; drop the claims that no longer hold")
    ap.add_argument("--top", type=int, default=20)
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    causes, base = read_files()
    if a.check_files:
        bad = file_problems(causes, base, json.loads(STILLS_RATCHET.read_text())["pixels"],
                            json.loads(FILMS_RATCHET.read_text()))
        print("\n".join(f"[reasons] {b}" for b in bad), file=sys.stderr, end="\n" if bad else "")
        if not bad:
            sh = base["floors"]
            print(f"[reasons] OK - {len(causes)} causes; with a reason: " + ", ".join(
                f"{k} {sh[k]['share']:.2%}" for k in ("stills", "films") if k in sh))
        return 1 if bad else 0

    run = Run(a.run) if a.run and (a.run / "report.json").is_file() else None
    films = load_films([d for d in a.films if d.is_dir()])
    if run is None and not films:
        if a.claim or a.bless:
            sys.exit("--claim and --bless need a run: --run or --films")
        if a.check:
            print("[skip] no stills run and no films to read")
            return 0
    if a.claim:
        if a.claim not in causes:
            sys.exit(f"{a.claim}: write its row in {REGISTER.name} first")
        if run and a.corrected:
            claim_corrected(base, a.claim, run, Run(a.corrected), {x for x in a.only.split(",") if x})
        if run and a.mask:
            claim_masked(base, a.claim, run, a.mask)
        if films and a.corrected_films:
            claim_films(base, a.claim, films, load_films(a.corrected_films, corrected=True), a.moment)
        if films and a.mask_film:
            if not a.frames:
                sys.exit("--mask-film needs --frames")
            claim_films_masked(base, a.claim, films, a.frames, a.mask_film)
        base["claims"] = {i: c for i, c in base["claims"].items() if c}
    stills, film_rows, held, marks = measure(base, run, films)
    sh = shares(stills, film_rows, held)
    print_shares(sh)
    if not a.check:
        print_ranking(causes, stills, film_rows, held, a.top)
    for k, rows in marks.items():
        for r in rows:
            print(f"  [{k}] {r}")
    if a.claim or a.bless:
        if a.bless:
            base["claims"] = {i: c for i, c in held.items() if c}
        base["stills"], base["films"] = stills, film_rows
        base["floors"] = floors(shares(stills, film_rows, base["claims"]), base["floors"])
        write_baseline(base)
        print(f"[write] {BASELINE}")
        return 0
    if a.check:
        bad = [f"stale: {r}. Measure it again (--claim), or --bless drops it" for r in marks["stale"]]
        bad += falls(base["floors"], sh)
        print("\n".join(f"  [fall] {b}" for b in bad) or
              f"[reasons] holds: {sum(len(c) for c in held.values())} claims of {len(held)} causes")
        return 1 if bad else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())

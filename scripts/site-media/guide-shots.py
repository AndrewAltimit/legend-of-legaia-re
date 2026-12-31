#!/usr/bin/env python3
"""Guide pictures: the user guides' screenshots, shot from the port and the site.

Reads the `[[guide]]` rows of `media.toml` beside this file. Each row shoots
one picture (or a few, side by side) into `site/img/guides/<file>`: a JPEG, or
a palette PNG for a flat UI screen (`file` ending `.png`, `colors` default 256). The kinds:

  launcher  the desktop launcher's first frame (`LEGAIA_LAUNCHER_SCREENSHOT`)
            under `xvfb-run`, with `HOME` on a scratch folder that holds the
            disc as `Downloads/Legend of Legaia (USA)/...`, so no real home
            folder or user name is in the picture
  engine    a `legaia-engine play-window` run, its frame at `tick`
            (site-media.py's runs: `scene`, `args`, `pad`, `keys`, `to`)
  page      a site page or a public web page in headless Chromium
            (`guide-browser.mjs`)
  android   PNGs that `android-shots.py` wrote from an emulator

    scripts/site-media/guide-shots.py                    # every row
    scripts/site-media/guide-shots.py --only newgame-rules,play-page
    scripts/site-media/guide-shots.py --no-shoot         # re-compose from the cache

Raw shots go under `--work` (default `captures/site-media/guides/`, gitignored:
game frames are rendered from the disc). Needs `LEGAIA_DISC_BIN`, the
`legaia-engine` binary (`LEGAIA_ENGINE_BIN`, default `target/release/`),
xvfb-run, playwright-core (see `scripts/ci/browser-session.mjs`) and Pillow.

Row fields beyond the kind's own: `file` under site/img/guides/, `crop`
[x, y, w, h] in the raw shot's pixels (or `panels`, a list of `{ shot, crop }`
set side by side on the page's dark ground), `width` (the picture is scaled
down to it), `quality` (JPEG, lowered until the file is under `max_bytes`,
default 120 KB).
"""
import argparse
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
spec = importlib.util.spec_from_file_location("site_media", HERE / "site-media.py")
sm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sm)
DISC_DIR = "Legend of Legaia (USA)"
DISC_NAME = "Legend of Legaia (USA).bin"
GROUND = (16, 16, 22)


def log(msg):
    print(f"guide-shots: {msg}", file=sys.stderr, flush=True)


def shoot_launcher(row, raw):
    """The launcher's first frame, on a scratch home: `settings` "none" (the
    first run, which finds the disc in Downloads), "no-disc" (a first run
    that finds none) or "disc" (the disc chosen before); `env` adds the launcher's screenshot switches."""
    disc = os.environ.get("LEGAIA_DISC_BIN")
    if not disc:
        sys.exit("guide-shots: LEGAIA_DISC_BIN unset")
    # The header shows the version: a player looks for it among the releases.
    version = subprocess.run([str(sm.ENGINE), "--version"], capture_output=True, text=True).stdout.split()
    if not version or version[-1].startswith("0."):
        sys.exit(f"guide-shots: {sm.ENGINE} is a development build ({' '.join(version)}); "
                 "build it with LEGAIA_RELEASE_VERSION set to the latest release or the next one")
    home = raw.parent / f"{row['name']}.home"
    shutil.rmtree(home, ignore_errors=True)
    (home / "Downloads" / DISC_DIR).mkdir(parents=True)
    staged = home / "Downloads" / DISC_DIR / DISC_NAME
    if row.get("settings") != "no-disc":
        staged.symlink_to(Path(disc).resolve())
    if row.get("settings", "none") == "disc":
        cfg = home / ".config/legaia-engine"
        cfg.mkdir(parents=True)
        (cfg / "launcher.toml").write_text(f'disc = "{staged}"\nrecent_discs = ["{staged}"]\n')
    # The update check runs only from an archive's command-line-tools folder.
    tools = home / "app/command-line-tools"
    tools.mkdir(parents=True)
    shutil.copy(sm.ENGINE, tools / "legaia-engine")
    env = {k: v for k, v in os.environ.items() if k != "LEGAIA_DISC_BIN"}
    env.update(HOME=str(home), XDG_CONFIG_HOME=str(home / ".config"),
               XDG_DATA_HOME=str(home / ".local/share"), XMODIFIERS="@im=none",
               LEGAIA_LAUNCHER_SCREENSHOT=str(raw), **row.get("env", {}))
    sm.run(["timeout", "120", "xvfb-run", "-a", "-s", "-screen 0 1920x1080x24",
            *sm.scope([str(tools / "legaia-engine")])], env=env, cwd=home,
           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    shutil.rmtree(home, ignore_errors=True)


def shoot_engine(row, raw, defaults):
    out = raw.parent / f"{row['name']}.frames"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    sm.shoot_engine(row, out, defaults)
    shutil.copy(sm.frame_at(out, row["tick"]), raw)
    shutil.rmtree(out, ignore_errors=True)
    shutil.rmtree(out.parent / (out.name + ".run"), ignore_errors=True)


def shoot_pages(rows, work):
    shots = []
    for r in rows:
        s = {k: r[k] for k in ("url", "viewport", "scheme", "steps", "clip", "pad", "disc") if k in r}
        s["name"] = r["name"]
        shots.append(s)
    spec_file = work / "pages.json"
    spec_file.write_text(json.dumps({"site": str(REPO / "site"), "repo": str(REPO), "shots": shots}))
    sm.run(["node", str(HERE / "guide-browser.mjs"), str(spec_file), str(work)])


def compose(row, work, dest):
    if "panels" in row:
        parts = []
        for p in row["panels"]:
            im = Image.open(work / f"{p['shot']}.png").convert("RGB")
            if "crop" in p:
                x, y, w, h = p["crop"]
                im = im.crop((x, y, x + w, y + h))
            parts.append(im)
        h = min(p.height for p in parts)
        parts = [p.resize((round(p.width * h / p.height), h), Image.LANCZOS) for p in parts]
        gap = row.get("gap", 24)
        im = Image.new("RGB", (sum(p.width for p in parts) + gap * (len(parts) - 1), h), GROUND)
        x = 0
        for p in parts:
            im.paste(p, (x, 0))
            x += p.width + gap
    else:
        im = Image.open(work / f"{row.get('shot', row['name'])}.png").convert("RGB")
        if "crop" in row:
            x, y, w, h = row["crop"]
            im = im.crop((x, y, x + w, y + h))
    if "width" in row and im.width > row["width"]:
        im = im.resize((row["width"], round(im.height * row["width"] / im.width)), Image.LANCZOS)
    budget = row.get("max_bytes", 120_000)
    if dest.suffix == ".png":
        # Flat UI (the launcher, the phone's dialogs): a palette PNG is a
        # fraction of a JPEG's size and keeps the lettering sharp.
        q = row.get("colors", 256)
        im.quantize(colors=q, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).save(dest, optimize=True)
    else:
        for q in range(row.get("quality", 85), 40, -5):
            im.save(dest, quality=q, optimize=True, progressive=True)
            if dest.stat().st_size <= budget:
                break
    log(f"{dest.relative_to(REPO)}: {im.width}x{im.height}, {dest.stat().st_size} bytes (q {q})")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--manifest", type=Path, default=HERE / "media.toml")
    ap.add_argument("--work", type=Path, default=REPO / "captures/site-media/guides")
    ap.add_argument("--only", help="comma-separated row names")
    ap.add_argument("--no-shoot", action="store_true", help="compose from the cached shots only")
    a = ap.parse_args()
    a.work = a.work.resolve()
    a.work.mkdir(parents=True, exist_ok=True)
    m = tomllib.loads(a.manifest.read_text())
    rows = [r for r in m.get("guide", []) if not a.only or r["name"] in a.only.split(",")]
    out_dir = REPO / "site/img/guides"

    if not a.no_shoot:
        pages = [r for r in rows if r["kind"] == "page"]
        if pages:
            shoot_pages(pages, a.work)
        for r in rows:
            raw = a.work / f"{r['name']}.png"
            if r["kind"] == "launcher":
                log(f"launcher {r['name']}")
                shoot_launcher(r, raw)
            elif r["kind"] == "engine":
                log(f"engine {r['name']}")
                shoot_engine(r, raw, m["defaults"])
    for r in rows:
        work = a.work / "android" if r["kind"] == "android" else a.work
        compose(r, work, out_dir / r["file"])


if __name__ == "__main__":
    main()

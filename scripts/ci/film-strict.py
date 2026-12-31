#!/usr/bin/env python3
"""Rank the cast-sequence films' worst moments across a set, on the strict pixel scores.

    scripts/ci/film-strict.py captures/films/seru captures/films/enemy
    scripts/ci/film-strict.py captures/films/enemy --forced captures/films/enemy-forced --out strict.tsv
    scripts/ci/film-strict.py captures/films/enemy-forced --check baseline.json
    scripts/ci/film-strict.py --self-test

Each argument is a directory of film directories whose `report.json` carries the `strict`
section (`legaia-engine cast-sequence-score`). Printed, per directory: the films, pairs,
mean and median `exact` and `step`, `within` beside them, and the identical pairs; then one
list of the worst moments over every film, and one of the `rand()` splits, each the first
pass where the engine drew another count of words than retail.

`--forced` pairs a free directory with the same films run on `--rand-force`, retail's word
on every pass: the difference of the two scores is what the engine's random stream costs.
The splits are still read off the free run's first one and every one of the forced run's.

A film whose configuration is not the strict one (`strict.config.problems`) is listed and
left out of every number. `--out` writes the whole moment list as TSV, `--bless` a baseline
of the films' forced means and `--check` holds a run to one: a film may lose at most
`MARGIN` of `exact` or `step`, may not gain a moment ranked `NEW_MOMENT` above its worst,
and may not hold fewer frames identical to retail's than it did. A baseline blessed with
`identical_at` (each identical scene pair's retail vsync) also fails a film any of whose
identical frames is no longer identical, even when another frame became identical in its
place: a frame identical to retail's stays identical.

    scripts/ci/film-strict.py --gate --out target/film-strict --jobs 8

is the full gate's step: it films `GATE_SETS` on retail's steps and words (engine side
only, from the recordings on this machine), then checks them against `BASELINE`. It prints
`[skip]` when none of the recordings is here and fails when only some are. `--propose`
writes the films as a candidate beside it.

    scripts/ci/film-strict.py --gate --only FILM,FILM --out DIR
    scripts/ci/film-strict.py --gate --only FILM --engine-env K=V --out FIXED

films some of the gate's films the same way; `--engine-env` films them with a cause
corrected, the run `pixel-reasons.py --corrected-films` measures a claim on. Such a film
is strict but for the setting it names, which `load(root, corrected=True)` lets through,
and it is checked against no baseline. `--sets strike,item` films other sets of
`film-sets/` the same way; a film without a baseline row is scored and not held.

    scripts/ci/film-strict.py --gate --page --only FILM,FILM --out DIR

films the browser play page over the same games (`cast-sequence.py --page`) and lists how far
its frames stand from the window's, worst film first, with both hosts' scores against retail;
the films are held to `PAGE_BASELINE` where that exists. See `docs/tooling/cast-sequence-oracle.md` ("The strict film score").
"""

from __future__ import annotations

import argparse
import concurrent.futures
import functools
import json
import os
import shlex
import statistics
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import film_reuse  # noqa: E402

# A film's loss that fails `--check`. The films are deterministic (two runs of one
# binary score the same to the last digit), so the margin buys no noise: it lets a
# change that moves one film's rounding through and stops one that moves its picture.
REPO = Path(__file__).resolve().parents[2]
BASELINE = REPO / "scripts" / "ci" / "film-strict-baseline.json"
PAGE_BASELINE = REPO / "scripts" / "ci" / "film-page-baseline.json"
DRIVER = REPO / "scripts" / "ci" / "cast-sequence.py"
GATE_SETS = ("seru", "enemy", "arts", "strike", "item", "reaction", "situations")
# The sets `PAGE_BASELINE`'s films come from.
PAGE_SETS = (*GATE_SETS, "battle-end")
# Of the strike set the gate films one fight a battle stage, and every fight a shared rule was read
# from (a double hit, a floor ring, a death, a spun backdrop); `--sets strike` films all 170.
GATE_FILMS = {"strike": frozenset(f"{n}_strike" for n in """
    balden_swordie_v2 bubu2_wailing_bird bylon_theeder_v2 cave01_red_piura chitei2_gilium deene_garnet
    deroa_iota_v2 dohaty_dohati dolk_drake_ghost doman_killer_wolf garmel_zeto geremi_kabuki_rat
    jagaroom_van_saryu jou_spoon_v3 jou_cort_181 jouind_gilium_lv3 kor_shade kor_gaza_166 korb2_ghost_knight
    map01_ostrich map01_gobu_gobu map02_wolf map02_hell_s_trigger map02_killer_bison map03_speed_wolf
    map03_death_trigger map03_scale_lizard map03_heavy_grude map03_acid_slime nilboa_che_delilas
    nilboa_lucifer noaru_songi retockin_skull_knight retona_lip_king rikuroa_caruban rikuroa2_pump_bat
    ropeway_curry_devil rugi_slippery rugi_puera_v2 stone_zenoir_v2 taiku_topaz teien_berserker
    tower_guardian town01_tetsu tunnela_mad_bird tunnelb_stone_lizard tunnelc_freed uru2_nurga vell_lippian
    vozz_viguro
""".split())}
# Where a film whose line names no recording (`--retail-from`) keeps its own.
RECORDINGS = ("captures/w48-A2/rec/enemy", "captures/w48-A2/rec/enemy2", "captures/w48-A2/rec/seru", "captures/film-retail",
              "captures/film-retail/_w69-battle-end")
# The shell's settings a film may see; any other would reach the engine and void the score.
KEPT_ENV = ("LEGAIA_DISC_BIN", "LEGAIA_CAST_SEQ_EXE", "LEGAIA_FILM_LIBRARY", "LEGAIA_EXTRACTED_DIR", "LEGAIA_SAVES_LIBRARY",
            "LEGAIA_DIAG_PAGE_FILM_GL", "LEGAIA_DIAG_PAGE_FILM_INSPECT", "LEGAIA_DIAG_PAGE_FILM_TICKS")
MARGIN = 0.002
# How far past a film's worst moment a new one may rank.
NEW_MOMENT = 0.05


def key_name(key) -> str:
    (kind, value), = key.items()
    return f"state {value:#04x}" if kind == "State" else f"{'arm' if kind == 'Module' else 'capture arm'} {value}"


# The one problem a correction run's films carry: the setting that corrected the cause.
OVERRIDE = "engine override_env is "


def load(root: Path, corrected: bool = False) -> tuple[dict[str, dict], dict[str, list[str]]]:
    """The strict films under `root`, and the rest with why. `corrected`: a film strict but
    for its `--engine-env` setting counts too."""
    films, refused = {}, {}
    for d in sorted(p for p in root.iterdir() if p.is_dir()):
        try:
            r = json.loads((d / "report.json").read_text())
        except (OSError, ValueError):
            refused[d.name] = ["no report.json"]
            continue
        s = r.get("strict")
        if s is None:
            refused[d.name] = ["scored before the strict section"]
        elif [p for p in s["config"]["problems"] if not (corrected and p.startswith(OVERRIDE))]:
            refused[d.name] = s["config"]["problems"]
        elif s["pairs"]:
            films[d.name] = r
        else:
            refused[d.name] = ["no scene pair"]
    return films, refused


def summary(films: dict[str, dict]) -> dict:
    """Set means: films weigh alike; the medians are over every scene pair."""
    pairs = [p for r in films.values() for p in r["pairs"] if p["class"] == "Scene"]
    strict = [r["strict"] for r in films.values()]
    mean = lambda v: sum(v) / len(v) if v else 0.0  # noqa: E731
    med = lambda k: statistics.median([p[k] for p in pairs]) if pairs else 0.0  # noqa: E731
    return {
        "films": len(films), "pairs": len(pairs),
        "within": mean([r["mean_within"] for r in films.values()]),
        "exact": mean([s["mean_exact"] for s in strict]), "median_exact": med("exact"),
        "step": mean([s["mean_step"] for s in strict]), "median_step": med("step"),
        "identical": sum(s["identical"] for s in strict),
        "same_word": sum(s["same_word"][0] for s in strict), "worded": sum(s["same_word"][1] for s in strict),
    }


def moment_rows(films: dict[str, dict]) -> list[dict]:
    rows = [{"film": f, **m} for f, r in films.items() for m in r["strict"]["moments"]]
    rows.sort(key=lambda m: -m["rank"])
    return rows


def split_rows(films: dict[str, dict]) -> list[dict]:
    """Every split a film's run proves: all of a forced run's, the first of a free one's."""
    out = []
    for f, r in films.items():
        s = r["strict"]
        forced = s["config"]["engine"].get("rand") == "forced"
        if s["rand"]["opened_apart"] and not forced:
            continue
        out += [{"film": f, **x} for x in (s["rand"]["splits"] if forced else s["rand"]["splits"][:1])]
    return out


def split_text(x: dict) -> str:
    if x["run_passes"]:
        return f"{x['run_passes'][0]} passes on retail, {x['run_passes'][1]} on the engine"
    n = lambda d: "?" if d is None else d  # noqa: E731
    return f"{n(x['retail_draws'])} draws on retail, {n(x['engine_draws'])} on the engine"


COLUMNS = ("rank", "film", "key", "retail_vsync", "engine_tick", "vsyncs", "passes", "worst_vsync", "worst_tick",
           "exact", "step", "within", "mean_exact", "mean_step", "shift", "same_word")


def cell(m: dict, c: str) -> str:
    v = m[c]
    if c == "key":
        return key_name(v)
    if c in ("retail_vsync", "engine_tick"):
        return f"{v[0]}..{v[1]}"
    if c == "same_word":
        return f"{v[0]}/{v[1]}"
    return "-" if v is None else f"{v:.4f}" if isinstance(v, float) else str(v)


def dump(baseline: dict[str, dict]) -> str:
    """The baseline as text: a key a line, a film's list of vsyncs on one."""
    films = [f" {json.dumps(f)}: {{\n" + ",\n".join(f"  {json.dumps(k)}: {json.dumps(v)}" for k, v in sorted(r.items()))
             + "\n }" for f, r in sorted(baseline.items())]
    return "{\n" + ",\n".join(films) + "\n}\n"


def identical_at(r: dict) -> list[int]:
    """The retail vsyncs of a film's scene pairs with every pixel retail's."""
    return sorted({p["retail_vsync"] for p in r["pairs"]
                   if p["class"] == "Scene" and p.get("exact") == 1.0 and "retail_vsync" in p})


def baseline_of(films: dict[str, dict]) -> dict:
    return {f: {"exact": round(r["strict"]["mean_exact"], 4), "step": round(r["strict"]["mean_step"], 4),
                "worst": round(max((m["rank"] for m in r["strict"]["moments"]), default=0.0), 3),
                "rand": r["strict"]["config"]["engine"].get("rand"), "steps": r["strict"]["config"]["engine"].get("steps"),
                "identical": r["strict"]["identical"], "pairs": r["strict"]["pairs"],
                "identical_at": identical_at(r)} for f, r in films.items()}


def check(base: dict, films: dict[str, dict]) -> list[str]:
    now, bad = baseline_of(films), []
    for f, b in sorted(base.items()):
        n = now.get(f)
        if n is None:
            bad.append(f"{f}: not measured, or not a strict score")
            continue
        if (n["rand"], n["steps"]) != (b["rand"], b["steps"]):
            bad.append(f"{f}: ran on {n['rand']} words and {n['steps']} steps, the baseline on {b['rand']} and {b['steps']}")
            continue
        for k in ("exact", "step"):
            if n[k] < b[k] - MARGIN - 1e-9:
                bad.append(f"{f}: {k} {b[k]:.4f} -> {n[k]:.4f}")
        if n["identical"] < b["identical"]:
            bad.append(f"{f}: identical frames {b['identical']} -> {n['identical']}")
        lost = sorted(set(b.get("identical_at", ())) - set(n["identical_at"]))
        if lost:
            shown = ", ".join(map(str, lost[:8])) + (" ..." if len(lost) > 8 else "")
            bad.append(f"{f}: {len(lost)} frame(s) identical to retail's are not any more (retail vsync {shown})")
        if n["worst"] > b["worst"] + NEW_MOMENT + 1e-9:
            bad.append(f"{f}: worst moment {b['worst']:.3f} -> {n['worst']:.3f}")
    return bad


def recording(name: str, args: list[str]) -> Path | None:
    """The finished retail recording of a film of a set, if this machine holds it."""
    named = [REPO / args[args.index("--retail-from") + 1]] if "--retail-from" in args else []
    for d in named or [REPO / r / name / "retail" for r in RECORDINGS]:
        if (d / "done.txt").is_file():
            return d.resolve()
    return None


@functools.lru_cache
def main_checkout() -> Path:
    """The tree this one is a worktree of, whose extracted disc the driver falls back to."""
    r = subprocess.run(["git", "-C", str(REPO), "rev-parse", "--git-common-dir"], capture_output=True, text=True)
    return (REPO / r.stdout.strip()).resolve().parent if r.returncode == 0 else REPO


def film_inputs(args: list[str], rec: Path, env: dict, engine_env: tuple[str, ...]) -> dict[str, str] | None:
    """The digests of what a film is made from ([`film_reuse.inputs`])."""
    built = REPO / "target" / "release-test"
    library = Path(env.get("LEGAIA_FILM_LIBRARY") or REPO / "saves" / "library")
    return film_reuse.inputs(REPO, Path(env.get("LEGAIA_CAST_SEQ_EXE") or built / "legaia-engine"), built / "pcsxr-state", DRIVER,
                             [*args, *(f"--engine-env={kv}" for kv in engine_env)], rec, env,
                             [REPO / "extracted", main_checkout() / "extracted"], library)


def film(name: str, args: list[str], rec: Path, out: Path, engine_env: tuple[str, ...] = (), page: bool = False,
         reuse: Path | None = None) -> str | None:
    """Film one cast on retail's steps and words, or take it over from the earlier run under `reuse`
    where nothing it is made from has changed. The failure, or `None`."""
    d = out / name
    env = {k: v for k, v in os.environ.items() if not k.startswith("LEGAIA_") or k in KEPT_ENV}
    env.setdefault("XMODIFIERS", "@im=none")
    key = None if page else film_inputs(args, rec, env, engine_env)
    if reuse:
        why = film_reuse.refusal(reuse / out.name / name, key)
        print(f"[reuse] {name}: {f'filmed, {why}' if why else 'taken over'}", flush=True)
        if why is None:
            film_reuse.take(reuse / out.name / name, d)
            return None
    d.mkdir(parents=True, exist_ok=True)
    # A report left by an earlier run would answer for a film that no longer records.
    for r in ("report.json", film_reuse.KEY, "page/pair.json"):
        (d / r).unlink(missing_ok=True)
    if (d / "retail").is_symlink():
        (d / "retail").unlink()
    (d / "retail").symlink_to(rec)
    line = args
    if "--retail-from" in args:
        i = args.index("--retail-from")
        args = args[:i] + args[i + 2:]
    with open(d / "film.log", "w") as log:
        rc = subprocess.run([sys.executable, str(DRIVER), *args, "--retail-steps", "--rand-force", "--no-build",
                             "--engine-only", *(["--page"] if page else []), *(x for kv in engine_env for x in ("--engine-env", kv)),
                             "--out", str(d)], cwd=REPO, env=env, stdout=log,
                            stderr=subprocess.STDOUT).returncode
    # The report holds the scores, `moments.png` the pictures worth a look; a set's frames are tens of gigabytes.
    for f in [*(d / "engine").glob("e_*.png"), *(d / "page").glob("**/e_*.png")]:
        f.unlink()
    # Without its frames the recording cannot stand in for the next run's.
    (d / "engine-key.txt").unlink(missing_ok=True)
    if rc != 0 or not (d / "report.json").is_file():
        return f"{name}: exit {rc}, see {d / 'film.log'}"
    # An input that moved while the film ran leaves it without a key.
    if key == film_inputs(line, rec, env, engine_env):
        film_reuse.note(d, key)
    return None


def set_films(sets: tuple[str, ...]) -> list[tuple[str, list[str], str]]:
    """The films of `sets` as (film, its line, set); the gate's own sets keep their `GATE_FILMS`."""
    kept = GATE_FILMS if sets == GATE_SETS else {}
    lines = [(name, shlex.split(line.split("#", 1)[0])) for name in sets
             for line in (REPO / "scripts" / "ci" / "film-sets" / f"{name}.txt").read_text().splitlines()]
    return [(w[0], w, name) for name, w in lines if w and w[0] in kept.get(name, {w[0]})]


def film_gate(out: Path, jobs: int, only: set[str] = frozenset(),
              engine_env: tuple[str, ...] = (), sets: tuple[str, ...] = GATE_SETS, page: bool = False,
              reuse: Path | None = None) -> tuple[list[Path], list[str]] | None:
    """Film the gate's sets (or `sets`), or the films `only` names. `None` when no recording
    of them is on this machine."""
    todo, bad = [], []
    # A film asked for by name need not be one of the gate's own strikes.
    for film_name, words, name in set_films(list(sets) if only else sets):
        if not only or film_name in only:
            rec = recording(film_name, words[1:])
            todo.append((film_name, words[1:], rec, out / name))
            if rec is None:
                bad.append(f"{film_name}: no recording on this machine")
    if unknown := only - {t[0] for t in todo}:
        sys.exit(f"--only: not a film of {', '.join(sets)}: {', '.join(sorted(unknown))}")
    if len(bad) == len(todo):
        return None
    # Built once here: the films run at once on `--no-build`, and each reads its state through `pcsxr-state`.
    engine = ["-p", "legaia-page-film", "--bin", "legaia-page-film"] if page else ["-p", "legaia-engine-shell",
        "--features", "legaia-engine-shell/oracles", "--bin", "legaia-engine"]
    if os.environ.get("LEGAIA_CAST_SEQ_EXE"):
        engine = []
    subprocess.run(["cargo", "build", "--profile", "release-test", "-p", "psx-pcsx-redux", "--bin", "pcsxr-state",
                    *engine], cwd=REPO, check=True)
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        bad += [b for b in pool.map(lambda t: film(*t, engine_env, page, reuse), [t for t in todo if t[2]]) if b]
    return [out / name for name in sets if (out / name).is_dir()], bad


def page_check(base: dict, films: dict[str, dict]) -> list[str]:
    """The falls of the page's films: `exact` and `step` against the window's frames."""
    bad = []
    for f, b in sorted(base.items()):
        if f not in films:
            bad.append(f"{f}: not filmed on the page")
            continue
        for k in ("exact", "step", "worst"):
            if films[f][k] < b[k] - MARGIN - 1e-9:
                bad.append(f"{f}: page {k} {b[k]:.4f} -> {films[f][k]:.4f}")
    return bad


def page_report(dirs: list[Path], bad: list[str], only: set[str], propose: Path | None, top: int) -> int:
    """List the page's films, worst first, and hold them to `PAGE_BASELINE`."""
    films, retail = {}, {}
    for d in sorted(p for root in dirs for p in root.iterdir() if p.is_dir()):
        try:
            pair = json.loads((d / "page" / "pair.json").read_text())
        except (OSError, ValueError):
            continue
        sides = [json.loads(r.read_text())["strict"]["mean_step"] for s in ("", "window")
                 if (r := d / "page" / s / "report.json").is_file()]
        films[d.name] = {"exact": round(pair["exact"], 4), "step": round(pair["step"], 4), "frames": pair["frames"],
                         "identical": pair["identical"],
                         "worst": round(pair["lowest"], 4)}
        retail[d.name] = sides, [w["tick"] for w in pair["worst"][:3]]
    print(f"\n{len(films)} films of the page: exact / step against the window, the worst frame's step, frames identical; "
          "step against retail, page and window:")
    for f, r in sorted(films.items(), key=lambda x: x[1]["step"])[:max(top, len(only))]:
        sides, ticks = retail[f]
        print(f"  {f}: {r['exact']:.4f} / {r['step']:.4f}  worst {r['worst']:.4f} at {ticks}  {r['identical']}/{r['frames']}"
              f"; retail {' '.join(f'{s:.4f}' for s in sides) or 'not scored'}")
    if propose:
        propose.write_text(json.dumps(films, indent=1, sort_keys=True) + "\n")
        print(f"[write] {propose}: {len(films)} films")
    if PAGE_BASELINE.is_file():
        held = json.loads(PAGE_BASELINE.read_text())
        bad = bad + page_check({f: b for f, b in held.items() if not only or f in only}, films)
    print("\n".join(f"  [fall] {b}" for b in bad) or "[film-strict] no film of the page fell")
    return 1 if bad else 0


def self_test() -> int:
    def film(exact, rank, rand="forced", problems=(), identical=0, same_at=()):
        pairs = [{"class": "Scene", "exact": exact, "step": exact, "retail_vsync": 1}]
        pairs += [{"class": "Scene", "exact": 1.0, "step": 1.0, "retail_vsync": v} for v in same_at]
        return {"mean_within": 1.0, "pairs": pairs,
                "strict": {"pairs": 1, "mean_exact": exact, "mean_step": exact, "identical": identical, "same_word": [1, 1],
                           "config": {"engine": {"rand": rand, "steps": "retail"}, "problems": list(problems)},
                           "rand": {"opened_apart": False, "splits": [{"n": 1}, {"n": 2}]},
                           "moments": [{"rank": rank}]}}
    base = baseline_of({"a": film(0.9, 0.5)})
    held = {"a": {"exact": 0.99, "step": 0.995, "worst": 0.98}}
    ok = (page_check(held, {"a": {"exact": 0.9885, "step": 0.996, "worst": 0.98}}) == []
          and len(page_check(held, {"a": {"exact": 0.99, "step": 0.99, "worst": 0.9}})) == 2
          and len(page_check(held, {})) == 1
          and check(base, {"a": film(0.8985, 0.54)}) == []
          and len(check(base, {"a": film(0.89, 0.5)})) == 2
          and len(check(base, {"a": film(0.9, 0.6)})) == 1
          and len(check(base, {"a": film(0.9, 0.5, "free")})) == 1
          and len(check(base, {})) == 1
          and len(check(baseline_of({"a": film(0.9, 0.5, identical=3)}), {"a": film(0.9, 0.5, identical=2)})) == 1
          # A frame that was identical must stay so, even when another takes its place in the count.
          and len(check(baseline_of({"a": film(0.9, 0.5, identical=2, same_at=(10, 20))}),
                        {"a": film(0.9, 0.5, identical=2, same_at=(10, 30))})) == 1
          and check(baseline_of({"a": film(0.9, 0.5, identical=2, same_at=(10, 20))}),
                    {"a": film(0.9, 0.5, identical=3, same_at=(10, 20, 30))}) == []
          # A baseline blessed before the list existed checks the count only.
          and check({"a": {k: v for k, v in baseline_of({"a": film(0.9, 0.5, same_at=(10,))})["a"].items()
                           if k != "identical_at"}}, {"a": film(0.9, 0.5)}) == []
          and json.loads(dump({"b": {"identical_at": [1, 2]}, "a": {"exact": 1.0}}))
          == {"b": {"identical_at": [1, 2]}, "a": {"exact": 1.0}}
          and len(set_films(("strike",))) > len([f for f in set_films(GATE_SETS) if f[2] == "strike"]) == len(GATE_FILMS["strike"])
          and len(split_rows({"a": film(1, 0), "b": film(1, 0, "free")})) == 3
          and [m["film"] for m in moment_rows({"a": film(1, 0.1), "b": film(1, 0.2)})] == ["b", "a"])
    ok = film_reuse.self_test() and ok
    print("self-test ok" if ok else "self-test FAILED")
    return 0 if ok else 1


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("dirs", nargs="*", type=Path, help="directories of film directories")
    ap.add_argument("--forced", action="append", default=[], type=Path,
                    help="the same films on --rand-force, one per directory in order")
    ap.add_argument("--top", type=int, default=20)
    ap.add_argument("--out", type=Path, help="write every moment as TSV; with --gate, the directory of the films")
    ap.add_argument("--gate", action="store_true", help="film the gate's sets into --out, then check them")
    ap.add_argument("--jobs", type=int, default=8, help="with --gate: films at once")
    ap.add_argument("--only", default="", metavar="FILM,..", help="with --gate: film these films only")
    ap.add_argument("--sets", default="", metavar="SET,..",
                    help="with --gate: film these film-sets/*.txt sets instead of the gate's; a film with no baseline row is only scored")
    ap.add_argument("--engine-env", action="append", default=[], metavar="K=V",
                    help="with --gate: film with this setting, a correction run (checked against no baseline)")
    ap.add_argument("--page", action="store_true",
                    help="with --gate: film the browser play page too, and rank and hold its scores")
    ap.add_argument("--reuse", type=Path, metavar="DIR",
                    help="with --gate, between merges only: take over from an earlier run's --out every film whose engine, "
                         "recording, state, line, settings, disc and scripts are all unchanged (film_reuse.py)")
    ap.add_argument("--propose", type=Path, metavar="JSON", help="with --gate: write a candidate baseline")
    ap.add_argument("--bless", type=Path, metavar="JSON", help="write the films as a baseline")
    ap.add_argument("--check", type=Path, metavar="JSON", help="hold the films to a baseline; exit 1 on a loss")
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    unfilmed: list[str] = []
    if a.reuse and not a.gate:
        sys.exit("--reuse goes with --gate")
    if a.gate:
        if not a.out:
            sys.exit("--gate needs --out")
        if a.reuse and (a.propose or a.bless or a.page):
            sys.exit("--reuse: a baseline and the page's films are measured, not taken over")
        only = {f for f in a.only.split(",") if f}
        sets = tuple(s for s in a.sets.split(",") if s) or GATE_SETS
        if a.page:
            exe = os.environ.get("LEGAIA_CAST_SEQ_EXE")
            if exe and not Path(exe).name.startswith("legaia-page-film"):
                sys.exit(f"--page: LEGAIA_CAST_SEQ_EXE is {exe}, which lends the page no frames; unset it, or name a legaia-page-film")
            if not only and not a.sets and PAGE_BASELINE.is_file():
                # The page's own films, which the gate's sets hold only part of.
                only, sets = set(json.loads(PAGE_BASELINE.read_text())), PAGE_SETS
        if (filmed := film_gate(a.out, a.jobs, only, tuple(a.engine_env), sets, a.page, a.reuse)) is None:
            print("[skip] none of the gate's recordings is on this machine")
            return 0
        a.dirs, unfilmed = filmed
        if a.page:
            return page_report(a.dirs, unfilmed, only, a.propose, a.top)
        a.check = BASELINE if BASELINE.is_file() and not a.engine_env else None
        a.bless, a.out = a.propose, a.out / "moments.tsv"
    every: dict[str, dict] = {}
    forced_all: dict[str, dict] = {}
    for i, root in enumerate(a.dirs):
        films, refused = load(root, corrected=bool(a.engine_env))
        named = [(root.name, films)]
        if i < len(a.forced):
            forced, refused_f = load(a.forced[i])
            both = films.keys() & forced.keys()
            named = [(f"{root.name} (free)", {f: films[f] for f in both}),
                     (f"{a.forced[i].name} (forced)", {f: forced[f] for f in both})]
            forced_all.update(forced)
            refused |= {f"{f} (forced)": w for f, w in refused_f.items()}
        for name, s in named:
            m = summary(s)
            print(f"[film-strict] {name}: {m['films']} films, {m['pairs']} pairs: exact {m['exact']:.4f} (median "
                  f"{m['median_exact']:.4f}), step {m['step']:.4f} (median {m['median_step']:.4f}), within "
                  f"{m['within']:.4f}, identical {m['identical']}, on retail's word {m['same_word']}/{m['worded']}")
        for f, why in refused.items():
            print(f"  [not strict] {f}: {'; '.join(why)}")
        every.update(films)
    if a.gate and not every:
        # The recordings are here, so this is a broken run and not a skip.
        print("\n".join(f"  [fall] {b}" for b in unfilmed or ["no film gave a strict report"]))
        return 1
    if not every:
        print("[skip] no strict film reports under the given directories")
        return 0
    # The forced run is the main one where it exists: it ranks drawing and timing.
    main_run = {**every, **forced_all}
    moments = moment_rows(main_run)
    print(f"\n{len(moments)} moments; the worst {min(a.top, len(moments))}:")
    for m in moments[:a.top]:
        print("  " + "  ".join(cell(m, c) for c in COLUMNS[:12]) + (f"  shift {m['shift']:+}" if m["shift"] else ""))
    splits = split_rows(main_run)
    print(f"\n{len(splits)} rand() splits in {len({x['film'] for x in splits})} films:")
    for x in splits[:a.top]:
        print(f"  {x['film']}  {key_name(x['key'])} pass {x['ordinal']}  vsync {x['retail_vsync']} tick "
              f"{x['engine_tick']}: {split_text(x)}")
    if a.out:
        with open(a.out, "w") as f:
            f.write("\t".join(COLUMNS) + "\n")
            f.writelines("\t".join(cell(m, c) for c in COLUMNS) + "\n" for m in moments)
            print(f"\n[write] {a.out}: {len(moments)} moments")
    if a.bless:
        a.bless.write_text(dump(baseline_of(main_run)))
        print(f"[write] {a.bless}: {len(main_run)} films")
    if a.check:
        held = json.loads(a.check.read_text())
        if a.gate:
            # The baseline holds more sets than one run films.
            asked = only or {f for f, _, _ in set_films(sets)}
            if left := len(held.keys() - asked):
                print(f"[film-strict] {left} films of the baseline are not of this run (--sets films theirs)")
            held = {f: b for f, b in held.items() if f in asked}
        bad = unfilmed + check(held, main_run)
        print("\n".join(f"  [fall] {b}" for b in bad) or "[film-strict] no film fell")
        return 1 if bad else 0
    if a.gate and a.engine_env:
        print("\n".join(f"  [fall] {b}" for b in unfilmed) or "[film-strict] a correction run: no baseline to hold")
        return 1 if unfilmed else 0
    if a.gate:
        print("\n".join(f"  [fall] {b}" for b in [*unfilmed, f"no baseline at {BASELINE}"]))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

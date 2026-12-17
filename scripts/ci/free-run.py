#!/usr/bin/env python3
"""Free-running comparison: one pad stream on retail and on the engine, from one
start, with no state restore and no resynchronisation after it.

The engine side is a `LEGAIA_DIAG_TICK_DIGEST` run of the full-game ladder's
continuous run (part C) from New Game in the retail-faithful configuration: its
last session holds one row a tick with the pad word the hand pressed. Retail
(`autorun_free_run.lua` under PCSX-Redux) cold-boots, presses through the title
to New Game, and plays that pad word vsync for vsync. Both sides are aligned
once, on the entry script's first placement of the player in the first scene,
and never again. The report gives, per channel, the first tick on which the two
sides differ, and the lag of each state event (scene, mode, talk, page, battle
state) by ordinal, which shows how the two clocks drift apart after it.
Report only; outputs under captures/ (retail RAM, never committed); the summary
numbers can be checked against scripts/ci/free-run-baseline.json.
See docs/tooling/free-run.md.
"""
import argparse
import csv
import json
import os
import re
import subprocess
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
LCG_A, LCG_C = 0x41C64E6D, 0x3039
FIELD_KV = re.compile(r" (\w+)=(\S+)")
BASELINE = REPO / "scripts/ci/free-run-baseline.json"
# The engine runs on PCSX-Redux's CD timing (the recording's), not a console's.
# The command-flow bytes behind the engine's flow names (gate-replay.py's table).
FLOW_BYTES = {"TurnPrompt": 0x1E, "CategoryMenu": 0x28, "EscapePrompt": 0x32, "ItemWindow": 0x3C,
              "MagicWindow": 0x46, "ArtsCommandEntry": 0x50, "TargetSelect": 0x5A, "TargetConfirm": 0x64,
              "CommitBegin": 0x6E, "AttackModePrompt": 0x78}

# The stretches. `until` is the ladder milestone the engine's continuous run
# stops at; `ticks` the engine ticks compared from the anchor.
STRETCHES = {
    "opening": dict(start="newgame", scene="opdeene", until="rim_elm", ticks=11800,
                    what="New Game: the prologue's three scenes, the world-map hand-off, Rim Elm's arrival"),
    "rim_elm_spar": dict(start="newgame", scene="opdeene", until="tetsu_spar", ticks=24000,
                         what="New Game to the end of the Tetsu spar: the opening, Rim Elm walking and talks, a battle"),
}


def engine_rows(path):
    """The last session of a tick digest as a list of dicts."""
    sessions, cur, prev = [], [], None
    with open(path) as f:
        for line in f:
            head = line.split(" |", 1)[0].rstrip("\n")
            parts = head.split(" ")
            frame = int(parts[1])
            if prev is not None and frame < prev:
                sessions.append(cur)
                cur = []
            prev = frame
            row = {"tick": frame, "kind": parts[2]}
            row.update(FIELD_KV.findall(" " + " ".join(parts[3:])))
            cur.append(row)
    sessions.append(cur)
    return sessions[-1]


def retail_rows(path):
    with open(path) as f:
        return list(csv.DictReader(f))


def xz(pl):
    if pl in (None, "-"):
        return None
    v = pl.split(",")
    return (int(v[0]), int(v[-1]))


def engine_anchor(rows):
    """The first tick on which the player stands elsewhere than on tick 0."""
    first = xz(rows[0].get("pl"))
    for i, r in enumerate(rows):
        if xz(r.get("pl")) != first:
            return i
    raise SystemExit("engine digest: the player never moves")


def write_pad(rows, anchor, lead, path, ticks):
    """Engine pad rows as anchor-relative vsyncs, `lead` vsyncs early."""
    out, last = [], None
    for r in rows[anchor:anchor + ticks]:
        mask = int(r["pad"], 16)
        if mask != last:
            out.append((max(0, r["tick"] - rows[anchor]["tick"] - lead), mask))
            last = mask
    with open(path, "w") as f:
        for v, m in out:
            f.write(f"{v},0x{m:04x}\n")
    return len(out)


def lcg_index(start, values, limit=2_000_000):
    """Each value's draw index from `start`, walking forward (None once it leaves the stream)."""
    idx, cur, n, out = {}, start, 0, []
    for v in values:
        while v != cur and n < limit:
            cur = (cur * LCG_A + LCG_C) & 0xFFFFFFFF
            n += 1
        out.append(n if v == cur else None)
        if v != cur:
            break
    return out


def engine_state(r):
    """(mode, scene, pos, rng, engaged, pager, act, flow, camera, flags) on the engine."""
    gm = int(r.get("gm", -1))
    pg = r.get("pg", "-")
    flow = FLOW_BYTES.get(r.get("flow"), -1) if r["kind"] == "Battle" else -1
    return dict(mode=gm, scene=r.get("sc"), pos=xz(r.get("pl")) if gm == 3 else None,
                rng=int(r["rng"], 16), engaged=int(r.get("eng", 0)) if gm == 3 else None,
                page=pg == "19", act=int(r.get("st", "0"), 16) if gm == 0x15 else -1, flow=flow,
                camera=tuple(int(v) for v in r["cam"].split(",")) if gm == 3 and "cam" in r else None,
                flags=int(r.get("sf", -1)))


def retail_state(r):
    mode = int(r["mode"])
    pos = (int(r["x"]), int(r["z"])) if mode == 3 and r["x"] != "-" else None
    flow = int(r["flow"])
    return dict(mode=mode, scene=r["scene"], pos=pos, rng=int(r["rng"], 16),
                engaged=int(r["engaged"]) if mode == 3 and r["engaged"] != "-" else None,
                page=int(r["pager"], 16) == 0x19 and mode == 3, act=int(r["act"]) if mode == 0x15 else -1,
                flow=flow if flow in FLOW_BYTES.values() else -1,
                camera=(int(r["pitch"]), int(r["yaw"]), int(r["h"]), int(r["focus_x"]), int(r["focus_z"]))
                if mode == 3 else None,
                flags=int(r["flags"]))


CHANNELS = ("mode", "scene", "flags", "engaged", "page", "flow", "act", "pos", "camera", "rng", "draws")


def first_divergence(eng, ret, e_draws, r_draws):
    """Per channel, the first anchor-relative tick the two sides differ on."""
    first = {}
    n = min(len(eng), len(ret))
    for k in range(n):
        e, r = eng[k], ret[k]
        for ch in CHANNELS:
            if ch in first:
                continue
            if ch == "draws":
                a = e_draws[k] if k < len(e_draws) else None
                b = r_draws[k] if k < len(r_draws) else None
                if a != b:
                    first[ch] = (k, a, b)
            elif ch in ("pos", "camera", "engaged"):
                # Only where both sides are in the field.
                if e[ch] is None and r[ch] is None:
                    continue
                if e[ch] != r[ch]:
                    first[ch] = (k, e[ch], r[ch])
            elif e[ch] != r[ch]:
                first[ch] = (k, e[ch], r[ch])
    return first, n


def events(states, key):
    """(tick, value) at every change of `key`."""
    out, prev = [], object()
    for k, s in enumerate(states):
        v = s[key]
        if v != prev:
            out.append((k, v))
            prev = v
    return out[1:]


def event_lags(eng, ret, key):
    """Pair each side's changes of `key` by ordinal among equal values: (value, n, e_tick, r_tick)."""
    ev_e, ev_r = events(eng, key), events(ret, key)
    by_r = {}
    for k, v in ev_r:
        by_r.setdefault(v, []).append(k)
    seen, out = {}, []
    for k, v in ev_e:
        n = seen.get(v, 0)
        seen[v] = n + 1
        rk = by_r.get(v, [])
        out.append((v, n, k, rk[n] if n < len(rk) else None))
    return out


def lockstep(first, channels=("mode", "scene", "pos", "rng")):
    ks = [first[c][0] for c in channels if c in first]
    return min(ks) if ks else None


def run_engine(stretch, digest, rng_seed):
    exe = sorted((REPO / "target/release-test/deps").glob("integration-*"), key=lambda p: p.stat().st_mtime)
    exe = [p for p in exe if os.access(p, os.X_OK) and p.suffix == ""]
    if not exe:
        raise SystemExit("build first: cargo test -p legaia-engine-shell --profile release-test --test integration --no-run")
    if digest.exists():
        digest.unlink()
    env = dict(os.environ, LEGAIA_EXTRACTED_DIR=str(REPO / "extracted"), LEGAIA_SAVES_LIBRARY=str(REPO / "saves/library"),
               LEGAIA_FGL_PIN_RETAIL="1", LEGAIA_FGL_RETAIL_DECODE="1", LEGAIA_FGL_NO_SHORTCUTS="1",
               LEGAIA_FGL_RNG_SEED=hex(rng_seed), LEGAIA_FGL_CONTINUOUS_UNTIL=stretch["until"],
               LEGAIA_FIELD_CD_TIMING="pcsx-redux", LEGAIA_BATTLE_CD_TIMING="pcsx-redux",
               LEGAIA_DIAG_TICK_DIGEST=str(digest), XMODIFIERS="@im=none")
    subprocess.run([str(exe[-1]), "full_game_ladder::continuous::part_c_continuous_run", "--exact",
                    "--nocapture", "--test-threads", "1"], cwd=REPO, env=env, check=True,
                   stdout=subprocess.DEVNULL)


def run_retail(stretch, out, pad, frames, iso, shots):
    env = dict(os.environ, LEGAIA_NO_SSTATE="1", LEGAIA_FASTBOOT="1", LEGAIA_FREE_START=stretch["start"],
               LEGAIA_FREE_SCENE=stretch["scene"], LEGAIA_FREE_PAD=str(pad), LEGAIA_FREE_FRAMES=str(frames),
               LEGAIA_SHOT_AT=",".join(str(s) for s in shots))
    timeout = 600 + frames // 30
    subprocess.run(["timeout", "--kill-after=5", str(timeout), "bash", str(REPO / "scripts/pcsx-redux/run_probe.sh"),
                    "--fast", "--headless", "--iso", iso, "--lua", str(REPO / "scripts/pcsx-redux/autorun_free_run.lua"),
                    "--out-dir", str(out), "--log", str(out / "pcsx.log")], cwd=REPO, env=env, check=False)


def fmt(v):
    if isinstance(v, int) and v > 0xFFFF:
        return f"{v:08x}"
    return str(v)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("stretch", choices=sorted(STRETCHES))
    ap.add_argument("--out", help="output directory (default captures/free-run/<stretch>)")
    ap.add_argument("--digest", help="an existing engine digest (default <out>/digest.txt, made with --run-engine)")
    ap.add_argument("--run-engine", action="store_true", help="run the engine's continuous run first")
    ap.add_argument("--run-retail", action="store_true", help="run the retail side (else reuse <out>/free_run.csv)")
    ap.add_argument("--rng-seed", type=lambda s: int(s, 0), default=0xD6A3F4F5,
                    help="the engine's stream at New Game: retail's rand word at the anchor (cold boot, -fastboot)")
    ap.add_argument("--lead", type=int, default=1, help="vsyncs retail gets each pad change ahead of the engine tick")
    ap.add_argument("--ticks", type=int, help="engine ticks compared from the anchor (default the stretch's)")
    ap.add_argument("--shots", default="", help="anchor-relative vsyncs retail screenshots")
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--json", help="write the summary numbers here")
    ap.add_argument("--check", action="store_true", help="fail if a stretch locks for fewer ticks than the baseline")
    ap.add_argument("--events", type=int, default=40, help="event rows to print per key")
    a = ap.parse_args()
    st = STRETCHES[a.stretch]
    out = Path(a.out or REPO / "captures" / "free-run" / a.stretch)
    out.mkdir(parents=True, exist_ok=True)
    digest = Path(a.digest) if a.digest else out / "digest.txt"
    if a.run_engine:
        run_engine(st, digest, a.rng_seed)
    rows = engine_rows(digest)
    anchor = engine_anchor(rows)
    ticks = min(a.ticks or st["ticks"], len(rows) - anchor)
    pad = out / "pad.txt"
    n_pad = write_pad(rows, anchor, a.lead, pad, ticks)
    print(f"{a.stretch}: {st['what']}")
    print(f"engine: {len(rows)} ticks, anchor at tick {anchor}, {ticks} compared, {n_pad} pad changes (lead {a.lead})")
    if a.run_retail:
        shots = [int(s) for s in a.shots.split(",") if s.strip()]
        run_retail(st, out, pad, ticks, a.iso, shots)
    ret_rows = retail_rows(out / "free_run.csv")
    eng = [engine_state(r) for r in rows[anchor:anchor + ticks]]
    ret = [retail_state(r) for r in ret_rows[:ticks]]
    start = eng[0]["rng"]
    if ret[0]["rng"] != start:
        print(f"note: rand at the anchor differs: engine {start:08x}, retail {ret[0]['rng']:08x}")
    e_draws = lcg_index(start, [s["rng"] for s in eng])
    r_draws = lcg_index(ret[0]["rng"], [s["rng"] for s in ret])
    first, n = first_divergence(eng, ret, e_draws, r_draws)
    print(f"retail: {len(ret_rows)} vsyncs from the anchor; {n} paired")
    print("\nfirst divergence (anchor-relative tick: engine | retail)")
    for ch in CHANNELS:
        if ch in first:
            k, e, r = first[ch]
            print(f"  {ch:8s} {k:6d}  {fmt(e)} | {fmt(r)}   ({k / 60:.1f} s)")
        else:
            print(f"  {ch:8s}   none over {n}")
    ls = lockstep(first)
    print(f"\nlockstep (mode, scene, position, rand all equal): {ls if ls is not None else n} ticks"
          f" ({(ls if ls is not None else n) / 60:.1f} s)")
    summary = {"stretch": a.stretch, "paired": n, "lockstep": ls if ls is not None else n,
               "first": {ch: first[ch][0] for ch in first}, "lags": {}}
    for key in ("scene", "mode", "flags", "engaged", "page", "flow"):
        lags = event_lags(eng, ret, key)
        if not lags:
            continue
        print(f"\n{key} events (value, ordinal, engine tick, retail vsync, lag)")
        shown = 0
        for v, i, ek, rk in lags:
            lag = None if rk is None else rk - ek
            if shown < a.events:
                print(f"  {fmt(v)!s:10s} #{i:<3d} {ek:6d} {'-' if rk is None else rk:>6} {'-' if lag is None else f'{lag:+d}':>6}")
                shown += 1
        paired = [(ek, rk - ek) for _, _, ek, rk in lags if rk is not None]
        summary["lags"][key] = {"events": len(lags), "paired": len(paired),
                                "last_lag": paired[-1][1] if paired else None}
    if a.json:
        Path(a.json).write_text(json.dumps(summary, indent=2) + "\n")
    if a.check and BASELINE.exists():
        base = json.loads(BASELINE.read_text()).get(a.stretch)
        if base and summary["lockstep"] < base["lockstep"]:
            print(f"FAIL: lockstep {summary['lockstep']} < baseline {base['lockstep']}")
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

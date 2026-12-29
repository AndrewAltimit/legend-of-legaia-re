#!/usr/bin/env python3
"""Field walk film: one retail state, one pad schedule, both sides pass by pass.

Retail: `autorun_field_walk_film.lua` under PCSX-Redux on a scratch-staged disc.
Engine: `legaia-engine retail-compare` with LEGAIA_RC_WALK_FILM, seated on the
state. Rows are paired on the player's walk: each retail vsync whose player or
camera moved is one pass, and pass N of the walk is compared with the engine's.
Output under captures/ (retail-derived, never committed). Both sides log the cue
ring's writes (`cues`), and each retail push is paired with the engine's
nearest push of the same id, its offset in vsyncs printed. `--audio` runs the
engine side with the hosts' audio director and scores the music columns: the
track word, the swap walk, the attach, the score's first key-on, the cue
voices and the side-band load (`report_music`).
"""
import argparse
import csv
import json
import os
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import lane_guards  # noqa: E402
CAMERA = ["pitch", "yaw", "h", "eye_x", "eye_y", "eye_z", "focus_x", "focus_z"]


def read(path):
    with open(path) as f:
        # A non-numeric column (the engine's scene name) stays a string.
        return [{k: int(v) if v.lstrip("-").isdigit() else v for k, v in r.items()} for r in csv.DictReader(f)]


def passes(rows):
    """Keep a row only when the player or the camera changed since the last kept."""
    keys = ["x", "y", "z", "heading", *CAMERA]
    out = []
    for r in rows:
        if not out or any(out[-1][k] != r[k] for k in keys):
            out.append(r)
    return out


def record_retail(a, out, fast):
    env = dict(os.environ, LEGAIA_PAD_SCRIPT=a.pad, LEGAIA_POKE=a.poke, LEGAIA_PAGE_AFTER=str(a.page))
    subprocess.run(
        ["timeout", "--kill-after=5", str(max(a.frames, 300)), "bash",
         str(REPO / "scripts/pcsx-redux/run_probe.sh"),
         # No window: a windowed probe in an agent or CI shell never quits.
         *(["--fast"] if fast else []), *([] if a.window else ["--headless"]), "--iso", a.iso,
         "--scenario", a.label, "--lua", str(REPO / "scripts/pcsx-redux/autorun_field_walk_film.lua"),
         "--frames", str(a.frames), "--out-dir", str(out)],
        cwd=REPO, env=env, check=False,
    )


def stalled(path, tail=60):
    """True when the pacer's ring cursor holds for the film's last `tail` vsyncs.

    The cursor `0x8007B758` moves once a game frame on any mode, so a film
    whose cursor never moves is a CPU that stopped running the game, not a
    game holding still.
    """
    try:
        rows = read(path)
    except FileNotFoundError:
        return False
    if len(rows) < tail or "ring_cur" not in rows[0]:
        return False
    return len({r["ring_cur"] for r in rows[-tail:]}) == 1


def first_moved(rows, n=0):
    for i, r in enumerate(rows):
        if (r["x"], r["z"]) != (rows[0]["x"], rows[0]["z"]):
            return max(i - 1 - n, 0)
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("label")
    ap.add_argument("--pad", required=True, help="A-B:BTN spans; retail in vsyncs, engine scaled by --ticks-per-vsync")
    ap.add_argument("--poke", default="",
                    help="V:X:Z entries: stand the player at world X, Z on vsync V, on both sides (a beat's walk-on tile)")
    ap.add_argument("--page", type=int, default=0,
                    help="page every box on both sides, this many vsyncs after its pager settles")
    ap.add_argument("--frames", type=int, default=240)
    ap.add_argument("--out")
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--no-retail", action="store_true", help="reuse the retail film")
    ap.add_argument("--no-engine", action="store_true", help="reuse the engine film")
    ap.add_argument("--window", action="store_true", help="show the PCSX-Redux window (default: --headless)")
    ap.add_argument("--interp", action="store_true",
                    help="record retail on the interpreter (default: the recompiler, falling back to the interpreter when the film stalls)")
    ap.add_argument("--run", action="store_true", help="force the engine's Field Move option to Run (default: the state's own option word, as retail reads it)")
    ap.add_argument("--show", type=int, default=40, help="pass rows printed")
    ap.add_argument("--json", help="write the cue and music pairings to this file (the sound film set's rows)")
    ap.add_argument("--audio", action="store_true",
                    help="run the engine side with its audio director and score the music columns")
    ap.add_argument("--fight", action="store_true",
                    help="with --audio: also score a fight the film runs on into, from the field's end through the "
                         "return (the start cue, the silence, the battle score, the menu's cues, the field's track back)")
    ap.add_argument("--allow-patched", action="store_true",
                    help="film a state saved on a patched disc (refused by default unless a committed film set names it)")
    a = ap.parse_args()
    lane_guards.refuse_patched_state(a.label, a.allow_patched, "walk-film")
    out = Path(a.out or REPO / "captures" / "walk-film" / a.label)
    out.mkdir(parents=True, exist_ok=True)
    if not a.no_retail:
        record_retail(a, out, fast=not a.interp)
        if not a.interp and stalled(out / "walk_film.csv"):
            # The recompiler can wedge on a state (the CPU parks in a BIOS
            # handler and the frame pacer never runs again), which reads as a
            # retail game that freezes. The interpreter runs it.
            print("[walk-film] retail frame pacer never advanced under the recompiler; re-recording on the interpreter")
            record_retail(a, out, fast=False)
    if not a.no_engine:
        env = dict(
            os.environ,
            LEGAIA_RC_WALK_FILM=a.pad,
            LEGAIA_RC_WALK_OUT=str(out / "engine.csv"),
            LEGAIA_RC_WALK_TICKS=str(a.frames),
            LEGAIA_RC_WALK_POKE=a.poke,
            RUST_LOG="error",
        )
        if poke_behind(out / "walk_film.csv", a.poke):
            env["LEGAIA_RC_WALK_POKE_BEHIND"] = "1"
        if a.page:
            env["LEGAIA_RC_WALK_PAGE"] = f"{a.page}:panels"
        if a.run:
            env["LEGAIA_RC_WALK_RUN"] = "1"
        if a.audio:
            env["LEGAIA_RC_WALK_AUDIO"] = "1"
            env["LEGAIA_SEAT_SCORE_FILM"] = "1"
        exe = os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target" / "release-test" / "legaia-engine"
        lane_guards.require_oracles(exe, "walk-film")
        subprocess.run(
            [str(exe), "retail-compare", "--out", str(out / "rc"), "--library", str(REPO / "saves/library"),
             "--extracted-root", str(REPO / "extracted"), "--manifest", str(REPO / "scripts/scenarios.toml"),
             "--filter", f"={a.label}"],
            cwd=REPO, env=env, check=True, stdout=subprocess.DEVNULL,
        )
    retail = passes(read(out / "walk_film.csv"))
    engine = passes(read(out / "engine.csv"))
    print(f"{a.label}: retail {len(retail)} passes, engine {len(engine)} passes")
    fields = ["x", "y", "z", "heading", *CAMERA, "offset_ease", "cursor", "rate"]
    # Pair each retail pass with the engine's last row standing on the same spot:
    # the engine walks a vsync at a time and eases on the pass grid.
    by_spot = {}
    for r in engine:
        by_spot[(r["x"], r["z"])] = r
    paired = [(r, by_spot.get((r["x"], r["z"]))) for r in retail]
    on_path = [(r, e) for r, e in paired if e is not None]
    if on_path:
        off = {f: sum(1 for r, e in on_path if r[f] != e[f]) for f in CAMERA}
        print(f"paired {len(on_path)}/{len(retail)} passes on the engine's path; camera fields off: {off}")
    print("pass  side " + " ".join(f"{f:>9}" for f in fields))
    for i in range(min(a.show, max(len(retail), len(engine)))):
        for side, rows in (("R", retail), ("E", engine)):
            if i < len(rows):
                print(f"{i:4}  {side}   " + " ".join(f"{rows[i][f]:>9}" for f in fields))
    report_actors(out, a.frames)
    cues = report_cues(out)
    music = report_music(out)
    levels = report_levels(out) if a.audio else None
    score = report_score(out) if a.audio else None
    fight = report_fight(out) if a.audio and a.fight else None
    if a.json:
        Path(a.json).write_text(json.dumps({"state": a.label, "pad": a.pad, "frames": a.frames,
                                            "cues": cues or [], "music": music or [],
                                            "levels": levels, "score": score, "fight": fight}, indent=1) + "\n")
    return 0


def poke_behind(path, poke):
    """Whether the recording's focus never followed its one plain poke (`V:X:Z`).

    The write lands on a vsync, anywhere in the game's frame. Behind the
    player's tick, the door or record it sets off holds him before his next
    one, and the focus stays where it stood; ahead of it, the tick pins the
    focus on him first. Both occur over the film sets.
    """
    parts = poke.split(":") if poke and "," not in poke else []
    if len(parts) != 3 or not path.is_file():
        return False
    at, x, z = map(int, parts)
    rows = read(path)
    if not rows or "focus_x" not in rows[0]:
        return False
    was = next(((r["focus_x"], r["focus_z"]) for r in rows if r["vsync"] == at - 1), None)
    behind = [r for r in rows if at <= r["vsync"] <= at + 4]
    return (was is not None and was != (-x, -z) and bool(behind)
            and all((r["focus_x"], r["focus_z"]) == was for r in behind))


def field_end(rows):
    """The first vsync retail spends outside the field's modes, or `None`."""
    return next((r["vsync"] for r in rows if r.get("mode", 3) not in FIELD_MODES), None)


def mask(v):
    """A voice-mask cell (`0x..`), `0` where the side wrote none."""
    try:
        return int(str(v), 16)
    except ValueError:
        return 0


# Game modes a field film scores: the field, its MAIN INIT (a door's load)
# and the menu-overlay screens. A film that runs on into a fight is scored up
# to the vsync retail leaves them.
FIELD_MODES = (2, 3, 0x17)
# Vsyncs past the field's end the cue column is still read: the intro's
# battle-start cue (`0x1F` / `0x4D`) lands six or seven in.
BATTLE_START_CUE_VSYNCS = 16
# Vsyncs an emitter's voices must hold their new state to count as an edge.
EMITTER_SETTLE_VSYNCS = 6


def music_events(rows, key, retail, until=None):
    """The music's edges off one side's rows, as `(kind, vsync, value)`.

    `word`: the track word changed. `swap`: the poller's pair parted (a load
    began). `close`: the field source closed (retail's source word `+0x8`;
    the engine's attached track gone). `stop`: the source stays open and
    its sequence stops (a timed release running out, a pause). `attach`: it
    plays a track (retail's
    source open with its sequence's play flag up, the requested index as the
    value; the engine's attached track, the id). `key`: the score's first key-on after
    an attach. `side` / `ack`: the side-band pair parted and levelled.
    `amb_on` / `amb_off`: a placed emitter's loop starts and ends (any of
    cue voices 16..21 sounding). `cuekey`: a cue voice keyed (retail: a voice record of owner `0x21` newly
    sounding, a record that drops for a vsync and returns counted once; the
    engine: key-ons on the cue bus). `fired` (engine only): the ids the
    scheduler keyed.
    """
    ev, prev, await_key, recent = [], None, False, {}
    # A placed emitter's loop: any of voices 16..21 sounding on the cue side
    # (the field's one-shots roll over 22 and 23), debounced like a cue key.
    # Retail's record drops for the vsync behind its key-on: a hole of one row
    # between two sounding ones is not an end, as `cuekey` counts it.
    amb, amb_run = None, 0
    loop = [bool(mask(r["cv"]) & 0x3F0000) for r in rows]
    if retail:
        loop = [on or (0 < i < len(loop) - 1 and loop[i - 1] and loop[i + 1]) for i, on in enumerate(loop)]
    for r, now in zip(rows, loop):
        v = r[key]
        if until is not None and v >= until:
            break
        if retail:
            # The source opens on the poller's install and plays from its
            # re-attach a frame on (the sequence's play flag, `+0x98` bit 0).
            cur = dict(word=r["word"], apart=r["req"] != r["loaded"], track=r["req"] if r["f_open"] else -1,
                       open=bool(r["f_open"]), play=bool(r["f_open"]) and r["f_flags"] > 0 and bool(r["f_flags"] & 1),
                       mv=mask(r["mv"]), cv=mask(r["cv"]),
                       side=r["side_req"] != r["side_ack"], sreq=r["side_req"])
        else:
            cur = dict(word=r["word"], apart=bool(r["swap"]), track=r["track"], open=r["track"] != -1,
                       play=r["track"] != -1 and r["playing"] == 1,
                       mv=mask(r["mv"]), cv=mask(r["cv"]), side=r["side_req"] != r["side_ack"], sreq=r["side_req"])
        if amb is None:
            amb = now
        elif now != amb:
            amb_run += 1
            if amb_run >= EMITTER_SETTLE_VSYNCS:
                amb, amb_run = now, 0
                ev.append(("amb_on" if now else "amb_off", v - EMITTER_SETTLE_VSYNCS + 1, ""))
        else:
            amb_run = 0
        if prev is None:
            ev.append(("start", v, f"word {cur['word']} track {cur['track']} voices {bin(cur['mv']).count('1')}"))
            prev = cur
            continue
        if cur["word"] != prev["word"]:
            ev.append(("word", v, cur["word"]))
        if cur["apart"] and not prev["apart"]:
            ev.append(("swap", v, ""))
        if prev["open"] and not cur["open"]:
            ev.append(("close", v, ""))
        elif prev["play"] and not cur["play"]:
            ev.append(("stop", v, ""))
        if cur["play"] and (not prev["play"] or (not retail and cur["track"] != prev["track"])):
            ev.append(("attach", v, cur["track"]))
            await_key = True
        keyed = (r["mk"] > 0) if not retail else bool(cur["mv"] & ~prev["mv"])
        if await_key and keyed and cur["open"]:
            # Both sides on the vsync the KON is written at. Retail's calc
            # stages the note-on (the voice record's `+0x6` rises) and its
            # next calc's head flush writes the KON (`jal 0x80065BAC` at
            # `0x80062FDC`); the film samples ahead of each vsync's calc, so
            # the record shows on the flush's vsync. The port writes its KON
            # at the end of the vsync the note-on fired in, which is that same
            # flush, a row on from the key-ons it counts.
            ev.append(("key", v if retail else v + 1, ""))
            await_key = False
        if cur["side"] and not prev["side"]:
            ev.append(("side", v, cur["sreq"]))
        if prev["side"] and not cur["side"]:
            ev.append(("ack", v, cur["sreq"]))
        if retail:
            new = [i for i in range(24) if (cur["cv"] & ~prev["cv"]) >> i & 1 and v - recent.get(i, -99) > 3]
            for i in range(24):
                if cur["cv"] >> i & 1:
                    recent[i] = v
            # One edge a voice on both sides, so a cue and an emitter keyed
            # on one row pair with retail's two.
            ev.extend(("cuekey", v, 1) for _ in new)
        else:
            ev.extend(("cuekey", v, 1) for _ in range(r["ck"]))
            if str(r["fired"]) not in ("-", ""):
                ev.append(("fired", v, r["fired"]))
        prev = cur
    # A close detaches the sequence a vsync ahead of the source: that stop
    # is the close's own.
    closes = [v for kind, v, _ in ev if kind == "close"]
    return [e for e in ev if not (e[0] == "stop" and any(0 <= c - e[1] <= 3 for c in closes))]


def report_music(out, window=90):
    """The music columns, edge by edge: each retail edge against the engine's
    nearest edge of the same kind, with the offset in vsyncs."""
    film, eng = out / "walk_film.csv", out / "engine.csv"
    if not (film.exists() and eng.exists()):
        return
    rr, er = read(film), read(eng)
    if not rr or "word" not in rr[0] or not er or "mk" not in er[0] or er[0]["mk"] == -1:
        return
    until = field_end(rr)
    retail, engine = music_events(rr, "vsync", True, until), music_events(er, "tick", False, until)
    loads = [r["vsync"] for r in rr if r.get("mode", 3) == 2]
    if loads:
        print(f"music: retail in the field init (mode 2) on vsyncs {loads[0]}..{loads[-1]} ({len(loads)})")
    if until is not None:
        print(f"music: retail leaves the field at vsync {until}; scored up to it")
    # What the field init does inside its load - the word and the side-band
    # request its entry slice stores, the poller's pairs parting and
    # levelling, an entry's pause of the source it is about to close - is on
    # screen as one black hold: those edges are not paired on either side.
    # The engine's load can end a few vsyncs off retail's, so its side of the
    # rule runs past retail's last load vsync. A request the scene makes on its
    # first field vsync stands inside that margin: the engine's edges there pair
    # with a retail edge of the same value, and go unreported when none asks.
    # The source's close, the attach and the first key are heard, and are.
    in_load = set(loads)
    internal = ("word", "swap", "side", "ack", "stop")
    retail = [e for e in retail if not (e[0] in internal and e[1] in in_load)]
    margin = {e for e in engine if e[0] in internal and any(abs(e[1] - v) <= 12 for v in loads[-1:])}
    engine = [e for e in engine if e in margin or not (e[0] in internal and e[1] in in_load)]
    used, n_pair, n_miss, rows = set(), 0, 0, []
    print(f"music: retail {len(retail)} edges, engine {len(engine)}")
    for kind, v, val in retail:
        best = None
        for k, (ek, t, tv) in enumerate(engine):
            if k in used or ek != kind or abs(t - v) > window:
                continue
            if engine[k] in margin and tv != val:
                continue
            if best is None or abs(t - v) < abs(engine[best][1] - v):
                best = k
        if best is None:
            n_miss += 1
            rows.append({"side": "retail", "kind": kind, "at": v, "value": str(val), "dt": None})
            print(f"  R {v:5} {kind:7} {val!s:14} engine: none")
        else:
            used.add(best)
            n_pair += 1
            rows.append({"side": "retail", "kind": kind, "at": v, "value": str(val), "dt": engine[best][1] - v})
            print(f"  R {v:5} {kind:7} {val!s:14} engine: {engine[best][2]!s:14} dt {engine[best][1] - v:+d}")
    extra = [e for k, e in enumerate(engine) if k not in used and e[0] != "fired" and e not in margin]
    for kind, t, val in extra:
        rows.append({"side": "engine", "kind": kind, "at": t, "value": str(val), "dt": None})
        print(f"  E {t:5} {kind:7} {val!s:14} engine only")
    fired = [(t, val) for kind, t, val in engine if kind == "fired"]
    if fired:
        print("  engine fired: " + " ".join(f"{t}:{val}" for t, val in fired))
    print(f"music: paired {n_pair}, retail-only {n_miss}, engine-only {len(extra)}")
    return rows


# Vsyncs of silence on the score's voices that make a gap between two tracks,
# not a rest inside one.
FIGHT_HUSH_VSYNCS = 20


def fight_events(rows, key, retail, start):
    """What is heard from the field's end on, as `(kind, vsync, value)`: `hush`
    (the score's voices silent for `FIGHT_HUSH_VSYNCS`), `score` (the first
    voice after one), `cue` (a ring push), and on the way back `attach` / `key`
    (the field's track playing and its first key-on, as `music_events` reads
    them)."""
    ev, silent, last_voice, prev = [], False, start, ["-1"] * 4
    for r in rows:
        v = r[key]
        if v < start:
            prev = str(r["cues"]).split(";")
            continue
        if mask(r["mv"]):
            if silent:
                ev.append(("score", v, ""))
            silent, last_voice = False, v
        elif not silent and v - last_voice >= FIGHT_HUSH_VSYNCS:
            silent = True
            ev.append(("hush", last_voice + 1, ""))
        cur = str(r["cues"]).split(";")
        if retail:
            ev += [("cue", v, int(c)) for c, p in zip(cur, prev) if c != p and c != "-1"]
        else:
            ev += [("cue", v, int(c)) for c in cur if c.lstrip("-").isdigit()]
        prev = cur
    # The field's track comes back once: its last attach on either side, off
    # the source the field's own film reads.
    back = [e for e in music_events(rows, key, retail) if e[0] in ("attach", "key") and e[1] > start]
    if retail or any(e[2] == rows[0]["word"] for e in back if e[0] == "attach"):
        at = max((e[1] for e in back if e[0] == "attach" and (retail or e[2] == rows[0]["word"])), default=None)
        if at is not None:
            ev += [e for e in back if e[1] >= at][:2]
    return sorted(ev, key=lambda e: e[1])


def report_fight(out, window=120):
    """The film's fight, from the field's end through the return: each edge
    retail makes against the engine's next edge of the same kind and value."""
    rr, er = read(out / "walk_film.csv"), read(out / "engine.csv")
    until = field_end(rr)
    if until is None:
        return []
    retail, engine = fight_events(rr, "vsync", True, until), fight_events(er, "tick", False, until)
    rows, used = [], set()
    print(f"fight: from vsync {until}, retail {len(retail)} edges, engine {len(engine)}")
    for kind, v, val in retail:
        same = [k for k, (ek, t, ev) in enumerate(engine)
                if k not in used and ek == kind and abs(t - v) <= window and (kind != "cue" or ev == val)]
        best = min(same, key=lambda k: abs(engine[k][1] - v), default=None)
        if best is not None:
            used.add(best)
        dt = None if best is None else engine[best][1] - v
        rows.append({"side": "retail", "kind": kind, "at": v, "value": str(val), "dt": dt})
        print(f"  R {v:5} {kind:7} {val!s:6} engine: " + ("none" if dt is None else f"dt {dt:+d}"))
    for k, (kind, t, val) in enumerate(engine):
        if k not in used:
            rows.append({"side": "engine", "kind": kind, "at": t, "value": str(val), "dt": None})
            print(f"  E {t:5} {kind:7} {val!s:6} engine only")
    return rows


def report_levels(out, window=6):
    """The placed emitters' voice volumes, vsync by vsync: each retail row's
    `voice:left:right` against the engine's nearest within `window` vsyncs (the
    two sides' passes open up to a frame step apart). `None` where either film
    has no level column, an older recording's."""
    film, eng = out / "walk_film.csv", out / "engine.csv"
    if not (film.exists() and eng.exists()):
        return None
    rr, er = read(film), read(eng)
    if not rr or "av" not in rr[0] or not er or "av" not in er[0]:
        return None
    levels = lambda r: {int(v): (int(a), int(b)) for v, a, b in
                        (t.split(":") for t in str(r["av"]).split(";") if t.count(":") == 2)}
    engine, until = {r["tick"]: levels(r) for r in er}, field_end(rr)
    scored = alike = widest = silent = 0
    seen = set()
    for r in rr:
        if until is not None and r["vsync"] >= until:
            break
        for voice, pair in levels(r).items():
            scored += 1
            seen.add(pair)
            near = [engine[t][voice] for t in range(r["vsync"] - window, r["vsync"] + window + 1)
                    if voice in engine.get(t, {})]
            if not near:
                silent += 1
                continue
            off = min(max(abs(a - pair[0]), abs(b - pair[1])) for a, b in near)
            alike += off == 0
            widest = max(widest, off)
    print(f"emitter levels: {scored} voice rows over {len(seen)} levels, {alike} alike, widest {widest} of 16256, "
          f"{silent} with no engine voice")
    return {"rows": scored, "levels": len(seen), "alike": alike, "widest": widest, "silent": silent}


def report_score(out, window=180):
    """The score's read offset, retail's `f_off` against the engine's `s_off`:
    for every vsync retail's cursor moves on while its source plays, how far
    off the engine's reaches the same event. `None` on an engine film with no
    offset column. A score that a menu holds, or that starts over, shows as a
    lag that steps; `stop`s and `attach`es are the music edges' own rows."""
    film, eng = out / "walk_film.csv", out / "engine.csv"
    if not (film.exists() and eng.exists()):
        return None
    rr, er = read(film), read(eng)
    if not rr or "f_off" not in rr[0] or not er or "s_off" not in er[0]:
        return None
    until, at, prev = field_end(rr), {}, None
    for r in er:
        if r["playing"] == 1 and r["s_off"] != prev:
            at.setdefault(r["s_off"], []).append(r["tick"])
        prev = r["s_off"] if r["playing"] == 1 else None
    moves = lags = missing = 0
    worst, shown, last = 0, [], None
    prev = None
    for r in rr:
        if until is not None and r["vsync"] >= until:
            break
        play = bool(r["f_open"]) and r["f_flags"] > 0 and bool(r["f_flags"] & 1) and r["f_off"] >= 0
        if play and prev is not None and r["f_off"] != prev:
            moves += 1
            near = [t - r["vsync"] for t in at.get(r["f_off"], []) if abs(t - r["vsync"]) <= window]
            if near:
                lag = min(near, key=abs)
                lags += 1
                worst = max(worst, abs(lag))
                if last is None or abs(lag - last) > 2:
                    shown.append(f"{r['vsync']}:{lag:+d}")
                last = lag
            else:
                missing += 1
        prev = r["f_off"] if play else None
    print(f"score position: {moves} moves, {lags} reached by the engine, widest lag {worst}, "
          f"{missing} never reached; lag at " + (" ".join(shown) or "-"))
    return {"moves": moves, "reached": lags, "widest": worst}


def cue_pushes(film):
    """Retail's cue pushes off the film's `cues` column: `(vsync, id)` for every
    id that newly fills a slot of the ring `0x8007B6D8` (the ager empties a
    played slot to `-1` the frame after, so a re-push shows as a new fill).

    A push inside the field init (mode 2) that is gone on the first field vsync
    is left out: the init runs no drainer, and the first frame's ager
    `FUN_8001698C` clears the slot ahead of the first drain, so it never sounds
    (`World::settle_load_cues` is the port's side)."""
    out, prev, loading, slots = [], ["-1"] * 4, False, {}
    for r in read(film):
        cur = str(r.get("cues", "")).split(";")
        if len(cur) != 4:
            continue
        init = r.get("mode", 3) == 2
        if loading and not init:
            unheard = {id(p) for s, p in slots.items() if cur[s] != str(p[1])}
            out = [p for p in out if id(p) not in unheard]
            slots = {}
        for s in range(4):
            if cur[s] != prev[s] and cur[s] != "-1":
                out.append((int(r["vsync"]), int(cur[s])))
                if init:
                    slots[s] = out[-1]
        prev, loading = cur, init
    return out


def report_cues(out, window=60):
    """Each retail cue push against the engine's nearest push of the same id."""
    film, eng = out / "walk_film.csv", out / "engine.csv"
    if not (film.exists() and eng.exists()):
        return
    # The battle-start cue is stored a few vsyncs into the intro's first
    # mode, so the cue column is read that far past the field's end.
    until = field_end(read(film))
    until = None if until is None else until + BATTLE_START_CUE_VSYNCS
    retail = [(v, c) for v, c in cue_pushes(film) if until is None or v < until]
    engine, fired = [], []
    for r in read(eng):
        if until is not None and r["tick"] >= until:
            break
        # A cue that rides another queue than the ring (the battle-start
        # sound) is on the engine's side only as a scheduler key.
        f = str(r.get("fired", "-"))
        if f not in ("-", ""):
            fired.extend((int(r["tick"]), int(i)) for i in f.split(";") if i.lstrip("-").isdigit())
        c = str(r.get("cues", "-"))
        if c not in ("-", ""):
            # The engine also tags the seek-ahead's stages (`seek<n>`) and a
            # one-shot's start (`xa`) here; only the ids are cue pushes.
            engine.extend((int(r["tick"]), int(i)) for i in c.split(";") if i.lstrip("-").isdigit())
    if not retail and not engine:
        return []
    used, rows = set(), []
    for v, cid in retail:
        best = None
        for k, (t, eid) in enumerate(engine):
            if k in used or eid != cid or abs(t - v) > window:
                continue
            if best is None or abs(t - v) < abs(engine[best][0] - v):
                best = k
        if best is None:
            off_ring = next((t for t, eid in fired if eid == cid and abs(t - v) <= window), None)
            rows.append((v, cid, None if off_ring is None else off_ring - v))
        else:
            used.add(best)
            rows.append((v, cid, engine[best][0] - v))
    extra = [engine[k] for k in range(len(engine)) if k not in used]
    print(f"cues: retail {len(retail)}, engine {len(engine)}, paired "
          f"{sum(1 for r in rows if r[2] is not None)}, engine-only {len(extra)}")
    for v, cid, dt in rows:
        print(f"  vsync {v:5} id {cid:#05x}  " + ("missing" if dt is None else f"dt {dt:+d}"))
    for t, cid in extra:
        print(f"  tick  {t:5} id {cid:#05x}  engine only")
    return ([{"side": "retail", "at": v, "id": cid, "dt": dt} for v, cid, dt in rows]
            + [{"side": "engine", "at": t, "id": cid, "dt": None} for t, cid in extra])


def report_actors(out, frames):
    """Per placement: heading and position against retail's at the same vsync."""
    rp, ep = out / "walk_film_actors.csv", out / "engine.actors.csv"
    if not (rp.exists() and ep.exists()):
        return
    with open(rp) as f:
        retail = list(csv.DictReader(f))
    # A vsync retail spends outside the field (game mode 0x02, a door's field
    # init loading the next scene) holds no placements of either scene: its
    # actor table is the load's scratch, so it is not scored.
    film = out / "walk_film.csv"
    if film.exists():
        outside = {r["vsync"] for r in read(film) if r.get("mode", 3) != 3}
        retail = [r for r in retail if int(r["vsync"]) not in outside]
    engine = {}
    with open(ep) as f:
        for r in csv.DictReader(f):
            engine[(int(r["tick"]), int(r["flat"]))] = r
    stats = {}
    for r in retail:
        v, flat = int(r["vsync"]), int(r["flat"])
        e = engine.get((v, flat))
        if e is None:
            continue
        h = (int(r["heading"]) - int(e["heading"]) + 2048) % 4096 - 2048
        d = abs(int(r["x"]) - int(e["x"])) + abs(int(r["z"]) - int(e["z"]))
        s = stats.setdefault(flat, dict(n=0, hoff=0, poff=0, first=None))
        s["n"] += 1
        if abs(h) > 16 or d > 8:
            s["hoff"] += abs(h) > 16
            s["poff"] += d > 8
            s["first"] = s["first"] or (v, r["x"], r["z"], r["heading"], e["x"], e["z"], e["heading"])
    off = {f: s for f, s in stats.items() if s["first"]}
    print(f"placements {len(stats)}, off retail {len(off)}")
    for f, s in sorted(off.items()):
        print(f"  flat {f}: {s['n']} rows, heading off {s['hoff']}, pos off {s['poff']}, first (vsync, R x z h, E x z h) {s['first']}")


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Minigame film: one retail minigame state, one pad schedule, both sides game frame by game frame.

Retail: `autorun_minigame_film.lua` under PCSX-Redux (the runner stages the disc
with no sibling .ppf). Engine: `legaia-engine retail-compare` with
LEGAIA_RC_MINIGAME_FILM_OUT, which takes the seeded state's warp, stands the
session where the capture's first vsync does and writes the same words a tick.

Both sides are cut into game frames (a row whose clock column moved) and paired
on that clock's value, so a vsync of entry latency on either side does not
read as a divergence. The report is the first diverging game frame per column
and each column's agreement. Output under captures/ (retail-derived, never
committed).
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

# Per minigame: the retail words (name, address, kind), the columns that make
# a game frame (a row is kept when one of them moved) and the pairing key.
SETS = {
    "dance": dict(
        words=[
            ("state", 0x801D5334, "u32"), ("counter", 0x801D5158, "u32"), ("go", 0x801D515C, "s32"),
            ("lead", 0x801D513C, "s32"),
            ("phase", 0x801D581C, "u32"), ("song", 0x801D5820, "u32"),
            ("score0", 0x801D53CC, "u32"), ("score1", 0x801D53D0, "u32"), ("score2", 0x801D53D4, "u32"),
            ("gauge0", 0x801D544C, "u32"), ("gauge1", 0x801D5450, "u32"), ("gauge2", 0x801D5454, "u32"),
            ("tri0", 0x801D534C, "u32"), ("tri1", 0x801D5350, "u32"), ("tri2", 0x801D5354, "u32"),
            ("chain0", 0x801D550C, "u32"), ("chain1", 0x801D5510, "u32"), ("chain2", 0x801D5514, "u32"),
            ("latch0", 0x801D548C, "u32"), ("latcht0", 0x801D54CC, "s32"), ("miss0", 0x801D568C, "u32"),
            ("newpad", 0x8007B874, "u16"),
            ("banked1", 0x801D5790, "u32"), ("banked2", 0x801D5794, "u32"),
            ("camkey", 0x801D5338, "s32"), ("camtimer", 0x801D533C, "s32"),
            ("pitch", 0x8007B790, "s16"), ("yaw", 0x8007B792, "s16"), ("roll", 0x8007B794, "s16"),
            ("eye_x", 0x800840B8, "s32"), ("eye_y", 0x800840BC, "s32"), ("eye_z", 0x800840C0, "s32"),
            ("dt", 0x1F800393, "u8"),
            # The lamp beams' clip cursors: the hall's plain actors on clips
            # 1 and 2 (the floor pass seats them at these nodes).
            ("beam1", 0x80082FFC + 0x68, "s16"), ("beam2", 0x80081E44 + 0x68, "s16"),
            ("rng", 0x80009010, "u32"),
        ],
        # The banner counter through READY, the GO! accumulator through its
        # fade, the lead-in count, then the song's game frames.
        key=lambda r: (r["state"], r["counter"]) if r["state"] == 3
        else (r["state"], r["go"]) if r["state"] in (4, 5)
        else (r["state"], r["lead"]) if r["state"] in (6, 7)
        else None,
        # A song frame is a move of the beat phase or the state.
        song=lambda r: r["state"] >= 10,
        moved=["phase", "state"],
        skip=lambda r: r["state"] < 3 or r["state"] > 20,
    ),
    # The fishing pond (PROT 0972): the driver's state word, the cast, the
    # lure's accumulators, the band check and the fight; the rand() word is
    # the BIOS seed, which the engine's pond stream is seated on (harness).
    # A game frame is a move of any word; each state's frames pair by their
    # ordinal in the state.
    "fishing": dict(
        words=[
            ("state", 0x801D926C, "u32"), ("power", 0x801D9274, "s32"), ("record", 0x801D927C, "s32"),
            ("height", 0x801D9178, "s32"), ("band", 0x801D90E8, "u32"), ("bandcd", 0x801D90EC, "s32"),
            ("tension", 0x801D9168, "s32"), ("casts", 0x80084460, "s32"), ("rng", 0x80009010, "u32"),
            ("lx", 0x801D9174, "s32"), ("lz", 0x801D917C, "s32"), ("species", 0x801D91CC, "u32"),
            ("strength", 0x801D91B8, "s32"), ("dt", 0x1F800393, "u8"),
            ("gframe", 0x8007B798, "u32"), ("held", 0x8007B850, "u16"), ("edge", 0x8007B874, "u16"),
            ("pull", 0x801D9148, "s32"), ("redge", 0x801D90D8, "u32"), ("sway", 0x801D9140, "s32"),
            ("onhook", 0x801D91B4, "u32"), ("fmove", 0x801D910C, "u32"), ("points", 0x8008444C, "s32"),
            ("rep", 0x8007B93C, "u32"), ("repcd", 0x8007B940, "s32"),
        ],
        # The replay's pad: Cross closed-loop on the fishing globals.
        policy="fishing_catch",
        key=lambda r: None,
        song=lambda r: True,
        moved=["state", "power", "record", "height", "band", "bandcd", "tension", "rng", "lx", "lz"],
        group="state",
        skip=lambda r: r["state"] < 0xC or r["state"] > 0x28,
    ),
    # The Baka Fighter cabinet (PROT 0976): the cabinet's state and clocks,
    # the round, both fighters' HP, wins, chosen attack and combo, and the
    # rand() word the cabinet's stream is seated on (harness). Frames pair
    # by their ordinal in each cabinet state.
    "baka": dict(
        words=[
            ("state", 0x801DBF44, "u32"), ("scene", 0x801DC128, "s32"), ("stimer", 0x801DBF88, "s32"),
            ("intro", 0x801DBE94, "s32"), ("round", 0x801DBF8C, "s32"), ("mphase", 0x801DBF78, "s32"),
            ("hp0", 0x801DBFC4, "s32"), ("hp1", 0x801DC06C, "s32"), ("wins0", 0x801DBFF0, "s32"),
            ("wins1", 0x801DC098, "s32"), ("type0", 0x801DBFE0, "s32"), ("type1", 0x801DC088, "s32"),
            ("combo0", 0x801DBFEC, "s32"), ("combo1", 0x801DC094, "s32"), ("rng", 0x80009010, "u32"),
            ("dt", 0x1F800393, "u8"), ("gframe", 0x8007B798, "u32"), ("held", 0x8007B850, "u16"),
            ("edge", 0x8007B874, "u16"),
            # The frame driver's cost ring and its cursor, and the drive word
            # the announcer's polls follow: retail's price of each frame.
            ("ringcur", 0x8007B758, "u32"), ("drive", 0x8007BC20, "u32"),
            *[(f"ring{i}", 0x80084098 + 2 * i, "s16") for i in range(16)],
        ],
        key=lambda r: None,
        song=lambda r: True,
        moved=["state", "scene", "stimer", "intro", "hp0", "hp1", "type0", "type1", "rng"],
        group="state",
        skip=lambda r: r["state"] > 200,
    ),
    # The Muscle Dome hub's first visit (PROT 0977): the arm byte and its
    # counter family, each arm's frames by their ordinal in the arm.
    # The slot machine (PROT 0975): the reel state word, the balance, the
    # feature words, the reels, the payout and both streams (the LCG the
    # stops draw, the BIOS rand() the feature roll draws; the engine's is
    # seated on the capture's, harness). Frames pair by ordinal in a state.
    "slots": dict(
        words=[
            ("state", 0x801D3C84, "s32"), ("balance", 0x801D4114, "s32"), ("net", 0x801D3D40, "s32"),
            ("mode", 0x801D3CAC, "s32"), ("bonus", 0x801D3CB0, "s32"),
            ("pos0", 0x801D3CC0, "s32"), ("pos1", 0x801D3CC4, "s32"), ("pos2", 0x801D3CC8, "s32"),
            ("payout", 0x801D3D38, "s32"), ("line", 0x801D3C8C, "s32"),
            ("lcg", 0x801D3C80, "u32"), ("rng", 0x80009010, "u32"), ("antic", 0x801D3CA4, "s32"),
            ("timer", 0x801D3C94, "s32"), ("stopped", 0x801D3D2C, "s32"),
            ("dt", 0x1F800393, "u8"), ("gframe", 0x8007B798, "u32"), ("edge", 0x8007B874, "u16"),
        ],
        # The engine keeps the reels in the payline frame.
        norm=dict.fromkeys(("pos0", "pos1", "pos2"), lambda v: (v + 0x1000) % 0x1400),
        # Both streams draw every vsync, so the engine's row 1 (the seat, the
        # state's own RAM) stands one vsync before retail's first row.
        lead=1,
        # ... and so every vsync is a frame of both streams: rows pair by vsync.
        by_vsync=True,
        key=lambda r: None,
        song=lambda r: True,
        moved=["state", "balance", "pos0", "pos1", "pos2", "payout", "lcg", "rng"],
        group="state",
        skip=lambda r: r["state"] < 0,
    ),
    "hub": dict(
        words=[
            ("arm", 0x801D1A78, "u8"),
            ("backdrop", 0x801D1A7C, "s32"), ("intro", 0x801D1A80, "s32"), ("card", 0x801D1A84, "s32"),
            ("scale", 0x801D1A88, "s32"), ("hold", 0x801D1A70, "s32"), ("card_hold", 0x801D1A8C, "s32"),
            ("dt", 0x1F800393, "u8"),
        ],
        key=lambda r: None,
        song=lambda r: True,
        moved=["arm", "backdrop", "intro", "card", "scale", "hold", "card_hold"],
        group="arm",
        skip=lambda r: r["arm"] < 0 or r["arm"] > 0x16,
    ),
}


# The columns that hold a `;`-joined list (`-` none). `keyed` and `silent` are
# the engine's own: the cue ids that started a voice, and how many ring cues
# came due and started none.
SOUND_COLUMNS = ("cues", "voices", "clips", "keyed", "silent")
# The music's: the track word, whether its sequence plays, the volume, the score's voices.
MUSIC_COLUMNS = ("word", "play", "vol", "mv")
# Vsyncs of silence on the score's voices that part two tracks, not two notes.
HUSH_VSYNCS = 20


def read(path):
    with open(path) as f:
        # The sound columns are `;`-joined lists; every other column is a number.
        return [{k: v if k in SOUND_COLUMNS else int(v) for k, v in r.items()} for r in csv.DictReader(f)]


def cue_stores(rows, ring):
    """`(vsync, id)` per cue stored. Retail's column is the ring's four slots
    (`ring`): a store is an id that newly fills one (the ager empties a played
    slot to `-1` the frame after, so a re-store shows as a new fill). The
    engine's column is the ids its tick stored (`-` none); an id it stores
    again on the next vsync is one store here, as the ring shows no more."""
    out, prev, last = [], ["-1"] * 4, {}
    for r in rows:
        c = r.get("cues") or "-"
        if not ring:
            ids = [int(x) for x in c.split(";") if x.lstrip("-").isdigit()]
            out += [(r["vsync"], i) for i in ids if last.get(i) != r["vsync"] - 1]
            last.update((i, r["vsync"]) for i in ids)
            continue
        cur = c.split(";")
        if len(cur) != 4:
            continue
        out += [(r["vsync"], int(cur[s])) for s in range(4) if cur[s] != prev[s] and cur[s] != "-1"]
        prev = cur
    return out


def calls(rows, column):
    """`(vsync, call)` per entry of a list column (`voices`, `clips`)."""
    return [(r["vsync"], c) for r in rows for c in (r.get(column) or "-").split(";") if c not in ("-", "")]


def music_edges(rows):
    """`(vsync, edge)`: `word:<id>` the track word changed, `play` / `stop` its
    sequence starts and stops, `hush` / `score` the score's voices fall silent
    for `HUSH_VSYNCS` and the first one after."""
    out, prev, silent, last = [], rows[0], False, rows[0]["vsync"]
    for r in rows:
        if r["word"] != prev["word"]:
            out.append((r["vsync"], f"word:{r['word']}"))
        if r["play"] != prev["play"]:
            out.append((r["vsync"], "play" if r["play"] else "stop"))
        if r["mv"]:
            if silent:
                out.append((r["vsync"], "score"))
            silent, last = False, r["vsync"]
        elif not silent and r["vsync"] - last >= HUSH_VSYNCS:
            silent = True
            out.append((last + 1, "hush"))
        prev = r
    return sorted(out)


# The track word that names no track: a store of it leaves what sounds alone.
PARK = 0x1000


def track_edges(rows):
    """`(vsync, edge)`: `on:<id>` a track starts, `off` what played stops."""
    out, now = [], None
    for i, r in enumerate(rows):
        was = now
        if not r["play"]:
            now = None
        elif now is None or r["word"] != PARK:
            now = r["word"]
        if i and now != was:
            out.append((r["vsync"], f"on:{now}" if now is not None else "off"))
    return out


def report_cues(retail, engine, out, name="cues"):
    """The two sides' cue stores aligned in order (a longest common
    subsequence of the ids): matched, retail-only and engine-only stores, and
    each match's vsync offset. `name`: the direct voice calls (`voices`) or the
    CD-XA clip starts (`clips`) instead."""
    import difflib
    if name == "music":
        # The engine's first row is the entry's, written without the director.
        r, e = music_edges(retail), music_edges(engine[1:])
        fmt = str
    elif name == "track":
        r, e = track_edges(retail), track_edges(engine[1:])
        fmt = str
    elif name != "cues":
        r, e = calls(retail, name), calls(engine, name)
        fmt = str
    else:
        r, e = cue_stores(retail, True), cue_stores(engine, False)
        fmt = lambda cid: f"{cid:#05x}"
    sm = difflib.SequenceMatcher(None, [i for _, i in r], [i for _, i in e], autojunk=False)
    lines, matched = [], 0
    for tag, a0, a1, b0, b1 in sm.get_opcodes():
        if tag == "equal":
            for k in range(a1 - a0):
                (rv, cid), (ev, _) = r[a0 + k], e[b0 + k]
                lines.append(f"{rv}\t{fmt(cid)}\t{ev}\t{ev - rv:+d}")
                matched += 1
            continue
        lines += [f"{v}\t{fmt(cid)}\t\tretail-only" for v, cid in r[a0:a1]]
        lines += [f"\t{fmt(cid)}\t{v}\tengine-only" for v, cid in e[b0:b1]]
    total = max(len(r), len(e))
    print(f"{name}: retail {len(r)}, engine {len(e)}, matched in order {matched}"
          + (f" ({matched / total:.3f})" if total else ""))
    for line in lines:
        if line.endswith("only"):
            print("  " + line.replace("\t", "  "))
    offs = [int(line.rsplit("\t", 1)[1]) for line in lines if not line.endswith("only")]
    if offs:
        print(f"  matched {name} offsets engine - retail (vsyncs): first {offs[0]}, min {min(offs)}, max {max(offs)}")
    with open(out / f"film-{name}.tsv", "w") as f:
        f.write("retail_vsync\tid\tengine_vsync\toffset\n" + "\n".join(lines) + "\n")
    # The film's constant offset is the state's own vsync phase, so a channel's
    # timing is how far its pairs spread about it.
    mid = sorted(offs)[len(offs) // 2] if offs else 0
    return dict(retail=len(r), engine=len(e), paired=matched, offset=mid, offsets=offs,
                spread=max((abs(o - mid) for o in offs), default=0))


def shift_spans(pad, shift):
    out = []
    for item in filter(None, (i.strip() for i in pad.split(","))):
        rng, btn = item.split(":")
        lo, hi = (int(x) + shift for x in rng.split("-"))
        out.append(f"{lo}-{hi}:{btn}")
    return ",".join(out)


def frames(rows, spec):
    """One row per game frame, keyed for pairing: the pre-song frames on the
    set's own key, the song's frames by their ordinal from its first."""
    out, seen, n, prev, visits = [], set(), 0, None, {}
    for r in rows:
        if spec["skip"](r):
            continue
        if spec["song"](r):
            if prev is None or any(r[c] != prev[c] for c in spec["moved"]):
                group = r[spec["group"]] if "group" in spec else "song"
                if "group" in spec and (prev is None or prev[spec["group"]] != group):
                    # A group the film re-enters (a second round's states) is
                    # its own run: the key carries which visit this is.
                    n = 0
                    visits[group] = visits.get(group, 0) + 1
                n += 1
                out.append(((group, visits.get(group, 1), n), r))
            prev = r
            continue
        k = spec["key"](r)
        if k not in seen:
            seen.add(k)
            out.append((k, r))
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("label")
    ap.add_argument("--set", required=True, choices=sorted(SETS))
    ap.add_argument("--pad", default="", help="A-B:BTN spans in vsyncs from the state's load (both sides)")
    ap.add_argument("--shift", type=int, default=0,
                    help="engine ticks the engine's row 1 stands ahead of retail's vsync 1: the engine's pad "
                         "spans move by this much (a no-pad run prints it as the vsync offset)")
    ap.add_argument("--frames", type=int, default=600, help="vsyncs filmed")
    ap.add_argument("--out")
    ap.add_argument("--iso", default=os.environ.get("LEGAIA_DISC_BIN"))
    ap.add_argument("--no-retail", action="store_true", help="reuse the retail film")
    ap.add_argument("--no-engine", action="store_true", help="reuse the engine film")
    ap.add_argument("--show", type=int, default=12, help="diverging frames printed per column")
    ap.add_argument("--shots", default="",
                    help="retail vsyncs whose displayed frame is scored against the engine's (comma list, or "
                         "A-B/N for every Nth vsync); the slot machine's film")
    ap.add_argument("--voices", action="store_true",
                    help="retail: log the overlay's direct voice keys and releases and every CD-XA clip start "
                         "(breakpoints, so the slower core); the film then scores a `voices` and a `clips` "
                         "channel beside the cues, the engine's behind the hosts' audio director")
    ap.add_argument("--policy", nargs="?", const="", default=None,
                    help="drive a closed-loop pad policy on both sides, each on its own words, with the "
                         "engine on its own clock: the set's own (fishing: `fishing_catch`, a catch) or "
                         "the one named (`fishing_snap`: hold Cross from the hook to the break)")
    ap.add_argument("--replay", action="store_true",
                    help="rules differential: the engine ticks the session once per retail game frame on "
                         "retail's step and pad words (fishing; harness-only), paired by retail vsync")
    ap.add_argument("--allow-patched", action="store_true",
                    help="film a state saved on a patched disc (refused by default unless a committed film set names it)")
    a = ap.parse_args()
    lane_guards.refuse_patched_state(a.label, a.allow_patched, "minigame-film")
    spec = SETS[a.set]
    shots = []
    for item in filter(None, (i.strip() for i in a.shots.split(","))):
        if "/" in item:
            rng, step = item.split("/")
            lo, hi = (int(x) for x in rng.split("-"))
            shots += range(lo, hi + 1, int(step))
        else:
            shots.append(int(item))
    out = Path(a.out or REPO / "captures" / "minigame-film" / a.label).resolve()
    out.mkdir(parents=True, exist_ok=True)
    if not a.no_retail:
        (out / ".tmp").mkdir(exist_ok=True)
        env = dict(
            os.environ,
            LEGAIA_PAD_SCRIPT=a.pad,
            LEGAIA_FILM_WORDS=",".join(f"{n}=0x{addr:08X}:{k}" for n, addr, k in spec["words"]),
            LEGAIA_FILM_POLICY=(a.policy or spec.get("policy", "")) if a.replay or a.policy is not None else "",
            LEGAIA_FILM_VOICES="1" if a.voices else "",
            LEGAIA_FILM_SHOTS=",".join(map(str, shots)),
            LEGAIA_PCSX_PROFILE_DIR=str(out / ".pcsx-profile"),
            TMPDIR=str(out / ".tmp"),
        )
        subprocess.run(
            ["timeout", "--kill-after=5", str(max(a.frames, 300) * (6 if a.voices else 1)), "bash",
             str(REPO / "scripts/pcsx-redux/run_probe.sh"),
             # No window: a windowed probe in an agent or CI shell never quits.
             # Breakpoints do not fire on the fast core.
             *([] if a.voices else ["--fast"]), "--headless", "--iso", a.iso, "--scenario", a.label,
             "--lua", str(REPO / "scripts/pcsx-redux/autorun_minigame_film.lua"),
             "--frames", str(a.frames), "--out-dir", str(out)],
            cwd=REPO, env=env, check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
    if not a.no_engine:
        env = dict(
            os.environ,
            LEGAIA_RC_MINIGAME_FILM=shift_spans(a.pad, a.shift + spec.get("lead", 0)),
            LEGAIA_SEAT_MINIGAME_FIELD_PAD=a.pad,
            LEGAIA_RC_MINIGAME_FILM_OUT=str(out / "engine.csv"),
            LEGAIA_RC_MINIGAME_FILM_TICKS=str(a.frames),
            RUST_LOG="error",
        )
        if a.voices:
            # The hosts' director behind a detached output: the `clips`,
            # `keyed` and `silent` columns.
            env["LEGAIA_RC_MINIGAME_FILM_AUDIO"] = "1"
        if a.replay:
            env["LEGAIA_RC_MINIGAME_FILM_REPLAY"] = str(out / "minigame_film.csv")
        elif a.policy is not None:
            env["LEGAIA_RC_MINIGAME_FILM_POLICY"] = a.policy or spec.get("policy", "")
        if shots:
            # The engine's row for a retail vsync stands the set's lead on.
            lead = spec.get("lead", 0)
            env["LEGAIA_RC_MINIGAME_FILM_SHOTS"] = ",".join(f"{v}:{v + lead}" for v in shots)
            env.setdefault("XMODIFIERS", "@im=none")
        exe = os.environ.get("LEGAIA_ENGINE_BIN") or REPO / "target" / "release-test" / "legaia-engine"
        lane_guards.require_oracles(exe, "minigame-film")
        subprocess.run(
            [str(exe), "retail-compare", "--out", str(out / "rc"), "--library", str(REPO / "saves/library"),
             "--extracted-root", str(REPO / "extracted"), "--manifest", str(REPO / "scripts/scenarios.toml"),
             "--filter", f"={a.label}", *(["--images"] if shots else [])],
            cwd=REPO, env=env, check=True, stdout=subprocess.DEVNULL,
        )
    retail = read(out / "minigame_film.csv")
    engine = read(out / "engine.csv")[spec.get("lead", 0):]
    for e in engine:
        e["vsync"] -= spec.get("lead", 0)
    for c, fn in spec.get("norm", {}).items():
        for r in retail:
            r[c] = fn(r[c])
    if a.replay or spec.get("by_vsync"):
        by_v = {r["vsync"]: r for r in retail}
        ef = [(e["vsync"], e) for e in engine[0 if spec.get("by_vsync") else 1:]]
        rf = [(v, by_v[v]) for v, _ in ef if v in by_v]
    else:
        rf = frames(retail, spec)
        ef = frames(engine, spec)
    by_key = dict(ef)
    paired = [(r, by_key.get(k)) for k, r in rf]
    keys = {id(r): k for k, r in rf}
    both = [(r, e) for r, e in paired if e is not None]
    cols = [c for c in engine[0] if c in retail[0] and c != "vsync" and c not in SOUND_COLUMNS + MUSIC_COLUMNS]
    print(f"{a.label}: retail {len(rf)} game frames, engine {len(ef)}, paired {len(both)}")
    if both:
        lag = [e["vsync"] - r["vsync"] for r, e in both]
        print(f"vsync offset engine - retail: first {lag[0]}, last {lag[-1]}, min {min(lag)}, max {max(lag)}")
    unpaired = [r for r, e in paired if e is None]
    if unpaired:
        print(f"retail game frames with no engine frame on the key: {len(unpaired)}, first at vsync "
              f"{unpaired[0]['vsync']} {keys[id(unpaired[0])]}")
    table = []
    for c in cols:
        off = [(r, e) for r, e in both if r[c] != e[c]]
        table.append((c, len(both) - len(off), len(both), off))
    print(f"{'column':>10} {'agree':>11}  first diverging game frame (retail vsync: retail / engine)")
    for c, ok, n, off in table:
        first = "" if not off else f"vsync {off[0][0]['vsync']}: {off[0][0][c]} / {off[0][1][c]}"
        print(f"{c:>10} {ok:>5}/{n:<5}  {first}")
    for c, ok, n, off in table:
        if off and a.show:
            print(f"-- {c}: " + ", ".join(f"{r['vsync']}:{r[c]}/{e[c]}" for r, e in off[: a.show]))
    with open(out / "film-score.tsv", "w") as f:
        f.write("column\tagree\tpaired\tfirst_vsync\tretail\tengine\n")
        for c, ok, n, off in table:
            fr = off[0] if off else None
            f.write(f"{c}\t{ok}\t{n}\t{fr[0]['vsync'] if fr else ''}\t{fr[0][c] if fr else ''}\t"
                    f"{fr[1][c] if fr else ''}\n")
    sound = {}
    if "cues" in retail[0] and "cues" in engine[0]:
        sound["cues"] = report_cues(retail, engine, out)
    for name in ("voices", "clips"):
        if name in retail[0] and name in engine[0] and (calls(retail, name) or a.voices):
            sound[name] = report_cues(retail, engine, out, name)
    if a.voices and "mv" in retail[0] and engine[-1].get("play", -1) != -1:
        sound["music"] = report_cues(retail, engine, out, "music")
        # The field track's starts and stops, on the film's own clock: a lone
        # pair spreads about nothing, so its offset is read against the cues'.
        track = report_cues(retail, engine, out, "track")
        clock = sound.get("cues", {}).get("offset", 0)
        track["spread"] = max((abs(o - clock) for o in track["offsets"]), default=0)
        sound["track"] = track
    mute = calls(engine, "silent")
    if mute:
        print(f"ring cues that came due and started no voice: {sum(int(n) for _, n in mute)}, "
              f"first at vsync {mute[0][0]}")
    sound["silent"] = sum(int(n) for _, n in mute)
    (out / "film-sound.json").write_text(json.dumps(sound, indent=1) + "\n")
    if (out / "film-images.tsv").exists():
        rows = [r for r in csv.DictReader(open(out / "film-images.tsv"), delimiter="\t") if r["within"] != "-"]
        if rows:
            w = [float(r["within"]) for r in rows]
            low = min(rows, key=lambda r: float(r["within"]))
            print(f"images: {len(rows)} shots, mean within {sum(w) / len(w):.4f}, min {min(w):.4f} "
                  f"at vsync {low['retail_vsync']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

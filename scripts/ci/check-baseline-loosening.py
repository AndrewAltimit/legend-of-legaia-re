#!/usr/bin/env python3
"""A ratchet baseline may not loosen without a ledger entry that says why.

Every ratchet in this repository compares a measurement against a committed
baseline file, and every one of them accepts a new baseline in the same commit
as the code that moved it. Most of those ratchets read inputs CI does not have
(the disc, the dump corpus, the save library), so on a runner they skip. What
is left is the baseline file itself, which is plain text and needs nothing: a
value in it that got worse is visible in the diff alone.

This gate reads each baseline at a base revision and in the working tree,
walks the numeric leaves, and fails on any that moved the wrong way - a score
that fell, a worklist that grew, an entry added to a known-bad set, a
baselined key that disappeared - unless `scripts/ci/baseline-loosenings.toml`
records that exact transition with a reason. The ledger is the record of
every time a ratchet was let out, which a squash-merged history otherwise
buries in a wave commit.

    check-baseline-loosening.py                 # working tree vs merge-base with main
    check-baseline-loosening.py --base REV      # working tree vs REV
    check-baseline-loosening.py --propose       # print ledger entries for what loosened
    check-baseline-loosening.py --self-test

Needs no disc and no build. Exits 1 on an unrecorded loosening.
"""

from __future__ import annotations

import argparse
import fnmatch
import json
import subprocess
import sys
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent.parent
LEDGER = Path(__file__).resolve().parent / "baseline-loosenings.toml"

# Which way each baselined leaf is allowed to move. First matching pattern
# wins; a numeric leaf no pattern covers is a finding, so a new baseline key
# cannot arrive unclassified.
#
#   up    higher is better: a fall is a loosening
#   down  lower is better: a rise is a loosening
#   absdown  a signed figure whose ideal is zero (a level in dB): a rise
#         in its magnitude is a loosening, whichever side of zero it sits
#   pin   a setting of the measurement: any change is a loosening
#   set   a list of known-bad entries: an addition is a loosening
#   skip  not a ratcheted value
RULES: dict[str, list[tuple[str, str]]] = {
    "scripts/ci/port-catalog-baseline.json": [
        ("totals/*", "up"),
        ("worklist/*", "down"),
        ("live/*", "down"),
    ],
    "scripts/ci/cost-baseline.json": [
        ("tolerance/*", "pin"),
        ("counts/*", "down"),
    ],
    "scripts/ci/disc-coverage-baseline.json": [("*", "up")],
    "scripts/ci/differential-coverage-baseline.json": [("*", "up")],
    "scripts/ci/port-provenance-baseline.json": [
        ("unwaived/*", "down"),
        ("stale_waivers", "down"),
    ],
    "scripts/ci/byte-account-baseline.json": [
        ("*work_bytes*", "down"),
        ("*", "up"),
    ],
    "scripts/ci/retail-compare-baseline.json": [
        ("settle_ticks", "pin"),
        ("classes/*", "skip"),
        ("states/*", "up"),
        # Identical pixels of a still (`baseline_report::ratcheted_pixels`).
        ("pixels/*", "up"),
    ],
    # The strict film score: a film's identical pixels and frames rise and its
    # worst moment falls. The pair count, words and steps name the run.
    "scripts/ci/film-strict-baseline.json": [
        ("*/pairs", "skip"),
        ("*/rand", "skip"),
        ("*/steps", "skip"),
        ("*/worst", "down"),
        ("*", "up"),
    ],
    # The register of reasons. A set's unexplained pixels fall; its share may fall
    # with them when a cause that had a reason is fixed. The losses are held by the
    # two ratchets above, and a claim is held to its pixels by its digest.
    "scripts/ci/pixel-reasons-baseline.json": [
        ("floors/*/unexplained", "down"),
        ("*", "skip"),
    ],
    "scripts/ci/film-cue-baseline.json": [
        ("films/*/retail_cues", "skip"),
        ("films/*", "up"),
    ],
    "scripts/ci/walk-film-rand-baseline.json": [
        ("films/*/draws", "skip"),
        ("films/*", "up"),
    ],
    # A talk beside its recording: the parts that differ and how far its box
    # opens and closes from retail's fall. The digest names the recording.
    "scripts/ci/npc-talks-baseline.json": [
        ("talks/*/parts", "down"),
        ("talks/*/open", "down"),
        ("talks/*/close", "down"),
        ("talks/*", "skip"),
    ],
    # People over 45 idle seconds: the vsyncs a placement is off retail's fall.
    "scripts/ci/npc-idle-baseline.json": [
        ("people/*/off", "down"),
        ("people/*", "skip"),
    ],
    # An NPC cast: the placement parts that differ from retail's fall.
    "scripts/ci/npc-casts-baseline.json": [
        ("casts/*/parts", "down"),
        ("casts/*", "skip"),
    ],
    # A walker with the player in its way: the paths that differ fall.
    "scripts/ci/npc-blocks-baseline.json": [
        ("films/*/off", "down"),
        ("films/*", "skip"),
    ],
    # A battle-end film: its cue, match and image figures and each state's
    # reach, rand and image rise; a state's length gap falls. The retail
    # lengths and cue count belong to the recording.
    "scripts/ci/battle-end-baseline.json": [
        ("films/*/retail_cues", "skip"),
        ("films/*/states/*/retail", "skip"),
        ("films/*/states/*/gap", "down"),
        ("films/*/states/*/cam_yaw", "down"),
        ("films/*/states/*/cam_tr", "down"),
        ("films/*", "up"),
    ],
    # A field, door or cutscene sound film: per edge group, the paired count rises, the widest
    # offset and the engine-only count fall; retail's count is the recording's.
    "scripts/ci/field-sound-baseline.json": [
        ("films/*/retail", "skip"),
        ("films/*/paired", "up"),
        ("films/*/widest", "down"),
        ("films/*/engine_only", "down"),
    ],
    "scripts/ci/door-sound-baseline.json": [
        ("films/*/retail", "skip"),
        ("films/*/paired", "up"),
        ("films/*/widest", "down"),
        ("films/*/engine_only", "down"),
    ],
    "scripts/ci/cutscene-sound-baseline.json": [
        ("films/*/retail", "skip"),
        ("films/*/paired", "up"),
        ("films/*/widest", "down"),
        ("films/*/engine_only", "down"),
    ],
    # The browser page's battle films against the window's, a film a key.
    "scripts/ci/film-page-baseline.json": [
        ("*/exact", "up"),
        ("*/step", "up"),
        ("*/worst", "up"),
        ("*/identical", "up"),
        ("*/frames", "skip"),
    ],
    # The played mix: the clipped samples follow the blows a fight rolls.
    "scripts/ci/played-sound-baseline.json": [
        ("films/*/within", "up"),
        ("films/*/level", "absdown"),
        ("films/*/missing", "down"),
        ("films/*/extra", "down"),
        ("films/*/steady", "up"),
        ("films/*/aligned", "up"),
        ("films/*", "skip"),
    ],
    # One battle action a film, the same score.
    "scripts/ci/played-battle-baseline.json": [
        ("films/*/within", "up"),
        ("films/*/level", "absdown"),
        ("films/*/missing", "down"),
        ("films/*/extra", "down"),
        ("films/*/steady", "up"),
        ("films/*/aligned", "up"),
        ("films/*", "skip"),
    ],
    # A picture film: the shares of equal pixels, the worst pass, and the paired
    # and identical passes rise; the passes either side has alone fall. The
    # digest names the recording.
    "scripts/ci/motion-films-baseline.json": [
        ("films/*/exact", "up"),
        ("films/*/step", "up"),
        ("films/*/worst", "up"),
        ("films/*/passes", "up"),
        ("films/*/identical", "up"),
        ("films/*/retail_alone", "down"),
        ("films/*/engine_alone", "down"),
        ("films/*", "skip"),
    ],
    "scripts/ci/entrance-films-baseline.json": [
        ("films/*/exact", "up"),
        ("films/*/step", "up"),
        ("films/*/worst", "up"),
        ("films/*/passes", "up"),
        ("films/*/identical", "up"),
        ("films/*/retail_alone", "down"),
        ("films/*/engine_alone", "down"),
        ("films/*", "skip"),
    ],
    "scripts/ci/field-situations-baseline.json": [
        ("films/*/exact", "up"),
        ("films/*/step", "up"),
        ("films/*/worst", "up"),
        ("films/*/passes", "up"),
        ("films/*/identical", "up"),
        ("films/*/retail_alone", "down"),
        ("films/*/engine_alone", "down"),
        ("films/*", "skip"),
    ],
    "scripts/ci/title-films-baseline.json": [
        ("films/*/exact", "up"),
        ("films/*/step", "up"),
        ("films/*/worst", "up"),
        ("films/*/passes", "up"),
        ("films/*/identical", "up"),
        ("films/*/retail_alone", "down"),
        ("films/*/engine_alone", "down"),
        ("films/*", "skip"),
    ],
    # A minigame sound film: per channel, as a field sound film's group; the
    # ring cues that started no voice fall.
    "scripts/ci/minigame-sound-baseline.json": [
        ("films/*/retail", "skip"),
        ("films/*/paired", "up"),
        ("films/*/spread", "down"),
        ("films/*/engine_only", "down"),
        ("films/*/silent", "down"),
    ],
    # A cutscene film: the stops the engine makes and whether it visits
    # retail's scenes rise; the widest lag and the camera's off vsyncs fall; the
    # lag on the last op is signed, best at zero. The op and vsync counts are
    # the recording's.
    "scripts/ci/cutscene-baseline.json": [
        ("films/*/ops", "skip"),
        ("films/*/vsyncs", "skip"),
        ("films/*/made", "up"),
        ("films/*/scenes", "up"),
        ("films/*/last", "absdown"),
        ("films/*/widest", "down"),
        ("films/*/camera", "down"),
    ],
    # The long story scenes, the same rows.
    "scripts/ci/cutscene-story-baseline.json": [
        ("films/*/ops", "skip"),
        ("films/*/vsyncs", "skip"),
        ("films/*/made", "up"),
        ("films/*/scenes", "up"),
        ("films/*/last", "absdown"),
        ("films/*/widest", "down"),
        ("films/*/camera", "down"),
    ],
    # The PCM channels: a correlation is better higher, the core residual
    # (dB below the recording) lower, and a level is the engine's dB off
    # retail's, signed, best at zero.
    "scripts/ci/audio-pcm-baseline.json": [
        # An emitter state's plain track score: where the score stands under
        # the emitter's energy, reported and not a ratchet.
        ("states/*/place_*", "skip"),
        ("states/*/*_corr", "up"),
        ("states/*/*_residual", "down"),
        ("states/*/*_level", "absdown"),
        # The whole mix: the share of seconds inside the tolerance, and the
        # widest lag among them.
        ("states/*/mix_within", "up"),
        ("states/*/mix_lag", "down"),
    ],
    "scripts/ci/audio-sweep-baseline.json": [("states/*", "up")],
    # The cue and sequencer differentials: a state's rows that differ from
    # retail's, and a track's vsyncs that do, may not rise. The row counts
    # beside them describe the measurement.
    "scripts/ci/cue-differential-baseline.json": [
        ("*/*/alike", "skip"),
        ("*/*/total", "skip"),
        ("*/*/*", "down"),
    ],
    "scripts/ghidra-analysis/dump-base-baseline.json": [("shifted", "set")],
    "scripts/ghidra-analysis/jal-target-baseline.json": [("unresolved", "set")],
    "scripts/replays/boot_logos_baseline.toml": [("*", "up")],
    "scripts/replays/chapter1_frontier_baseline.toml": [("*", "up")],
    "scripts/replays/critical_path_baseline.toml": [("*", "up")],
    # Part C's shortcut rows are ceilings (a run asserts <=), so they ratchet down.
    "scripts/replays/full_game_baseline.toml": [("shortcuts/*", "down"), ("*", "up")],
    "scripts/replays/menu_replay_baseline.toml": [("*", "up")],
    "scripts/replays/minigame_replay_baseline.toml": [("*", "up")],
    "scripts/replays/play_compose_baseline.toml": [("*", "up")],
}

ABSENT = "absent"

# Sections of one baseline that are the same ratchet split across lists. A
# leaf under the first prefix is compared and ledgered under the second, so
# moving a row between the lists is no loosening and the ledger keeps one key
# per measurement. The retail-compare baseline files its patched-disc states
# (`resident_patch`) under `patched_states`, apart from the retail list the
# ratchet and the site read; their values still may not fall unrecorded.
FOLD: dict[str, list[tuple[str, str]]] = {
    "scripts/ci/retail-compare-baseline.json": [("patched_states/", "states/")],
}


def parse(path: str, text: str) -> dict:
    return tomllib.loads(text) if path.endswith(".toml") else json.loads(text)


def direction(rules: list[tuple[str, str]], key: str) -> str | None:
    for pattern, way in rules:
        if fnmatch.fnmatchcase(key, pattern):
            return way
    return None


def leaves(node, rules: list[tuple[str, str]], prefix: str = "") -> dict[str, object]:
    """Flatten a baseline to `{key: value}` over its ratcheted leaves. A list
    under a `set` rule contributes one `key/<entry>` leaf per entry."""
    out: dict[str, object] = {}
    if isinstance(node, dict):
        for name, child in node.items():
            out.update(leaves(child, rules, f"{prefix}/{name}" if prefix else str(name)))
    elif isinstance(node, list):
        if direction(rules, prefix) == "set":
            for entry in node:
                out[f"{prefix}/{entry}"] = "listed"
    elif isinstance(node, bool):
        pass
    elif isinstance(node, (int, float)):
        out[prefix] = node
    return out


def folded(path: str, flat: dict[str, object]) -> dict[str, object]:
    """`flat` with each `FOLD` prefix of `path` renamed to its target."""
    out: dict[str, object] = {}
    for key, value in flat.items():
        for src, dst in FOLD.get(path, []):
            if key.startswith(src):
                key = dst + key[len(src):]
                break
        out[key] = value
    return out


def loosenings(path: str, old: dict, new: dict) -> tuple[list[tuple[str, object, object]], list[str]]:
    """`(key, from, to)` for every leaf that moved the wrong way between two
    parses of one baseline, plus the keys no rule classifies."""
    rules = RULES[path]
    before, after = folded(path, leaves(old, rules)), folded(path, leaves(new, rules))
    found: list[tuple[str, object, object]] = []
    unclassified: list[str] = []
    for key in sorted(before.keys() | after.keys()):
        was, now = before.get(key, ABSENT), after.get(key, ABSENT)
        # A set entry is classified by its list, not its own name.
        way = "set" if "listed" in (was, now) else direction(rules, key)
        if way is None:
            unclassified.append(key)
            continue
        if way == "skip" or was == now:
            continue
        if way == "set":
            if was == ABSENT:
                found.append((key, was, now))
            continue
        if was == ABSENT:
            continue  # a newly baselined figure tightens the ratchet
        if now == ABSENT:
            found.append((key, was, now))
        elif (
            way == "pin"
            or (way == "up" and now < was)
            or (way == "down" and now > was)
            or (way == "absdown" and abs(now) > abs(was))
        ):
            found.append((key, was, now))
    return found, unclassified


def load_ledger(path: Path = LEDGER) -> tuple[set[tuple[str, str, str, str]], list[str]]:
    """The recorded transitions as `(file, key, from, to)` strings, and the
    ledger's own defects."""
    recorded: set[tuple[str, str, str, str]] = set()
    problems: list[str] = []
    if not path.is_file():
        return recorded, problems
    for i, entry in enumerate(tomllib.loads(path.read_text()).get("loosening", [])):
        where = f"{path.name} entry {i + 1}"
        file = entry.get("file", "")
        if file not in RULES:
            problems.append(f"{where}: `file` is not a baseline this gate reads: {file!r}")
            continue
        if len(str(entry.get("reason", "")).split()) < 4:
            problems.append(f"{where}: `reason` must say why the ratchet was let out")
            continue
        for change in entry.get("changes", []):
            if len(change) != 3:
                problems.append(f"{where}: a change is [key, from, to]: {change!r}")
                continue
            key, was, now = change
            recorded.add((file, str(key), str(was), str(now)))
    return recorded, problems


def git(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(["git", *args], cwd=REPO, capture_output=True, text=True)


def resolve_base(requested: str | None) -> str:
    if requested:
        return requested
    head = git("rev-parse", "HEAD").stdout.strip()
    for main in ("origin/main", "main"):
        found = git("merge-base", "HEAD", main)
        if found.returncode == 0 and found.stdout.strip():
            base = found.stdout.strip()
            # On main itself the merge-base is HEAD: compare the tree to it.
            return base if base != head else "HEAD"
    return "HEAD"


def toml_value(value: object) -> str:
    return json.dumps(value)


def propose(found: dict[str, list[tuple[str, object, object]]]) -> str:
    out = []
    for file, changes in found.items():
        out.append("[[loosening]]")
        out.append(f'file = "{file}"')
        out.append('reason = ""')
        out.append("changes = [")
        for key, was, now in changes:
            out.append(f"  [{toml_value(key)}, {toml_value(was)}, {toml_value(now)}],")
        out.append("]")
        out.append("")
    return "\n".join(out)


def self_test() -> int:
    path = "scripts/ci/port-catalog-baseline.json"
    old = {"totals": {"ported": 10}, "worklist": {"port": 0}, "live": {"gap": 0}}
    cases = [
        ({"totals": {"ported": 11}, "worklist": {"port": 0}, "live": {"gap": 0}}, []),
        ({"totals": {"ported": 9}, "worklist": {"port": 0}, "live": {"gap": 0}}, ["totals/ported"]),
        ({"totals": {"ported": 10}, "worklist": {"port": 2}, "live": {"gap": 0}}, ["worklist/port"]),
        ({"totals": {"ported": 10}, "worklist": {"port": 0}}, ["live/gap"]),
    ]
    failures = 0
    for new, want in cases:
        got = [k for k, _, _ in loosenings(path, old, new)[0]]
        if got != want:
            print(f"self-test: {new} -> {got}, want {want}")
            failures += 1
    sets = "scripts/ghidra-analysis/jal-target-baseline.json"
    got = [k for k, _, _ in loosenings(sets, {"unresolved": ["a"]}, {"unresolved": ["b"]})[0]]
    if got != ["unresolved/b"]:
        print(f"self-test: set growth -> {got}")
        failures += 1
    pinned = "scripts/ci/retail-compare-baseline.json"
    got = loosenings(
        pinned,
        {"settle_ticks": 60, "states": {"s": {"image": 0.9}}, "classes": {"s": "battle"}},
        {"settle_ticks": 30, "states": {"s": {"image": 0.95}}, "classes": {}},
    )[0]
    if [k for k, _, _ in got] != ["settle_ticks"]:
        print(f"self-test: pin -> {got}")
        failures += 1
    moved = {"settle_ticks": 60, "states": {}, "patched_states": {"s": {"image": 0.9}}}
    got = loosenings(pinned, {"settle_ticks": 60, "states": {"s": {"image": 0.9}}}, moved)[0]
    if got:
        print(f"self-test: a row moved to patched_states -> {got}")
        failures += 1
    fell = {"settle_ticks": 60, "patched_states": {"s": {"image": 0.8}}}
    got = [k for k, _, _ in loosenings(pinned, moved, fell)[0]]
    if got != ["states/s/image"]:
        print(f"self-test: a patched_states fall -> {got}")
        failures += 1
    level = "scripts/ci/audio-pcm-baseline.json"
    base = {"states": {"s": {"track_level": -0.10, "track_corr": 0.99}}}
    for now, want in ((0.08, []), (-0.12, ["states/s/track_level"]), (0.11, ["states/s/track_level"])):
        new = {"states": {"s": {"track_level": now, "track_corr": 0.99}}}
        got = [k for k, _, _ in loosenings(level, base, new)[0]]
        if got != want:
            print(f"self-test: level -0.10 -> {now}: {got}, want {want}")
            failures += 1
    ends = "scripts/ci/battle-end-baseline.json"
    st = {"retail": 256, "reached": 1, "gap": 2, "rand": 1, "image": 0.99, "cam_yaw": 3, "cam_tr": 42}
    base = {"films": {"f": {"recording": "x", "image": 0.97, "cue": 1.0, "matched": 4, "retail_cues": 4, "states": {"s": st}}}}
    for change, want in (({"gap": 1, "retail": 200}, []), ({"gap": 3}, ["films/f/states/s/gap"]),
                         ({"rand": 0}, ["films/f/states/s/rand"]), ({"image": 0.98}, ["films/f/states/s/image"]),
                         ({"cam_tr": 34, "cam_yaw": 0}, []), ({"cam_tr": 43}, ["films/f/states/s/cam_tr"]),
                         ({"cam_yaw": 4}, ["films/f/states/s/cam_yaw"])):
        new = json.loads(json.dumps(base))
        new["films"]["f"]["states"]["s"].update(change)
        got = [k for k, _, _ in loosenings(ends, base, new)[0]]
        if got != want:
            print(f"self-test: battle-end {change} -> {got}, want {want}")
            failures += 1
    mg = "scripts/ci/minigame-sound-baseline.json"
    row = {"recording": "x", "silent": 0, "cues": {"retail": 3, "paired": 2, "spread": 4, "engine_only": 1}}
    for change, want in (({"paired": 3, "spread": 2}, []), ({"paired": 1, "spread": 5}, ["films/f/cues/paired", "films/f/cues/spread"])):
        new = {"films": {"f": {**row, "cues": {**row["cues"], **change}}}}
        got = [k for k, _, _ in loosenings(mg, {"films": {"f": row}}, new)[0]]
        if got != want:
            print(f"self-test: minigame-sound {change} -> {got}, want {want}")
            failures += 1
    if [k for k, _, _ in loosenings(mg, {"films": {"f": row}}, {"films": {"f": {**row, "silent": 2}}})[0]] != ["films/f/silent"]:
        print("self-test: minigame-sound silent")
        failures += 1
    sound = "scripts/ci/field-sound-baseline.json"
    grp = {"retail": 3, "paired": 2, "widest": 4, "engine_only": 1}
    base = {"films": {"f": {"recording": "x", "cues": grp}}}
    for change, want in (({"paired": 3, "widest": 2, "retail": 5}, []), ({"paired": 1}, ["films/f/cues/paired"]),
                         ({"widest": 5, "engine_only": 2}, ["films/f/cues/engine_only", "films/f/cues/widest"])):
        new = {"films": {"f": {"recording": "x", "cues": {**grp, **change}}}}
        got = [k for k, _, _ in loosenings(sound, base, new)[0]]
        if got != want:
            print(f"self-test: field-sound {change} -> {got}, want {want}")
            failures += 1
    cut = "scripts/ci/cutscene-baseline.json"
    row = {"recording": "x", "ops": 9, "made": 8, "last": -3, "widest": 5, "camera": 10, "vsyncs": 99, "scenes": 1}
    base = {"films": {"f": row}}
    for change, want in (({"last": 2, "ops": 4, "vsyncs": 50}, []), ({"last": 4}, ["films/f/last"]),
                         ({"made": 7, "camera": 11}, ["films/f/camera", "films/f/made"])):
        new = {"films": {"f": {**row, **change}}}
        got = sorted(k for k, _, _ in loosenings(cut, base, new)[0])
        if got != want:
            print(f"self-test: cutscene {change} -> {got}, want {want}")
            failures += 1
    unclassified = loosenings(path, old, {**old, "extra": 1})[1]
    if unclassified != ["extra"]:
        print(f"self-test: unclassified -> {unclassified}")
        failures += 1
    print("self-test: FAILED" if failures else "self-test: ok")
    return 1 if failures else 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--base", help="revision to compare against (default: merge-base with main)")
    ap.add_argument("--propose", action="store_true", help="print ledger entries for the loosenings found")
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args()
    if args.self_test:
        return self_test()

    base = resolve_base(args.base)
    if git("rev-parse", "--verify", "--quiet", f"{base}^{{commit}}").returncode != 0:
        print(f"baseline loosening: base revision {base!r} is not in this clone", file=sys.stderr)
        return 1

    recorded, problems = load_ledger()
    found: dict[str, list[tuple[str, object, object]]] = {}
    compared = 0
    for path in RULES:
        shown = git("show", f"{base}:{path}")
        if shown.returncode != 0:
            continue  # not baselined at the base: nothing to loosen
        old = parse(path, shown.stdout)
        here = REPO / path
        if not here.is_file():
            if (path, path, "present", "removed") not in recorded:
                found.setdefault(path, []).append((path, "present", "removed"))
            continue
        compared += 1
        moved, unclassified = loosenings(path, old, parse(path, here.read_text()))
        for key in unclassified:
            problems.append(f"{path}: `{key}` matches no rule in RULES - say which way it ratchets")
        for key, was, now in moved:
            if (path, key, str(was), str(now)) not in recorded:
                found.setdefault(path, []).append((key, was, now))

    if args.propose:
        print(propose(found), end="")
        return 0
    for problem in problems:
        print(f"baseline loosening: {problem}", file=sys.stderr)
    for path, changes in found.items():
        for key, was, now in changes:
            print(f"baseline loosening: {path}: {key}: {was} -> {now}", file=sys.stderr)
    total = sum(len(c) for c in found.values())
    if total or problems:
        if total:
            print(
                f"baseline loosening: {total} value(s) loosened against {base} with no ledger entry.\n"
                f"  If the code regressed, fix it. If the measurement legitimately moved, record it:\n"
                f"  scripts/ci/check-baseline-loosening.py --propose >> scripts/ci/baseline-loosenings.toml\n"
                f"  and fill in each `reason`.",
                file=sys.stderr,
            )
        return 1
    print(f"baseline loosening: OK ({compared} baselines against {base})")
    return 0


if __name__ == "__main__":
    sys.exit(main())

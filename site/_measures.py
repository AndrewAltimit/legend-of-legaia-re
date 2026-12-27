"""How the port compares with the original: the measures behind the home page's comparison section
and the timelines of the score page.

Every figure is read at build time from a committed file under `scripts/ci/` or `scripts/replays/`,
so the pages move when a baseline does and nothing here is typed by hand. A `Measure` counts the
recordings of one set that match the original, says in words what was compared and what that
leaves out, and lists the recordings that differ, worst first. The words for single recordings and for
the largest gaps are in `differences.toml`.

A strip says where in a recording the differences fall. Strips come from `film-timelines.json`
(`scripts/ci/film-timelines.py`); one that does not belong to its baseline row is left out.

    python3 site/_measures.py        # the measures as text, and the entries of differences.toml that no longer apply
"""

from __future__ import annotations

import html
import importlib.util
import json
import sys
import tomllib
from collections.abc import Callable
from dataclasses import dataclass, field, replace
from pathlib import Path

import _scores

REPO = Path(__file__).resolve().parent.parent
CI = REPO / "scripts" / "ci"
VSYNC = 60  # vertical syncs a second, for lengths in seconds

_spec = importlib.util.spec_from_file_location("film_timelines", CI / "film-timelines.py")
timelines = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(timelines)

# What the levels of a strip and of a bar mean, by kind of sample. The bounds are LEVELS of
# `film-timelines.py`; a test in `scripts/ci/test_site_measures.py` holds the two together.
STRIP_WORDS = {
    "picture": ("up to 0.1% of the picture", "up to 1%", "up to 5%", "more than 5%"),
    "camera": ("off for part of the interval", "up to half", "up to three quarters", "nearly all of it"),
    "sound": ("2.5 to 4 dB apart", "4 to 6 dB", "6 to 10 dB", "more than 10 dB"),
    "pace": ("up to 3 frames of 1/60 s apart", "4 to 9", "10 to 30", "more than 30"),
}


@dataclass
class Row:
    """One recording that differs."""
    id: str
    score: str
    rank: float
    strip: str = ""
    seconds: float = 0.0


@dataclass
class Measure:
    id: str
    noun: str                 # "battle recordings"
    same: str                 # what the matching ones do, after "N of M battle recordings ..."
    compared: str
    not_shown: str
    href: str
    link: str
    total: int = 0
    misses: int = 0
    kind: str = ""            # a key of STRIP_WORDS, when the rows have strips
    bands: list[tuple[str, int, int]] = field(default_factory=list)  # (label, count, level 0..4; 5 = not comparable)
    band_title: str = ""
    rows: list[Row] = field(default_factory=list)
    notes: list[str] = field(default_factory=list)
    usual: str = "No cause recorded."  # said of a recording with no entry in differences.toml


def _json(name: str) -> dict:
    try:
        return json.loads((CI / name).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


def _films(name: str, key: str = "films") -> dict:
    return _json(f"{name}-baseline.json").get(key, {})


def n_of(n: int) -> str:
    return f"{n:,}"


def plural(n: int, one: str, many: str | None = None) -> str:
    return f"{n:,} {one if n == 1 else many or one + 's'}"


def _strips(section: str) -> dict[str, dict]:
    """The section's strips that belong to the committed baseline, by film."""
    have = timelines.load().get("sections", {}).get(section, {})
    base = timelines.baseline(section)
    return {n: r for n, r in have.items()
            if n in base and r.get("off") and timelines.strip_problem(section, n, r, base[n]) is None}


def _bands(values: list[float], bounds: tuple, labels: tuple) -> list[tuple[str, int, int]]:
    """Counts of `values` by level; `labels` has one more entry than `bounds`, the first for zero."""
    counts = [0] * len(labels)
    for v in values:
        counts[0 if v <= 0 else 1 + sum(v > b for b in bounds)] += 1
    return [(lab, n, i) for i, (lab, n) in enumerate(zip(labels, counts))]


PICTURE_BANDS = ("identical", "up to 0.1% of the picture differs", "0.1% to 1%", "1% to 5%", "more than 5%")


def _share(v: float) -> str:
    """A share of pixels that differ, without rounding a difference to nothing."""
    return "less than 0.01%" if 0 < v < 0.0001 else f"{100 * v:.2f}%" if v < 0.01 else f"{100 * v:.1f}%"


# ---------------------------------------------------------------------------
# The measures. Each returns None when its baseline is missing or empty.
# ---------------------------------------------------------------------------

def story() -> Measure | None:
    lad = _scores.ladder()
    n, reached = lad["milestones"], lad["reached"]
    if not n or not isinstance(reached, int):
        return None
    runs = 1 + lad["seeds"]
    short = (reached < n) + lad["seeds"] - lad["seeds_full"]
    how = ("It uses only the buttons: a run that has to move or turn the player directly fails."
           if lad["pad_only"] else
           f"Where it finds no way to an object it may move or turn the player directly; the main run is "
           f"allowed {plural(lad['shortcuts'], 'such move')}.")
    return Measure(
        "story", "complete playthroughs", "reach the credits",
        f"A test program plays from New Game to the credits, through {n} story milestones, once on fixed "
        f"random numbers and {lad['seeds']} times on others. {how}",
        "Whether anything looks, sounds or behaves as it did: nothing here is compared with the original. "
        "Optional content is not covered, and a run may reload its own save after losing a fight.",
        "tooling/full-game-ladder.html", "How the playthroughs work", runs, short,
        bands=[("reach the credits", runs - short, 0), ("stop earlier", short, 4)], band_title="Complete playthroughs",
        notes=[f"The main run reaches {reached} of {n} milestones."])


def _still_causes(names: set[str]) -> tuple[int, int]:
    """Of these stills, how many have a measured cause in the capture, and how many in the port."""
    kinds = {c["id"]: c.get("kind") for c in _scores._toml(CI / "pixel-reasons.toml").get("cause", [])}
    capture, port = set(), set()
    for cause, rows in _json("pixel-reasons-baseline.json").get("claims", {}).items():
        (port if kinds.get(cause) == "engine-gap" else capture).update(names & set(rows))
    return len(capture - port), len(port)


def stills() -> Measure | None:
    st = _scores.stills()
    if not st:
        return None
    off = [(k, 1 - e) for k, _, e, _ in st if e < 1]
    low = {k for k, v in off if v > 0.01}
    capture, port = _still_causes(low)
    doc = _json("retail-compare-baseline.json")
    unscored, patched = len(doc.get("states", {})) - len(st), len(doc.get("patched_states", {}))
    notes = []
    if low:
        rest = len(low) - capture - port
        why = [f"{n} {text}" for n, text in (
            (capture, "because the saved game does not record what the screen was still showing or the capture was set up "
                      "differently"),
            (port, "because of a known fault in the port"), (rest, "without a measured cause")) if n]
        notes.append(f"{plural(len(low), 'picture')} {'differs' if len(low) == 1 else 'differ'} in more than 1% of the "
                     f"pixels: {', '.join(why)}.")
    if unscored or patched:
        notes.append(f"Not counted: {plural(unscored, 'saved moment')} with no usable picture and "
                     f"{patched} made on modified discs.")
    return Measure(
        "stills", "still pictures", "match the original exactly",
        "The port is put in the same situation as a saved game from the original, draws one picture at the "
        "console's 320x240 resolution, and every pixel is compared. One differing pixel counts.",
        "Movement, or the port's default enhancements. What a saved game does not hold, such as how far an "
        "animation had got, is copied from the original first.",
        "tooling/retail-compare.html", "How pictures are compared", len(st), len(off),
        bands=_bands([1 - e for _, _, e, _ in st], timelines.LEVELS["picture"], PICTURE_BANDS),
        band_title="Pictures by how much of the picture differs",
        rows=[Row(k, f"{_share(v)} of the pixels", v) for k, v in off], notes=notes)


def battle() -> Measure | None:
    films = _scores.strict_films()
    if not films:
        return None
    strips = _strips("battle")
    off = [(k, e, i, p) for k, e, i, p in films if i < p]
    pairs = sum(p for *_, p in films)
    lost = sum(p - i for _, _, i, p in films)
    worst = max((max(1 - e, 1e-9) for _, e, _, _ in off), default=0)
    return Measure(
        "battle", "battle recordings", "are identical in every picture",
        "Spells, summons, arts, strikes and items, picture by picture. "
        f"{n_of(lost)} of {n_of(pairs)} pictures differ. The port is given the original's frame lengths and random "
        "numbers, so this tests only the drawing and the animation.",
        "Whether a battle keeps the original's speed, which is counted separately. All-white and all-black pictures, and "
        "those during a disc read, are left out.",
        "tooling/cast-sequence-oracle.html", "How battles are recorded", len(films), len(off), "picture",
        # A film's mean rounds to 1.0000 while a frame still differs: it stays in the first band.
        bands=_bands([0 if i == p else max(1 - e, 1e-9) for _, e, i, p in films], timelines.LEVELS["picture"],
                     ("identical throughout", *PICTURE_BANDS[1:])),
        band_title="Recordings by how much of the picture differs, averaged over the recording",
        rows=[Row(k, f"{plural(p - i, 'picture')} of {n_of(p)}", (1 - e) / worst + (p - i) / p,
                  strips.get(k, {}).get("strip", ""), strips.get(k, {}).get("vsyncs", 0) / VSYNC)
              for k, e, i, p in off])


def motion() -> Measure | None:
    films = _films("motion-films")
    if not films:
        return None
    strips = _strips("motion")
    off = {k: v for k, v in films.items() if v["identical"] < v["passes"]}
    alone = sum(v["engine_alone"] + v["retail_alone"] for v in films.values())
    return Measure(
        "motion", "recordings of walks, menus and minigames", "are identical in every picture",
        "Walking, menus, shops and minigames, picture by picture, also on the original's frame lengths and random "
        "numbers. One differing pixel counts.",
        "Speed. "
        f"{plural(alone, 'picture')} that only one side showed {'is' if alone == 1 else 'are'} left out.",
        "tooling/walk-film.html", "How walks are recorded", len(films), len(off), "picture",
        bands=_bands([0 if v["identical"] == v["passes"] else max(1 - v["exact"], 1e-9) for v in films.values()],
                     timelines.LEVELS["picture"], ("identical throughout", *PICTURE_BANDS[1:])),
        band_title="Recordings by how much of the picture differs, averaged over the recording",
        rows=[Row(k, f"{_share(max(1 - v['exact'], 1e-9))} of the pixels on average", 1 - v["exact"],
                  strips.get(k, {}).get("strip", ""), strips.get(k, {}).get("vsyncs", 0) / VSYNC)
              for k, v in off.items()])


def _cutscene_films() -> dict[str, dict]:
    return {**_films("cutscene"), **_films("cutscene-story")}


def cutscenes() -> Measure | None:
    films = _cutscene_films()
    if not films:
        return None
    strips = {**_strips("cutscene"), **_strips("cutscene-story")}
    off = {k: v for k, v in films.items() if v["camera"]}
    cam, all_ = sum(v["camera"] for v in films.values()), sum(v["vsyncs"] for v in films.values())
    return Measure(
        "cutscenes", "cutscenes", "keep the camera in the same place throughout",
        "The camera's position, direction and zoom, compared 60 times a second. Together the cutscenes run for "
        f"{all_ / VSYNC / 60:.0f} minutes, and the camera differs for {cam / VSYNC:.0f} seconds of that. The port "
        "keeps its own time here, as it does for a player.",
        "The picture itself, or by how much the camera is off: the smallest difference counts. The recorded "
        f"scenes are {len(films)} of the game's cutscenes, not all of them.",
        "tooling/walk-film.html", "How cutscenes are recorded", len(films), len(off), "camera",
        bands=_bands([v["camera"] / max(1, v["vsyncs"]) for v in films.values()], (0.01, 0.1, 0.25),
                     ("never off", "off for up to 1% of the scene", "1% to 10%", "10% to 25%", "more than 25%")),
        band_title="Cutscenes by how long the camera is off",
        rows=[Row(k, f"off for {v['camera'] / VSYNC:.1f} of the {v['vsyncs'] / VSYNC:.0f} seconds compared",
                  v["camera"], strips.get(k, {}).get("strip", ""), strips.get(k, {}).get("vsyncs", 0) / VSYNC)
              for k, v in off.items()],
        usual="Not looked into on its own. Nearly all of the difference in this set is frame timing.")


def mix() -> Measure | None:
    films = _films("played-sound")
    if not films:
        return None
    strips = _strips("played-sound")
    off = {k: v for k, v in films.items() if v["within"] < 1}
    level = max((abs(v["level"]) for v in films.values()), default=0)
    return Measure(
        "mix", "sound recordings", "sound alike in every second",
        "Everything heard during a door, a walk, a talk, a fight, a menu or a minigame, one second at a time. A second "
        f"counts when its bass, middle and treble are on average more than {timelines.SOUND_ALIKE:g} dB louder or "
        f"quieter. Over a whole recording the volume is at most {level:.2f} dB away.",
        "Whether a difference is a fault: in fights and minigames the two sides draw different random numbers, so "
        "the same sounds come at different times.",
        "subsystems/audio.html", "How the sound works", len(films), len(off), "sound",
        bands=_bands([1 - v["within"] for v in films.values()], (0.1, 0.25, 0.4),
                     ("alike in every second", "up to 10% of the seconds differ", "10% to 25%", "25% to 40%",
                      "more than 40%")),
        band_title="Recordings by share of seconds that differ",
        rows=[Row(k, f"{100 * (1 - v['within']):.0f}% of the seconds", 1 - v["within"],
                  strips.get(k, {}).get("strip", ""), strips.get(k, {}).get("vsyncs", 0) / VSYNC)
              for k, v in off.items()])


def cues() -> Measure | None:
    films = _films("film-cue")
    if not films:
        return None
    off = {k: v for k, v in films.items() if v["cue"] < 1 or v["matched"] < v["retail_cues"] or v.get("voice", 1) < 1}
    total = sum(v["retail_cues"] for v in films.values())
    voices = sum("voice" in v for v in films.values())
    return Measure(
        "cues", "battle recordings", "play every sound effect at the right time",
        f"Which sound effect starts and when, over {n_of(total)} sounds the original starts. "
        f"{n_of(voices)} of the recordings also hold the voice lines.",
        "What the sounds are like once they start. Most recordings run on the original's action timing.",
        "tooling/cast-sequence-oracle.html", "How battle sounds are compared", len(films), len(off),
        rows=[Row(k, f"{v['matched']} of {plural(v['retail_cues'], 'sound')} in place"
                  + (", with others the original does not have" if v["matched"] == v["retail_cues"] and v["cue"] < 1 else "")
                  + (", and a voice line missing" if v.get("voice", 1) < 1 else ""), 1 - min(v["cue"], v.get("voice", 1)))
              for k, v in off.items()])


EVENT_SETS = (("field-sound", "walking about"), ("door-sound", "doors"), ("cutscene-sound", "cutscenes"),
              ("minigame-sound", "minigames"))


def events() -> Measure | None:
    total, rows, made = 0, [], 0
    for name, what in EVENT_SETS:
        for k, v in _films(name).items():
            total += 1
            groups = [g for n, g in v.items() if isinstance(g, dict) and "paired" in g and n != "score"]
            made += sum(g["retail"] for n, g in v.items() if isinstance(g, dict) and "paired" in g and n not in ("score", "level"))
            missing, extra = sum(g["retail"] - g["paired"] for g in groups), sum(g["engine_only"] for g in groups)
            if missing or extra or v.get("silent"):
                rows.append(Row(k, f"{what}: {missing} missing, {extra} extra", missing + extra))
    if not total:
        return None
    return Measure(
        "events", "other recordings", "make the same sounds and music changes",
        f"Every start, stop and change of a sound or a piece of music while walking, going through doors, watching "
        f"cutscenes and playing minigames: {n_of(made)} on the original's side.",
        "What the sounds are like once they start, or how long a gap was between the two sides.",
        "tooling/walk-film-sound.html", "How field sounds are compared", total, len(rows), rows=rows)


def tracks() -> Measure | None:
    states = _json("audio-sweep-baseline.json").get("states", {})
    if not states:
        return None
    words = {"track": "another track", "battle_track": "another battle track", "playing": "plays or is silent when it should not",
             "tempo": "another speed", "seq_vol": "another volume", "ambient": "background sounds differ"}
    rows = [Row(k, ", ".join(words.get(c, c) for c, x in v.items() if x < 1), sum(1 - x for x in v.values()))
            for k, v in states.items() if any(x < 1 for x in v.values())]
    notes_ = _json("cue-differential-baseline.json").get("seq", {})
    wrong = sum(any(r.values()) for r in notes_.values())
    return Measure(
        "tracks", "saved places", "play the same music",
        "Which piece of music plays, its speed and its volume, in every saved game from the original. In battles "
        "only the choice of the track is compared.",
        "How the music sounds. Some of these places were reached by moving the player directly to them.",
        "subsystems/audio.html", "How the sound works", len(states), len(rows), rows=rows,
        notes=[f"Note by note, {wrong} of {len(notes_)} pieces of music differ over their first 40 seconds."] if notes_ else [])


def talks() -> Measure | None:
    films = _films("npc-talks", "talks")
    if not films:
        return None
    off = {k: v for k, v in films.items() if v["off"]}
    own = sum(bool(v["fault"]) for v in off.values())
    listed = 0
    try:
        for line in (CI / "film-sets" / "npc-talks.txt").read_text(encoding="utf-8").splitlines():
            words = line.split("#", 1)[0].split()
            listed += len(words[1].split(";")) if len(words) > 1 else 0
    except OSError:
        pass
    notes = []
    if off:
        notes.append(f"{own} of the {len(off)} still differ when the port is given the original's random numbers and frame "
                     "lengths, so the cause is in the port or in how the recording was set up.")
    if listed > len(films):
        notes.append(f"{n_of(listed - len(films))} more people and objects are on the list and have no comparison. Most of "
                     "them do nothing when touched, and a few could not be reached.")
    words = {"before": "before the talk", "opens": "whether it opens", "heading": "the talker's turns", "clip": "the talker's animation",
             "player": "the player's turns", "after": "the talker afterwards", "others": "a bystander"}
    return Measure(
        "talks", "conversations", "have everyone turn, move and stand the same way",
        "The player talks to one person after another. The turns, animations and final positions of the "
        "talker, the player and everyone else in view are compared. The port keeps its own time and random numbers.",
        "The words, which come from the disc, and people whose talk needs a story event that no saved game has.",
        "tooling/walk-film.html", "How conversations are recorded", len(films), len(off),
        bands=_bands([len(v["off"]) for v in films.values()], (1, 2, 3),
                     ("the same", "one part differs", "two parts", "three parts", "more")),
        band_title="Conversations by how much differs",
        rows=[Row(k, ", ".join(words.get(o, o) for o in v["off"]), len(v["off"]) + 10 * len(v["fault"])) for k, v in off.items()],
        notes=notes)


def casts() -> Measure | None:
    films = _films("npc-casts", "casts")
    if not films:
        return None
    off = {k: v for k, v in films.items() if v["off"]}
    fresh = sum(k.startswith("cast ") for k in films)
    fresh_off = sum(k.startswith("cast ") for k in off)
    return Measure(
        "casts", "scenes", "have every person and object placed the same",
        "Where everyone in a scene stands, which way they face, and their animation, colour and visibility, "
        "for many points of the story.",
        "People who walk about: their position depends on random numbers, so only the rest of their state is compared.",
        DOCS + "tooling/npc-casts.md", "How scenes are compared", len(films), len(off),
        rows=[Row(k, plural(v["parts"], "difference"), v["parts"]) for k, v in off.items()],
        notes=[f"{n_of(fresh)} of the scenes were entered fresh, and {fresh_off} of those differ. The other "
               f"{n_of(len(off) - fresh_off)} differences are in saved games, where an earlier event may have moved someone."])


def blocks() -> Measure | None:
    films = _films("npc-blocks")
    if not films:
        return None
    off = {k: v for k, v in films.items() if v["off"]}
    return Measure(
        "blocks", "recordings of someone walking into the player", "take the same path",
        "The player stands in the way of someone who walks, and then pushes into them. Every step of both is compared, "
        "on the original's frame lengths and random numbers.",
        "People who never meet the player.", "tooling/walk-film.html", "How walks are recorded", len(films), len(off),
        rows=[Row(k, plural(v["off"], "path"), v["off"]) for k, v in off.items()])


PACE_LABELS = ("no drift", "up to 0.05 s", "up to 0.15 s", "up to half a second", "more")


def pace() -> Measure | None:
    films = timelines.load().get("sections", {}).get("pace", {})
    if not films:
        return None
    same = {k: v for k, v in films.items() if v["same_turn"]}
    other = len(films) - len(same)
    off = {k: v for k, v in same.items() if v["worst"]}
    bands = _bands([abs(v["worst"]) for v in same.values()], timelines.LEVELS["pace"], PACE_LABELS)
    if other:
        bands.append(("played another turn, not comparable", other, 5))
    waits = {k: v for k, v in same.items() if v["wall"]}
    ends = sum(v["length"][0] - v["over"][0] != v["length"][1] - v["over"][1] for v in same.values())
    notes = [f"{n_of(ends)} of the {n_of(len(same))} comparable actions end at another moment."]
    if waits:
        most = max(abs(v["wall"]) for v in waits.values()) / VSYNC
        notes.append(
            f"With the waits counted, {n_of(len(waits))} of the {n_of(len(same))} drift, by up to {most:.0f} seconds. The largest "
            "are summons: while a voice line plays, the emulator waits on its disc drive for far longer than a console is "
            "estimated to, so the recording is the slow side.")
    if other:
        notes.append(f"{plural(other, 'action')} rolled another hit or reaction than the recording and so played out "
                     "differently. They are counted as differing.")
    return Measure(
        "pace", "battle actions", "keep time with the recording throughout",
        "The battle recordings again, now with the port keeping its own time and drawing its own random numbers, as it "
        "does for a player. Both sides start together and are never lined up again. Moments when the game waits, mostly for "
        "the disc, are left out on both sides.",
        "Those waits, or the speed on a real console. The recordings are an emulator's, and in play the port uses an "
        "estimate of a console's timing instead.",
        DOCS + "tooling/cast-sequence-oracle/own-pace.md", "How battle speed is measured",
        len(films), len(off) + other, "pace", bands=bands, band_title="Battle actions by the largest drift",
        rows=[Row(k, f"up to {abs(v['worst']) / VSYNC:.2f} s {'late' if v['worst'] > 0 else 'early'}", abs(v["worst"]),
                  v.get("strip", ""), v["length"][0] / VSYNC) for k, v in off.items()], notes=notes,
        usual="Not looked into on its own. The usual cause is a frame whose length was predicted wrongly.")


def scene_length() -> Measure | None:
    films = _cutscene_films()
    if not films:
        return None
    off = {k: v for k, v in films.items() if v["last"]}
    return Measure(
        "scene-length", "cutscenes", "end at the same moment",
        "The time from the start of a cutscene's script to the last step that both sides reach.",
        "Scenes that wait for a button press at a different moment.",
        "subsystems/cutscene.html", "How cutscenes work", len(films), len(off),
        rows=[Row(k, f"{abs(v['last']) / VSYNC:.2f} s {'late' if v['last'] > 0 else 'early'}", abs(v["last"]))
              for k, v in off.items()])


DOCS = _scores.DOCS_BLOB
BUILDERS: tuple[Callable[[], Measure | None], ...] = (
    story, stills, battle, motion, cutscenes, mix, cues, events, tracks, talks, casts, blocks, pace, scene_length)


def measures() -> dict[str, Measure]:
    out = {}
    for build in BUILDERS:
        m = build()
        if m and m.total:
            m.rows.sort(key=lambda r: (-r.rank, r.id))
            out[m.id] = m
    return out


def free_run() -> str:
    """The two runs with nothing lined up again, as one sentence, or ""."""
    d = _json("free-run-baseline.json")
    parts = [(what, d[k]) for k, what in (("rim_elm_spar", "a New Game"), ("rikuroa", "the climb of Mt. Rikuroa, from a saved game"))
             if isinstance(d.get(k), dict) and "lockstep" in d[k]]
    if not parts:
        return ""
    said = "; ".join(f"for {what}, the first difference comes after {v['lockstep'] / VSYNC:.1f} seconds and the camera "
                     f"stays within {8 / VSYNC:.2f} s until {v['camera_within'] / VSYNC:.0f} seconds" for what, v in parts)
    return ("With the same button presses played into both games from the start and nothing corrected on the way: "
            f"{said}.")


# ---------------------------------------------------------------------------
# HTML
# ---------------------------------------------------------------------------

@dataclass(frozen=True)
class Group:
    id: str
    question: str
    lead: tuple[str, ...]     # drawn in full
    more: tuple[str, ...] = ()  # one line each
    extra: Callable[[], str] | None = None
    wide: bool = False        # a card over the whole width


def _enemy_note() -> str:
    return ("How an enemy chooses its action is not recorded as a set. The routine that picks it is run from the disc beside "
            'the port\'s version on generated situations (<a href="{p}tooling/retail-kernel-differential.html">how</a>).')


GROUPS = (
    Group("play", "Can I play it to the end?", ("story",)),
    Group("look", "Does it look the same?", ("stills",)),
    Group("move", "Does it move the same?", ("battle", "motion", "cutscenes")),
    Group("sound", "Does it sound the same?", ("mix",), ("cues", "events", "tracks")),
    Group("behave", "Do people and enemies behave the same?", ("talks",), ("casts", "blocks"), _enemy_note),
    Group("speed", "Does it run at the same speed?", ("pace",), ("scene-length",), free_run, wide=True),
)


def notes_file() -> dict:
    return _scores._toml(Path(__file__).resolve().parent / "differences.toml")


def _names() -> dict[tuple[str, str], dict]:
    return {(r["measure"], r["id"]): r for r in notes_file().get("recording", [])}


def _link(href: str, prefix: str) -> str:
    return html.escape(href if href.startswith("http") else prefix + href)


def clock(seconds: float) -> str:
    return f"{int(seconds) // 60}:{int(seconds) % 60:02d}"


def strip_words(strip: str, seconds: float) -> str:
    """A strip in words: the times it differs between."""
    spans, start = [], None
    for i, c in enumerate(strip + "."):
        if c in "1234" and start is None:
            start = i
        elif c not in "1234" and start is not None:
            spans.append((start, i))
            start = None
    if not spans:
        return "No difference shown."
    at = lambda i: clock(seconds * i / len(strip))  # noqa: E731
    said = [at(a) if at(a) == at(b) else f"{at(a)} to {at(b)}" for a, b in spans]
    shown = list(dict.fromkeys(said))
    more = f" and {len(shown) - 6} more times" if len(shown) > 6 else ""
    return f"Differs at {', '.join(shown[:6])}{more}, of {clock(seconds)}."


def strip_svg(strip: str, seconds: float, name: str) -> str:
    """One recording as a row of bars: taller and stronger where more differs."""
    n = len(strip)
    label = html.escape(f"{name}. {strip_words(strip, seconds)}", quote=True)
    paths = []
    for lv in "1234":
        # Equal neighbours are one bar, so a long difference is one shape.
        d, i = [], 0
        while i < n:
            if strip[i] != lv:
                i += 1
                continue
            j = i
            while j < n and strip[j] == lv:
                j += 1
            h = 3 * int(lv)
            d.append(f"M{i} {12 - h}h{j - i}v{h}h-{j - i}z")
            i = j
        if d:
            paths.append(f'<path class="l{lv}" d="{"".join(d)}"/>')
    return (f'<svg class="tl" viewBox="0 0 {n} 12" preserveAspectRatio="none" role="img" aria-label="{label}">'
            f'<title>{label}</title><path class="l0" d="M0 11h{n}v1h-{n}z"/>{"".join(paths)}</svg>')


def bar_html(m: Measure) -> str:
    """A measure's recordings in one bar, split by how much they differ, with every count in its key."""
    if not m.bands or not m.total:
        return ""
    shown = [b for b in m.bands if b[1]]
    parts = "".join(f'<i class="l{lv}" style="flex-grow:{n}"></i>' for _, n, lv in shown)
    key = "".join(f'<li><i class="l{lv}" aria-hidden="true"></i><b>{n_of(n)}</b> {html.escape(lab)}</li>'
                  for lab, n, lv in shown)
    title = f'<p class="cmp-cap">{html.escape(m.band_title)}</p>' if m.band_title else ""
    return f'{title}<div class="cmp-bar" aria-hidden="true">{parts}</div><ul class="cmp-key">{key}</ul>'


def _name_html(m: Measure, r: Row, names: dict) -> tuple[str, str, str]:
    """`(name as HTML, name as text, known cause)` of a recording."""
    e = names.get((m.id, r.id))
    if e:
        return html.escape(e["title"]), e["title"], e.get("known", "")
    # `cast balden2@story`, `state name`: the scene is what a reader can use.
    return f"<code>{html.escape(r.id)}</code>", r.id, ""


def rows_html(m: Measure, names: dict, limit: int, known: bool = True, with_ids: bool = False) -> str:
    out = []
    for r in m.rows[:limit]:
        shown, text, cause = _name_html(m, r, names)
        if with_ids and text != r.id:
            shown += f" <code>{html.escape(r.id)}</code>"
        svg = (f'<div class="cmp-strip">{strip_svg(r.strip, r.seconds, text)}<span>{clock(r.seconds)}</span></div>'
               if r.strip else "")
        why = (f'<p class="cmp-known">{html.escape(cause or m.usual)}</p>'
               if known and (cause or m.kind) else "")
        out.append(f'<li><p class="cmp-name">{shown}<span>{html.escape(r.score)}</span></p>{svg}{why}</li>')
    return f'<ol class="cmp-rows">{"".join(out)}</ol>' if out else ""


def strip_key(kind: str) -> str:
    items = "".join(f'<li><i class="l{i}" aria-hidden="true"></i>{html.escape(w)}</li>'
                    for i, w in enumerate(STRIP_WORDS[kind], 1))
    return f'<ul class="cmp-key cmp-key-strip"><li>Bar height in a strip:</li>{items}</ul>'


def tally(m: Measure) -> tuple[str, str]:
    """How many recordings match, and what they are a count of: `("790 of 833", "battle recordings ...")`."""
    good = f"{n_of(m.total - m.misses)} of {n_of(m.total)}" if m.misses else f"All {n_of(m.total)}"
    return good, f"{m.noun} {m.same}"


def count_html(m: Measure) -> str:
    """The count of what matches first, then what it is a count of."""
    good, what = tally(m)
    lead, _, rest = good.partition(" of ")
    return f'<p class="cmp-count"><b>{lead}</b>{" of " + rest if rest else ""} {html.escape(what)}</p>'


def _more_line(m: Measure, prefix: str) -> str:
    good, what = tally(m)
    lead, _, rest = good.partition(" of ")
    return (f'<li><b>{lead}</b>{" of " + rest if rest else ""} {html.escape(what)}. '
            f'<a href="{prefix}tooling/score-distribution.html#{m.id}">What was compared</a></li>')


def lead_html(m: Measure, prefix: str, names: dict, limit: int, extra: str = "") -> str:
    """A measure on the home page: the count, its bar and the largest difference; the rest unfolds."""
    drawn = m.rows[:limit] if m.kind or m.id == "stills" else []
    has_strip = bool(m.kind) and any(r.strip for r in drawn)
    first, rest = (rows_html(replace(m, rows=part), names, limit) if part else "" for part in (drawn[:1], drawn[1:]))
    head = ""
    if first:
        head = f'<p class="cmp-cap">{"Largest difference, and when it happens" if has_strip else "Largest difference"}</p>'
    about = [f"<p>{html.escape(m.compared)}</p>", f'<p class="cmp-not"><b>Not shown:</b> {html.escape(m.not_shown)}</p>',
             *(f"<p>{html.escape(x)}</p>" for x in m.notes), f"<p>{extra}</p>" if extra else "",
             f'<p class="cmp-cap">Next largest</p>{rest}' if rest else "", strip_key(m.kind) if has_strip else ""]
    listed = f'<a href="{prefix}tooling/score-distribution.html#{m.id}">List of differences</a> ' if m.rows else ""
    links = f'<p class="cmp-links">{listed}<a href="{_link(m.href, prefix)}">{html.escape(m.link)}</a></p>'
    parts = [f'<div class="cmp-measure" id="m-{m.id}">', count_html(m), bar_html(m), head, first,
             f'<details class="cmp-about"><summary>What this compares</summary>{"".join(about)}</details>', links, "</div>"]
    return "\n".join(p for p in parts if p)


def gaps_html(ms: dict[str, Measure], prefix: str) -> str:
    out = []
    for g in _live_gaps(ms):
        out.append(f'<li><details><summary>{html.escape(g["title"])}</summary><p>{html.escape(g["text"])} '
                   f'<a href="{_link(g["href"], prefix)}">{html.escape(g["link"])}</a></p></details></li>')
    if not out:
        return ""
    return ('<div class="cmp-gaps" id="what-still-differs"><h3>What still differs</h3>'
            f'<ul>{"".join(out)}</ul>'
            f'<p><a href="{prefix}reference/open-rev-eng-threads.html">All open questions</a></p></div>')


def _live_gaps(ms: dict[str, Measure]) -> list[dict]:
    register = (REPO / "docs/reference/open-rev-eng-threads.md").read_text(encoding="utf-8")
    out = []
    for g in notes_file().get("gap", []):
        if "thread" in g:
            if f"| {g['thread']} |" not in register:
                continue
            n = of = 0
        else:
            m = ms.get(g["measure"])
            ids = set(g.get("ids", ()))
            n, of = (sum(r.id in ids for r in m.rows), len(ids)) if m and ids else (m.misses, m.total) if m else (0, 0)
            if not n:
                continue
        out.append({**g, "text": g["text"].replace("{n}", n_of(n)).replace("{of}", n_of(of))})
    return out


def research_line(prefix: str) -> str:
    """The research and porting totals, one line while every one is complete."""
    t, acc = _scores.tracks(), _scores.accounted()
    if not t:
        return ""
    diff = t.get("differential", {})
    parts = [(t[k], word) for k, word in (("decompilation", "the main program's code traced"),
                                          ("formats", "the disc's data in a documented format")) if k in t]
    done = all(float(x.get("pct", 0)) >= 100 for x in t.values()) and (acc is None or acc >= 100)
    said = [f"{float(x['pct']):.{0 if float(x['pct']) >= 100 else 1}f}% of {w}" for x, w in parts]
    if acc is not None:
        said.append(f"{acc:.{0 if acc >= 100 else 1}f}% of the game's functions ported, covered by the engine or shown to do nothing")
    if diff:
        said.append(f"{n_of(diff['covered'])} of {n_of(diff['ported'])} ported functions run beside the original's own code")
    head = "Research complete" if done else "Research in progress"
    return (f'<p class="cmp-research" id="research"><b>{head}:</b> {"; ".join(said)}. These count what has been studied, '
            f'and do not show that the port behaves the same. <a href="{prefix}tooling/disc-coverage.html">Coverage by '
            f'part of the disc</a></p>')


def home_section(prefix: str = "") -> str:
    """The home page's comparison section, or "" with no committed measurement."""
    ms, names = measures(), _names()
    if not ms:
        return ""
    cards = []
    for g in GROUPS:
        leads = [ms[i] for i in g.lead if i in ms]
        more = [ms[i] for i in g.more if i in ms]
        if not leads and not more:
            continue
        extra = (g.extra() if g.extra else "").replace("{p}", prefix)
        body = [lead_html(m, prefix, names, 2, extra if m is leads[-1] else "") for m in leads]
        if more:
            body.append(f'<ul class="cmp-more">{"".join(_more_line(m, prefix) for m in more)}</ul>')
        wide = " cmp-wide" if len(leads) > 1 else " cmp-full" if g.wide else ""
        cards.append(f'<section class="cmp-card{wide}" id="compare-{g.id}"><h3>{html.escape(g.question)}</h3>'
                     f'<div class="cmp-body">{"".join(body)}</div></section>')
    return "\n".join([
        '<div class="cmp">', '<h2 id="how-it-compares">How it compares with the original</h2>',
        '<p class="cmp-lede">The port is tested against recordings of the original game. Each figure counts the '
        "recordings that <em>match</em>, so higher is better, and the bar under it shows how far off the others are. Open <em>What this compares</em> to see how it was "
        "measured and what it leaves out. The recordings were "
        "made in emulators, not on a console, and most were chosen by the project, so a count describes this set and "
        "not the whole game.</p>",
        f'<div class="cmp-grid">{"".join(cards)}</div>', gaps_html(ms, prefix), research_line(prefix), "</div>"])


def score_section(prefix: str = "../", limit: int = 60) -> str:
    """The score page's list of every measure and its recordings, worst first."""
    ms, names, out = measures(), _names(), []
    for g in GROUPS:
        for i in (*g.lead, *g.more):
            m = ms.get(i)
            if not m or i in ("story", "stills"):  # nothing to list; and the page has its own section
                continue
            rest = len(m.rows) - limit
            rows = rows_html(m, names, limit, known=False, with_ids=True)
            out.append(
                f'<section class="doc-section cmp-detail" id="{m.id}"><h2>{html.escape(DETAIL_TITLES[i])}</h2>'
                + count_html(m) + f"<p>{html.escape(m.compared)}</p>"
                + f'<p class="cmp-not"><b>Not shown:</b> {html.escape(m.not_shown)}</p>' + bar_html(m)
                + "".join(f"<p>{html.escape(x)}</p>" for x in m.notes)
                + (f"<details><summary>Recordings that differ, largest first</summary>"
                   f"{strip_key(m.kind) if m.kind and any(r.strip for r in m.rows) else ''}{rows}"
                   + (f"<p>{n_of(rest)} more differ by less.</p>" if rest > 0 else "") + "</details>" if rows else "")
                + f'<p><a href="{_link(m.href, prefix)}">{html.escape(m.link)}</a></p></section>')
    return "\n".join(out)


DETAIL_TITLES = {
    "battle": "Pictures in battle", "motion": "Pictures in walks, menus and minigames", "cutscenes": "Camera in cutscenes",
    "mix": "Sound as the player hears it", "cues": "Sound effects in battle", "events": "Sounds outside battle",
    "tracks": "Music in saved places", "talks": "Conversations", "casts": "People and objects in scenes",
    "blocks": "Walking into the player", "pace": "Battle speed", "scene-length": "Length of cutscenes",
}


def outdated(ms: dict[str, Measure]) -> list[str]:
    """Entries of differences.toml that name a recording that no longer differs, or a gap that is closed."""
    live = {(m.id, r.id) for m in ms.values() for r in m.rows}
    out = [f"recording {m}/{i}" for m, i in sorted(_names().keys() - live)]
    shown = {g["title"] for g in _live_gaps(ms)}
    return out + [f"gap {g['title']!r}" for g in notes_file().get("gap", []) if g["title"] not in shown]


def text_report() -> str:
    ms = measures()
    lines = []
    for g in GROUPS:
        lines.append(g.question)
        for i in (*g.lead, *g.more):
            if i in ms:
                m = ms[i]
                lines.append(f"  {' '.join(tally(m))}")
                lines += [f"      {r.score:44} {r.id}" for r in m.rows[:3]]
    old = outdated(ms)
    return "\n".join(lines + (["", "No longer apply in site/differences.toml:"] + [f"  {x}" for x in old] if old else [])) + "\n"


if __name__ == "__main__":
    sys.stdout.write(text_report())

"""How many ways each filmed action has been filmed, for `capture-coverage.py`.

A film shows an action once: on one battle stage, from one seat, on one target, with so
many members and monsters standing. A picture can depend on each of them, so an action
filmed twenty times on one stage is still untested on the others. This groups the action
films by what they play and lists the values each has been seen with.

Everything but the scene is read off the recording: `done.txt` names the actor and the
target, `meta.csv` the seats alive when the action begins.
"""

from __future__ import annotations

import csv
from collections import defaultdict
from pathlib import Path

GROUP = {8: "the party", 9: "every enemy"}
EVERY = 40  # vsyncs between the pictures of the sparsest films
AXES = ("scenes", "casters", "targets", "standing members", "standing monsters", "monsters hit", "levels")


def _kv(path: Path) -> dict[str, str]:
    return dict(line.split("=", 1) for line in path.read_text().splitlines() if "=" in line)


def cut_short(rows: list[dict[str, str]]) -> str:
    """Where the pictures stop, when the action runs on past the last one.

    The probe keeps a capped number of pictures, and the rows go on without them."""
    acting = [r for r in rows if int(r["st7"]) in range(0x28, 0x50) or int(r["st7"]) == 0x70]
    shots = [r for r in rows if r.get("shot")]
    if not acting or not shots or int(shots[-1]["vsync"]) >= int(acting[-1]["vsync"]) - EVERY:
        return ""
    last, end = shots[-1], acting[-1]
    return f"arm {last['phase']} of {end['phase']}, {int(end['vsync']) - int(last['vsync'])} vsyncs early"


def one(rec: Path, scene: str, monster_ids: list[int], learned: int) -> dict[str, object] | None:
    """The values one recording stands for, or `None` where it holds no action."""
    done = _kv(rec / "done.txt")
    begin = max(int(done.get("cast", -1)), 0)
    with open(rec / "meta.csv", newline="") as f:
        rows = [r for r in csv.DictReader(f) if int(r["vsync"]) >= begin]
    if not rows:
        return None
    alive = [i for i in range(7) if int(rows[0].get(f"hp{i}") or 0)]
    party, foes = [i for i in alive if i < 3], [i for i in alive if i >= 3]
    caster = int(done.get("caster") or -1)
    target = int(done.get("cast_target") or done.get("target") or -1)
    if target >= 3 and target not in GROUP:
        slot = target - 3
        hit = str(monster_ids[slot]) if slot < len(monster_ids) else "?"
    elif target == 9:
        hit = "+".join(str(monster_ids[i - 3]) for i in foes if i - 3 < len(monster_ids))
    else:
        hit = ""
    return {"scenes": scene, "casters": f"seat {caster}" if caster >= 0 else "?",
            "targets": GROUP.get(target, f"seat {target}"), "standing members": len(party),
            "standing monsters": len(foes), "monsters hit": hit, "levels": learned,
            "cut short": cut_short(rows)}


class Variety:
    """The films of each action, by the values of `AXES`."""

    def __init__(self) -> None:
        self.rows: dict[tuple[str, str], list[tuple[str, dict]]] = defaultdict(list)

    def add(self, kind: str, action: str, film: str, seen: dict | None) -> None:
        if seen:
            self.rows[kind, action].append((film, seen))

    def values(self, key: tuple[str, str], axis: str) -> list:
        return sorted({s[axis] for _, s in self.rows[key]} - {""}, key=str)

    def counts(self) -> dict[str, dict[str, int]]:
        """Per kind: the actions, their films, and how many hold one value on each axis."""
        out: dict[str, dict[str, int]] = {}
        for (kind, action), films in self.rows.items():
            c = out.setdefault(kind, {"actions": 0, "films": 0} | {a: 0 for a in AXES[:5]})
            c["actions"] += 1
            c["films"] += len(films)
            for a in AXES[:5]:
                c[a] += len(self.values((kind, action), a)) == 1
        return out

    def render(self) -> list[str]:
        out = ["", "## Filmed one way", "",
               "How many actions of each kind have been filmed with one value only of the thing in the column.", "",
               "| Kind | Actions | Films | " + " | ".join(f"One of {a}" for a in AXES[:5]) + " |", "|" + "---|" * 8]
        for kind, c in self.counts().items():
            out.append(f"| {kind} | " + " | ".join(str(v) for v in c.values()) + " |")
        for kind in self.counts():
            out += ["", f"### {kind}", "", "| Action | Films | " + " | ".join(a.capitalize() for a in AXES) + " |",
                    "|" + "---|" * (len(AXES) + 2)]
            for key in sorted((k for k in self.rows if k[0] == kind), key=lambda k: (len(self.rows[k]), k[1])):
                cells = [", ".join(map(str, self.values(key, a)[:8])) for a in AXES]
                out.append(f"| {key[1]} | {len(self.rows[key])} | " + " | ".join(cells) + " |")
        return out + self.render_cut_short()

    def render_cut_short(self) -> list[str]:
        """The films whose pictures stop inside the action, and whether another film shows its end."""
        out = ["", "## Films cut short", "",
               "Recordings that ran out of pictures before the action ended.", "",
               "| Action | Film | Pictures stop at | Another film shows the end |", "|---|---|---|---|"]
        for key, films in sorted(self.rows.items()):
            whole = any(not s["cut short"] for _, s in films)
            out += [f"| {key[1]} | {name} | {s['cut short']} | {'yes' if whole else 'no'} |" for name, s in films if s["cut short"]]
        return out

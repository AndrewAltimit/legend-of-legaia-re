"""Which battle situations a recording shows, for `capture-coverage.py`.

An action film says what is played; this says on whom and with what outcome. Everything
is read off the recording: `done.txt` names the actor, `meta.csv` holds the action state
and every seat's HP per vsync, `seats.csv` the clips, and the state's RAM (with the image
kept at the cast begin, where there is one) the status words, stances and the latched
formation advantage `ctx[+0x291]`.

An item is an `(action, situation)` pair. `SITUATIONS` says which actions each situation
applies to, so a pair no fight can show is not in the denominator.
"""

from __future__ import annotations

import csv
from pathlib import Path

STRING, CAST, ITEM, SPIRIT, STRIKE, SPECIAL = "party attack", "party cast", "party item", "Spirit turn", "enemy attack", "enemy cast"
PARTY = (STRING, CAST, ITEM, SPIRIT)
EVERY = (*PARTY, STRIKE, SPECIAL)
HITS = (STRING, CAST, STRIKE, SPECIAL)

SITUATIONS = {
    "a lone party member": EVERY,
    "a full party of three standing": EVERY,
    "a party member down": EVERY,
    "two or more monsters standing": EVERY,
    "two or more monsters of one kind standing": (STRING, CAST, STRIKE, SPECIAL),
    "the target falls": HITS,
    "two or more fall in one action": (CAST, SPECIAL),
    "the action ends the fight": HITS,
    "the action takes no HP": (STRING, STRIKE),
    "a hit is blocked": (STRING, STRIKE),
    "the actor has a status": EVERY,
    "an opponent has a status": HITS,
    "the party is in the Spirit stance": (STRIKE, SPECIAL),
    "a back attack": (STRIKE, SPECIAL),
    "a pre-emptive strike": (STRING, CAST, ITEM, SPIRIT),
    "a counterattack": (STRIKE,),
    "another actor's action follows": EVERY,
}
# Ends of a fight or a turn that are no action of a seat.
OUTCOMES = {
    "run: the party gets away": 0x66,
    "run: the roll fails": 0x64,
    "a Seru is absorbed": 0x52,
    "a monster runs or is taken": 0x68,
    "the party is wiped out": 0xEA,
    "a win reaches the results": 0xE2,
    "a boss changes form": 0xFC,
}
# Outcomes no action state names: read off the RAM and the HP, or off the film's line.
NOT_ABSORBED, LEVEL_UP = "a Seru falls and is not absorbed", "a win brings a level-up"
# The states an action begins on: strike seed, cast, item, Spirit.
OPENS = (0x14, 0x28, 0x3C, 0x46, 0x64, 0x68)
ACTOR_TABLE, CTX_PTR = 0x801C9370, 0x8007BD24
MONSTER_RECORDS, PARTY_IDS, CHAR_RECORDS, CHAR_STRIDE = 0x801C9348, 0x8007BD10, 0x80084708, 0x414
CATEGORY = {0: STRING, 1: ITEM, 2: CAST, 3: STRING, 4: SPIRIT}


def items() -> dict[tuple[str, str], str]:
    out = {(a, s): f"{a}: {s}" for s, acts in SITUATIONS.items() for a in acts}
    return out | {("outcome", s): s for s in (*OUTCOMES, NOT_ABSORBED, LEVEL_UP)}


def _kv(path: Path) -> dict[str, str]:
    return dict(line.split("=", 1) for line in path.read_text().splitlines() if "=" in line)


def seats(ram: bytes | None, u32) -> dict[int, dict[str, int]]:
    """Each battle seat's status word, category and block entry in a RAM image."""
    out = {}
    if ram:
        for slot in range(7):
            p = u32(ram, ACTOR_TABLE + slot * 4)
            if 0x80000000 <= p < 0x80200000 - 0x220:
                out[slot] = {"status": u32(ram, p + 0x16C) >> 16, "category": u32(ram, p + 0x1DC) >> 16 & 0xFF,
                             "block": u32(ram, p + 0x1F0) >> 24}
    return out


def absorbable(ram: bytes | None, u32, seat: int, foe: int) -> bool:
    """Whether party seat `seat`'s killing blow on `foe` can absorb a Seru: the monster's
    record names one (`+0x3E`), the member holds its Ra-Seru (`ctx[+0x25F + seat]`) and its
    spell list (`+0x13C`) lacks the Seru. FUN_801EC3E4, `0x801EE1C0..0x801EE2E8`."""
    def u8(a: int) -> int:
        return u32(ram, a & ~3) >> 8 * (a & 3) & 0xFF
    rec, ctx = (u32(ram, MONSTER_RECORDS + 4 * (foe - 3)), u32(ram, CTX_PTR)) if ram else (0, 0)
    if not 0x80000000 <= rec < 0x80200000 - 0x40 or not ctx:
        return False
    seru, member = u8(rec + 0x3E), CHAR_RECORDS + CHAR_STRIDE * (u8(PARTY_IDS + seat) - 1)
    known = {u8(member + 0x13D + i) for i in range(u8(member + 0x13C))}
    return bool(seru) and u8(ctx + 0x25F + seat) != 0 and seru + 0x80 not in known


def of_recording(rec: Path, party_len: int, monster_ids: list[int], ram: bytes | None, u32, category: int | None = None) -> set[tuple[str, str]]:
    """Every item of [`items`] the recording at `rec` shows."""
    done = _kv(rec / "done.txt")
    with open(rec / "meta.csv", newline="") as f:
        rows = [{k: int(r[k] or 0) for k in ("vsync", "st7", "acting", *(f"hp{i}" for i in range(7)))} for r in csv.DictReader(f)]
    begin = int(done.get("cast", -1))
    span = [r for r in rows if r["vsync"] >= begin]
    if not span:
        return set()
    got = set()
    states = {r["st7"] for r in span}
    for name, st in OUTCOMES.items():
        if name == "run: the roll fails":
            if 0x64 in states | {r["st7"] for r in rows} and 0x66 not in states and 0x50 in states:
                got.add(("outcome", name))
        elif st in states:
            got.add(("outcome", name))
    at_begin = seats(ram, u32)
    ctx = u32(ram, CTX_PTR) if ram else 0
    advantage = u32(ram, ctx + 0x290) >> 8 & 0xFF if ctx else 0
    clips = []
    if (rec / "seats.csv").is_file():
        with open(rec / "seats.csv", newline="") as f:
            clips = [(int(r["vsync"]), [int(r[f"s{i}clip"] or 0) for i in range(7)]) for r in csv.DictReader(f)]
    turns = actions(span)
    for n, act in enumerate(turns):
        if n and not any(r["st7"] in (0x50, 0x51, 0x52) for r in act):
            continue  # the recording's end cuts it off
        seat = int(done.get("caster", -1)) if n == 0 else -1
        if not 0 <= seat < 7:
            seat = act[0]["acting"]
        string = seat < 3 and (category if n == 0 and category is not None else at_begin.get(seat, {}).get("category", 0)) in (0, 3)
        fell = [i for i in range(3, 7) if act[0][f"hp{i}"] and any(r[f"hp{i}"] == 0 for r in act)]
        if string and 0x52 not in {r["st7"] for r in act} and any(absorbable(ram, u32, seat, i) for i in fell):
            got.add(("outcome", NOT_ABSORBED))
        got |= of_action(act, seat, category if n == 0 else None, any(t[0]["acting"] != seat for t in turns[n + 1:n + 2]),
                         at_begin, advantage, clips, party_len, monster_ids)
    return got


def actions(span: list[dict[str, int]]) -> list[list[dict[str, int]]]:
    """The actions a recording holds, each from its opening state to the pass after its
    Done band (an end film goes on past it). The first opens with the span."""
    turns: list[list[dict[str, int]]] = [[]]
    seen_done = over = False
    for r in span:
        if over:
            if r["st7"] not in OPENS[:4]:
                continue
            turns.append([])
            seen_done = over = False
        seen_done |= r["st7"] in (0x50, 0x51, 0x52)
        if seen_done and r["st7"] not in (0x50, 0x51, 0x52, 0x5A):
            over = True
        else:
            turns[-1].append(r)
    return turns


def of_action(act: list[dict[str, int]], seat: int, category: int | None, followed: bool, at_begin: dict[int, dict[str, int]],
              advantage: int, seat_clips: list[tuple[int, list[int]]], party_len: int, monster_ids: list[int]) -> set[tuple[str, str]]:
    """The items one action shows. A later action of a recording has no RAM of its own: its
    status words, stances and commands are read from the round's opening image, where the
    whole round is already committed."""
    if seat < 3:
        kind = CATEGORY.get(category or at_begin.get(seat, {}).get("category", 0))
    else:
        kind = SPECIAL if any(0x28 <= r["st7"] <= 0x38 or 0x6E <= r["st7"] <= 0x71 for r in act) else STRIKE
    if kind is None:
        return set()
    hp0 = {i: act[0][f"hp{i}"] for i in range(7)}
    party, foes = [i for i in range(party_len) if hp0[i]], [i for i in range(3, 7) if hp0[i] and i - 3 < len(monster_ids)]
    ids = [monster_ids[i - 3] for i in foes]
    others = foes if seat < 3 else party
    lost = [i for i in others if any(r[f"hp{i}"] < hp0[i] for r in act)]
    fell = [i for i in others if any(r[f"hp{i}"] == 0 for r in act)]
    clips: dict[int, set[int]] = {i: set() for i in others}
    for vsync, row in seat_clips:
        if act[0]["vsync"] <= vsync <= act[-1]["vsync"]:
            for i in others:
                clips[i].add(row[i])
    # The swap falls between the strike loop and its recovery (`0x1E`, then `0x1F`).
    acting = [r["acting"] for r in act if 0x1E <= r["st7"] <= 0x20]
    shows = {
        "a lone party member": party_len == 1,
        "a full party of three standing": len(party) == 3,
        "a party member down": len(party) < party_len,
        "two or more monsters standing": len(foes) > 1,
        "two or more monsters of one kind standing": len(set(ids)) < len(ids),
        "the target falls": bool(fell),
        "two or more fall in one action": len(fell) > 1,
        "the action ends the fight": bool(others) and len(fell) == len(others),
        "the action takes no HP": not lost and 0x1E in {r["st7"] for r in act},
        "a hit is blocked": any(at_begin.get(i, {}).get("block") in c - {0} for i, c in clips.items()),
        "the actor has a status": bool(at_begin.get(seat, {}).get("status")),
        "an opponent has a status": any(at_begin.get(i, {}).get("status") for i in others),
        "the party is in the Spirit stance": any(at_begin.get(i, {}).get("category") == 4 for i in party),
        "a back attack": advantage == 1,
        "a pre-emptive strike": advantage == 2,
        "a counterattack": len(set(acting)) > 1,
        "another actor's action follows": followed,
    }
    return {(kind, s) for s, yes in shows.items() if yes and kind in SITUATIONS[s]}

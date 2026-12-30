"""Enemy attacks and clips the disc holds and the game never plays, for `capture-coverage.py`.

Each row has its reason. The evidence is in docs/tooling/capture-coverage.md,
"Attacks and clips the game never plays".
"""

# Monsters no formation row, battle id or Muscle Dome roster entry seats.
UNSEATED = {
    78: "no fight seats Comm",
    **dict.fromkeys((140, 176, 177, 178), "no fight seats this Evil Bat"),
    **dict.fromkeys((183, 184, 185, 186), "no fight seats this copy of Cort"),
}

# (monster, None) is its physical attack.
ATTACKS = {
    (168, None): "the picker queues a cast on every round",
    (180, None): "the picker forces a cast on every round",
}

_OTHER_CAST_CLIP = "its cast module plays another clip"
_NO_CAST_CLIP = "its cast module plays no clip on the caster"
_NO_WALK = "it only casts, and no cast walks it"
CLIPS = {
    **{(m, e): "the close-in is searched only behind a walk-in, and it has none" for m, e in ((34, 6), (35, 6), (36, 6))},
    **{(m, e): _OTHER_CAST_CLIP for m in (122, 123, 124) for e in (7, 8)},
    **{(m, 9): _OTHER_CAST_CLIP for m in (159, 160, 161)},
    (165, 11): _OTHER_CAST_CLIP,
    (164, 11): _OTHER_CAST_CLIP,
    **{(m, 7): _NO_CAST_CLIP for m in (31, 32, 33, 55, 56, 57)},
    **{(m, 11): _NO_CAST_CLIP for m in (119, 120, 121)},
    **{(m, e): _NO_CAST_CLIP for m in (92, 93, 94) for e in (9, 10)},
    **{(m, 10): _NO_CAST_CLIP for m in (153, 154, 155)},
    **{(167, e): _NO_CAST_CLIP for e in (8, 9, 10, 11)},
    **{(m, 10): "a staged cast takes the last cast entry, and its capture cast plays none" for m in (75, 151, 152)},
    (28, 8): "it has no spell",
    (168, 1): _NO_WALK,
    (180, 1): _NO_WALK,
}


def attack(monster: int, spell: int | None) -> str | None:
    """Why the game never plays the attack (`None` for the physical one), or `None`."""
    return UNSEATED.get(monster) or ATTACKS.get((monster, spell))


def clip(holders: list[tuple[int, int]]) -> str | None:
    """Why no record that holds a clip ever plays it, or `None`: `(monster, entry)` each."""
    why = [UNSEATED.get(m) or CLIPS.get((m, e)) for m, e in holders]
    return next((CLIPS[h] for h in holders if h in CLIPS), why[0]) if holders and all(why) else None

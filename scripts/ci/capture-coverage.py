#!/usr/bin/env python3
"""Capture coverage: which parts of the game the retail comparison corpus shows.

The retail comparison corpus (`docs/tooling/retail-compare.md`) scores the
engine at every captured moment; its median is only as broad as the moments it
holds. This report takes the denominator from the disc, the way
`disc-coverage.py` does for code, and asks per item whether at least one
retail-disc corpus state covers it:

    scenes          every town / field / world-map block (data/gamedata/scenes.toml)
    monsters        every populated monster record (PROT 0867)
    enemy attacks   every (monster, attack) pair: its physical attack plus
                    each named magic attack its record carries
    player casts    every named summon-band spell (0x81..=0xA0)
    enemy clips     every distinct clip data of the monster records that a fight
                    can play: each swing the physical pick rolls, each cast clip,
                    walk, taunt and reaction; monsters that share a clip's data
                    are one row
    party swings    every distinct direction swing of the three battle files, by
                    the item worn in its equipment section
    party arts      every art of the executable's arts table, plus the Super Arts
    battle items    every item the battle window offers, attack items first
    side effects    every Seru cast's side effect at each magic level it steps at
    monster deaths  every monster a formation seats, its last HP lost on film
    status effects  the ailment bits of the battle seats' `+0x16E`, on film
    cast modules    every slot-B cast / summon image (PROT 0903..0966)
    mode classes    every corpus class, and the pause-menu screens
    cutscenes       every partition-2 record that stages the camera over a text
                    or two or more actors, by the record a state is running
    scene parts     per field scene: placements with a motion stream, tracks,
                    palette fades, morphs, lights and tints, and how many values
                    the corpus holds of the story flags its spawn sections read

"Covered" has these tiers: `held` (a retail-disc state shows it) and `scored`
(that state is in the committed baseline with an image score). States made on a
patched disc (`resident_patch`) never cover anything.

The battle dimensions carry a third tier, `filmed`: a film of the committed sets
(`scripts/ci/film-sets/*.txt`) plays the item, so its motion, pacing and sound
are measured and not only one instant of it. The cutscenes carry it too, off
`film-sets/cutscene.txt` (`scripts/ci/cutscene-films.py`), which also scores
their cues.

The per-state facts come from `legaia-engine retail-compare --census`
(`crates/parity/src/retail_coverage.rs`), which reads each state's RAM with no
engine run, plus the disc's monster / spell / formation lists. The report and
the census carry names read off the disc, so both live under the gitignored
`captures/` directory. See `docs/tooling/capture-coverage.md`.

    scripts/ci/capture-coverage.py               # build, census, report
    scripts/ci/capture-coverage.py --no-build    # reuse target/release-test/legaia-engine
    scripts/ci/capture-coverage.py --census F    # report from an existing census JSON
    scripts/ci/capture-coverage.py --summary     # headline lines only

Exit 0 and a `[skip]` line when the library or the extracted disc is missing.
"""

import argparse
import csv
import importlib.util
import json
import os
import re
import shlex
import subprocess
import sys
import tomllib
from collections import defaultdict
from pathlib import Path

import film_situations
import film_variety
import never_played

REPO = Path(__file__).resolve().parents[2]
BASELINE = REPO / "scripts" / "ci" / "retail-compare-baseline.json"
SCENES = REPO / "data" / "gamedata" / "scenes.toml"
FILM_SETS = REPO / "scripts" / "ci" / "film-sets"
# The sets whose films play a battle action start to end (`gate` repeats lines
# of the others; `field-*` hold no battle action).
ACTION_FILM_SETS = ("seru", "enemy", "strike", "arts", "item", "reaction",
                    "enemy-gaps", "enemy-seats", "seru-level", "summon-whole", "monster-reaction", "monster-death", "battle-end", "situations", "enemy-clips")
PROFILE = "release-test"

# Scene categories a state can stand in (the rest are cutscene, system,
# audio and battle-stage blocks).
SCENE_CATEGORIES = ("town", "field", "world_map")
# The pause menu's screens (`DAT_801E46A4`, docs/tooling/retail-compare.md
# "Menu states") plus the card-boot / title family (word clear) and the
# script-entered prize exchange.
MENU_SCREENS = {
    0x00: "title / card boot",
    0x01: "pause root",
    0x05: "Items",
    0x06: "Items Use list",
    0x07: "Items Throw Out list",
    0x09: "Items all-party apply",
    0x0A: "Items single-target apply",
    0x0B: "Door of Light confirm",
    0x0C: "Door of Wind list",
    0x0D: "Incense confirm",
    0x0E: "Magic",
    0x0F: "Magic spell list",
    0x10: "Magic group cast",
    0x11: "Magic target cast",
    0x12: "Equip character pick",
    0x13: "Equip slot browse",
    0x14: "Equip candidates",
    0x15: "Status",
    0x17: "Options",
    0x18: "Load",
    0x19: "Save",
    0x1A: "shop Buy / Sell / Quit",
    0x1B: "shop buy list",
    0x1C: "shop buy recipient",
    0x1D: "shop buy quantity",
    0x1E: "shop sell list",
    0x1F: "shop sell quantity",
    0x20: "prize exchange",
    "map": "world map display (game mode 0x0D)",
}
# The command flow's surfaces (`ctx[+0x06]`, battle-command-flow.md) plus the
# results frame of the action SM.
BATTLE_SURFACES = {
    0x1E: "round prompt",
    0x28: "command ring",
    0x32: "run confirm",
    0x3C: "item window",
    0x46: "magic window",
    0x50: "arts entry",
    0x5A: "target cursor",
    0x64: "item target",
    0x6E: "commit confirm",
    0x78: "Auto / Command prompt",
    "results": "results window",
}
CLASSES = ("field", "world_map", "battle", "menu", "field_init", "minigame", "cutscene", "other")
# The summon band the player casts (`FUN_8003EC70(id - 0x79)`, PROT 0903..0934).
PLAYER_CASTS = range(0x81, 0xA1)
# A summon flute's turn swaps its item id in the queue for the spell it casts.
FLUTE_CASTS = {0x96: 0x98, 0x97: 0x99}
CAST_MODULES = range(903, 967)
PHYSICAL = "physical"
# Pairs of the picker's per-monster switch that no fight takes: Iota's Paralyzing
# Wave asks for 200 MP (`0x801EB6C4`) and his first record holds 160; Zora shares
# Jette's arm, whose Clone tests for Jette's id (`0x801EB894..0x801EB90C`).
SCRIPTED_UNREACHED = {(0x99, 0x75), (0xA9, 0xAE)}
# The magic levels a Seru cast's side effect steps at, and the casts whose
# module stages none (Nighto, Aluru): docs/subsystems/battle-formulas.md
# "Seru-magic side effects".
SIDE_EFFECT_LEVELS = (3, 5, 7, 9)
SIDE_EFFECT_CASTS = [s for s in range(0x81, 0x96) if s not in (0x85, 0x8E)]
# System flag 7 stands raised in every played state, so a record it blocks
# never spawns.
NEVER_CLEAR = 7


# The ailment bits of a battle actor's `+0x16E` that a retail writer sets, and
# who holds them (docs/subsystems/battle-round-loop.md).
STATUS_BITS = {0x1: "venom", 0x2: "toxic", 0x8: "rot (left)", 0x10: "rot (right)", 0x20: "rot (up and down)",
               0x4: "stone", 0x380: "delegated turn", 0x400: "numb", 0x1000: "curse"}


def _load_retail_compare_driver():
    spec = importlib.util.spec_from_file_location(
        "retail_compare_driver", REPO / "scripts" / "ci" / "retail-compare.py"
    )
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def run_census(out: Path, build: bool, jobs: int | None = None) -> Path | None:
    rc = _load_retail_compare_driver()
    library = rc.resolve("LEGAIA_SAVES_LIBRARY", "saves/library", Path.is_dir)
    extracted = rc.resolve(
        "LEGAIA_EXTRACTED_DIR", "extracted",
        lambda p: (p / "PROT.DAT").exists() and (p / "CDNAME.TXT").exists(),
    )
    if library is None or extracted is None:
        print("[skip] save library or extracted disc not found")
        return None
    if build:
        subprocess.run(
            ["cargo", "build", "-p", "legaia-engine-shell", "--profile", PROFILE,
             "--features", "oracles", "--bin", "legaia-engine"],
            cwd=REPO, check=True,
        )
    out.mkdir(parents=True, exist_ok=True)
    census = out / "census.json"
    env = dict(os.environ)
    env.setdefault("RUST_LOG", "error")
    subprocess.run(
        [os.environ.get("LEGAIA_ENGINE_BIN") or str(REPO / "target" / PROFILE / "legaia-engine"), "retail-compare",
         "--library", str(library), "--extracted-root", str(extracted),
         "--manifest", str(REPO / "scripts" / "scenarios.toml"),
         "--out", str(out), "--census", str(census), "--jobs", str(jobs or rc.default_jobs())],
        cwd=REPO, env=env, check=True,
    )
    return census


class Coverage:
    """One dimension: items in disc order, each with the states that cover it."""

    def __init__(self, name: str):
        self.name = name
        self.items: dict = {}  # key -> label
        self.held: dict = defaultdict(list)
        self.scored: dict = defaultdict(list)
        self.filmed: dict = defaultdict(list)
        self.has_films = False
        self.film_covers = False  # a film takes an item off the worklist
        self.rank: dict = {}  # key -> sort weight (higher = more valuable)
        self.hint: dict = {}  # key -> where to capture it
        self.never: dict = {}  # key -> why the game never plays it (`never_played`)

    def add(self, key, label, rank=0, hint=""):
        self.items[key] = label
        self.rank[key] = rank
        self.hint[key] = hint

    def cover(self, key, state_label, scored, film=None):
        if key not in self.items:
            return
        if film is not None:
            self.filmed[key].append(film)
            return
        self.held[key].append(state_label)
        if scored:
            self.scored[key].append(state_label)

    def unfilmed(self):
        keys = [k for k in self.items if not self.filmed[k] and k not in self.never]
        return sorted(keys, key=lambda k: (-self.rank[k], list(self.items).index(k)))

    def counts(self):
        n = len(self.items)
        held = sum(1 for k in self.items if self.held[k])
        scored = sum(1 for k in self.items if self.scored[k])
        return n, held, scored

    def film_counts(self):
        """`(filmed, items the game plays)`."""
        played = [k for k in self.items if k not in self.never]
        return sum(1 for k in played if self.filmed[k]), len(played)

    def uncovered(self):
        keys = [k for k in self.items if not self.held[k] and k not in self.never
                and not (self.film_covers and self.filmed[k])]
        return sorted(keys, key=lambda k: (-self.rank[k], list(self.items).index(k)))


def read_films():
    """Each committed film as `(name, args)`: its state, and the caster with
    the spell, item or Spirit turn it injects."""
    ap = argparse.ArgumentParser(add_help=False)
    ap.add_argument("--state")
    ap.add_argument("--spell", type=lambda v: int(v, 0))
    ap.add_argument("--item", type=lambda v: int(v, 0))
    ap.add_argument("--spirit", action="store_true")
    ap.add_argument("--caster", type=int, default=255)
    ap.add_argument("--learned", type=int, default=0)
    ap.add_argument("--level-up", default="")
    for stem in ACTION_FILM_SETS:
        path = FILM_SETS / f"{stem}.txt"
        if not path.exists():
            continue
        for line in path.read_text().splitlines():
            line = line.split("#", 1)[0].strip()
            if line:
                name, *args = shlex.split(line)
                film = ap.parse_known_args(args)[0]
                film.recording = recording_of(name, args)
                yield name, film


def recording_of(name: str, args: list[str]) -> Path | None:
    """A film's finished retail recording on this machine (`film-strict.py`'s rule)."""
    spec = importlib.util.spec_from_file_location("film_strict", REPO / "scripts" / "ci" / "film-strict.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod.recording(name, args)


def played_clips(rec: Path) -> set[tuple[int, int]]:
    """Each `(pool slot, clip)` a recording's seats committed (`seats.csv`)."""
    out = set()
    with open(rec / "seats.csv", newline="") as f:
        for row in csv.DictReader(f):
            for slot in range(8):
                if row.get(f"s{slot}clip", "") != "":
                    out.add((slot, int(row[f"s{slot}clip"])))
    return out


def felled_slots(rec: Path) -> set[int]:
    """The pool slots whose HP a recording takes from above zero to zero."""
    out, last = set(), {}
    with open(rec / "meta.csv", newline="") as f:
        for row in csv.DictReader(f):
            for slot in range(7):
                hp = int(row.get(f"hp{slot}") or 0)
                if hp == 0 and last.get(slot, 0) > 0:
                    out.add(slot)
                last[slot] = hp
    return out


def recording_ram(rec: Path, ram_of: dict):
    """The RAM images of a recording's start: its state's, then those it kept."""
    cs = ram_of.get("module")
    if cs is None:
        spec = importlib.util.spec_from_file_location("cast_sequence", REPO / "scripts" / "ci" / "cast-sequence.py")
        cs = ram_of["module"] = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cs)
    state = cs.read_kv(rec / "manifest.txt").get("sstate", "")
    if state not in ram_of:
        ram_of[state] = cs.state_ram(state)
    images = [ram_of[state], *(p.read_bytes() for p in sorted(rec.glob("ram_*.bin")))]
    return cs, [ram for ram in images if ram is not None and len(ram) >= cs.RAM_TOP - cs.RAM_BASE]


def status_words(rec: Path, ram_of: dict) -> set[int]:
    """The nonzero status halfwords of the battle seats in a recording's state
    and in the RAM it kept at its cast begin."""
    out = set()
    cs, images = recording_ram(rec, ram_of)
    for ram in images:
        for slot in range(7):
            p = cs.ram_u32(ram, 0x801C9370 + slot * 4)
            if cs.RAM_BASE <= p < cs.RAM_TOP - 0x220 and cs.ram_u32(ram, p + 0x14C) & 0xFFFF:
                out.add(cs.ram_u32(ram, p + 0x16C) >> 16)
    return out - {0}


def clip_kind(tag: int) -> str:
    """What a monster's action entry is, off its tag (docs/formats/monster-animation.md)."""
    if 0x0C <= tag <= 0x1F:
        return "swing"
    return {0: "idle", 1: "walk", 2: "flinch", 3: "flinch", 4: "knockdown", 5: "get-up", 0x0B: "block",
            0x20: "walk-in", 0x21: "close-in", 0x22: "taunt", 0x23: "cast"}.get(tag, f"tag 0x{tag:02X}")


def cutscene_films():
    """The `(scene, flat)` each film of the cutscene set opens, with its name."""
    path = FILM_SETS / "cutscene.txt"
    for line in path.read_text().splitlines() if path.exists() else []:
        line = line.split("#", 1)[0].split()
        if line:
            yield (line[0].split("_p2_")[0], int(line[5])), line[0]


def is_cutscene(r):
    """A beat: a partition-2 record that stages a shot over a line or a cast,
    and that a play can open."""
    return (r["partition"] == 2 and r["camera"] and (r["texts"] or r["actors"] >= 2)
            and NEVER_CLEAR not in r["blocked_by"])


def openers(r, states):
    """The scene's field states whose story flags let the record spawn."""
    return [s for s in states if s["class"] == "field"
            and not set(r["blocked_by"]) & set(s["flags"]) and set(r["needs"]) <= set(s["flags"])]


def cutscenes(disc, retail, scored):
    """The cutscene dimension, and the per-scene table of everything else."""
    dim = Coverage("cutscenes (camera-staged records)")
    dim.has_films = dim.film_covers = True
    here = defaultdict(list)
    for s in retail:
        here[s["scene"]].append(s)
    table = []
    for sc in disc["scenes"]:
        states, recs = here[sc["label"]], sc.get("records") or []
        for r in recs:
            if not is_cutscene(r):
                continue
            src = openers(r, states)
            hint = f'from {src[0]["label"]}' if src else "no state's flags open it"
            if r["tiles"]:
                x, z = r["tiles"][len(r["tiles"]) // 2]
                hint += f", walk-on tile ({x}, {z}) = world ({x * 128 + 64}, {z * 128 + 64})"
            # Length on screen: what it waits, and about a second a line.
            dim.add((sc["label"], r["flat"]),
                    f'{sc["label"]} P2[{r["index"]}]: {r["texts"]} lines, {r["camera"]} shots, {r["actors"]} actors'
                    + (f', to {"/".join(r["changes"])}' if r["changes"] else ""),
                    rank=r["waits"] + 60 * r["texts"], hint=hint)
        p = sc.get("parts")
        if p:
            flags = p["entry_flags"]
            table.append({
                "scene": sc["label"], "stills": len(states), "scored": sum(scored(s["label"]) for s in states),
                "parts": p, "variants": len({tuple(f in set(s["flags"]) for f in flags) for s in states}),
            })
    for s in retail:
        for flat in s.get("running") or []:
            dim.cover((s["scene"], flat), s["label"], scored(s["label"]))
    for key, name in cutscene_films():
        dim.cover(key, None, False, film=name)
    return dim, table


def scripted_casts() -> list[tuple[int, int]]:
    """Every `(monster, spell)` the AI picker's per-monster switch can queue,
    off the engine's transcription of it (the monster animation sweep's
    table), less the arms no fight reaches."""
    src = (REPO / "crates/engine-core/tests/monster_special_anim_sweep_disc.rs").read_text()
    table = src.split("const SCRIPTED_AI_CASTS", 1)[1].split("];", 1)[0]
    pairs = [(int(m, 16), int(q, 16)) for m, q in re.findall(r"\(0x([0-9A-F]+), 0x([0-9A-F]+)\)", table)]
    return [p for p in pairs if p not in SCRIPTED_UNREACHED]


def build(census: dict, baseline: dict) -> dict:
    scenes_toml = tomllib.loads(SCENES.read_text())["scene"]
    disc = census["disc"]
    base_states = baseline.get("states", {})

    def scored(label):
        return "image" in base_states.get(label, {})

    retail = [s for s in census["states"] if not s["resident_patch"] and not s["error"]]

    # Where each monster is met: scene label -> formation rows naming it.
    met = defaultdict(lambda: defaultdict(int))
    for sc in disc["scenes"]:
        for row in sc["formations"]:
            for mid in set(row):
                met[mid][sc["label"]] += 1

    def where(mid):
        scenes = sorted(met[mid].items(), key=lambda kv: -kv[1])
        return ", ".join(s for s, _ in scenes[:4]) or "no MAN formation row (scripted / battle-id fight)"

    spell_name = {s["id"]: s["name"] for s in disc["spells"]}
    spell_module = {s["id"]: s["module_prot"] for s in disc["spells"]}

    dims = {}
    sc = dims["scenes"] = Coverage("scenes")
    for row in scenes_toml:
        if row["category"] in SCENE_CATEGORIES:
            sc.add(row["id"], f'{row["id"]} ({row["name"]}, {row["category"]})',
                   rank={"town": 2, "field": 1}.get(row["category"], 0))
    walk = dims["scene_walk"] = Coverage("scenes walked (field / world-map state)")
    for k, v in sc.items.items():
        walk.add(k, v, sc.rank[k])

    mo = dims["monsters"] = Coverage("monsters")
    for m in disc["monsters"]:
        rows = sum(met[m["id"]].values())
        mo.add(m["id"], f'{m["id"]:3} {m["name"]}', rank=rows, hint=where(m["id"]))

    ea = dims["enemy_attacks"] = Coverage("enemy attacks (monster, attack)")
    es = dims["enemy_spells"] = Coverage("enemy magic attacks (distinct spell id)")
    users = defaultdict(list)
    for m in disc["monsters"]:
        rows = sum(met[m["id"]].values())
        ea.add((m["id"], PHYSICAL), f'{m["id"]:3} {m["name"]}: physical', rank=rows, hint=where(m["id"]))
        for sid in m["magic_attacks"]:
            ea.add((m["id"], sid), f'{m["id"]:3} {m["name"]}: 0x{sid:02X} {spell_name.get(sid)}',
                   rank=rows, hint=where(m["id"]))
            users[sid].append(m["id"])
    # The picker's per-monster switch queues casts no record carries.
    names = {m["id"]: m["name"] for m in disc["monsters"]}
    for mid, sid in scripted_casts():
        if (mid, sid) not in ea.items:
            ea.add((mid, sid), f"{mid:3} {names.get(mid, '?')}: 0x{sid:02X} {spell_name.get(sid)} (scripted)",
                   rank=sum(met[mid].values()), hint=where(mid))
            users[sid].append(mid)
    for sid in sorted(users):
        es.add(sid, f"0x{sid:02X} {spell_name.get(sid)}", rank=len(users[sid]),
               hint="cast by " + ", ".join(str(u) for u in users[sid][:6]))

    for mid, sid in ea.items:
        if why := never_played.attack(mid, None if sid == PHYSICAL else sid):
            ea.never[mid, sid] = why

    pc = dims["player_casts"] = Coverage("player summon-band casts")
    for sid in PLAYER_CASTS:
        if spell_name.get(sid):
            pc.add(sid, f"0x{sid:02X} {spell_name[sid]}")

    ps = dims["party_strikes"] = Coverage("party strikes (character, chain / Hyper Art)")
    for cid, cname in ((1, "Vahn"), (2, "Noa"), (3, "Gala")):
        ps.add((cid, "chain"), f"{cname}: direction chain")
        ps.add((cid, "hyper"), f"{cname}: Hyper Art")

    pa = dims["party_arts"] = Coverage("party arts")
    roster = {1: "Vahn", 2: "Noa", 3: "Gala"}
    for a in disc["arts"]:
        pa.add((a["character"], a["name"]), f'{roster[a["character"]]}: {a["name"]} ({a["kind"]})',
               rank={"miracle": 3, "super": 2, "hyper": 1}.get(a["kind"], 0))
    it = dims["battle_items"] = Coverage("battle items")
    for i in disc["items"]:
        it.add(i["id"], f'0x{i["id"]:02X} {i["name"]} (effect class {i["class"]})',
               rank=int(i["enemy_side"]))

    sfx = dims["side_effects"] = Coverage("Seru side effects by level")
    for q in SIDE_EFFECT_CASTS:
        for level in SIDE_EFFECT_LEVELS:
            sfx.add((q, level), f"0x{q:02X} {spell_name.get(q)} at level {level}")
    dead = dims["monster_deaths"] = Coverage("monster deaths")
    for m in disc["monsters"]:
        if met[m["id"]]:
            dead.add(m["id"], f'{m["id"]:3} {m["name"]}', rank=sum(met[m["id"]].values()), hint=where(m["id"]))

    ail = dims["status_effects"] = Coverage("status effects")
    for bits, what in STATUS_BITS.items():
        ail.add(bits, f"0x{bits:03X} {what}")

    sit = dims["situations"] = Coverage("battle situations (action, situation)")
    for key, label in film_situations.items().items():
        sit.add(key, label)
    fp = dims["full_party_casts"] = Coverage("player casts with three members standing")
    for sid, label in pc.items.items():
        fp.add(sid, label)

    cm = dims["cast_modules"] = Coverage("slot-B cast modules")
    module_spells = defaultdict(list)
    for s in disc["spells"]:
        if s["module_prot"] and s["name"]:
            module_spells[s["module_prot"]].append(f'0x{s["id"]:02X} {s["name"]}')
    for prot in CAST_MODULES:
        cm.add(prot, f"{prot:04} " + "; ".join(module_spells[prot][:3]),
               rank=len(module_spells[prot]))

    mc = dims["mode_classes"] = Coverage("game-mode classes")
    for c in CLASSES:
        mc.add(c, c)
    ms = dims["menu_screens"] = Coverage("menu screens")
    for k, v in MENU_SCREENS.items():
        ms.add(k, f"0x{k:02X} {v}" if isinstance(k, int) else v)
    bs = dims["battle_surfaces"] = Coverage("battle screens")
    for k, v in BATTLE_SURFACES.items():
        bs.add(k, f"0x{k:02X} {v}" if isinstance(k, int) else v)

    # A clip counts once however many records hold its data. Rows are keyed on
    # the data; `clip_data` finds it from a seat's monster and committed entry.
    clip_data, holders = {}, defaultdict(list)
    for m in disc["monsters"]:
        for c in m.get("clips", []):
            if clip_kind(c["tag"]) == "swing" and not c["rolled"]:
                continue
            # A swing dearer than the gauge is never paid for.
            if clip_kind(c["tag"]) == "swing" and c["cost"] > m["agility"]:
                continue
            clip_data[m["id"], c["entry"]] = (clip_kind(c["tag"]), c["data"])
            holders[clip_kind(c["tag"]), c["data"]].append((m, c))
    ec = dims["enemy_clips"] = Coverage("enemy clips (distinct data)")
    esw = dims["enemy_swings"] = Coverage("enemy swings (distinct data)")
    for key, who in holders.items():
        rows = sum(sum(met[m["id"]].values()) for m, _ in who)
        label = ", ".join(f'{m["id"]} {m["name"]} entry {c["entry"]}' for m, c in who[:4])
        dim = esw if key[0] == "swing" else ec
        dim.add(key, f"{key[0]}: {label}", rank=rows, hint=where(who[0][0]["id"]))
        if why := never_played.clip([(m["id"], c["entry"]) for m, c in who]):
            dim.never[key] = why
    pw = dims["party_swings"] = Coverage("party swings (distinct data)")
    swing_data = {}
    for w in disc.get("swings", []):
        key = (w["character"], w["slot"], w["data"])
        swing_data[w["character"], w["section"], w["slot"], w["item"]] = key
        if key not in pw.items:
            pw.add(key, f'{roster[w["character"]]} {"LRDU"[w["slot"] - 0x0C]}: item 0x{w["item"]:02X}')
        else:
            pw.items[key] += f', 0x{w["item"]:02X}'

    def cover_clips(b, clips, lab, sco, film=None):
        """Cover the clips the seats of battle row `b` have committed."""
        for slot, clip in clips:
            if slot < 3:
                if slot >= len(b["party"]) or not 0x0C <= clip <= 0x0F:
                    continue
                # Sections 2..4 hold L, R and D + U (`swing_battle_animations`).
                section = min(clip - 0x0A, 4)
                item = b["equipped"][slot][section]
                who = b["party"][slot]
                pw.cover(swing_data.get((who, section, clip, item)) or swing_data.get((who, section, clip, 0)),
                         lab, sco, film)
            elif slot - 3 < len(b["monster_ids"]):
                key = clip_data.get((b["monster_ids"][slot - 3], clip))
                for d in (ec, esw):
                    if key and not (film and film in d.filmed[key]):
                        d.cover(key, lab, sco, film)

    def cover_action(b, lab, sco, film=None):
        """Cover what the battle row `b` has on screen, as a still or a film."""
        acting = b["band"] in ("attack", "magic", "summon", "module") or (
            b["band"] == "spirit" and b["category"] in (1, 2)  # an item or a heal-class cast
        )
        if not acting:
            return
        q = b["queued_action"]
        m = b["active_monster"]
        if m is None and b["category"] == 3 and b["band"] == "attack":
            seat = b["active_seat"]
            if seat is not None and seat < len(b["party"]):
                # The first queue byte: a swing opens a chain, 0x1A a Hyper Art.
                who = b["party"][seat]
                if b.get("art"):
                    pa.cover((who, b["art"]), lab, sco, film)
                if 0x0C <= q <= 0x0F:
                    ps.cover((who, "chain"), lab, sco, film)
                elif q == 0x1A:
                    ps.cover((who, "hyper"), lab, sco, film)
        if m is not None:
            if b["category"] == 3 and b["band"] == "attack":
                ea.cover((m, PHYSICAL), lab, sco, film)
            elif b["category"] == 2:
                # A cast neither the record nor the scripted table names
                # joins the denominator when a capture shows it.
                if (m, q) not in ea.items:
                    name = next((x["name"] for x in disc["monsters"] if x["id"] == m), "?")
                    ea.add((m, q), f"{m:3} {name}: 0x{q:02X} {spell_name.get(q)} (scripted)")
                if q not in es.items:
                    es.add(q, f"0x{q:02X} {spell_name.get(q)} (scripted)")
                ea.cover((m, q), lab, sco, film)
                es.cover(q, lab, sco, film)
                cm.cover(spell_module.get(q), lab, sco, film)
        elif b["category"] == 1 and q in FLUTE_CASTS:
            it.cover(FLUTE_CASTS[q], lab, sco, film)
            pc.cover(q, lab, sco, film)
            cm.cover(spell_module.get(q), lab, sco, film)
        elif b["category"] == 1:
            it.cover(q, lab, sco, film)
        elif b["category"] == 2:
            pc.cover(q, lab, sco, film)
            cm.cover(spell_module.get(q), lab, sco, film)

    for s in retail:
        lab, sco, cls = s["label"], scored(s["label"]), s["class"]
        sc.cover(s["scene"], lab, sco)
        if cls in ("field", "world_map"):
            walk.cover(s["scene"], lab, sco)
        mc.cover(cls, lab, sco)
        if cls == "menu":
            if s["game_mode"] == 0x0D:
                ms.cover("map", lab, sco)
            else:
                ms.cover(s["menu_subscreen"] if s["menu_subscreen"] is not None else 0x00, lab, sco)
        b = s.get("battle")
        if b:
            # The results frame sits past the action SM's Done band.
            if b["flow"] == 0xFF and b["action_state"] == 0x5A:
                bs.cover("results", lab, sco)
            elif b["flow"] != 0xFF:
                # The arms of a surface sit a few bytes on from its base.
                base = {0x5C: 0x5A}.get(b["flow"], b["flow"])
                if base in BATTLE_SURFACES:
                    bs.cover(base, lab, sco)
        b = s["battle"]
        if not b:
            continue
        for mid in set(b["monster_ids"]):
            mo.cover(mid, lab, sco)
        cover_action(b, lab, sco)
        cover_clips(b, b.get("clips", []), lab, sco)

    # A film plays the action its line injects (`--spell` on `--caster`, or a
    # party member's `--item`), or the one its state holds (`--physical`).
    flute_spell = {item: spell for spell, item in FLUTE_CASTS.items()}
    by_label = {s["label"]: s for s in retail}
    unread, ram_of, variety = [], {}, film_variety.Variety()
    monster_name = {m["id"]: m["name"] for m in disc["monsters"]}
    for name, film in read_films():
        st = by_label.get(film.state)
        b = st and st["battle"]
        if not b:
            unread.append(name)
            continue
        if film.recording and "equipped" in b:
            cover_clips(b, played_clips(film.recording), film.state, False, film=name)
        if film.recording:
            for word in status_words(film.recording, ram_of):
                for bits in STATUS_BITS:
                    if word & bits:
                        ail.cover(bits, film.state, False, film=name)
            cs, images = recording_ram(film.recording, ram_of)
            # The image a recording kept at its cast begin is nearest to the action.
            kept = film.spell is not None or film.item is not None or film.spirit
            shown = film_situations.of_recording(
                film.recording, len(b["party"]), b["monster_ids"],
                images[1 if kept and len(images) > 1 else 0] if images else None, cs.ram_u32,
                2 if film.spell is not None else 1 if film.item is not None else 4 if film.spirit else None)
            if film.level_up:
                shown.add(("outcome", film_situations.LEVEL_UP))
            for key in shown:
                sit.cover(key, film.state, False, film=name)
            if (film_situations.CAST, "a full party of three standing") in shown:
                fp.cover(film.spell, film.state, False, film=name)
            for slot in felled_slots(film.recording):
                if 0 <= slot - 3 < len(b["monster_ids"]):
                    dead.cover(b["monster_ids"][slot - 3], film.state, False, film=name)
        if film.spell is not None and film.learned:
            step = max((v for v in SIDE_EFFECT_LEVELS if v <= film.learned), default=None)
            sfx.cover((film.spell, step), film.state, False, film=name)
        if film.recording:
            seat = b["active_seat"] if film.caster == 255 or film.spell is None else film.caster
            foe = b["monster_ids"][seat - 3] if seat is not None and 3 <= seat < 3 + len(b["monster_ids"]) else None
            if film.spell is not None:
                what = f"0x{film.spell:02X} {spell_name.get(film.spell)}"
                kind = "player casts" if film.spell in PLAYER_CASTS or film.spell in FLUTE_CASTS else "enemy casts"
            elif film.item is not None:
                kind, what = "items", f"0x{film.item:02X}"
            elif film.spirit:
                kind, what = "Spirit turns", "Spirit"
            elif foe is not None and b["category"] == 2:
                kind, what = "enemy casts", f'0x{b["queued_action"]:02X} {spell_name.get(b["queued_action"])}'
            elif foe is not None:
                kind, what = "enemy strikes", f"{foe:3} {monster_name.get(foe)}"
            else:
                who = b["party"][seat] if seat is not None and seat < len(b["party"]) else None
                kind, what = "party attacks", f'{roster.get(who, "?")}: {b.get("art") or "chain"}'
            variety.add(kind, what, name, film_variety.one(film.recording, st["scene"], b["monster_ids"], film.learned))
        if film.spell is not None:
            seat = film.caster - 3
            ids = b["monster_ids"]
            b = dict(b, band="magic", category=2, queued_action=film.spell,
                     active_monster=ids[seat] if 0 <= seat < len(ids) else None)
        elif film.item is not None:
            b = dict(b, band="spirit", category=1, active_monster=None,
                     queued_action=flute_spell.get(film.item, film.item))
        elif film.spirit:
            continue
        cover_action(b, film.state, False, film=name)
    for d in (ea, es, pc, pa, ps, it, cm, ec, esw, pw, sfx, dead, ail, sit, fp):
        d.has_films = True

    dims["cutscenes"], table = cutscenes(disc, retail, scored)

    return {"scene_parts": table, "variety": variety, "dims": dims, "unread_films": unread, "retail_states": len(retail), "states": len(census["states"])}


def render(result: dict, worklist_rows: int) -> str:
    dims = result["dims"]
    out = ["# Capture coverage", ""]
    out.append(f'{result["retail_states"]} retail-disc corpus states of {result["states"]} read; '
               "`held` = a retail state shows the item, `scored` = that state carries a baselined image score.")
    out += ["", "| Dimension | Items | Held | Scored | Filmed |", "|---|---|---|---|---|"]
    for d in dims.values():
        n, h, s = d.counts()
        f, played = d.film_counts()
        film = f"{f} of {played} ({f / played:.0%})" if played and d.has_films else "-"
        out.append(f"| {d.name} | {n} | {h} ({h / n:.0%}) | {s} ({s / n:.0%}) | {film} |" if n
                   else f"| {d.name} | 0 | - | - | - |")
    if result["unread_films"]:
        out += ["", "Films whose state the census holds no battle for: " + ", ".join(result["unread_films"])]
    for key in ("cutscenes", "enemy_attacks", "monsters", "enemy_spells", "scene_walk", "enemy_swings", "enemy_clips", "party_swings", "cast_modules",
                "player_casts", "party_arts", "battle_items", "party_strikes", "menu_screens", "battle_surfaces", "mode_classes"):
        d = dims[key]
        un = d.uncovered()
        out += ["", f"## Uncovered {d.name} ({len(un)})", ""]
        if not un:
            out.append("none")
            continue
        out += ["| Item | Weight | Where to capture |", "|---|---|---|"]
        for k in un[:worklist_rows]:
            out.append(f"| {d.items[k]} | {d.rank[k]} | {d.hint[k]} |")
        if len(un) > worklist_rows:
            out.append(f"| ... {len(un) - worklist_rows} more | | |")
    for d in dims.values():
        if not d.has_films:
            continue
        un = d.unfilmed()
        out += ["", f"## No film: {d.name} ({len(un)})", ""]
        out += [f"- {d.items[k]}" + ("" if d.held[k] else " [no still either]") for k in un] or ["none"]
    out += ["", "## Never played by the game", ""]
    for d in dims.values():
        out += [f"- {d.items[k]}: {why}" + (" **[a film shows it]**" if d.filmed[k] else "") for k, why in d.never.items()]
    out += result["variety"].render()
    out += ["", "## Scene parts", "",
            "`Variants` is how many settings of the spawn sections' story flags the corpus holds.", "",
            "| Scene | Stills | Scored | Placements | Moving | Tracks | CLUT | Morphs | Lights | Tints | Entry flags | Variants |",
            "|" + "---|" * 12]
    for t in result["scene_parts"]:
        p = t["parts"]
        out.append(f'| {t["scene"]} | {t["stills"]} | {t["scored"]} | {p["placements"]} | {len(p["moving"])} '
                   f'| {len(p["tracks"])} | {p["clut_fx"]} | {p["morphs"]} | {p["lights"]} | {p["tints"]} '
                   f'| {len(p["entry_flags"])} | {t["variants"]} |')
    out += ["", "## Held items and their states", ""]
    for d in dims.values():
        held = [k for k in d.items if d.held[k]]
        if not held:
            continue
        out.append(f"### {d.name}")
        out.append("")
        for k in held:
            tag = "scored" if d.scored[k] else "held"
            out.append(f"- {d.items[k]} [{tag}]: {', '.join(d.held[k][:4])}"
                       + (f" (+{len(d.held[k]) - 4})" if len(d.held[k]) > 4 else ""))
        out.append("")
    return "\n".join(out) + "\n"


def summary_json(result: dict) -> dict:
    out = {}
    for k, d in result["dims"].items():
        out[k] = dict(zip(("items", "held", "scored"), d.counts()))
        if d.has_films:
            out[k]["filmed"], out[k]["played"] = d.film_counts()
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--census", type=Path, help="report from this census JSON instead of running one")
    ap.add_argument("--out", type=Path, default=REPO / "captures" / "capture-coverage")
    ap.add_argument("--no-build", action="store_true")
    ap.add_argument("--jobs", type=int, help="census children (default: retail-compare's)")
    ap.add_argument("--rows", type=int, default=40, help="worklist rows per dimension")
    ap.add_argument("--summary", action="store_true", help="print the headline table only")
    a = ap.parse_args()
    census_path = a.census or run_census(a.out, not a.no_build, a.jobs)
    if census_path is None:
        return 0
    census = json.loads(census_path.read_text())
    baseline = json.loads(BASELINE.read_text()) if BASELINE.exists() else {}
    result = build(census, baseline)
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / "report.md").write_text(render(result, a.rows))
    (a.out / "summary.json").write_text(json.dumps(summary_json(result), indent=1) + "\n")
    for k, v in summary_json(result).items():
        n = v["items"] or 1
        print(f'{k:<14} {v["items"]:4} items  held {v["held"]:4} ({v["held"] / n:5.1%})  '
              f'scored {v["scored"]:4} ({v["scored"] / n:5.1%})'
              + (f'  filmed {v["filmed"]:4} of {v["played"]:4} ({v["filmed"] / (v["played"] or 1):5.1%})' if "filmed" in v else ""))
    if not a.summary:
        print(f"report -> {a.out / 'report.md'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

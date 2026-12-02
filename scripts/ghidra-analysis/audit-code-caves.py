#!/usr/bin/env python3
"""Audit every code cave a patcher feature writes over retail bytes.

A cave is a retail routine (or a record) the patcher overwrites because
nothing reaches it. "Nothing reaches it" has to hold for the whole body, not
just its entry, and for every reference form - including the one that put
the Fury Bloom arm over the Point Card strike: a **jump-table or pointer-table
word**. FUN_800402F4's class-14 arm has no effect descriptor, so a sweep keyed
on descriptors called it dead; its address sits in the applier's jump table
`0x80014FA0` all the same, and the battle reaches that slot by item id.

For each cave `[lo, hi)` this sweeps SCUS_942.54, every based overlay image
and (with `--prot`) every PROT entry, in one pass, for anything that lands
*inside* the cave from *outside* it:

  WORD    a word whose value is in the range (jump / pointer tables)
  J/JAL   an absolute jump whose target is in the range
  BR      a PC-relative branch into the range (its own image only)
  LUI     a `lui` + `addiu` / `ori` / load / store pair forming an address in
          the range (the partner within 8 instructions, same register)

A `CONTROL` row (the Point Card strike itself) must report its jump-table word,
so a clean run of the others is not a blind scanner.

    scripts/ghidra-analysis/audit-code-caves.py            # SCUS + overlays
    scripts/ghidra-analysis/audit-code-caves.py --prot     # + every PROT entry

A hit is a lead, not a verdict. A hit in a base-less PROT entry with no code
around it is chance bytes in compressed or table data and is hidden unless
`--show-incidental`; an overlay branch or jump reaching a slot-A VA
from a *different* slot-A image is an alias (marked `~`, hidden unless
`--show-incidental`), and a WORD hit
classified `incidental` sits in data far from code. Every other hit needs the
reaching index or call site ruled out before the cave can stand; the ones
already ruled out are listed in `RULED_OUT` with their reason. Exit 0 when
the control fires and no lead is open, 1 when the control is blind, 2 when a
lead is open.
"""

from __future__ import annotations

import argparse
import importlib.util
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("refs", HERE / "find-address-word-refs.py")
refs = importlib.util.module_from_spec(_spec)
sys.modules["refs"] = refs
_spec.loader.exec_module(refs)

SCUS = "SCUS_942.54"
BATTLE = "0898/"

# (label, home image prefix, lo, hi). Each row is a span a patcher feature
# overwrites; the module that owns it names the same bounds.
CAVES = [
    ("CONTROL Point Card strike (applier arm 14)", SCUS, 0x8004209C, 0x800421A0),
    ("--custom-items elixir arm (FUN_80025054)", SCUS, 0x80025054, 0x800250D4),
    ("--custom-items conversion 1 (FUN_8003EDAC)", SCUS, 0x8003EDAC, 0x8003EE00),
    ("--custom-items conversion 2 + names (FUN_8003F210)", SCUS, 0x8003F210, 0x8003F290),
    ("--custom-items Fury Bloom arm (FUN_80035764)", SCUS, 0x80035764, 0x800357FC),
    ("--custom-items MP-skip + descriptions (FUN_80055974)", SCUS, 0x80055974, 0x800559EC),
    ("--delilas-challenge AI block + grant (FUN_80035274)", SCUS, 0x80035274, 0x80035334),
    ("--delilas-challenge display + free-cast flag (FUN_800260DC)", SCUS, 0x800260DC, 0x8002611C),
    ("--delilas-challenge Gi arm (FUN_80050D40)", SCUS, 0x80050D40, 0x80050E00),
    ("--conkram-freeze-fix quiet malloc (FUN_80025B10)", SCUS, 0x80025B10, 0x80025B30),
    ("--enemy-hp-bar fragment S (FUN_8005126C)", SCUS, 0x8005126C, 0x8005133C),
    ("--enemy-hp-bar fragment A (FUN_801F2D54)", BATTLE, 0x801F2D54, 0x801F2E10),
    ("--enemy-hp-bar fragment B (FUN_801F463C)", BATTLE, 0x801F463C, 0x801F46C8),
    ("--enemy-hp-bar fragment C (FUN_801DBB2C)", BATTLE, 0x801DBB2C, 0x801DBB8C),
    ("--delilas-party effect records 37/38", BATTLE, 0x801F5B64, 0x801F5BBC),
    # The zero-run arenas of `legaia_disc_patch::space_ledger` (read-watch
    # verified; listed so a table word or address pair into them shows too).
    ("arena SCUS_GAP", SCUS, 0x80077728, 0x80077828),
    ("arena SLOT6", SCUS, 0x80078A88, 0x80078ACC),
    ("arena libspu zero buffer", SCUS, 0x8007AB38, 0x8007AF38),
    ("arena ARENA2 (reverb preset 0)", SCUS, 0x8007AFF8, 0x8007B040),
    ("arena menu run-C", "0899/", 0x801EA440, 0x801EB340),
    ("arena menu Moves descriptions", "0899/", 0x801EB400, 0x801EB94F),
]

LUI_WINDOW = 8

# Leads already ruled out, with the reason: (cave label prefix, image name
# prefix, VA of the referencing word or None for the whole image, reason).
RULED_OUT = [
    ("--custom-items elixir arm", SCUS, 0x8007061C,
     "+0x08 tick word of actor template 0x80070614, which nothing materialises "
     "(no word, jump, lui pair or gp form names it; port-catalog-ignore.toml [unreferenced] 80025054)"),
    ("--delilas-party effect records", BATTLE, 0x801F63B8,
     "prototype table 0x801F6324 id 37; every reader indexes with a data-borne byte and "
     "the disc-wide census selects neither 37 nor 38 (delilas_effects.rs, SPARE_EFFECT_IDS)"),
    ("--delilas-party effect records", BATTLE, 0x801F63BC,
     "prototype table 0x801F6324 id 38; same census"),
    ("arena libspu zero buffer", SCUS, 0x8006B7C0,
     "SpuClearReverbWorkArea's buffer base; DMA'd only by a reverb set with the clear flag, "
     "which retail never makes (space_ledger.rs)"),
    ("arena libspu zero buffer", "0896/", None, "PROT 0896 is never loaded (memory-map.md)"),
    ("arena ARENA2", SCUS, None,
     "SpuSetReverbModeParam's preset table base 0x8007AFF8 + 0x44 * mode; retail sets "
     "mode 4 only (space_ledger.rs)"),
]


def ruled_out(label: str, image, off: int) -> str | None:
    for cave, home, va, why in RULED_OUT:
        if label.startswith(cave) and is_home(image, home) and (va is None or image.va(off) == va):
            return why
    return None


def is_home(image, home: str) -> bool:
    return image.name == home if home == SCUS else image.name.startswith(home)


def inside_cave(image, off: int, cave) -> bool:
    _, home, lo, hi = cave
    va = image.va(off)
    return va is not None and is_home(image, home) and lo <= va < hi


def scan(images, caves):
    hits = {c[0]: [] for c in caves}

    def add(cave, image, off, kind, target, note=""):
        if inside_cave(image, off, cave):
            return
        # A streamed PROT entry has no load base: a hit there is only worth
        # reading when it sits among code (frame opens / `jr ra`); in
        # compressed or table data the four bytes are chance.
        if image.base is None and refs.code_markers(image, off) < 3:
            note = "incidental (no code nearby)"
        # An instruction-form hit (branch / jump / lui) amid data is a data
        # word that happens to decode as one.
        if not kind.startswith("WORD") and refs.code_markers(image, off) < 2:
            note = "incidental (data decoded as an instruction)"
        hits[cave[0]].append((image, off, kind, target, note))

    for image in images:
        data = image.data
        n = len(data) // 4
        words = struct.unpack_from(f"<{n}I", data, 0)
        for i, w in enumerate(words):
            off = i * 4
            for cave in caves:
                _, home, lo, hi = cave
                if lo <= w < hi:
                    verdict, _ = refs.classify(image, off, w)
                    alias = home != SCUS and image.kind == "overlay" and not is_home(image, home)
                    add(cave, image, off, "WORD~" if alias else "WORD", w, verdict)
            op = w >> 26
            if op in (2, 3):
                t = 0x80000000 | ((w & 0x03FFFFFF) << 2)
                for cave in caves:
                    _, home, lo, hi = cave
                    if lo <= t < hi:
                        alias = home != SCUS and image.kind == "overlay" and not is_home(image, home)
                        add(cave, image, off, ("JAL" if op == 3 else "J") + ("~" if alias else ""), t)
            if image.base is not None and op in refs.BRANCH_OPS:
                if op == 0x01 and ((w >> 16) & 0x1F) not in (0, 1, 16, 17):
                    pass
                else:
                    imm = w & 0xFFFF
                    t = image.base + off + 4 + ((imm - 0x10000 if imm >= 0x8000 else imm) << 2)
                    for cave in caves:
                        _, home, lo, hi = cave
                        if lo <= t < hi:
                            alias = not is_home(image, home)
                            add(cave, image, off, "BR~" if alias else "BR", t)
            if op == 0x0F:  # lui
                rt = (w >> 16) & 0x1F
                hi16 = w & 0xFFFF
                for j in range(1, LUI_WINDOW + 1):
                    if i + j >= n:
                        break
                    p = words[i + j]
                    pop, prs, prt = p >> 26, (p >> 21) & 0x1F, (p >> 16) & 0x1F
                    low = p & 0xFFFF
                    addr = None
                    if prs == rt and (pop == 0x09 or pop in refs.MEM_OPS):
                        addr = ((hi16 << 16) + (low - 0x10000 if low >= 0x8000 else low)) & 0xFFFFFFFF
                    elif prs == rt and pop == 0x0D:
                        addr = (hi16 << 16) | low
                    if addr is not None:
                        for cave in caves:
                            _, home, lo, hi = cave
                            if lo <= addr < hi:
                                alias = home != SCUS and image.kind == "overlay" and not is_home(image, home)
                                add(cave, image, off, "LUI~" if alias else "LUI", addr)
                    # Stop at the first other writer of `rt`.
                    if pop in (0x09, 0x0D, 0x0F) or pop in refs.MEM_OPS and pop < 0x28:
                        if prt == rt:
                            break
                    if pop == 0 and ((p >> 11) & 0x1F) == rt:
                        break
    return hits


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--prot", action="store_true", help="also sweep every PROT entry")
    ap.add_argument("--show-incidental", action="store_true", help="list incidental word hits too")
    args = ap.parse_args()

    images = []
    scus = refs.load_scus()
    if scus:
        images.append(scus)
    overlays = refs.load_overlays()
    images.extend(overlays)
    if args.prot:
        images.extend(refs.load_prot_entries({im.name[:4] for im in overlays}))
    if not scus:
        sys.exit("no SCUS - extract the disc first (docs/tooling/extraction.md)")
    print(f"# {len(images)} images, {sum(len(i.data) for i in images) / 1e6:.1f} MB")

    hits = scan(images, CAVES)
    rc = 0
    for label, home, lo, hi in CAVES:
        rows = hits[label]
        live = [
            r
            for r in rows
            if not r[2].endswith("~")
            and not r[4].startswith("incidental")
            and not ruled_out(label, r[0], r[1])
        ]
        print(f"\n=== {label}  [{lo:08x}, {hi:08x})  home {home}")
        for image, off, kind, target, note in rows:
            if note.startswith("incidental") and not args.show_incidental:
                continue
            if kind.endswith("~") and not args.show_incidental:
                continue
            why = ruled_out(label, image, off)
            print(f"  {kind:<5} {image.label(off):<52s} -> 0x{target:08x} {note}")
            if why and not label.startswith("CONTROL"):
                print(f"        ruled out: {why}")
        if label.startswith("CONTROL"):
            ok = any(r[2] == "WORD" and r[0].name == SCUS for r in rows)
            print(f"  control: jump-table word {'FOUND' if ok else 'MISSING - the scan is blind'}")
            rc |= 0 if ok else 1
        elif not live:
            print("  clean: nothing outside the cave reaches inside it")
        else:
            print(f"  {len(live)} lead(s) to rule out")
            rc |= 2
    return rc


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""The release workflow and the signing scripts use the same secret names.

android-signing-names.sh defines them; release.yml has to spell out
`NAME: ${{ secrets.NAME }}`, so this compares the two. Every defined name must
be mapped to itself, and the workflow may use no other ANDROID secret.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
NAMES = ROOT / "scripts/ci/android-signing-names.sh"
WORKFLOW = ROOT / ".github/workflows/release.yml"


def problems(names_text: str, workflow_text: str) -> list[str]:
    defined = set(re.findall(r'^ANDROID_\w+_SECRET="(\w+)"$', names_text, re.M))
    if len(defined) != 2:
        return [f"expected 2 secret names in {NAMES.name}, found {sorted(defined)}"]
    mapped = set(re.findall(r"^\s*(\w+):\s*\$\{\{\s*secrets\.\1\s*\}\}\s*$", workflow_text, re.M))
    used = {n for n in re.findall(r"secrets\.(\w+)", workflow_text) if "ANDROID" in n}
    out = [f"release.yml does not map {n}" for n in sorted(defined - mapped)]
    out += [f"release.yml reads {n}, which {NAMES.name} does not define" for n in sorted(used - defined)]
    return out


def main() -> int:
    found = problems(NAMES.read_text(), WORKFLOW.read_text())
    for p in found:
        print(f"android signing: {p}", file=sys.stderr)
    if not found:
        print("android signing: the workflow and the scripts name the same secrets")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())

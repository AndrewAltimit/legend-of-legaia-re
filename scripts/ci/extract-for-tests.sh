#!/usr/bin/env bash
# Give a checkout the extracted disc its tests read, from a folder kept outside it.
#
# About 1,500 of the workspace's tests read `extracted/` beside the disc image
# and skip without it, and a CI checkout has none. This extracts the image into
# a cache folder and links the checkout's `extracted` to it. The tree is named
# after the image and the extractor's binary, by content, so it is made again
# when either changes and used as it stands otherwise; a tree of another name
# is deleted.
#
# The files are Sony's. They stay in the cache folder: `git clean` takes the
# link and not what it points at, no step uploads the folder, and the
# extractor's own output, which names files of the disc, goes to a log beside
# the trees.
#
# Usage (LEGAIA_DISC_BIN must name the image; the folder must be called
# legaia-ci-extracted):
#     scripts/ci/extract-for-tests.sh CACHE_DIR

set -euo pipefail

BASE="${1:?usage: extract-for-tests.sh CACHE_DIR}"
BASE="${BASE%/}"
# This deletes folders under BASE, so BASE must be the dedicated cache.
if [[ "$(basename "${BASE}")" != legaia-ci-extracted ]]; then
    echo "extract-for-tests: refusing to manage '${BASE}' (expected a folder named legaia-ci-extracted)" >&2
    exit 1
fi
if [[ ! -f "${LEGAIA_DISC_BIN:-}" ]]; then
    echo "extract-for-tests: LEGAIA_DISC_BIN names no disc image" >&2
    exit 1
fi
cd "$(git rev-parse --show-toplevel)"
if [[ -e extracted && ! -L extracted ]]; then
    echo "extract-for-tests: this checkout has an extracted/ of its own; leaving it" >&2
    exit 1
fi

cargo build --quiet --profile release-test -p legaia-extract --bin legaia-extract
extractor="${CARGO_TARGET_DIR:-target}/release-test/legaia-extract"

digest() { sha256sum -- "$1" | cut -c1-16; }
key="disc-$(digest "${LEGAIA_DISC_BIN}")-extractor-$(digest "${extractor}")"
tree="${BASE}/${key}"
mkdir -p "${BASE}"

for old in "${BASE}"/disc-*; do
    if [[ -d "${old}" && "${old}" != "${tree}" ]]; then
        echo "extract-for-tests: deleting $(basename "${old}")"
        rm -rf -- "${old}"
    fi
done

if [[ -d "${tree}" ]]; then
    echo "extract-for-tests: ${key} is there"
else
    # Under another name until it is whole, so a run cut short leaves no tree to trust.
    began="${SECONDS}"
    if ! "${extractor}" "${LEGAIA_DISC_BIN}" --out "${tree}.part" >"${BASE}/extract.log" 2>&1; then
        echo "extract-for-tests: the extractor failed; its output is in ${BASE}/extract.log on this machine" >&2
        exit 1
    fi
    mv -- "${tree}.part" "${tree}"
    echo "extract-for-tests: made ${key} in $((SECONDS - began)) s"
fi
ln -sfn -- "${tree}" extracted

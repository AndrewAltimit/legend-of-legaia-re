#!/usr/bin/env bash
# Build ot-soft (see ot-soft.cpp) and quad-probe (quad-probe.cpp) against a
# local PCSX-Redux checkout.
#
#   scripts/pcsx-redux/ot-soft/build.sh [REDUX_CHECKOUT] [OUT]
#
# REDUX_CHECKOUT defaults to ~/Tools/pcsx-redux, OUT to target/ot-soft;
# quad-probe lands beside it. The
# checkout's software GPU is compiled in place; only its soft.h is copied to a
# temporary include root beside the stub, so soft.cc finds `core/gpu.h` there.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
redux=${1:-$HOME/Tools/pcsx-redux}
out=${2:-$here/../../../target/ot-soft}
soft=$redux/src/gpu/soft
[ -f "$soft/soft.cc" ] || { echo "no $soft/soft.cc" >&2; exit 1; }
inc=$(mktemp -d)
trap 'rm -rf "$inc"' EXIT
mkdir -p "$inc/gpu/soft" "$inc/core"
cp "$soft/soft.h" "$inc/gpu/soft/soft.h"
cp "$here/core_gpu_stub.h" "$inc/core/gpu.h"
mkdir -p "$(dirname "$out")"
g++ -std=c++20 -O2 -include cassert -I"$inc" -o "$out" "$here/ot-soft.cpp" "$soft/soft.cc"
g++ -std=c++20 -O2 -include cassert -I"$inc" -o "$(dirname "$out")/quad-probe" "$here/quad-probe.cpp" "$soft/soft.cc"
echo "built $out and $(dirname "$out")/quad-probe"

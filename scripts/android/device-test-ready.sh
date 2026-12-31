#!/usr/bin/env bash
#
# Whether this machine can build the test APK and boot the Cuttlefish device it is tested
# on. Exits 0 when it can; otherwise prints what is missing, on one line, and exits 1.
# Reads only: nothing is fetched and no container is started.
#
#     scripts/android/device-test-ready.sh
#
# The SDK is $ANDROID_HOME and the device build $LEGAIA_CF_CACHE, each at the default of
# the script that provisions it when the variable is unset.

set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SDK="${ANDROID_HOME:-$HOME/.cache/legaia-android/sdk}"
CACHE="${LEGAIA_CF_CACHE:-$HOME/.cache/legaia-android/cuttlefish}"
missing=()

for d in build-tools/36.0.0 platforms/android-36 ndk/29.0.14206865; do
    [[ -d "$SDK/$d" ]] || missing+=("no $d under ANDROID_HOME=$SDK (scripts/android/setup-android-sdk.sh)")
done
[[ -d "$(rustc --print target-libdir --target aarch64-linux-android 2>/dev/null)" ]] ||
    missing+=("no aarch64-linux-android Rust target")
command -v javac >/dev/null || missing+=("no JDK")
[[ "$(uname -m)" == aarch64 ]] || missing+=("the device needs an aarch64 host")
for d in /dev/kvm /dev/net/tun; do
    [[ -r "$d" && -w "$d" ]] || missing+=("no access to $d")
done
docker info >/dev/null 2>&1 || missing+=("Docker does not answer")
build="$(sed -n 's/^BUILD_ID=//p' "$HERE/cuttlefish/cuttlefish.sh")"
[[ -f "$CACHE/$build/tree/.unpacked" ]] ||
    missing+=("no device build $build under LEGAIA_CF_CACHE=$CACHE (scripts/android/cuttlefish/cuttlefish.sh fetch)")

if ((${#missing[@]})); then
    printf '%s' "${missing[0]}"
    ((${#missing[@]} == 1)) || printf '; %s' "${missing[@]:1}"
    echo
    exit 1
fi

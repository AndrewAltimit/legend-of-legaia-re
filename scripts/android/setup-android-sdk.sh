#!/usr/bin/env bash
#
# Provision the Android SDK pieces the APK build needs, without root, under
# $ANDROID_HOME (default ~/.cache/legaia-android/sdk), and print the
# ANDROID_HOME line to export.
#
#     scripts/android/setup-android-sdk.sh [--accept-licenses]
#
# Downloads from Google's SDK repository and checks each archive's SHA-1
# against the repository's own manifest: build-tools 36.0.0, platform
# android-36, NDK r29, and the aarch64-linux-android Rust target. Using them
# means accepting the Android SDK License
# (https://developer.android.com/studio/terms); the script stops unless
# --accept-licenses is given or LEGAIA_ACCEPT_ANDROID_SDK_LICENSE=1.
#
# On an aarch64 host (the self-hosted runner) Google ships x86_64 build tools
# only, so a private x86_64 glibc is unpacked beside them for qemu-x86_64
# (android-env.sh runs them through it); qemu-user-static must be installed.
# Idempotent.

set -euo pipefail
ANDROID_HOME="${ANDROID_HOME:-$HOME/.cache/legaia-android/sdk}"
REPO=https://dl.google.com/android/repository
log() { printf '[setup-android] %s\n' "$*" >&2; }

if [[ "${1:-}" != --accept-licenses && "${LEGAIA_ACCEPT_ANDROID_SDK_LICENSE:-}" != 1 ]]; then
    log "the SDK is under the Android SDK License: https://developer.android.com/studio/terms"
    log "re-run with --accept-licenses (or LEGAIA_ACCEPT_ANDROID_SDK_LICENSE=1) to accept it"
    exit 2
fi

mkdir -p "$ANDROID_HOME/.downloads"
DL="$ANDROID_HOME/.downloads"
[[ -s "$DL/repository2-3.xml" ]] || curl -fsSL -o "$DL/repository2-3.xml" "$REPO/repository2-3.xml"

# fetch <archive> <dest dir> <name inside the zip to rename to dest>
fetch() {
    local zip="$1" dest="$2" inner="$3"
    [[ -d "$ANDROID_HOME/$dest" ]] && return 0
    local sum
    sum="$(python3 -I - "$DL/repository2-3.xml" "$zip" <<'PY'
import re, sys
xml, name = sys.argv[1:]
s = open(xml).read()
m = re.search(r"<checksum[^>]*>([0-9a-f]{40})</checksum>\s*<url>" + re.escape(name) + "</url>", s)
print(m.group(1) if m else "")
PY
)"
    [[ -n "$sum" ]] || { log "no checksum for $zip in Google's manifest"; exit 1; }
    log "fetching $zip"
    curl -fsSL -o "$DL/$zip" "$REPO/$zip"
    echo "$sum  $DL/$zip" | sha1sum -c --quiet - || { log "$zip: checksum mismatch"; exit 1; }
    local tmp="$DL/unpack"
    rm -rf "$tmp" && mkdir -p "$tmp"
    unzip -q "$DL/$zip" -d "$tmp"
    mkdir -p "$(dirname "$ANDROID_HOME/$dest")"
    mv "$tmp/$inner" "$ANDROID_HOME/$dest"
    rm -rf "$tmp" "$DL/$zip"
}

fetch build-tools_r36_linux.zip build-tools/36.0.0 android-16
fetch platform-36_r02.zip platforms/android-36 android-36
fetch android-ndk-r29-linux.zip ndk/29.0.14206865 android-ndk-r29

if [[ "$(uname -m)" != x86_64 && ! -e "$ANDROID_HOME/x86_64-glibc/usr/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2" ]]; then
    command -v qemu-x86_64-static >/dev/null || { log "install qemu-user-static: the build tools are x86_64"; exit 1; }
    log "unpacking an x86_64 glibc for the build tools"
    idx="$DL/Packages"
    : >"$idx"
    for s in noble-updates noble; do
        curl -fsSL "http://archive.ubuntu.com/ubuntu/dists/$s/main/binary-amd64/Packages.gz" | gunzip -c >>"$idx"
    done
    for pkg in libc6 libgcc-s1; do
        fn="$(awk -v p="$pkg" '/^Package: /{c=$2} /^Filename: /{if(c==p){print $2; exit}}' "$idx")"
        curl -fsSL -o "$DL/$pkg.deb" "http://archive.ubuntu.com/ubuntu/$fn"
        dpkg -x "$DL/$pkg.deb" "$ANDROID_HOME/x86_64-glibc"
        rm -f "$DL/$pkg.deb"
    done
    rm -f "$idx"
fi

rustup target list --installed | grep -qx aarch64-linux-android || rustup target add aarch64-linux-android
log "ready"
echo "export ANDROID_HOME=$ANDROID_HOME"

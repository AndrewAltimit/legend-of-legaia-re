#!/usr/bin/env bash
#
# Boot and tear down the arm64 Cuttlefish device the Android end-to-end tests
# run on (scripts/android/e2e.py), in a Docker container, without root.
#
#     scripts/android/cuttlefish/cuttlefish.sh fetch
#     scripts/android/cuttlefish/cuttlefish.sh up   <name> <workdir>
#     scripts/android/cuttlefish/cuttlefish.sh down <name> <workdir>
#
#   fetch   download the pinned device build (images + host tools) from
#           ci.android.com into the cache, check both archives' SHA-256 and
#           unpack them once. `up` runs it itself.
#   up      build the container image if it is missing, start container
#           <name> on a copy of the unpacked build under <workdir>, boot the
#           device and wait for it. Writes <workdir>/env: the ADB serial
#           (LEGAIA_CF_SERIAL), a private ADB server port and a PATH entry
#           holding the container's own adb, for e2e.py to source. A boot
#           that fails is tried once more from scratch; each failed attempt
#           leaves its launcher and device logs in <workdir>-logs/attempt-<n>.
#   down    remove the container and <workdir>, not the saved logs. Safe to
#           run twice, and on a failed `up`.
#
# Needs Docker, /dev/kvm and /dev/net/tun on an aarch64 Linux host. The cache
# is $LEGAIA_CF_CACHE (default ~/.cache/legaia-android/cuttlefish; CI points
# it at the runner's tool cache): about 2.1 GB of archives and 3 GB unpacked.
# Fetching means accepting the terms the device build carries (the AOSP
# licences and Google's Cuttlefish terms); nothing fetched is redistributed.

set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
log() { printf '[cuttlefish] %s\n' "$*" >&2; }

# The device build: aosp_cf_arm64_only_phone (64-bit only, so it runs on a
# host CPU without AArch32), Android 17. Bump all four together.
BUILD_ID=17087704
TARGET=aosp_cf_arm64_only_phone-userdebug
IMG_ZIP=aosp_cf_arm64_only_phone-img-${BUILD_ID}.zip
IMG_SHA256=5daf3b68254f22061922f7ff1a693179a7991cd958d71377b9cba5a8e2634898
HOST_TGZ=cvd-host_package.tar.gz
HOST_SHA256=da1e2242ad6a62ab534e4bd4670e630345aefbfa5cfbae69bb634f7446dd8d82

# The launcher now and then gives up on a boot that the next one completes.
BOOT_ATTEMPTS=2

CACHE="${LEGAIA_CF_CACHE:-$HOME/.cache/legaia-android/cuttlefish}/$BUILD_ID"
TREE="$CACHE/tree"
# The image tag follows the Dockerfile and the init script, so a change to
# either builds a new image instead of reusing a stale one.
IMAGE="legaia-cuttlefish:$(cat "$HERE/Dockerfile" "$HERE/container-init.sh" | sha256sum | cut -c1-12)"

# ci.android.com serves each artifact through a page naming a signed,
# short-lived storage URL; the checksum, not the URL, is what is pinned.
artifact_url() {
    python3 -I - "$BUILD_ID" "$TARGET" "$1" <<'PY'
import json, re, sys, urllib.request
build, target, name = sys.argv[1:]
page = f"https://ci.android.com/builds/submitted/{build}/{target}/latest/view/{name}"
html = urllib.request.urlopen(page, timeout=60).read().decode()
m = re.search(r'"artifactUrl":"([^"]*)"', html)
if not m:
    sys.exit(f"no artifact URL for {name} on {page} (build gone? bump BUILD_ID)")
print(json.loads('"' + m.group(1) + '"'))
PY
}

fetch_one() {
    local name="$1" sum="$2"
    if [[ -f "$CACHE/$name" ]] && echo "$sum  $CACHE/$name" | sha256sum -c --quiet - 2>/dev/null; then
        return 0
    fi
    log "fetching $name (build $BUILD_ID)"
    local url
    url="$(artifact_url "$name")"
    curl -fsSL --retry 3 -o "$CACHE/$name.part" "$url"
    echo "$sum  $CACHE/$name.part" | sha256sum -c --quiet - || {
        rm -f "$CACHE/$name.part"
        log "$name: checksum mismatch"
        exit 1
    }
    mv "$CACHE/$name.part" "$CACHE/$name"
}

cmd_fetch() {
    mkdir -p "$CACHE"
    # One fetch at a time per cache: a second caller waits, then finds it done.
    exec 9>"$CACHE/.lock"
    flock 9
    [[ -f "$TREE/.unpacked" ]] && return 0
    fetch_one "$IMG_ZIP" "$IMG_SHA256"
    fetch_one "$HOST_TGZ" "$HOST_SHA256"
    log "unpacking into $TREE"
    rm -rf "$TREE" && mkdir -p "$TREE"
    unzip -q "$CACHE/$IMG_ZIP" -d "$TREE"
    tar -xzf "$CACHE/$HOST_TGZ" -C "$TREE"
    touch "$TREE/.unpacked"
}

cmd_image() {
    if docker image inspect "$IMAGE" >/dev/null 2>&1; then
        return 0
    fi
    log "building $IMAGE"
    docker build -q -t "$IMAGE" "$HERE" >/dev/null
}

free_port() {
    python3 -I -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])'
}

# Copy what a failed boot left behind, before its container and workdir go.
save_logs() {
    local name="$1" work="$2" out="$3" f
    mkdir -p "$out"
    cp "$work/launch.log" "$out/" 2>/dev/null || true
    docker logs "$name" >"$out/container.log" 2>&1 || true
    # Read inside the container: the instance directory can sit in its /tmp.
    docker exec "$name" find "$work/home" /tmp /var/tmp -xdev -type f \
        \( -name '*.log' -o -name logcat \) 2>/dev/null | sort -u |
        while IFS= read -r f; do
            docker exec "$name" cat "$f" </dev/null >"$out/$(tr / _ <<<"${f#"$work/"}")" 2>/dev/null || true
        done || true
    { uptime; free -m; df -h "$work"; } >"$out/host.txt" 2>&1 || true
    log "logs of the failed boot: $out"
}

cmd_up() {
    local name="${1:?name}" work="${2:?workdir}" n
    cmd_fetch
    cmd_image
    work="$(realpath -m "$work")"
    rm -rf "$work-logs"
    for n in $(seq "$BOOT_ATTEMPTS"); do
        # Its own process, so `set -e` still holds inside the condition.
        if "$HERE/cuttlefish.sh" up-once "$name" "$work"; then
            return 0
        fi
        log "boot attempt $n of $BOOT_ATTEMPTS failed"
        save_logs "$name" "$work" "$work-logs/attempt-$n"
        cmd_down "$name" "$work"
    done
    exit 1
}

# One boot attempt, over a fetched build and a built image.
cmd_up_once() {
    local name="${1:?name}" work="${2:?workdir}"
    rm -rf "$work"
    mkdir -p "$work/home" "$work/bin"
    # The launcher writes into both trees (locks beside the images, its own
    # tools linked into the host package, the vbmeta images rewritten in
    # place), so each run gets its own copy: hard links for the host package
    # and super.img, which it only replaces or reads, and real copies of every
    # other image, so nothing it writes reaches the cache.
    cp -al "$TREE" "$work/cf"
    local f
    for f in "$TREE"/*; do
        if [[ -f "$f" && "$(basename "$f")" != super.img ]]; then
            cp --remove-destination "$f" "$work/cf/"
        fi
    done
    local port adb_port
    port="$(free_port)"
    adb_port="$(free_port)"
    docker rm -f "$name" >/dev/null 2>&1 || true
    docker run -d --name "$name" --label legaia-cuttlefish=1 \
        --device /dev/kvm --device /dev/net/tun --cap-add NET_ADMIN \
        -e LEGAIA_CF_UID="$(id -u)" -p "127.0.0.1:$port:6520" \
        -v "$work:$work" "$IMAGE" sleep infinity >/dev/null
    log "container $name up; booting the device (adb on 127.0.0.1:$port)"
    # The init script is still making the user and its groups when `run`
    # returns; it marks the end.
    for _ in $(seq 60); do
        docker exec "$name" test -e /run/legaia-cf-ready 2>/dev/null && break
        sleep 1
    done
    docker exec "$name" test -e /run/legaia-cf-ready || {
        docker logs "$name" >&2 || true
        log "container $name did not finish its setup"
        exit 1
    }
    docker exec -u cf -e HOME="$work/home" -w "$work/cf" "$name" \
        cvd --verbosity=INFO create --host_path="$work/cf" --product_path="$work/cf" \
        --vhost_user_vsock=true --daemon --report_anonymous_usage_stats=n \
        --enable_sandbox=false --gpu_mode=guest_swiftshader --cpus=6 --memory_mb=6144 \
        --display0=width=1920,height=1080,dpi=320,refresh_rate_hz=60 \
        --enable_wifi=false --enable_host_bluetooth=false --start_webrtc=false \
        >"$work/launch.log" 2>&1 || {
        tail -n 40 "$work/launch.log" >&2
        log "the device did not boot"
        exit 1
    }
    # The container's own adb (aarch64, built for this Ubuntu), on a private
    # server port so no other adb server on the machine is touched.
    docker cp "$name:/usr/lib/cuttlefish-common/bin/adb" "$work/bin/adb" >/dev/null
    local serial="127.0.0.1:$port"
    export ANDROID_ADB_SERVER_PORT="$adb_port"
    "$work/bin/adb" connect "$serial" >/dev/null
    for _ in $(seq 120); do
        [[ "$("$work/bin/adb" -s "$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]] && break
        sleep 2
        "$work/bin/adb" connect "$serial" >/dev/null 2>&1 || true
    done
    [[ "$("$work/bin/adb" -s "$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]] || {
        log "adb never saw boot_completed on $serial"
        exit 1
    }
    cat >"$work/env" <<EOF
export LEGAIA_CF_SERIAL=$serial
export ANDROID_ADB_SERVER_PORT=$adb_port
export PATH=$work/bin:\$PATH
EOF
    log "device ready: $serial, Android $("$work/bin/adb" -s "$serial" shell getprop ro.build.version.release | tr -d '\r')"
}

cmd_down() {
    local name="${1:?name}" work="${2:?workdir}"
    if [[ -f "$work/env" ]]; then
        # shellcheck disable=SC1091
        (source "$work/env" && adb kill-server >/dev/null 2>&1) || true
    fi
    docker rm -f "$name" >/dev/null 2>&1 || true
    if [[ -d "$work" ]]; then
        # Files the launcher made inside the container are the caller's uid;
        # anything else goes through a throwaway container.
        rm -rf "$work" 2>/dev/null || docker run --rm --entrypoint rm -v "$(dirname "$work"):/w" "$IMAGE" \
            -rf "/w/$(basename "$work")" >/dev/null 2>&1 || true
    fi
    log "container $name and $work removed"
}

case "${1:-}" in
    fetch) cmd_fetch ;;
    up) shift; cmd_up "$@" ;;
    up-once) shift; cmd_up_once "$@" ;;
    down) shift; cmd_down "$@" ;;
    *) echo "usage: $0 fetch | up <name> <workdir> | down <name> <workdir>" >&2; exit 2 ;;
esac

#!/usr/bin/env bash
#
# Build the Android APK: the engine as liblegaia_android.so, the activity in
# crates/android/java, the manifest and the icon, aligned and signed.
#
#     scripts/android/build-apk.sh [--test] [--profile P] <version> <release|throwaway> <out.apk>
#
#   version     the release version (1.52.0), or anything else for a
#               development build (version code 1)
#   release     sign with the key in the environment (android-sign-apk.sh)
#   throwaway   sign with a key made for this build
#   --test      package id with a `.test` suffix and "(test)" in the name, so
#               a test build installs beside a release build; debuggable, and
#               with the test control server (docs/tooling/android.md)
#   --profile   the cargo profile (default release)
#
# Needs: ANDROID_HOME with build-tools;36.0.0, platforms;android-36 and
# ndk;29.0.14206865 (scripts/android/setup-android-sdk.sh provisions them),
# the aarch64-linux-android rust target, clang + lld, a JDK, python3.
# The APK carries no game data.

set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
# shellcheck source=scripts/android/android-env.sh
source "$HERE/android-env.sh"

TEST=0 PROFILE=release
while [[ "${1:-}" == --* ]]; do
    case "$1" in
        --test) TEST=1 ;;
        --profile) PROFILE="$2"; shift ;;
        *) echo "unknown option $1" >&2; exit 2 ;;
    esac
    shift
done
VERSION="${1:?version}" SIGN="${2:?release|throwaway}" OUT="${3:?out.apk}"
OUT="$(realpath -m "$OUT")"

PACKAGE=org.legaiaengine.app LABEL="Legend of Legaia"
if [[ $TEST == 1 ]]; then PACKAGE+=.test; LABEL+=" (test)"; fi
if [[ "$VERSION" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)$ ]]; then
    CODE=$(( BASH_REMATCH[1] * 1000000 + BASH_REMATCH[2] * 1000 + BASH_REMATCH[3] ))
else
    CODE=1
fi

WORK="$ROOT/target/android-apk"
rm -rf "$WORK"
mkdir -p "$WORK"/{classes,res,lib/arm64-v8a}
log() { printf '[build-apk] %s\n' "$*"; }

FEATURES=()
[[ $TEST == 1 ]] && FEATURES=(--features test-control)
log "native library ($PROFILE${FEATURES[1]:+, ${FEATURES[1]}})"
(cd "$ROOT" && LEGAIA_RELEASE_VERSION="$VERSION" cargo build -p legaia-android --lib \
    --target aarch64-linux-android --profile "$PROFILE" "${FEATURES[@]}")
DIR="$PROFILE"
[[ "$PROFILE" == dev ]] && DIR=debug
cp "${CARGO_TARGET_DIR:-$ROOT/target}/aarch64-linux-android/$DIR/liblegaia_android.so" "$WORK/lib/arm64-v8a/"
"$LLVM_STRIP" --strip-debug "$WORK/lib/arm64-v8a/liblegaia_android.so"

log "activity"
javac --release 11 -Xlint:-options -classpath "$ANDROID_JAR" -d "$WORK/classes" \
    $(find "$ROOT/crates/android/java" -name '*.java')
java -cp "$BUILD_TOOLS/lib/d8.jar" com.android.tools.r8.D8 --release --min-api 29 \
    --lib "$ANDROID_JAR" --output "$WORK" $(find "$WORK/classes" -name '*.class')

log "resources and manifest ($PACKAGE $VERSION, code $CODE)"
sed -e "s/@PACKAGE@/$PACKAGE/" -e "s/@LABEL@/$LABEL/" -e "s/@VERSION_CODE@/$CODE/" \
    -e "s/@VERSION_NAME@/$VERSION/" "$ROOT/crates/android/AndroidManifest.xml" >"$WORK/AndroidManifest.xml"
aapt2 compile --dir "$ROOT/crates/android/res" -o "$WORK/res.zip"
# A test build is debuggable, so its files can be read with `run-as`.
DEBUG=()
[[ $TEST == 1 ]] && DEBUG=(--debug-mode)
aapt2 link -o "$WORK/base.apk" -I "$ANDROID_JAR" --manifest "$WORK/AndroidManifest.xml" \
    "${DEBUG[@]}" "$WORK/res.zip"

log "package"
# The dex compressed, the library stored so the system maps it in place
# (extractNativeLibs="false"); zipalign then puts it on a 16 KiB page.
# Our licence and the notices of every crate the library links, as in the
# desktop archives (docs/tooling/releases.md#third-party-notices).
mkdir -p "$WORK/assets"
cp LICENSE "$WORK/assets/LICENSE"
cp LICENSE-MIT "$WORK/assets/LICENSE-MIT"
python3 scripts/ci/third-party-licenses.py --target aarch64-linux-android --root legaia-android \
    --out "$WORK/assets/THIRD-PARTY-LICENSES.txt"

python3 -I - "$WORK/base.apk" "$WORK" <<'PY'
import sys, zipfile
apk, work = sys.argv[1:]
with zipfile.ZipFile(apk, "a") as z:
    z.write(f"{work}/classes.dex", "classes.dex", zipfile.ZIP_DEFLATED)
    for name in ("LICENSE", "LICENSE-MIT", "THIRD-PARTY-LICENSES.txt"):
        z.write(f"{work}/assets/{name}", f"assets/{name}", zipfile.ZIP_DEFLATED)
    z.write(f"{work}/lib/arm64-v8a/liblegaia_android.so", "lib/arm64-v8a/liblegaia_android.so", zipfile.ZIP_STORED)
PY
zipalign -f -P 16 4 "$WORK/base.apk" "$WORK/aligned.apk"

log "sign ($SIGN)"
mkdir -p "$(dirname "$OUT")"
"$ROOT/scripts/ci/android-sign-apk.sh" "$SIGN" "$WORK/aligned.apk" "$OUT"
log "$OUT ($(du -h "$OUT" | cut -f1))"

#!/usr/bin/env bash
#
# Sign an aligned APK and prove who signed it.
#
#     scripts/ci/android-sign-apk.sh <release|throwaway> <in.apk> <out.apk>
#
#   release     the key from the environment variables named in
#               android-signing-names.sh; fails when either is missing. The
#               signer must be that keystore's certificate and, when
#               scripts/ci/android-signing-cert.sha256 is committed, that one.
#   throwaway   a key made for this run and deleted. Such an APK installs, but
#               never updates one signed with another key. With
#               LEGAIA_ANDROID_DEV_KEY_DIR set, the key is made there once and
#               reused, so test builds update each other.
#
# Needs keytool and $ANDROID_HOME/build-tools (apksigner.jar is plain Java).

set -euo pipefail
set +x
umask 077
MODE="${1:?usage: $0 <release|throwaway> <in.apk> <out.apk>}"
IN="${2:?}" OUT="${3:?}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/ci/android-signing-names.sh
source "$HERE/android-signing-names.sh"
PIN="${LEGAIA_ANDROID_CERT_PIN:-$HERE/../../$ANDROID_CERT_PIN}"
die() { printf '[android-sign] ERROR: %s\n' "$*" >&2; exit 1; }

: "${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}"
JAR="$(find "$ANDROID_HOME/build-tools" -path '*/lib/apksigner.jar' | sort -V | tail -n 1)"
[[ -n "$JAR" ]] || die "no apksigner.jar under $ANDROID_HOME/build-tools"

TMP="$(mktemp -d)"
trap 'rm -rf -- "$TMP"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

case "$MODE" in
    release)
        for name in "$ANDROID_KEYSTORE_SECRET" "$ANDROID_PASSWORD_SECRET"; do
            [[ -n "${!name:-}" ]] || die "$name is not set. A published APK needs the release key: the repository owner runs scripts/ci/setup-android-signing.sh once (docs/tooling/releases.md#the-android-signing-key)."
        done
        # printf is a shell builtin: no value reaches a command line.
        printf '%s' "${!ANDROID_KEYSTORE_SECRET}" | base64 -d >"$TMP/key.p12" 2>/dev/null ||
            die "$ANDROID_KEYSTORE_SECRET is not base64"
        printf '%s' "${!ANDROID_PASSWORD_SECRET}" >"$TMP/pass"
        ;;
    throwaway)
        KEEP="${LEGAIA_ANDROID_DEV_KEY_DIR:-}"
        if [[ -n "$KEEP" && -f "$KEEP/key.p12" && -f "$KEEP/pass" ]]; then
            cp "$KEEP/key.p12" "$KEEP/pass" "$TMP/"
        else
            head -c 48 /dev/urandom | base64 -w0 | tr '+/' '-_' >"$TMP/pass"
            LC_ALL=C keytool -genkeypair -keystore "$TMP/key.p12" -storetype PKCS12 \
                -storepass:file "$TMP/pass" -alias "$ANDROID_KEY_ALIAS" -keyalg RSA -keysize 2048 \
                -validity 3650 -dname "CN=Legaia Engine test key" >/dev/null 2>&1
            if [[ -n "$KEEP" ]]; then
                mkdir -p "$KEEP"
                chmod 700 "$KEEP"
                cp "$TMP/key.p12" "$TMP/pass" "$KEEP/"
            fi
        fi
        ;;
    *) die "unknown mode: $MODE" ;;
esac
unset "$ANDROID_KEYSTORE_SECRET" "$ANDROID_PASSWORD_SECRET"

want="$(LC_ALL=C keytool -list -v -keystore "$TMP/key.p12" -storetype PKCS12 \
    -storepass:file "$TMP/pass" -alias "$ANDROID_KEY_ALIAS" 2>/dev/null |
    awk '/SHA256:/ {gsub(":", "", $2); print tolower($2)}' | sed -n 1p)"
[[ "$want" =~ ^[0-9a-f]{64}$ ]] || die "the keystore does not open with its password, or has no '$ANDROID_KEY_ALIAS' key"
if [[ "$MODE" == release && -f "$PIN" ]]; then
    [[ "$(tr -d '[:space:]' <"$PIN")" == "$want" ]] ||
        die "the signing secret is not the key $ANDROID_CERT_PIN names; installed copies could not update to this APK"
fi

java -jar "$JAR" sign --ks "$TMP/key.p12" --ks-type PKCS12 --ks-key-alias "$ANDROID_KEY_ALIAS" \
    --ks-pass "file:$TMP/pass" --v4-signing-enabled false --out "$OUT" "$IN"

# Ask the finished file, not the signer, who signed it.
certs="$(java -jar "$JAR" verify --print-certs "$OUT")" || die "apksigner rejects $OUT"
got="$(sed -n 's/^.*certificate SHA-256 digest: //p' <<<"$certs" | sort -u)"
[[ "$got" == "$want" ]] || die "signer of $OUT is '$got', expected $want"
chmod 644 "$OUT"
printf '[android-sign] %s: %s key, certificate SHA-256 %s\n' "$(basename "$OUT")" "$MODE" "$got"

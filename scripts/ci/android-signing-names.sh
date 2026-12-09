# shellcheck shell=bash
# The one definition of the Android signing names. Sourced by
# setup-android-signing.sh (which sets the repository secrets) and
# android-sign-apk.sh (which reads them from the environment).
# check-android-signing.py compares .github/workflows/release.yml with it,
# because a workflow has to spell `secrets.NAME` out.

# Repository secrets, and the environment variables the release job maps them to.
# shellcheck disable=SC2034  # read by the scripts that source this file
ANDROID_KEYSTORE_SECRET="LEGAIA_ANDROID_KEYSTORE_BASE64"
# shellcheck disable=SC2034
ANDROID_PASSWORD_SECRET="LEGAIA_ANDROID_KEYSTORE_PASSWORD"

# The key's name inside the keystore.
# shellcheck disable=SC2034
ANDROID_KEY_ALIAS="legaia-release"

# The public SHA-256 fingerprint of the release certificate, relative to the
# repository root. When the file exists a release APK must carry that signer.
# shellcheck disable=SC2034
ANDROID_CERT_PIN="scripts/ci/android-signing-cert.sha256"

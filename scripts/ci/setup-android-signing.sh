#!/usr/bin/env bash
#
# Create the Android release signing key and store it as repository secrets.
# Run once, by the repository owner:
#
#     scripts/ci/setup-android-signing.sh
#
# It generates a random password and a 50-year key, keeps a private backup
# outside the repository, and sets the secrets release.yml signs the APK with.
# It shows the repository and what it will do, and asks once before it writes.
#
#   --dry-run          do everything except write: no secret, no kept key
#   --repo OWNER/NAME  target repository (default: the `origin` remote)
#   --backup-dir DIR   where the key is kept
#                      (default: $LEGAIA_ANDROID_SIGNING_DIR, else
#                      ${XDG_CONFIG_HOME:-~/.config}/legaia-android-signing)
#   --reupload         set the secrets again from the existing backup
#   --replace-key      make a NEW key. Nobody who installed an earlier APK can
#                      update in place after this; they must uninstall first
#                      and lose the saves stored inside the app.
#
# Without those last two flags nothing that exists is overwritten. A run that
# stopped between the backup and the last secret is finished by running it
# again. The password is never an argument, never printed, and never leaves
# the backup folder except encrypted to GitHub by `gh`.
# docs/tooling/releases.md#the-android-signing-key

set -euo pipefail
set +x
umask 077

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
# shellcheck source=scripts/ci/android-signing-names.sh
source "$HERE/android-signing-names.sh"

# Public in every APK: a project name, nothing personal.
DNAME="CN=Legaia Engine"
VALIDITY_DAYS=18263 # 50 years
SECRETS=("$ANDROID_KEYSTORE_SECRET" "$ANDROID_PASSWORD_SECRET")
PIN="${LEGAIA_ANDROID_CERT_PIN:-$ROOT/$ANDROID_CERT_PIN}"

say() { printf '%s\n' "$*"; }
die() {
    printf 'ERROR: %s\n' "$1" >&2
    shift
    if [[ $# -gt 0 ]]; then printf '       %s\n' "$@" >&2; fi
    exit 1
}

DRY=0 REUPLOAD=0 REPLACE=0 REPO=""
BACKUP="${LEGAIA_ANDROID_SIGNING_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/legaia-android-signing}"
while [[ $# -gt 0 ]]; do
    case "$1" in
        --dry-run) DRY=1 ;;
        --reupload) REUPLOAD=1 ;;
        --replace-key) REPLACE=1 ;;
        --repo) REPO="${2:?--repo needs OWNER/NAME}"; shift ;;
        --backup-dir) BACKUP="${2:?--backup-dir needs a folder}"; shift ;;
        -h | --help) sed -n '3,30s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"; exit 0 ;;
        *) die "unknown argument: $1" "see --help" ;;
    esac
    shift
done
[[ $REUPLOAD == 1 && $REPLACE == 1 ]] && die "--reupload and --replace-key contradict each other"

# --- Checks: nothing is created before all of these pass ---------------------
command -v keytool >/dev/null || die "keytool not found" "install a JDK, e.g. apt install default-jdk-headless"
command -v gh >/dev/null || die "gh not found" "install the GitHub CLI: https://cli.github.com"
if [[ -z "$REPO" ]]; then
    url="$(git -C "$ROOT" remote get-url origin 2>/dev/null)" || die "no 'origin' remote; pass --repo OWNER/NAME"
    REPO="$(sed -E 's#^.*github\.com[:/]##; s#\.git/?$##' <<<"$url")"
fi
[[ "$REPO" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] || die "not a GitHub repository name: $REPO" "pass --repo OWNER/NAME"

case "$(realpath -m "$BACKUP")/" in
    "$ROOT"/*) die "the backup folder is inside the repository: $BACKUP" "choose one outside it with --backup-dir" ;;
esac
BACKUP="$(realpath -m "$BACKUP")"

gh auth status >/dev/null 2>&1 </dev/null || die "gh is not logged in" "run: gh auth login"
[[ "$(gh api "repos/$REPO" --jq .permissions.admin 2>/dev/null </dev/null)" == true ]] ||
    die "this gh login cannot administer $REPO" "setting secrets needs admin rights; check 'gh auth status'"
existing="$(gh secret list --repo "$REPO" 2>/dev/null </dev/null)" ||
    die "this gh login cannot read the secret names of $REPO" "a token needs the repo scope, or 'Secrets: read and write'"
# A `gh` wrapper may refuse standard input. Prove the route with a dummy value:
# --no-store encrypts it and prints the result without storing anything.
printf 'probe' | gh secret set "$ANDROID_PASSWORD_SECRET" --repo "$REPO" --no-store >/dev/null 2>&1 ||
    die "'gh secret set' does not accept a value on standard input here" \
        "if gh is a wrapper, run this with the real gh first on PATH"

present=()
for name in "${SECRETS[@]}"; do
    if awk '{print $1}' <<<"$existing" | grep -x -- "$name" >/dev/null; then present+=("$name"); fi
done

KEY="$BACKUP/legaia-release.p12"
PASS="$BACKUP/password.txt"
# Which repository a run from this backup began to fill, until it finishes.
PENDING="$BACKUP/upload-in-progress"

have_backup=0
if [[ -f "$KEY" && -f "$PASS" ]]; then
    have_backup=1
elif [[ -e "$KEY" || -e "$PASS" ]]; then
    die "the backup in $BACKUP is incomplete" "it needs both $(basename "$KEY") and $(basename "$PASS"); restore the missing file"
fi

# The public fingerprint, as 64 lowercase hex digits. Also proves that the
# password opens the keystore.
fingerprint() { # keystore password-file
    LC_ALL=C keytool -list -v -keystore "$1" -storetype PKCS12 -storepass:file "$2" \
        -alias "$ANDROID_KEY_ALIAS" 2>/dev/null </dev/null |
        awk '/SHA256:/ {gsub(":", "", $2); print tolower($2)}' | sed -n 1p
}
pretty() { sed -E 's/(..)/\1:/g; s/:$//' <<<"${1^^}"; }

# --- Decide ------------------------------------------------------------------
if [[ $REPLACE == 1 ]]; then
    mode=replace
elif [[ $have_backup == 1 ]]; then
    if [[ $REUPLOAD == 1 || ${#present[@]} == 0 ]]; then
        mode=upload
    elif [[ -f "$PENDING" && "$(<"$PENDING")" == "$REPO" ]]; then
        mode=upload
    else
        die "$REPO already has: ${present[*]}" \
            "and a key is backed up in $BACKUP. Nothing was changed." \
            "To set the secrets again from that backup: --reupload"
    fi
elif [[ $REUPLOAD == 1 ]]; then
    die "there is no backup in $BACKUP to upload"
elif [[ ${#present[@]} -gt 0 ]]; then
    die "$REPO already has: ${present[*]}" \
        "but there is no backup in $BACKUP. Nothing was changed." \
        "If the key is backed up elsewhere, pass that folder with --backup-dir." \
        "--replace-key makes a new key; read its warning in --help first."
else
    mode=new
fi

if [[ $mode == upload ]]; then
    sha="$(fingerprint "$KEY" "$PASS")"
    [[ "$sha" =~ ^[0-9a-f]{64}$ ]] || die "the backup in $BACKUP does not open with its password"
fi
if [[ $mode != replace && -f "$PIN" ]]; then
    pinned="$(tr -d '[:space:]' <"$PIN")"
    [[ $mode == upload && "$pinned" == "$sha" ]] ||
        die "$PIN already names a release key, and it is not this one" \
            "find the backup of that key; --replace-key gives it up"
fi

say "Android release signing"
say "  repository : $REPO"
say "  backup     : $BACKUP"
case "$mode" in
    new) say "  will       : create a new signing key, back it up, and set 2 secrets" ;;
    upload)
        say "  will       : set 2 secrets from the key already backed up there"
        say "  key SHA-256: $(pretty "$sha")"
        ;;
    replace)
        say "  will       : create a NEW signing key and REPLACE the secrets"
        say ""
        say "  WARNING: Android only updates an app signed with the same key. Everyone"
        say "  who installed an earlier APK must uninstall it before installing the next"
        say "  one, which deletes the saves and settings stored inside the app."
        ;;
esac
for name in "${SECRETS[@]}"; do say "  secret     : $name"; done
if [[ $DRY == 1 ]]; then
    say "  dry run    : no secret is written and no new key is kept"
else
    say ""
    want=yes
    if [[ $mode == replace ]]; then want="replace"; fi
    printf "Type '%s' to continue: " "$want"
    read -r answer || answer=""
    say ""
    [[ "$answer" == "$want" ]] || die "stopped; nothing was changed"
fi

# --- Make the key ------------------------------------------------------------
TMP=""
trap 'if [[ -n "$TMP" ]]; then rm -rf -- "$TMP"; fi' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

if [[ $mode != upload ]]; then
    if [[ $DRY == 1 ]]; then
        TMP="$(mktemp -d)"
    else
        # Same file system as the backup, so the finished pair moves in whole.
        mkdir -p "$BACKUP"
        chmod 700 "$BACKUP"
        TMP="$(mktemp -d "$BACKUP/.new.XXXXXX")"
    fi
    # 48 random bytes, 64 characters, straight into the file.
    head -c 48 /dev/urandom | base64 -w0 | tr '+/' '-_' >"$TMP/password.txt"
    [[ "$(wc -c <"$TMP/password.txt")" == 64 ]] || die "could not generate a password"
    LC_ALL=C keytool -genkeypair -keystore "$TMP/legaia-release.p12" -storetype PKCS12 \
        -storepass:file "$TMP/password.txt" -alias "$ANDROID_KEY_ALIAS" \
        -keyalg RSA -keysize 4096 -sigalg SHA256withRSA \
        -validity "$VALIDITY_DAYS" -dname "$DNAME" >/dev/null 2>&1 </dev/null ||
        die "keytool could not create the key"
    sha="$(fingerprint "$TMP/legaia-release.p12" "$TMP/password.txt")"
    [[ "$sha" =~ ^[0-9a-f]{64}$ ]] || die "the new key does not open with its password"
    if [[ $DRY == 1 ]]; then
        KEY="$TMP/legaia-release.p12" PASS="$TMP/password.txt"
    else
        if [[ $have_backup == 1 ]]; then
            old="$BACKUP/replaced-$(date +%Y%m%d-%H%M%S)"
            mkdir "$old"
            mv -- "$KEY" "$PASS" "$old/"
            say "The old key is kept in $old"
        fi
        mv -- "$TMP/password.txt" "$PASS"
        mv -- "$TMP/legaia-release.p12" "$KEY"
        chmod 600 "$KEY" "$PASS"
        say "Key created and backed up."
    fi
fi

# --- Set the secrets ---------------------------------------------------------
keystore_value() { base64 <"$KEY" | tr -d '\n'; }
if [[ $DRY == 1 ]]; then
    keystore_value | gh secret set "$ANDROID_KEYSTORE_SECRET" --repo "$REPO" --no-store >/dev/null
    gh secret set "$ANDROID_PASSWORD_SECRET" --repo "$REPO" --no-store <"$PASS" >/dev/null
    say ""
    say "Dry run finished: the key was made and encrypted for $REPO, and nothing was stored."
    if [[ $mode == upload ]]; then
        say "Certificate SHA-256: $(pretty "$sha")"
    else
        say "Certificate SHA-256 of the discarded test key: $(pretty "$sha")"
    fi
    exit 0
fi

printf '%s\n' "$REPO" >"$PENDING"
retry="The key is safe in $BACKUP. Run this script again to finish."
keystore_value | gh secret set "$ANDROID_KEYSTORE_SECRET" --repo "$REPO" >/dev/null ||
    die "could not set $ANDROID_KEYSTORE_SECRET" "$retry"
say "Set $ANDROID_KEYSTORE_SECRET"
gh secret set "$ANDROID_PASSWORD_SECRET" --repo "$REPO" <"$PASS" >/dev/null ||
    die "could not set $ANDROID_PASSWORD_SECRET" "$retry"
say "Set $ANDROID_PASSWORD_SECRET"
rm -f -- "$PENDING"
(umask 022 && printf '%s\n' "$sha" >"$PIN")

say ""
say "Done. Release APKs for $REPO are signed with this key."
say "Certificate SHA-256 (public): $(pretty "$sha")"
say ""
say "Two things left for you:"
say "  1. Copy this folder somewhere safe, such as a password manager or an"
say "     offline drive:"
say "         $BACKUP"
say "     GitHub cannot give a secret back. If this key is lost, people who"
say "     installed the app can never update it in place."
say "  2. Commit the public fingerprint, so a release signed with any other key"
say "     fails:"
say "         $PIN"

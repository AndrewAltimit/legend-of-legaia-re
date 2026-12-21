# legaia-updater

One-click updates for the programs a player opens: the game's launcher
(`legaia-engine` with no subcommand, and the Android app's) and Legaia
Explorer. Each looks
for a newer release on GitHub when it starts and, when there is one, shows an
*Update* button; one click installs it and starts the program again.

An update is the release folder's files replaced by the new archive's:
`install` downloads this platform's archive, checks it against the release's
`SHA256SUMS`, unpacks it inside the folder (`.legaia-update`) and moves each file over its old
copy, renaming the old one aside first (`.update-old`), since a running
program cannot be overwritten on Windows; the next start removes those
(`cleanup`). Settings, saves and logs live in the per-user folders, or in
`portable-data` in a portable install (which `cleanup` never enters), so
none of the player's files are touched, and a file the player added to the
release folder stays.

Nothing installs without the click: `Checker` only finds out whether there is
something to offer, and `Checker::is_latest` whether the check reached the
release list and found nothing newer (the launcher's *up to date*; a failed
check stays silent). Only a release build updates (`legaia_release_version::RELEASE`),
and only from an unpacked release folder; `LEGAIA_NO_UPDATE_CHECK=1` turns
the check off and `LEGAIA_UPDATE_AS_VERSION=<x.y.z>` checks as if the build
were that release (how a local build tries the button out).

The network and the unpacking go through the system's `curl` and `tar`
(Windows' own in `System32` since Windows 10 1803, whose `tar` reads the
`.zip`), so the programs link no TLS stack. Only assets served from this
repository's own release downloads are accepted, and an archive that does
not match `SHA256SUMS` is not installed.

The Android app updates through the same `Checker`, started with
`Checker::start_on` and a `Host` the activity implements: the host fetches
and downloads (Android has no `curl`), the release's APK
(`legend-of-legaia-<version>-android-arm64.apk`, the `android-arm64` target)
is checked against `SHA256SUMS` here, and the host hands it to the system's
package installer, which asks the player. Only the release package of a
release build looks (`host_enabled`). `LEGAIA_DIAG_UPDATE_SERVER=<base>`
points the check at a server with GitHub's URL shapes instead of GitHub (the
Android update test's fake release).

## Scope

This crate covers the release-facing half of updating: the version comparison, which asset a
platform takes, the checksum check, the in-place install and the background
state a program polls. Each program draws its own buttons
(`engine-shell`'s launcher, `explorer`'s top bar).

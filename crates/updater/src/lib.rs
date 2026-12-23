//! One-click updates for the desktop programs: the game's launcher and
//! Legaia Explorer look for a newer release on GitHub when they start and,
//! when there is one, offer a button that installs it and restarts.
//!
//! The release archive (`docs/tooling/releases.md`) is a folder the player
//! unpacked and runs in place, so an update is that folder's files replaced
//! by the new archive's: [`install`] downloads this platform's archive,
//! checks it against the release's `SHA256SUMS`, unpacks it beside the
//! folder and moves each file over its old copy. Settings, saves and logs
//! live in the per-user folders, never in the archive's, so nothing of the
//! player's is touched; a file the player added there (a pack dropped in
//! `packs/`) stays.
//!
//! Nothing is installed without the player's click: [`Checker`] only finds
//! out whether there is something to offer. Only a release build updates
//! ([`legaia_release_version::RELEASE`]; a `cargo build` has no release to
//! compare and no archive folder to replace), and `LEGAIA_NO_UPDATE_CHECK`
//! turns the check off.
//!
//! The network and the unpacking go through the system's `curl` and `tar`,
//! which every platform the release ships for carries (Windows since 10
//! 1803, whose `tar` reads the `.zip` too), so the programs link no TLS
//! stack of their own. The archive's integrity is the release's
//! `SHA256SUMS`, fetched from the same release over HTTPS; every URL the
//! updater fetches must be this repository's release download.
//!
//! The Android app has neither `curl` nor `tar` nor a folder to replace: it
//! is one APK, updated by installing the next release's APK over it. It
//! hands the network and the install to its activity through a [`Host`]
//! ([`Checker::start_on`]): the same check offers the release's APK, which
//! is downloaded into the app's cache, checked against `SHA256SUMS` here,
//! and given to Android's package installer, which asks the player to
//! confirm. Only the release package ([`ANDROID_PACKAGE`]) of a release build
//! looks ([`host_enabled`]).

use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

/// The repository the releases come from.
pub const REPOSITORY: &str = "AndrewAltimit/legend-of-legaia-re";

/// Set to anything but empty or `0` to never look for an update.
pub const NO_CHECK_ENV: &str = "LEGAIA_NO_UPDATE_CHECK";

/// Set to a version to look for updates as if this build were that release:
/// how a local build tries the button out. A release build takes it too.
pub const AS_VERSION_ENV: &str = "LEGAIA_UPDATE_AS_VERSION";

/// Set to a server's base URL to look for releases there instead of GitHub:
/// `<base>/releases/latest` for the latest release and
/// `<base>/releases/download/v<version>/<name>` for its files (the GitHub
/// shapes). How the Android end-to-end test serves a fake release; the
/// Android app takes it from the `debug.legaia.update_server` property.
pub const SERVER_ENV: &str = "LEGAIA_DIAG_UPDATE_SERVER";

/// The Android release app's package. The `.test` build beside it
/// (`build-apk.sh --test`) never updates: a test build is signed with a
/// throwaway key no release APK installs over.
pub const ANDROID_PACKAGE: &str = "org.legaiaengine.app";

/// The release target of the Android APK ([`ARCHIVE_TARGET`] on Android).
pub const ANDROID_TARGET: &str = "android-arm64";

/// The suffix an old file is renamed to while its replacement moves in (a
/// running program cannot be overwritten on Windows, but it can be renamed),
/// removed by [`cleanup`] on the next start.
pub const OLD_SUFFIX: &str = ".update-old";

/// The folder in the archive folder an update unpacks into, removed once it
/// is done.
pub const STAGING_DIR: &str = ".legaia-update";

/// The release target this build's archive is named for
/// (`scripts/ci/release-build.sh`'s matrix), from `build.rs`.
pub const ARCHIVE_TARGET: &str = env!("LEGAIA_UPDATER_TARGET");

/// The server [`SERVER_ENV`] names, without a trailing `/`.
fn server_override() -> Option<String> {
    std::env::var(SERVER_ENV)
        .ok()
        .map(|s| s.trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
}

/// The `latest release` endpoint of [`REPOSITORY`].
pub fn latest_release_url() -> String {
    match server_override() {
        Some(base) => format!("{base}/releases/latest"),
        None => format!("https://api.github.com/repos/{REPOSITORY}/releases/latest"),
    }
}

/// Where every file of release `version` downloads from.
fn download_prefix(version: &str) -> String {
    match server_override() {
        Some(base) => format!("{base}/releases/download/v{version}/"),
        None => format!("https://github.com/{REPOSITORY}/releases/download/v{version}/"),
    }
}

/// The file a build for release target `target` downloads for release
/// `version`: the APK on Android, else the tools archive
/// (`docs/tooling/releases.md`).
pub fn asset_name(target: &str, version: &str) -> String {
    if target == ANDROID_TARGET {
        return format!("legend-of-legaia-{version}-{ANDROID_TARGET}.apk");
    }
    let ext = if target.contains("-windows-") {
        "zip"
    } else {
        "tar.gz"
    };
    format!("legaia-tools-{version}-{target}.{ext}")
}

/// The archive this platform downloads for release `version`.
pub fn archive_name(version: &str) -> String {
    asset_name(ARCHIVE_TARGET, version)
}

/// The archive's one top-level folder.
fn archive_folder(version: &str) -> String {
    format!("legaia-tools-{version}-{ARCHIVE_TARGET}")
}

/// A release version: `major.minor.patch`, numbers only. A prerelease
/// (`1.2.0-rc1`) is not one the updater offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// `1.45.0` or `v1.45.0`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let mut parts = text.split('.');
        let mut next = || -> Option<u32> {
            let p = parts.next()?;
            (!p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                .then(|| p.parse().ok())
                .flatten()
        };
        let v = Self(next()?, next()?, next()?);
        parts.next().is_none().then_some(v)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// A newer release this build can install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub version: Version,
    /// The archive's download URL and its size in bytes (for the progress).
    pub archive_url: String,
    pub archive_size: u64,
    /// The release's `SHA256SUMS`.
    pub sums_url: String,
}

/// The update `release` (the JSON of the `latest release` endpoint) offers a
/// build of `current`: `None` when it is not newer, is a draft or a
/// prerelease, or lacks this platform's archive or the checksums. Only
/// assets served from [`REPOSITORY`]'s own release downloads count, so a
/// response cannot point the updater anywhere else.
pub fn offered_update(release: &serde_json::Value, current: Version) -> Option<Update> {
    offered_update_for(release, current, ARCHIVE_TARGET)
}

/// [`offered_update`] for a build of release target `target`
/// ([`asset_name`]).
pub fn offered_update_for(
    release: &serde_json::Value,
    current: Version,
    target: &str,
) -> Option<Update> {
    if release["draft"].as_bool() != Some(false) || release["prerelease"].as_bool() != Some(false) {
        return None;
    }
    let version = Version::parse(release["tag_name"].as_str()?)?;
    if version <= current {
        return None;
    }
    let tag = version.to_string();
    let prefix = download_prefix(&tag);
    let asset = |name: &str| {
        release["assets"].as_array()?.iter().find_map(|a| {
            let url = a["browser_download_url"].as_str()?;
            (a["name"].as_str() == Some(name) && url == format!("{prefix}{name}"))
                .then(|| (url.to_string(), a["size"].as_u64().unwrap_or(0)))
        })
    };
    let (archive_url, archive_size) = asset(&asset_name(target, &tag))?;
    let (sums_url, _) = asset("SHA256SUMS")?;
    Some(Update {
        version,
        archive_url,
        archive_size,
        sums_url,
    })
}

/// `sha256sum` output (`<hash>  <name>`, or `<hash> *<name>`): file name to
/// lowercase hex hash.
pub fn parse_sha256_sums(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let (hash, rest) = line.split_once(' ')?;
            let name = rest.strip_prefix([' ', '*'])?.trim();
            (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && !name.is_empty())
                .then(|| (name.to_string(), hash.to_ascii_lowercase()))
        })
        .collect()
}

/// The version this build compares releases against: [`AS_VERSION_ENV`]
/// when set, else the release it was built for. `None` for a build made for
/// no release.
pub fn current_version() -> Option<Version> {
    std::env::var(AS_VERSION_ENV)
        .ok()
        .and_then(|v| Version::parse(&v))
        .or_else(|| Version::parse(legaia_release_version::RELEASE?))
}

/// The unpacked archive folder the program at `exe` runs from: the first of
/// the four folders above it holding the archive's
/// [`legaia_app_theme::release_layout::TOOLS_DIR`]. `None` for a program
/// that is not in one (a `cargo build`).
pub fn install_root(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .skip(1)
        .take(4)
        .find(|d| d.join(legaia_app_theme::release_layout::TOOLS_DIR).is_dir())
        .map(Path::to_path_buf)
}

/// Whether [`NO_CHECK_ENV`] turns the check off.
fn check_turned_off() -> bool {
    std::env::var(NO_CHECK_ENV).is_ok_and(|v| !v.is_empty() && v != "0")
}

/// Whether this program can update itself: a build for a release (or told
/// to act as one), running from an unpacked release archive, with the check
/// not turned off.
pub fn enabled() -> bool {
    !check_turned_off()
        && current_version().is_some()
        && std::env::current_exe()
            .ok()
            .and_then(|exe| install_root(&exe))
            .is_some()
}

/// A system program, without a console window flashing up on Windows. On
/// Windows the one in `System32` by its full path: a `tar` from Git for
/// Windows earlier on the `PATH` reads no `.zip`.
fn quiet(program: &str) -> Command {
    #[cfg(windows)]
    let program = match std::env::var_os("SystemRoot") {
        Some(root) => PathBuf::from(root)
            .join("System32")
            .join(format!("{program}.exe")),
        None => PathBuf::from(program),
    };
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// `curl` fetching `url`: following redirects, failing on an HTTP error,
/// giving up on a connection that stalls.
fn curl(url: &str) -> Command {
    let mut cmd = quiet("curl");
    cmd.args(["--fail", "--silent", "--show-error", "--location"])
        .args([
            "--connect-timeout",
            "10",
            "--speed-time",
            "30",
            "--speed-limit",
            "1",
        ])
        .args(["--user-agent", "legaia-updater"])
        .arg(url);
    cmd
}

/// The body of `url`, as text.
fn fetch_text(url: &str, extra: &[&str]) -> Result<String, String> {
    let out = curl(url)
        .args(extra)
        .output()
        .map_err(|e| format!("could not run curl: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("could not reach GitHub: {}", err.trim()));
    }
    String::from_utf8(out.stdout).map_err(|_| "GitHub sent something that is not text".to_string())
}

/// Ask GitHub whether there is a release newer than this build:
/// `Ok(None)` when there is not (or this build does not update).
pub fn check() -> Result<Option<Update>, String> {
    check_with(|url| {
        fetch_text(
            url,
            &[
                "--max-time",
                "15",
                "--header",
                "Accept: application/vnd.github+json",
            ],
        )
    })
}

/// [`check`], fetching the latest release's JSON with `fetch`.
fn check_with(fetch: impl Fn(&str) -> Result<String, String>) -> Result<Option<Update>, String> {
    let Some(current) = current_version() else {
        return Ok(None);
    };
    let text = fetch(&latest_release_url())?;
    let release: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("GitHub's answer did not read: {e}"))?;
    Ok(offered_update(&release, current))
}

/// Whether a program the system installs as one package (the Android app,
/// [`Checker::start_on`]) looks for updates: the release package
/// ([`ANDROID_PACKAGE`], not the `.test` build) of a build for a release
/// (`version`, [`current_version`]), with the check not turned off (`off`,
/// [`NO_CHECK_ENV`]).
pub fn host_enabled(off: bool, version: Option<Version>, package: &str) -> bool {
    !off && version.is_some() && package == ANDROID_PACKAGE
}

/// How an install through a [`Host`] can end short of installing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostInstallError {
    /// The player said no (the installer's confirm screen, or the setting
    /// that lets the app install): the update stays on offer.
    Cancelled,
    /// The system refused it, and why.
    Failed(String),
}

/// What a program without `curl`, `tar` or a release folder (the Android
/// app) does for the updater: fetch, download and hand a package to the
/// system's installer. Called from the updater's own threads, never the
/// event loop's, so each call may block.
pub trait Host: Send + Sync {
    /// The app's package name ([`host_enabled`]).
    fn package(&self) -> String;
    /// A folder of the app's own to download into, emptied of what an
    /// earlier update left there when the checker starts.
    fn cache_dir(&self) -> PathBuf;
    /// The body of `url`, as text.
    fn fetch_text(&self, url: &str) -> Result<String, String>;
    /// Download `url` to `dest`, returning once it is all in.
    fn download(&self, url: &str, dest: &Path) -> Result<(), String>;
    /// Install the package at `path` (already checked against
    /// `SHA256SUMS`), returning once the system answers. A successful
    /// install of the running app itself may end this process first.
    fn install_package(&self, path: &Path) -> Result<(), HostInstallError>;
}

/// Where an update stands, as a program shows it.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// Looking for a newer release (or the check is off).
    Checking,
    /// Nothing newer, or the check failed (offline): nothing to show.
    UpToDate,
    /// A newer release can be installed.
    Available(Update),
    /// Installing: the download's share done, `0..=1`.
    Installing(f32),
    /// Installed: the program restarts into it.
    Installed(Version),
    /// The install failed (why); the program keeps running as it was, and
    /// the update stays on offer for another try.
    Failed(Update, String),
}

/// The update state a program polls each frame, filled in from a thread:
/// [`Checker::start`] looks for a release, [`Checker::install`] installs it.
#[derive(Clone)]
pub struct Checker {
    state: Arc<Mutex<State>>,
    /// The check reached the release list and found nothing newer (a
    /// failed check is [`State::UpToDate`] too, but leaves this unset).
    latest: Arc<std::sync::atomic::AtomicBool>,
    /// What fetches and installs, on a program that is one package
    /// ([`Checker::start_on`]); `None` on the desktop (`curl`, `tar`).
    host: Option<Arc<dyn Host>>,
}

impl std::fmt::Debug for Checker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Checker")
            .field("state", &self.state())
            .field("host", &self.host.is_some())
            .finish()
    }
}

impl Checker {
    /// Look for a newer release in the background; [`State::UpToDate`] at
    /// once when this program does not update ([`enabled`]).
    pub fn start() -> Self {
        let on = enabled();
        let state = Arc::new(Mutex::new(if on {
            State::Checking
        } else {
            State::UpToDate
        }));
        let latest = Arc::new(std::sync::atomic::AtomicBool::new(false));
        if on {
            let s = Arc::clone(&state);
            let l = Arc::clone(&latest);
            std::thread::spawn(move || {
                let found = match check() {
                    Ok(Some(u)) => State::Available(u),
                    Ok(None) => {
                        l.store(true, std::sync::atomic::Ordering::Relaxed);
                        State::UpToDate
                    }
                    Err(e) => {
                        log::info!("update check: {e}");
                        State::UpToDate
                    }
                };
                if let Ok(mut st) = s.lock() {
                    *st = found;
                }
            });
        }
        Self {
            state,
            latest,
            host: None,
        }
    }

    /// Look for a newer release in the background through `host` (the
    /// Android app), installing through it too; [`State::UpToDate`] at once
    /// when it does not update ([`host_enabled`]). First removes what an
    /// earlier update left in the host's cache.
    pub fn start_on(host: std::sync::Arc<dyn Host>) -> Self {
        let on = host_enabled(check_turned_off(), current_version(), &host.package());
        let checker = Self {
            state: Arc::new(Mutex::new(if on {
                State::Checking
            } else {
                State::UpToDate
            })),
            latest: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            host: Some(Arc::clone(&host)),
        };
        if !on {
            return checker;
        }
        let s = Arc::clone(&checker.state);
        let l = Arc::clone(&checker.latest);
        std::thread::spawn(move || {
            clean_host_cache(&host.cache_dir());
            let found = match check_with(|url| host.fetch_text(url)) {
                Ok(Some(u)) => State::Available(u),
                Ok(None) => {
                    l.store(true, std::sync::atomic::Ordering::Relaxed);
                    State::UpToDate
                }
                Err(e) => {
                    log::info!("update check: {e}");
                    State::UpToDate
                }
            };
            if let Ok(mut st) = s.lock() {
                *st = found;
            }
        });
        checker
    }

    /// A checker that never looks (a scripted capture, a test).
    pub fn off() -> Self {
        Self {
            state: Arc::new(Mutex::new(State::UpToDate)),
            latest: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            host: None,
        }
    }

    /// The check reached the release list and this is its newest release:
    /// a program may say so beside its version. `false` while checking,
    /// when the check is off or failed (offline), and with an update out.
    pub fn is_latest(&self) -> bool {
        self.latest.load(std::sync::atomic::Ordering::Relaxed)
            && matches!(self.state(), State::UpToDate)
    }

    /// The state now.
    pub fn state(&self) -> State {
        self.state
            .lock()
            .map(|s| s.clone())
            .unwrap_or(State::UpToDate)
    }

    /// The update on offer (or whose install failed), if nothing is
    /// installing.
    pub fn available(&self) -> Option<Update> {
        match self.state() {
            State::Available(u) | State::Failed(u, _) => Some(u),
            _ => None,
        }
    }

    /// Whether the state can still change without the player (a check or
    /// an install running): a program redraws while it does.
    pub fn busy(&self) -> bool {
        matches!(self.state(), State::Checking | State::Installing(_))
    }

    /// Install the offered update in the background. Does nothing unless
    /// one is on offer.
    pub fn install(&self) {
        let Some(update) = self.available() else {
            return;
        };
        if let Ok(mut st) = self.state.lock() {
            *st = State::Installing(0.0);
        }
        let s = Arc::clone(&self.state);
        let host = self.host.clone();
        std::thread::spawn(move || {
            let progress = {
                let s = Arc::clone(&s);
                move |f: f32| {
                    if let Ok(mut st) = s.lock() {
                        *st = State::Installing(f.clamp(0.0, 1.0));
                    }
                }
            };
            let result = match &host {
                Some(host) => install_on(&update, host.as_ref(), progress),
                None => std::env::current_exe()
                    .map_err(|e| e.to_string())
                    .and_then(|exe| install(&update, &exe, progress))
                    .map_err(HostInstallError::Failed),
            };
            let done = match result {
                Ok(()) => State::Installed(update.version),
                Err(HostInstallError::Cancelled) => {
                    log::info!("update to {} cancelled", update.version);
                    State::Available(update)
                }
                Err(HostInstallError::Failed(e)) => {
                    log::warn!("update to {} failed: {e}", update.version);
                    State::Failed(update, e)
                }
            };
            if let Ok(mut st) = s.lock() {
                *st = done;
            }
        });
    }
}

/// Install `update` over the release folder the program at `exe` runs
/// from, reporting the download's progress (`0..=1`).
pub fn install(update: &Update, exe: &Path, progress: impl Fn(f32)) -> Result<(), String> {
    let root = install_root(exe).ok_or("this program is not in an unpacked release folder")?;
    let version = update.version.to_string();
    let name = archive_name(&version);
    // Unpacked inside the release folder: on the same disk, so every file
    // moves into place by a rename, and nothing is written outside it.
    let staging = root.join(STAGING_DIR);
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| write_problem(&staging, &e))?;
    let result = (|| {
        let sums = parse_sha256_sums(&fetch_text(&update.sums_url, &["--max-time", "60"])?);
        let expected = sums
            .get(&name)
            .ok_or_else(|| format!("the release does not list a checksum for {name}"))?;
        let archive = staging.join(&name);
        download(update, &archive, &progress)?;
        let bytes =
            std::fs::read(&archive).map_err(|e| format!("could not read the download: {e}"))?;
        let actual: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if &actual != expected {
            return Err(format!(
                "the download is damaged ({name} does not match the release's SHA256SUMS)"
            ));
        }
        let unpacked = staging.join("unpacked");
        std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
        let out = quiet("tar")
            .arg("-xf")
            .arg(&archive)
            .arg("-C")
            .arg(&unpacked)
            .output()
            .map_err(|e| format!("could not run tar: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "could not unpack {name}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let new_root = unpacked.join(archive_folder(&version));
        if !new_root
            .join(legaia_app_theme::release_layout::TOOLS_DIR)
            .is_dir()
        {
            return Err(format!("{name} is not laid out as a release"));
        }
        replace_files(&new_root, &root)
    })();
    let _ = std::fs::remove_dir_all(&staging);
    progress(1.0);
    result
}

/// The suffix of a download into a [`Host`]'s cache while it comes in.
const PART_SUFFIX: &str = ".part";

/// Remove the packages an earlier update left in a [`Host`]'s cache (an
/// install that ended the process before it could clean up).
fn clean_host_cache(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let path = e.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with("legend-of-legaia-")
            && (name.ends_with(".apk") || name.ends_with(PART_SUFFIX))
        {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// The lowercase hex SHA-256 of the file at `path`.
fn file_sha256(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut f =
        std::fs::File::open(path).map_err(|e| format!("could not read the download: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("could not read the download: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Install `update` through `host`: download its package into the host's
/// cache, refuse it unless it matches the release's `SHA256SUMS`, then hand
/// it to the system's installer. The package is removed afterwards whatever
/// happened (and by [`Checker::start_on`] if the install ended the process).
pub fn install_on(
    update: &Update,
    host: &dyn Host,
    progress: impl Fn(f32),
) -> Result<(), HostInstallError> {
    let failed = HostInstallError::Failed;
    let name = archive_name(&update.version.to_string());
    let dir = host.cache_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| failed(format!("could not make {}: {e}", dir.display())))?;
    let package = dir.join(&name);
    let part = dir.join(format!("{name}{PART_SUFFIX}"));
    let result = (|| {
        let sums = parse_sha256_sums(&host.fetch_text(&update.sums_url).map_err(failed)?);
        let expected = sums
            .get(&name)
            .ok_or_else(|| failed(format!("the release does not list a checksum for {name}")))?
            .clone();
        let _ = std::fs::remove_file(&part);
        std::thread::scope(|scope| {
            let job = scope.spawn(|| host.download(&update.archive_url, &part));
            while !job.is_finished() {
                if update.archive_size > 0 {
                    let got = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                    progress(got as f32 / update.archive_size as f32 * 0.95);
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            job.join()
                .unwrap_or_else(|_| Err("the download stopped".into()))
        })
        .map_err(|e| failed(format!("the download failed: {e}")))?;
        if file_sha256(&part).map_err(failed)? != expected {
            return Err(failed(format!(
                "the download is damaged ({name} does not match the release's SHA256SUMS)"
            )));
        }
        std::fs::rename(&part, &package)
            .map_err(|e| failed(format!("could not keep the download: {e}")))?;
        progress(1.0);
        host.install_package(&package)
    })();
    let _ = std::fs::remove_file(&part);
    let _ = std::fs::remove_file(&package);
    result
}

/// Download `update`'s archive to `dest`, reporting how much of it is in.
///
/// Every stream is set, none inherited: the launcher runs without a console
/// on Windows, and a child handed its invalid standard handles fails to start
/// with `ERROR_NOT_SUPPORTED` (os error 50). curl writes the archive to
/// `--output`, so it needs neither stdin nor stdout.
fn download(update: &Update, dest: &Path, progress: &impl Fn(f32)) -> Result<(), String> {
    let mut child = curl(&update.archive_url)
        .arg("--output")
        .arg(dest)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run curl: {e}"))?;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if status.success() {
                return Ok(());
            }
            let mut err = String::new();
            if let Some(mut e) = child.stderr.take() {
                use std::io::Read;
                let _ = e.read_to_string(&mut err);
            }
            return Err(format!("the download failed: {}", err.trim()));
        }
        if update.archive_size > 0 {
            let got = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
            progress(got as f32 / update.archive_size as f32 * 0.95);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Why a file or folder at `path` could not be written, in the words the
/// programs use for their own settings and saves.
fn write_problem(path: &Path, e: &std::io::Error) -> String {
    let dir = path.parent().unwrap_or(path);
    legaia_app_theme::settings_file::write_problem(dir, e).0
}

/// Move every file under `from` to the same place under `to`: an existing
/// file is first renamed aside ([`OLD_SUFFIX`]), so a running program's file
/// can be replaced on Windows too, and put back if its replacement cannot
/// move in.
fn replace_files(from: &Path, to: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            std::fs::create_dir_all(&dst).map_err(|e| write_problem(&dst, &e))?;
            replace_files(&src, &dst)?;
            continue;
        }
        let old = aside(&dst);
        let moved_aside = dst.exists() || dst.is_symlink();
        if moved_aside {
            let _ = std::fs::remove_file(&old);
            std::fs::rename(&dst, &old).map_err(|e| write_problem(&dst, &e))?;
        }
        if let Err(e) = std::fs::rename(&src, &dst) {
            if moved_aside {
                let _ = std::fs::rename(&old, &dst);
            }
            return Err(write_problem(&dst, &e));
        }
    }
    Ok(())
}

/// `path` with [`OLD_SUFFIX`] on its file name.
fn aside(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(OLD_SUFFIX);
    path.with_file_name(name)
}

/// Remove what an earlier update left in the release folder the program at
/// `exe` runs from: the old files it renamed aside (in use until that run
/// ended). Quiet: a file still in use stays for the next start.
pub fn cleanup(exe: &Path) {
    fn sweep(dir: &Path, depth: u32) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let path = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                // A portable install's saves and settings are the player's.
                let player = depth == 0 && e.file_name() == legaia_app_theme::portable::DATA_DIR;
                if depth < 6 && !player {
                    sweep(&path, depth + 1);
                }
            } else if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(OLD_SUFFIX))
            {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    if let Some(root) = install_root(exe) {
        sweep(&root, 0);
    }
}

/// Start this program again, with the arguments it was started with: the
/// updated binary, now at the same path.
///
/// The new run inherits this one's standard streams, so a run from a terminal
/// keeps printing there. When those streams cannot be handed on (a run the
/// launcher stub started with no console, whose handles Windows refuses to
/// pass with `ERROR_NOT_SUPPORTED`), it starts again with none.
pub fn relaunch() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let command = || {
        let mut cmd = Command::new(&exe);
        // The engine is a console program the launcher stub starts without a
        // console window; started again, it must not get one either.
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.args(std::env::args_os().skip(1));
        cmd
    };
    command()
        .spawn()
        .or_else(|_| {
            use std::process::Stdio;
            command()
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        })
        .map(|_| ())
        .map_err(|e| format!("could not start the new version: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, version: &str) -> serde_json::Value {
        let prefix = download_prefix(version);
        serde_json::json!({
            "tag_name": tag,
            "draft": false,
            "prerelease": false,
            "assets": [
                {"name": archive_name(version), "size": 1000,
                 "browser_download_url": format!("{prefix}{}", archive_name(version))},
                {"name": "SHA256SUMS", "size": 10,
                 "browser_download_url": format!("{prefix}SHA256SUMS")},
            ],
        })
    }

    #[test]
    fn versions_parse_and_order() {
        assert_eq!(Version::parse("v1.45.0"), Some(Version(1, 45, 0)));
        assert_eq!(Version::parse("1.45.0"), Some(Version(1, 45, 0)));
        assert!(Version(1, 46, 0) > Version(1, 45, 9));
        assert!(Version(2, 0, 0) > Version(1, 99, 99));
        for bad in ["1.45", "1.45.0-rc1", "1.45.0.1", "x.1.2", "", "1..2"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_newer_release_with_this_platforms_archive_is_offered() {
        let u = offered_update(&release("v1.46.0", "1.46.0"), Version(1, 45, 0)).unwrap();
        assert_eq!(u.version, Version(1, 46, 0));
        assert!(u.archive_url.ends_with(&archive_name("1.46.0")));
        assert_eq!(u.archive_size, 1000);
        assert!(u.sums_url.ends_with("/v1.46.0/SHA256SUMS"));
    }

    #[test]
    fn nothing_is_offered_that_is_not_newer_final_and_ours() {
        let current = Version(1, 46, 0);
        assert_eq!(offered_update(&release("v1.46.0", "1.46.0"), current), None);
        assert_eq!(offered_update(&release("v1.45.0", "1.45.0"), current), None);
        let mut pre = release("v1.47.0", "1.47.0");
        pre["prerelease"] = true.into();
        assert_eq!(offered_update(&pre, current), None);
        let mut draft = release("v1.47.0", "1.47.0");
        draft["draft"] = true.into();
        assert_eq!(offered_update(&draft, current), None);
        // An asset served from anywhere but this repository's downloads.
        let mut elsewhere = release("v1.47.0", "1.47.0");
        elsewhere["assets"][0]["browser_download_url"] =
            format!("https://example.com/{}", archive_name("1.47.0")).into();
        assert_eq!(offered_update(&elsewhere, current), None);
        // No checksums.
        let mut unsummed = release("v1.47.0", "1.47.0");
        unsummed["assets"].as_array_mut().unwrap().pop();
        assert_eq!(offered_update(&unsummed, current), None);
    }

    #[test]
    fn sums_read_both_sha256sum_modes() {
        let h = "a".repeat(64);
        let sums = parse_sha256_sums(&format!(
            "{h}  one.tar.gz\n{} *two.zip\nnoise\n",
            "B".repeat(64)
        ));
        assert_eq!(sums.get("one.tar.gz"), Some(&h));
        assert_eq!(sums.get("two.zip"), Some(&"b".repeat(64)));
        assert_eq!(sums.len(), 2);
    }

    #[test]
    fn the_archive_is_named_as_the_release_names_it() {
        let name = archive_name("1.2.3");
        assert!(name.starts_with("legaia-tools-1.2.3-"));
        assert!(name.ends_with(".tar.gz") || name.ends_with(".zip"));
        assert_eq!(
            name.trim_end_matches(".tar.gz").trim_end_matches(".zip"),
            archive_folder("1.2.3")
        );
    }

    #[test]
    fn android_offers_the_apk_and_the_desktop_its_archive() {
        assert_eq!(
            asset_name(ANDROID_TARGET, "1.53.0"),
            "legend-of-legaia-1.53.0-android-arm64.apk"
        );
        assert_eq!(
            asset_name("x86_64-pc-windows-gnu", "1.53.0"),
            "legaia-tools-1.53.0-x86_64-pc-windows-gnu.zip"
        );
        assert_eq!(
            asset_name("aarch64-unknown-linux-gnu", "1.53.0"),
            "legaia-tools-1.53.0-aarch64-unknown-linux-gnu.tar.gz"
        );
        // A release carrying both: each build takes its own.
        let prefix = download_prefix("1.53.0");
        let apk = asset_name(ANDROID_TARGET, "1.53.0");
        let tgz = asset_name("aarch64-unknown-linux-gnu", "1.53.0");
        let mut rel = release("v1.53.0", "1.53.0");
        for (name, size) in [(&apk, 77), (&tgz, 88)] {
            rel["assets"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!({
                    "name": name, "size": size,
                    "browser_download_url": format!("{prefix}{name}"),
                }));
        }
        let current = Version(1, 52, 0);
        let u = offered_update_for(&rel, current, ANDROID_TARGET).unwrap();
        assert!(u.archive_url.ends_with(&apk));
        assert_eq!(u.archive_size, 77);
        let u = offered_update_for(&rel, current, "aarch64-unknown-linux-gnu").unwrap();
        assert!(u.archive_url.ends_with(&tgz));
        // No APK in the release: nothing for Android.
        assert_eq!(
            offered_update_for(&release("v1.53.0", "1.53.0"), current, ANDROID_TARGET),
            None
        );
    }

    #[test]
    fn only_the_release_package_of_a_release_build_looks() {
        let v = Some(Version(1, 52, 0));
        assert!(host_enabled(false, v, ANDROID_PACKAGE));
        assert!(!host_enabled(true, v, ANDROID_PACKAGE), "turned off");
        assert!(!host_enabled(false, None, ANDROID_PACKAGE), "a dev build");
        assert!(!host_enabled(false, v, "org.legaiaengine.app.test"));
        assert!(!host_enabled(false, v, ""));
    }

    /// A [`Host`] serving one package and its sums, recording installs.
    struct FakeHost {
        dir: PathBuf,
        sums: String,
        body: Vec<u8>,
        answer: Result<(), HostInstallError>,
        installed: Mutex<Vec<Vec<u8>>>,
    }

    impl Host for FakeHost {
        fn package(&self) -> String {
            ANDROID_PACKAGE.into()
        }
        fn cache_dir(&self) -> PathBuf {
            self.dir.clone()
        }
        fn fetch_text(&self, _url: &str) -> Result<String, String> {
            Ok(self.sums.clone())
        }
        fn download(&self, _url: &str, dest: &Path) -> Result<(), String> {
            std::fs::write(dest, &self.body).map_err(|e| e.to_string())
        }
        fn install_package(&self, path: &Path) -> Result<(), HostInstallError> {
            self.installed
                .lock()
                .unwrap()
                .push(std::fs::read(path).unwrap());
            self.answer.clone()
        }
    }

    fn host_update(version: Version) -> Update {
        Update {
            version,
            archive_url: "u".into(),
            archive_size: 4,
            sums_url: "s".into(),
        }
    }

    #[test]
    fn a_host_installs_only_a_package_matching_the_sums() {
        let dir = tempfile::tempdir().unwrap();
        let v = Version(1, 53, 0);
        let name = archive_name(&v.to_string());
        let body = b"apk!".to_vec();
        let good: String = Sha256::digest(&body)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let host = |sum: &str, answer| FakeHost {
            dir: dir.path().join("update"),
            sums: format!("{sum}  {name}\n"),
            body: body.clone(),
            answer,
            installed: Mutex::new(Vec::new()),
        };
        let ok = host(&good, Ok(()));
        assert_eq!(install_on(&host_update(v), &ok, |_| {}), Ok(()));
        assert_eq!(*ok.installed.lock().unwrap(), vec![body.clone()]);
        // Nothing left in the cache.
        assert_eq!(std::fs::read_dir(&ok.dir).unwrap().count(), 0);

        let bad = host(&"0".repeat(64), Ok(()));
        let r = install_on(&host_update(v), &bad, |_| {});
        assert!(
            matches!(&r, Err(HostInstallError::Failed(e)) if e.contains("does not match")),
            "{r:?}"
        );
        assert!(bad.installed.lock().unwrap().is_empty(), "refused");
        assert_eq!(std::fs::read_dir(&bad.dir).unwrap().count(), 0);

        let unlisted = FakeHost {
            sums: String::new(),
            ..host(&good, Ok(()))
        };
        assert!(matches!(
            install_on(&host_update(v), &unlisted, |_| {}),
            Err(HostInstallError::Failed(_))
        ));
        assert!(unlisted.installed.lock().unwrap().is_empty());

        let no = host(&good, Err(HostInstallError::Cancelled));
        assert_eq!(
            install_on(&host_update(v), &no, |_| {}),
            Err(HostInstallError::Cancelled)
        );
        assert_eq!(std::fs::read_dir(&no.dir).unwrap().count(), 0);
    }

    #[test]
    fn the_host_cache_loses_only_old_packages() {
        let dir = tempfile::tempdir().unwrap();
        for f in [
            "legend-of-legaia-1.52.0-android-arm64.apk",
            "legend-of-legaia-1.53.0-android-arm64.apk.part",
            "keep.txt",
        ] {
            std::fs::write(dir.path().join(f), "x").unwrap();
        }
        clean_host_cache(dir.path());
        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(left, vec!["keep.txt".to_string()]);
    }

    #[test]
    fn files_move_in_over_old_ones_and_the_old_are_swept() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("legaia-tools-1.0.0-x");
        let tools = root.join(legaia_app_theme::release_layout::TOOLS_DIR);
        std::fs::create_dir_all(&tools).unwrap();
        std::fs::write(tools.join("legaia-engine"), "old").unwrap();
        std::fs::write(root.join("mine.lxpack"), "player's").unwrap();
        // A portable install: the marker, and a player's file whose name the
        // sweep would take anywhere else.
        use legaia_app_theme::portable;
        std::fs::write(root.join(portable::MARKER), "").unwrap();
        let mine = root.join(portable::DATA_DIR).join("legaia-engine/saves");
        std::fs::create_dir_all(&mine).unwrap();
        let mine = mine.join(format!("memcard1.mcr{OLD_SUFFIX}"));
        std::fs::write(&mine, "save").unwrap();
        let new = dir.path().join("new");
        std::fs::create_dir_all(new.join(legaia_app_theme::release_layout::TOOLS_DIR)).unwrap();
        std::fs::write(
            new.join(legaia_app_theme::release_layout::TOOLS_DIR)
                .join("legaia-engine"),
            "new",
        )
        .unwrap();
        std::fs::write(new.join("README-PLAY.txt"), "readme").unwrap();
        replace_files(&new, &root).unwrap();
        assert_eq!(
            std::fs::read_to_string(tools.join("legaia-engine")).unwrap(),
            "new"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("README-PLAY.txt")).unwrap(),
            "readme"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("mine.lxpack")).unwrap(),
            "player's"
        );
        assert!(aside(&tools.join("legaia-engine")).exists());
        let exe = tools.join("legaia-engine");
        assert_eq!(install_root(&exe).as_deref(), Some(root.as_path()));
        cleanup(&exe);
        assert!(!aside(&tools.join("legaia-engine")).exists());
        assert!(tools.join("legaia-engine").exists());
        assert_eq!(portable::find_root(&exe).as_deref(), Some(root.as_path()));
        assert_eq!(std::fs::read_to_string(&mine).unwrap(), "save");
    }
}

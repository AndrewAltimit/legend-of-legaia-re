//! First-run launcher logic: the remembered disc path, disc validation, and
//! the "play now or ask for a disc" decision.
//!
//! `legaia-engine` run with **no subcommand** (a double-click, a desktop
//! shortcut) goes through here. The window half - the picker screen - lives
//! in the binary (`legaia-engine/launcher_window.rs`); everything in this
//! module is pure enough to test without a display or a disc:
//!
//! - [`LauncherSettings`] is the TOML file in the platform config directory
//!   ([`settings_path`]) holding the disc path the user last picked.
//! - [`validate_disc`] opens a candidate image the same way
//!   [`legaia_engine_session::native::NativeSession::open_disc`] will (`.cue` sheets resolve to their
//!   `.bin`, the ISO9660 tree is walked by [`legaia_engine_scene::vfs::DiscVfs`])
//!   and checks it is the disc the engine runs on: `SYSTEM.CNF` boots
//!   `SCUS_942.54` (Legend of Legaia, USA), and `PROT.DAT` is present.
//! - [`decide`] turns the saved settings into [`LaunchDecision::Play`] or
//!   [`LaunchDecision::Prompt`] with the reason the picker shows.
//!
//! The settings file stores a path only. No disc bytes are copied anywhere.

use std::fmt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use legaia_app_theme::portable;
use legaia_engine_session::session_switches::PersistedSwitches;
use serde::{Deserialize, Serialize};

mod patch;
pub use patch::{
    DiscText, LanguageOffer, PATCH_EXTENSIONS, Patch, PatchKind, PatchProblem, Patched, bases,
    bundled_languages, is_disc_patch_file, language_offers, own_disc,
};

/// Directory name under the platform config / data directories.
pub const APP_DIR: &str = "legaia-engine";
/// Settings file name inside [`config_dir`].
pub const SETTINGS_FILE: &str = "launcher.toml";
/// The boot executable of the disc the engine runs on.
pub const USA_EXECUTABLE: &str = "SCUS_942.54";

/// Environment override for the config directory (tests, portable installs).
pub const CONFIG_DIR_ENV: &str = "LEGAIA_ENGINE_CONFIG_DIR";
/// Environment override for the data directory (saves, key bindings, options).
pub const DATA_DIR_ENV: &str = "LEGAIA_ENGINE_DATA_DIR";

/// Where [`SETTINGS_FILE`] lives: `$LEGAIA_ENGINE_CONFIG_DIR`, else the
/// program folder's own when it is portable
/// ([`legaia_app_theme::portable`]), else the platform config dir (`~/.config/legaia-engine` on Linux,
/// `%APPDATA%\legaia-engine` on Windows,
/// `~/Library/Application Support/legaia-engine` on macOS).
pub fn config_dir() -> Option<PathBuf> {
    env_dir(CONFIG_DIR_ENV)
        .or_else(|| portable::dir(APP_DIR))
        .or_else(|| dirs::config_dir().map(|d| d.join(APP_DIR)))
}

/// The working directory a launcher-started game runs in, so the
/// cwd-relative `legaia-input.toml`, `legaia-options.toml` and `saves/`
/// land in one per-user place no matter where the binary was started from:
/// `$LEGAIA_ENGINE_DATA_DIR`, else the program folder's own when it is
/// portable ([`legaia_app_theme::portable`]), else the platform data dir
/// (`~/.local/share/legaia-engine`, `%APPDATA%\legaia-engine`,
/// `~/Library/Application Support/legaia-engine`).
pub fn data_dir() -> Option<PathBuf> {
    env_dir(DATA_DIR_ENV)
        .or_else(|| portable::dir(APP_DIR))
        .or_else(per_user_data_dir)
}

/// The data directory of a game that is not portable.
fn per_user_data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join(APP_DIR))
}

/// The per-user folder holding saves made before the game was made
/// portable, while the portable folder has none of its own: what the
/// launcher points at, so a player who adds `portable.txt` does not think
/// the saves are gone. They are never moved, copied or deleted.
pub fn saves_left_behind() -> Option<PathBuf> {
    portable::root()?;
    saves_left_in(&per_user_data_dir()?, &data_dir()?)
}

/// `path` as a player can paste it into a file manager, with the long start
/// of a per-user folder in its short form: `~/...`, or `%APPDATA%\\...` on
/// Windows.
pub fn short_user_path(path: &Path) -> String {
    let (base, short) = if cfg!(windows) {
        (std::env::var_os("APPDATA").map(PathBuf::from), "%APPDATA%")
    } else {
        (dirs::home_dir(), "~")
    };
    match base.and_then(|b| path.strip_prefix(b).ok().map(Path::to_path_buf)) {
        Some(rest) => Path::new(short).join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

/// `old`'s saves folder when it holds files and `new`'s does not.
fn saves_left_in(old: &Path, new: &Path) -> Option<PathBuf> {
    let has_files = |d: &Path| {
        std::fs::read_dir(d).is_ok_and(|entries| entries.flatten().any(|e| e.path().is_file()))
    };
    let kept = old.join(SAVES_DIR);
    (has_files(&kept) && !has_files(&new.join(SAVES_DIR))).then_some(kept)
}

/// Where the game keeps its Vulkan pipeline cache
/// ([`portable::pipeline_cache_dir`]).
pub fn pipeline_cache_dir() -> Option<PathBuf> {
    portable::pipeline_cache_dir(dirs::cache_dir())
}

/// Keep the driver's compiled pipelines across launches: its own caches, and
/// the game's in [`pipeline_cache_dir`]. The warm-up builds them one at a time
/// on some drivers (`engine-render`'s `pipes`). Ahead of the first device.
pub fn keep_pipelines() {
    portable::keep_driver_caches();
    if let Some(dir) = pipeline_cache_dir() {
        legaia_engine_render::set_pipeline_cache_dir_unguarded(dir);
    }
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Set on the game the launcher starts, so the game can offer the way back
/// to it ([`legaia_app_theme::game_exit::BACK_TO_LAUNCHER_EXIT`]). A game
/// started any other way has no launcher waiting for it.
pub const FROM_LAUNCHER_ENV: &str = "LEGAIA_FROM_LAUNCHER";

/// The line a game the launcher started prints on its standard output once
/// its window shows a frame (the loading screen or the game). The launcher
/// keeps its *Starting the game...* frame up until it reads it, so the
/// screen never stands empty between the two windows.
pub const WINDOW_UP_LINE: &str = "legaia-engine: game window up";

/// Print [`WINDOW_UP_LINE`], once per process, for a game the launcher
/// started (`from_launcher`).
pub fn announce_window_up(from_launcher: bool) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if from_launcher {
        ONCE.call_once(|| {
            use std::io::Write as _;
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{WINDOW_UP_LINE}");
            let _ = out.flush();
        });
    }
}

/// Finds [`WINDOW_UP_LINE`] in a stream read in chunks of any size: the
/// line may straddle two reads.
#[derive(Debug, Default)]
pub struct WindowUpWatch {
    tail: Vec<u8>,
}

impl WindowUpWatch {
    /// Take the next chunk; true once the line has been seen.
    pub fn feed(&mut self, chunk: &[u8]) -> bool {
        let needle = WINDOW_UP_LINE.as_bytes();
        self.tail.extend_from_slice(chunk);
        if self.tail.windows(needle.len()).any(|w| w == needle) {
            return true;
        }
        let keep = needle.len() - 1;
        if self.tail.len() > keep {
            self.tail.drain(..self.tail.len() - keep);
        }
        false
    }
}

/// Whether the *UI layout* row offers *Auto* (the touch-aware layout,
/// `OptionsState::ui_layout_auto`): a touch build, or any host with a touch
/// platform installed.
pub fn offers_touch_layout() -> bool {
    cfg!(target_os = "android") || crate::platform::get().is_some()
}

/// Full path of the settings file, if a config directory is known.
pub fn settings_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join(SETTINGS_FILE))
}

/// The launcher's persisted state.
///
/// Only what the game has no option of its own for lives here: the disc,
/// and the `play-window` launch switches with no persisted option behind
/// them ([`PersistedSwitches`]: `--psx-render`, `--retail`,
/// `--no-entry-pulse`, `--smart-monsters` and the gameplay tweaks), which
/// the play page remembers in the same layout. The enhancement knobs the game
/// itself remembers (lighting, fog, see-through walls, ...) are edited in
/// the game's own [`OPTIONS_FILE`], so the launcher and the in-game keys
/// change one value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherSettings {
    /// The disc image the user picked (`.bin`, or the `.cue` they chose).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disc: Option<PathBuf>,
    /// The expansion pack to play with (a pack folder or an `.lxpack`
    /// bundle), passed to the game as `--expansion`. `None` plays the game
    /// as it shipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expansion: Option<PathBuf>,
    /// More packs played with [`Self::expansion`] as one set, in the
    /// player's order (the Mods page): each rides as another `--expansion`,
    /// and the game orders the set by `requires`
    /// (`legaia_expansion_format::stack`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expansion_stack: Vec<PathBuf>,
    /// An emulator memory card (`.mcr` / `.mcd` / `.gme` / `.mcs`) mounted
    /// in the save screen's second card port, passed to the game as
    /// `--card`: the player's saves from another emulator, loaded and saved
    /// in place. The browser play page imports the same containers through
    /// the same reader (`legaia_save::emu::MountedCard`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<PathBuf>,
    /// Memory cards mounted here before, newest first, at most
    /// [`RECENT_CARDS_MAX`] ([`Self::remember_card`]): a player with cards
    /// from two emulators (or a card per playthrough) steps between them
    /// with *Saves folder*'s second action instead of a file dialog each
    /// time ([`next_recent_card`]). Removing the card keeps it listed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_cards: Vec<PathBuf>,
    /// Disc images that validated here before, newest first, at most
    /// [`RECENT_DISCS_MAX`] ([`Self::remember_disc`]). [`Self::disc`] is the
    /// head of the list once one has been chosen; the rest are what *Choose
    /// disc* offers back (a retail disc beside a patched copy, a disc on a
    /// drive that comes and goes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_discs: Vec<PathBuf>,
    /// The `play-window` launch switches, in the layout the play page
    /// stores too (one serde shape for both hosts), flattened so the file
    /// keeps its keys at the top level.
    #[serde(flatten)]
    pub switches: PersistedSwitches,
}

/// How many disc images [`LauncherSettings::recent_discs`] keeps.
pub const RECENT_DISCS_MAX: usize = 6;
/// How many memory cards [`LauncherSettings::recent_cards`] keeps.
pub const RECENT_CARDS_MAX: usize = 6;

impl LauncherSettings {
    /// Make `path` the disc to boot and the newest entry of
    /// [`Self::recent_discs`] (an older entry for the same file moves up).
    pub fn remember_disc(&mut self, path: &Path) {
        self.disc = Some(path.to_path_buf());
        self.note_recent_disc(path);
    }

    /// The packs to play with, in the player's order: [`Self::expansion`]
    /// then [`Self::expansion_stack`].
    pub fn enabled_packs(&self) -> Vec<PathBuf> {
        self.expansion
            .iter()
            .chain(&self.expansion_stack)
            .cloned()
            .collect()
    }

    /// Set the packs to play with, in order (the first is
    /// [`Self::expansion`]).
    pub fn set_enabled_packs(&mut self, packs: Vec<PathBuf>) {
        let mut it = packs.into_iter();
        self.expansion = it.next();
        self.expansion_stack = it.collect();
    }

    /// Put `path` at the head of [`Self::recent_discs`] without making it
    /// the disc to boot.
    pub fn note_recent_disc(&mut self, path: &Path) {
        self.recent_discs.retain(|p| p != path);
        self.recent_discs.insert(0, path.to_path_buf());
        self.recent_discs.truncate(RECENT_DISCS_MAX);
    }

    /// Make `path` the mounted memory card and the newest entry of
    /// [`Self::recent_cards`] (an older entry for the same file moves up).
    pub fn remember_card(&mut self, path: &Path) {
        // A card mounted by a settings file older than the list joins it, so
        // it is not lost when another one replaces it.
        if let Some(old) = self.card.take()
            && !self.recent_cards.contains(&old)
        {
            self.recent_cards.insert(0, old);
        }
        self.card = Some(path.to_path_buf());
        self.recent_cards.retain(|p| p != path);
        self.recent_cards.insert(0, path.to_path_buf());
        self.recent_cards.truncate(RECENT_CARDS_MAX);
    }

    /// How many remembered cards are not the mounted one.
    pub fn other_recent_cards(&self) -> usize {
        self.recent_cards
            .iter()
            .filter(|p| self.card.as_deref() != Some(p.as_path()))
            .count()
    }

    /// The remembered discs other than [`Self::disc`], newest first.
    pub fn other_recent_discs(&self) -> impl Iterator<Item = &Path> {
        self.recent_discs
            .iter()
            .map(PathBuf::as_path)
            .filter(move |p| self.disc.as_deref() != Some(*p))
    }

    /// Every path in the settings, through `f`.
    fn map_paths(&mut self, f: impl Fn(&Path) -> PathBuf) {
        let one = [&mut self.disc, &mut self.expansion, &mut self.card];
        let lists = [
            &mut self.expansion_stack,
            &mut self.recent_cards,
            &mut self.recent_discs,
        ];
        for p in one.into_iter().flatten().chain(lists.into_iter().flatten()) {
            *p = f(p);
        }
    }

    /// The settings in `text`. A portable program folder's file names what
    /// is in the folder relative to it ([`portable::stored_path`]).
    fn parse(text: &str, root: Option<&Path>) -> std::result::Result<Self, toml::de::Error> {
        let mut s: Self = toml::from_str(text)?;
        if let Some(root) = root {
            s.map_paths(|p| portable::loaded_path(root, p));
        }
        Ok(s)
    }

    /// The text [`Self::parse`] reads back.
    fn to_text(&self, root: Option<&Path>) -> std::result::Result<String, toml::ser::Error> {
        let Some(root) = root else {
            return toml::to_string(self);
        };
        let mut s = self.clone();
        s.map_paths(|p| portable::stored_path(root, p));
        toml::to_string(&s)
    }

    /// Read the settings file. A missing file is the first-run case and
    /// yields the empty default; a file that exists but does not parse is an
    /// error (the caller re-prompts rather than guessing).
    pub fn load(path: &Path) -> Result<Self> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
        };
        Self::parse(&text, portable::root()).with_context(|| format!("parse {}", path.display()))
    }

    /// Write the settings file, creating its directory. The write lands
    /// whole or not at all ([`legaia_app_theme::settings_file::write_whole`]),
    /// so a crash mid-save cannot leave a file the next start must set aside.
    /// It does not wait for the disk: a launch switch is written at every
    /// step, and the window stands still until the write returns.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        }
        let text = self
            .to_text(portable::root())
            .context("serialise launcher settings")?;
        legaia_app_theme::settings_file::write_whole(path, text.as_bytes())
            .with_context(|| format!("write {}", path.display()))
    }
}

/// What [`open_settings`] found in the settings file at start-up.
#[derive(Debug)]
pub struct OpenedSettings {
    /// The settings, or the [`DiscProblem::BadSettings`] the picker shows.
    pub settings: std::result::Result<LauncherSettings, DiscProblem>,
    /// Whether the launcher may write the file from here on. `false` when it
    /// could be neither read nor set aside: writing the defaults over it
    /// would lose what is in it.
    pub keep_file: bool,
}

/// Read the settings file at start-up. A missing file is the first run. A
/// file that does not parse is renamed to `launcher.toml.broken`
/// ([`legaia_app_theme::settings_file::set_aside`]) so the defaults this
/// start saves cannot overwrite the discs, switches and card in it, and the
/// problem names the backup.
pub fn open_settings(path: &Path) -> OpenedSettings {
    use legaia_app_theme::settings_file::set_aside;
    let bad = |why: String, kept: Option<PathBuf>| DiscProblem::BadSettings {
        path: path.to_path_buf(),
        why,
        kept,
    };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return OpenedSettings {
                settings: Ok(LauncherSettings::default()),
                keep_file: true,
            };
        }
        Err(e) => {
            return OpenedSettings {
                settings: Err(bad(e.to_string(), None)),
                keep_file: false,
            };
        }
    };
    let err = match LauncherSettings::parse(&text, portable::root()) {
        Ok(s) => {
            return OpenedSettings {
                settings: Ok(s),
                keep_file: true,
            };
        }
        Err(e) => e,
    };
    log::warn!(
        "launcher: {} does not parse ({})",
        path.display(),
        err.message().trim().replace('\n', "; ")
    );
    let why = settings_mistake(&err, &text);
    match set_aside(path) {
        Ok(kept) => {
            log::info!(
                "launcher: kept the unreadable settings as {}",
                kept.display()
            );
            OpenedSettings {
                settings: Err(bad(why, Some(kept))),
                keep_file: true,
            }
        }
        Err(e) => {
            log::warn!("launcher: could not set {} aside ({e})", path.display());
            OpenedSettings {
                settings: Err(bad(why, None)),
                keep_file: false,
            }
        }
    }
}

/// Where a settings file stops reading, for the picker screen. The parser's
/// own words ("unclosed array, expected `]`") go to the log.
fn settings_mistake(err: &toml::de::Error, text: &str) -> String {
    match err.span() {
        Some(span) => {
            let line = text[..span.start.min(text.len())].matches('\n').count() + 1;
            format!("the file has a mistake on line {line}")
        }
        None => "the file has a mistake in it".into(),
    }
}

impl DiscInfo {
    /// The language of the release's own text, by its name in English.
    pub fn language_name(&self) -> &'static str {
        legaia_translate::lift::source_build_for_exe(&self.executable)
            .and_then(|b| legaia_translate::language::by_code(b.lang))
            .map_or("English", |l| l.english)
    }

    /// The disc's build. A disc that validated always names one; the USA
    /// build answers for a hand-made value that does not.
    pub fn version(&self) -> legaia_prot::DiscVersion {
        legaia_prot::DiscVersion::from_executable(&self.executable)
            .unwrap_or(legaia_prot::DiscVersion::Usa)
    }

    /// `true` for a build the engine runs through a relocation map rather
    /// than natively: experimental, and not a base for USA disc patches.
    pub fn is_experimental(&self) -> bool {
        self.version().support() == legaia_prot::Support::Experimental
    }
}

/// A disc image that passed [`validate_disc`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscInfo {
    /// The path as chosen (kept as-is so a `.cue` stays a `.cue`).
    pub path: PathBuf,
    /// The raw `.bin` the engine reads (`path` itself unless it was a cue).
    pub bin: PathBuf,
    /// `SYSTEM.CNF`'s boot executable.
    pub executable: String,
    /// Whether it is the release as it shipped, patched or translated.
    pub text: DiscText,
}

/// Why a disc cannot be used, phrased for the picker screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscProblem {
    /// No disc has been chosen yet (first run).
    NotSet,
    /// The settings file exists but is unreadable or malformed; `kept` is
    /// where [`open_settings`] moved it (`None`: it stays and is not
    /// written over).
    BadSettings {
        path: PathBuf,
        why: String,
        kept: Option<PathBuf>,
    },
    /// No file at this path.
    Missing(PathBuf),
    /// The remembered disc's file is gone (moved, renamed, drive unplugged).
    Moved(PathBuf),
    /// The file exists but is not a readable Mode2/2352 PlayStation image.
    /// `fix` says what to choose instead when the file was recognised (a
    /// 2048-byte `.iso`, a `.chd`, an archive: `psx_iso::sniff`).
    Unreadable {
        path: PathBuf,
        reason: String,
        fix: Option<String>,
    },
    /// A readable disc image, but not a Legend of Legaia disc the engine
    /// runs. `fix` is what to do instead when the reason has one of its own
    /// (a program no release boots: the discs that play; not a game disc at
    /// all).
    WrongDisc {
        path: PathBuf,
        reason: String,
        fix: Option<String>,
    },
    /// Legend of Legaia, but a release the engine does not start (Spain,
    /// English Europe, Japan): named for what it is, not as another game.
    OtherRelease {
        path: PathBuf,
        version: legaia_prot::DiscVersion,
    },
}

impl DiscProblem {
    /// What is wrong, without the file's name or what to do about it.
    pub fn why(&self) -> String {
        match self {
            Self::Unreadable { reason, .. } | Self::WrongDisc { reason, .. } => {
                reason.trim_end_matches('.').to_string()
            }
            Self::OtherRelease { version, .. } => Self::other_release_why(*version),
            other => other.to_string(),
        }
    }

    /// What to do about a release the engine does not start: what still
    /// works with it, then the discs that play.
    pub fn other_release_fix(version: legaia_prot::DiscVersion) -> String {
        match version.support() {
            legaia_prot::Support::ExtractOnly => format!(
                "Legaia Explorer can still browse it. {}",
                legaia_prot::PLAYABLE_RELEASES
            ),
            _ => legaia_prot::PLAYABLE_RELEASES.to_string(),
        }
    }

    /// The release clause for [`Self::OtherRelease`]: the build by its
    /// region and the serial printed on its case.
    pub fn other_release_why(version: legaia_prot::DiscVersion) -> String {
        format!(
            "it is the release for {} ({})",
            version.name(),
            version.serial()
        )
    }
}

impl fmt::Display for DiscProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiscProblem::NotSet => {
                write!(f, "Choose your Legend of Legaia disc image to start.")
            }
            DiscProblem::BadSettings { path, why, kept } => write!(
                f,
                "{} Choose the disc again.",
                legaia_app_theme::settings_file::set_aside_notice(path, why, kept.as_deref())
            ),
            DiscProblem::Missing(p) => write!(f, "There is no file at {}", p.display()),
            DiscProblem::Moved(p) => write!(
                f,
                "The disc image used last time is no longer there: {}",
                p.display()
            ),
            DiscProblem::Unreadable { path, reason, fix } => {
                write!(f, "{} is not a usable disc image: {reason}", path.display())?;
                if fix.is_some() && !reason.trim_end().ends_with(['.', '!', '?']) {
                    f.write_str(".")?;
                }
                match fix {
                    Some(fix) => write!(f, " {fix}"),
                    None => Ok(()),
                }
            }
            DiscProblem::WrongDisc { path, reason, fix } => {
                write!(f, "{} is not Legend of Legaia: {reason}", path.display())?;
                if fix.is_some() && !reason.trim_end().ends_with(['.', '!', '?']) {
                    f.write_str(".")?;
                }
                match fix {
                    Some(fix) => write!(f, " {fix}"),
                    None => Ok(()),
                }
            }
            DiscProblem::OtherRelease { path, version } => write!(
                f,
                "{} is Legend of Legaia, but {}, which the engine does not run. {}",
                path.display(),
                Self::other_release_why(*version),
                Self::other_release_fix(*version)
            ),
        }
    }
}

/// Check that `path` is a Legend of Legaia disc image the engine can boot:
/// the USA disc, or a build [`legaia_prot::DiscVersion::plays`] names. Opens the image through the same reader the game uses, so a disc
/// that passes here is one [`legaia_engine_session::native::NativeSession::open_disc`] accepts.
pub fn validate_disc(path: &Path) -> std::result::Result<DiscInfo, DiscProblem> {
    use legaia_engine_scene::vfs::Vfs;

    if !path.exists() {
        return Err(DiscProblem::Missing(path.to_path_buf()));
    }
    // A typed relative path is made absolute against the directory it was
    // typed in: the game runs in the data directory, where it would not
    // resolve, and the remembered path must survive a different start
    // directory.
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let path = absolute.as_path();
    let unreadable = |reason: String| DiscProblem::Unreadable {
        path: path.to_path_buf(),
        reason,
        fix: None,
    };
    let wrong = |reason: String, fix: Option<&str>| DiscProblem::WrongDisc {
        path: path.to_path_buf(),
        reason,
        fix: fix.map(str::to_string),
    };
    let damaged = |reason: String| DiscProblem::Unreadable {
        path: path.to_path_buf(),
        reason,
        fix: Some(legaia_app_theme::disc_text::DAMAGED_FIX.into()),
    };
    if path.is_dir() {
        return Err(unreadable(
            "it is a folder; choose the .bin (or .cue) file".into(),
        ));
    }
    // A file the reader would refuse is named for what it is (a 2048-byte
    // .iso, a .chd, a zip, a .cue whose .bin was renamed) rather than with
    // the reader's terminal message, which repeats the path and talks
    // sector layouts.
    if let Some(d) = psx_iso::sniff::diagnose_path(path) {
        return Err(DiscProblem::Unreadable {
            path: path.to_path_buf(),
            reason: d.what,
            fix: Some(d.fix),
        });
    }
    let bin = psx_iso::raw::resolve_disc_path(path).map_err(|e| unreadable(e.to_string()))?;
    if let Some(reason) = image_cut_short(&bin) {
        return Err(DiscProblem::Unreadable {
            path: path.to_path_buf(),
            reason,
            fix: Some(legaia_app_theme::disc_text::INCOMPLETE_FIX.into()),
        });
    }
    // The reader's own chain repeats the path the message already names;
    // its root cause is the part a player can act on.
    let vfs = legaia_engine_scene::vfs::DiscVfs::open(&bin).map_err(|e| {
        unreadable(format!(
            "it could not be read as a disc ({})",
            e.root_cause()
        ))
    })?;
    let cnf = vfs.read("SYSTEM.CNF").map_err(|_| {
        wrong(
            "it is not a PlayStation game disc (it has no SYSTEM.CNF boot file)".into(),
            Some("Choose the image of your Legend of Legaia game disc."),
        )
    })?;
    let detected = psx_iso::region::parse(&cnf).map_err(|e| {
        damaged(format!(
            "its boot file SYSTEM.CNF does not name a program ({})",
            e.root_cause()
        ))
    })?;
    // The build decides: the USA disc and a build with a measured relocation
    // map play; any other is named for what it is.
    let version = legaia_prot::DiscVersion::from_executable(&detected.executable);
    let plays = version.is_some_and(legaia_prot::DiscVersion::plays);
    if !plays {
        return Err(match version {
            Some(version) => DiscProblem::OtherRelease {
                path: path.to_path_buf(),
                version,
            },
            None => wrong(
                format!(
                    "it is the {} release ({}), not a Legend of Legaia disc the engine knows",
                    detected.region.name(),
                    detected.executable,
                ),
                Some(legaia_prot::PLAYABLE_RELEASES),
            ),
        });
    }
    if !vfs.exists("PROT.DAT") {
        return Err(damaged(
            "PROT.DAT, the file that holds the game's data, is missing from it".into(),
        ));
    }
    // A mapped build answers this read with its own program laid out at the
    // USA addresses, which is what every table reader is then handed.
    let program = &detected.executable;
    let exe = vfs.read(USA_EXECUTABLE).map_err(|e| {
        if program.eq_ignore_ascii_case(USA_EXECUTABLE) {
            damaged(format!(
                "its game program {program} cannot be read ({})",
                e.root_cause()
            ))
        } else {
            // A patch that keeps the program's size plays (the Portuguese
            // translation of the Spanish disc is one); this one does not.
            DiscProblem::Unreadable {
                path: path.to_path_buf(),
                reason: format!("its game program {program} was changed in size by a patch."),
                fix: Some("Use the unpatched disc, or a patch made for the USA disc.".into()),
            }
        }
    })?;
    if !exe.starts_with(b"PS-X EXE") {
        return Err(damaged(format!(
            "its game program {program} is damaged (it is not a PlayStation program)"
        )));
    }
    Ok(DiscInfo {
        path: path.to_path_buf(),
        bin,
        text: patch::disc_text(&exe, &detected.executable),
        executable: detected.executable,
    })
}

/// How `bin` falls short of the disc its own file table describes, when a
/// copy or a download stopped early. Any other read failure is `None`: the
/// reader that follows reports it.
fn image_cut_short(bin: &Path) -> Option<String> {
    use legaia_app_theme::disc_text;
    use psx_iso::iso9660;

    let cut = |e: anyhow::Error| {
        e.chain()
            .any(disc_text::is_short_read)
            .then(|| disc_text::CUT_SHORT.to_string())
    };
    let mut disc = psx_iso::raw::RawDisc::open(bin).ok()?;
    let vol = match iso9660::read_volume(&mut disc) {
        Ok(v) => v,
        Err(e) => return cut(e),
    };
    let files = match iso9660::walk_files(&mut disc, &vol.root) {
        Ok(f) => f,
        Err(e) => return cut(e),
    };
    let needed = disc_text::sectors_needed(files.iter().map(|(_, f)| (f.lba, f.size)));
    disc_text::incomplete_image(std::fs::metadata(bin).ok()?.len(), needed)
}

/// The folder the game was unpacked into, where a player sees *Legend of
/// Legaia* itself: not the `command-line-tools` folder the engine runs from.
fn program_folder() -> Option<PathBuf> {
    portable::program_folder(&std::env::current_exe().ok()?)
}

/// The folders [`find_disc`] looks in on a first run: the program's own
/// folder (the release archive, a disc beside the game), then the places a
/// downloaded dump lands. Nothing else on the machine is read, and nothing
/// is written.
pub fn disc_search_dirs() -> Vec<PathBuf> {
    let exe_dir = program_folder();
    // A desktop with no user-dirs configuration reports no Downloads.
    let home = dirs::home_dir();
    let mut dirs: Vec<PathBuf> = [
        exe_dir,
        dirs::download_dir().or_else(|| home.as_ref().map(|h| h.join("Downloads"))),
        dirs::desktop_dir().or_else(|| home.as_ref().map(|h| h.join("Desktop"))),
        dirs::document_dir().or_else(|| home.as_ref().map(|h| h.join("Documents"))),
        home.clone(),
    ]
    .into_iter()
    .flatten()
    .collect();
    dirs.dedup();
    dirs
}

/// How many entries of one folder the finder reads
/// (`legaia_app_theme::folder_list::FIND_ENTRY_LIMIT`).
const FIND_DISC_ENTRY_LIMIT: usize = legaia_app_theme::folder_list::FIND_ENTRY_LIMIT;
/// How many candidates [`find_disc`] checks with `validate`.
const FIND_DISC_CANDIDATE_LIMIT: usize = 12;

/// A disc image in `dirs` (each folder and its direct subfolders) that passes
/// `validate` ([`validate_disc`] in the binary). Offered, never adopted, on a
/// first run, so a player who already has the dump in Downloads presses
/// Enter instead of hunting through a file dialog. Only files named for the
/// game are checked (`legaia_app_theme::folder_list::find_dumps`, the search
/// Explorer's first run makes too). A `.cue` is preferred to the `.bin`
/// beside it, and the USA disc ([`USA_EXECUTABLE`]) to any other release
/// found beside it: a folder of dumps that sorts *Legend of Legaia
/// (France)* first still offers the disc the game is built on.
pub fn find_disc(
    dirs: &[PathBuf],
    validate: impl Fn(&Path) -> std::result::Result<DiscInfo, DiscProblem>,
) -> Option<DiscInfo> {
    let mut first = None;
    for p in legaia_app_theme::folder_list::find_dumps(dirs, FIND_DISC_CANDIDATE_LIMIT) {
        let Ok(info) = validate(&p) else { continue };
        if info.executable == USA_EXECUTABLE {
            return Some(info);
        }
        first.get_or_insert(info);
    }
    first
}

/// The remembered disc `missing` under its own file name in `dirs` (each
/// folder, then each one's direct subfolders), passing `validate`: a dump
/// moved from Downloads into Documents, or into a folder of its own, is
/// offered back without a hunt (`legaia_app_theme::folder_list::find_moved`,
/// the search Explorer makes for the disc it opened last). A renamed file is
/// left to [`find_disc`].
pub fn find_moved_disc(
    missing: &Path,
    dirs: &[PathBuf],
    validate: impl Fn(&Path) -> std::result::Result<DiscInfo, DiscProblem>,
) -> Option<DiscInfo> {
    legaia_app_theme::folder_list::find_moved(missing, dirs, |p| validate(p).ok())
}

/// What one row of the disc finder's folder listing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderEntryKind {
    /// A folder to open.
    Folder,
    /// A file the finder takes: a `.bin` or `.cue` to try as the disc, or
    /// the memory card or expansion pack it was opened for.
    File,
}

/// One row of [`list_disc_folder`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEntry {
    pub path: PathBuf,
    pub name: String,
    pub kind: FolderEntryKind,
}

/// The folders and disc images (`folder_list::DISC_FILES`) in `dir`, for the
/// launcher's own disc finder: the list a controller can work, where the
/// desktop's file dialog takes a mouse or a keyboard. Folders come first,
/// then the images, each by name ignoring case; hidden entries (a leading
/// `.`) and every other file are left out. A `.cue` beside its `.bin` is
/// one row, the `.bin` (`folder_list::fold_cue_pairs`). Reads at most as many entries as
/// [`find_disc`] does from one folder.
pub fn list_disc_folder(dir: &Path) -> std::io::Result<Vec<FolderEntry>> {
    list_finder_folder(dir, legaia_app_theme::folder_list::DISC_FILES)
}

/// The folders and the files with one of `extensions` in `dir`, as
/// [`list_disc_folder`] lists disc images: the finder's listing for a memory
/// card or an expansion pack (`legaia_app_theme::folder_list`, the listing
/// Explorer's file browser shares).
pub fn list_finder_folder(dir: &Path, extensions: &[&str]) -> std::io::Result<Vec<FolderEntry>> {
    use legaia_app_theme::folder_list;
    let mut entries = folder_list::list(dir, extensions, FIND_DISC_ENTRY_LIMIT)?;
    if extensions.contains(&"cue") {
        entries = folder_list::fold_cue_pairs(entries);
    }
    Ok(entries
        .into_iter()
        .map(|e| FolderEntry {
            kind: match e.kind {
                folder_list::EntryKind::Folder => FolderEntryKind::Folder,
                folder_list::EntryKind::File => FolderEntryKind::File,
            },
            path: e.path,
            name: e.name,
        })
        .collect())
}

/// The folder the disc finder opens on: the folder of the disc in use (or
/// the one last remembered), else Downloads, else the home folder.
pub fn disc_finder_start(remembered: Option<&Path>) -> Option<PathBuf> {
    let home = dirs::home_dir();
    remembered
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .filter(|d| d.is_dir())
        .or_else(|| {
            dirs::download_dir()
                .or_else(|| home.as_ref().map(|h| h.join("Downloads")))
                .filter(|d| d.is_dir())
        })
        .or(home)
}

/// The places the disc finder lists under its folder, each a folder that
/// exists: the home folder, Downloads, Desktop, Documents, the program's own
/// folder, then the top of every drive (`C:\` and on, on Windows; `/`, and
/// the removable drives under `/media` and `/run/media`, elsewhere).
pub fn disc_finder_places() -> Vec<(String, PathBuf)> {
    let home = dirs::home_dir();
    let mut places: Vec<(String, PathBuf)> = Vec::new();
    let mut add = |label: &str, dir: Option<PathBuf>| {
        if let Some(d) = dir.filter(|d| d.is_dir())
            && !places.iter().any(|(_, p)| *p == d)
        {
            places.push((label.to_string(), d));
        }
    };
    add("Home folder", home.clone());
    add(
        "Downloads",
        dirs::download_dir().or_else(|| home.as_ref().map(|h| h.join("Downloads"))),
    );
    add(
        "Desktop",
        dirs::desktop_dir().or_else(|| home.as_ref().map(|h| h.join("Desktop"))),
    );
    add(
        "Documents",
        dirs::document_dir().or_else(|| home.as_ref().map(|h| h.join("Documents"))),
    );
    add("This program's folder", program_folder());
    for (label, dir) in legaia_app_theme::folder_list::drive_places() {
        add(&label, Some(dir));
    }
    places
}

/// The folders where the common emulators keep their memory cards, each
/// one that exists, for the memory card finder's places: DuckStation's
/// `memcards`, Mednafen's `sav`, RetroArch's `saves`, and ePSXe's
/// `memcards` beside a Windows install in the usual place.
pub fn card_finder_places() -> Vec<(String, PathBuf)> {
    let home = dirs::home_dir();
    let data = dirs::data_dir();
    let config = dirs::config_dir();
    let docs = dirs::document_dir().or_else(|| home.as_ref().map(|h| h.join("Documents")));
    let candidates: [(&str, Option<PathBuf>); 7] = [
        (
            "DuckStation cards",
            data.as_ref()
                .map(|d| d.join("duckstation").join("memcards")),
        ),
        (
            "DuckStation cards",
            docs.as_ref()
                .map(|d| d.join("DuckStation").join("memcards")),
        ),
        (
            "DuckStation cards",
            home.as_ref().map(|h| {
                h.join("Library/Application Support/DuckStation")
                    .join("memcards")
            }),
        ),
        (
            "Mednafen saves",
            home.as_ref().map(|h| h.join(".mednafen").join("sav")),
        ),
        (
            "RetroArch saves",
            config.as_ref().map(|c| c.join("retroarch").join("saves")),
        ),
        (
            "RetroArch saves",
            data.as_ref().map(|d| d.join("RetroArch").join("saves")),
        ),
        (
            "ePSXe cards",
            cfg!(windows).then(|| PathBuf::from(r"C:\ePSXe\memcards")),
        ),
    ];
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for (label, dir) in candidates {
        if let Some(d) = dir.filter(|d| d.is_dir())
            && !out.iter().any(|(_, p)| *p == d)
        {
            out.push((label.to_string(), d));
        }
    }
    out
}

/// The disc images Legaia Explorer opened, newest first, from its settings
/// file's text (`settings.json`: `last_source`, then `recent`): what a first
/// run of the game tries before it searches the usual folders, so a disc
/// opened in Explorer is not hunted for a second time. Extracted folders
/// and anything that is not a disc image are left out.
pub fn explorer_discs_from_json(text: &str) -> Vec<PathBuf> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = Vec::new();
    let last = v.get("last_source").and_then(|s| s.as_str());
    let recent = v
        .get("recent")
        .and_then(|r| r.as_array())
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str());
    let whole = |p: &str| {
        let p = Path::new(p);
        // A portable folder's file names what is in the folder relative to it.
        portable::root().map_or(p.to_path_buf(), |r| portable::loaded_path(r, p))
    };
    for p in last.into_iter().chain(recent).map(whole) {
        let disc = legaia_app_theme::folder_list::has_extension(
            &p,
            legaia_app_theme::folder_list::DISC_IMAGES,
        );
        if disc && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Legaia Explorer's settings file (`legaia-explorer/settings.json` in the
/// platform config dir, or in a portable program folder's data), the file [`explorer_discs_from_json`] reads.
pub fn explorer_settings_path() -> Option<PathBuf> {
    portable::dir("legaia-explorer")
        .or_else(|| dirs::config_dir().map(|d| d.join("legaia-explorer")))
        .map(|d| d.join("settings.json"))
}

/// The first disc Legaia Explorer opened that passes `validate`
/// ([`validate_disc`] in the binary).
pub fn explorer_disc(
    settings_text: Option<&str>,
    validate: impl Fn(&Path) -> std::result::Result<DiscInfo, DiscProblem>,
) -> Option<DiscInfo> {
    explorer_discs_from_json(settings_text?)
        .iter()
        .take(FIND_DISC_CANDIDATE_LIMIT)
        .find_map(|p| validate(p).ok())
}

/// What the launcher does on start-up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchDecision {
    /// The remembered disc is good: start the game on it.
    Play(DiscInfo),
    /// Show the picker, with this reason on screen.
    Prompt(DiscProblem),
}

/// Decide from the loaded settings (or the problem loading them,
/// [`open_settings`]) whether to play straight away. `validate` is
/// [`validate_disc`] in the binary and a stub in tests.
pub fn decide(
    settings: std::result::Result<LauncherSettings, DiscProblem>,
    validate: impl Fn(&Path) -> std::result::Result<DiscInfo, DiscProblem>,
) -> LaunchDecision {
    let settings = match settings {
        Ok(s) => s,
        Err(p) => return LaunchDecision::Prompt(p),
    };
    let Some(disc) = settings.disc else {
        return LaunchDecision::Prompt(DiscProblem::NotSet);
    };
    match validate(&disc) {
        Ok(info) => LaunchDecision::Play(info),
        // A remembered path that vanished reads as "moved", not "mistyped".
        Err(DiscProblem::Missing(p)) => LaunchDecision::Prompt(DiscProblem::Moved(p)),
        Err(p) => LaunchDecision::Prompt(p),
    }
}

/// Remember `info` as the disc to boot next time (and the newest recent disc).
/// A settings file that does not parse is an error, not replaced.
pub fn remember(settings_file: &Path, info: &DiscInfo) -> Result<()> {
    let mut s = LauncherSettings::load(settings_file)?;
    s.remember_disc(&info.path);
    s.save(settings_file)
}

/// The recent disc after [`LauncherSettings::disc`] in
/// [`LauncherSettings::recent_discs`] that still validates, wrapping round
/// the list: what *Choose disc*'s second action steps to. When the current
/// disc itself no longer validates the walk starts at the newest entry. Stepping does not
/// reorder the list (only [`LauncherSettings::remember_disc`] does), so
/// repeated steps visit every remembered disc in turn.
pub fn next_recent_disc(
    settings: &LauncherSettings,
    validate: impl Fn(&Path) -> std::result::Result<DiscInfo, DiscProblem>,
) -> Option<DiscInfo> {
    let list = &settings.recent_discs;
    let cur = settings.disc.as_deref();
    // From a current disc that no longer validates (moved, unplugged) the
    // newest good disc comes first.
    let start = cur
        .filter(|c| validate(c).is_ok())
        .and_then(|c| list.iter().position(|p| p == c))
        .map_or(0, |i| i + 1);
    (0..list.len())
        .map(|k| list[(start + k) % list.len()].as_path())
        .filter(|p| Some(*p) != cur)
        .find_map(|p| validate(p).ok())
}

/// The remembered card after [`LauncherSettings::card`] in
/// [`LauncherSettings::recent_cards`] that still mounts: what *Saves
/// folder*'s second action steps to. With no card mounted (or one not in
/// the list) the walk starts at the newest. It does not wrap: past the
/// oldest card the answer is `None`, and the caller offers a file dialog,
/// so every step either mounts a card used before or asks for a new one.
/// Stepping does not reorder the list ([`LauncherSettings::remember_card`]
/// does, for a card chosen from a file).
pub fn next_recent_card(
    settings: &LauncherSettings,
    inspect: impl Fn(&Path) -> std::result::Result<CardInfo, String>,
) -> Option<CardInfo> {
    let list = &settings.recent_cards;
    let cur = settings.card.as_deref();
    let start = cur
        .and_then(|c| list.iter().position(|p| p == c))
        .map_or(0, |i| i + 1);
    list[start.min(list.len())..]
        .iter()
        .map(PathBuf::as_path)
        .filter(|p| Some(*p) != cur)
        .find_map(|p| inspect(p).ok())
}

/// The `play-window` argument list a launcher start boots: the title screen
/// (`--boot-ui`) on the validated disc. Everything else keeps its default.
pub fn play_args(info: &DiscInfo) -> Vec<std::ffi::OsString> {
    vec![
        "play-window".into(),
        "--disc".into(),
        info.bin.clone().into_os_string(),
        "--boot-ui".into(),
    ]
}

/// [`play_args`] plus the launch switches `settings` turns on.
pub fn play_args_with(info: &DiscInfo, settings: &LauncherSettings) -> Vec<std::ffi::OsString> {
    let mut args = play_args(info);
    // The pack is the player's own choice of content, not a port switch, so
    // it rides with `--retail` too.
    for pack in settings.enabled_packs() {
        args.push("--expansion".into());
        args.push(pack.into_os_string());
    }
    // The memory card is the player's own saves: it rides with `--retail`
    // too.
    if let Some(card) = &settings.card {
        args.push("--card".into());
        args.push(card.clone().into_os_string());
    }
    if settings.switches.psx_render {
        args.push("--psx-render".into());
    }
    if settings.switches.retail {
        // `--retail` holds the two switches below off itself, and clap
        // refuses them beside it.
        args.push("--retail".into());
        return args;
    }
    if settings.switches.no_entry_pulse {
        args.push("--no-entry-pulse".into());
    }
    if settings.switches.no_smooth_motion {
        args.push("--no-smooth-motion".into());
    }
    if settings.switches.load_pauses {
        args.push("--load-pauses".into());
    }
    if settings.switches.no_instant_controls {
        args.push("--no-instant-controls".into());
    }
    if settings.switches.arts_saved_list {
        args.push("--arts-saved-list".into());
    }
    if settings.switches.smart_monsters {
        args.push("--smart-monsters".into());
    }
    if settings.switches.no_shiny_seru {
        args.push("--no-shiny-seru".into());
    }
    if settings.switches.flee_exp {
        args.push("--flee-exp".into());
    }
    if let Some(rate) = settings
        .switches
        .exp_rate_permille
        .filter(|&r| r != EXP_RATE_RETAIL)
    {
        args.push("--exp-rate".into());
        args.push(format!("{}", f64::from(rate) / 1000.0).into());
    }
    if let Some(rate) = settings
        .switches
        .gold_rate_permille
        .filter(|&r| r != GOLD_RATE_RETAIL)
    {
        args.push("--gold-rate".into());
        args.push(format!("{}", f64::from(rate) / 1000.0).into());
    }
    if settings.switches.no_fortress_encounter_fix {
        args.push("--no-fortress-encounter-fix".into());
    }
    if settings.switches.no_tetsu_spar_fix {
        args.push("--no-tetsu-spar-fix".into());
    }
    if settings.switches.no_enemy_item_cursor_fix {
        args.push("--no-enemy-item-cursor-fix".into());
    }
    if settings.switches.jewel_fix {
        args.push("--jewel-fix".into());
    }
    if settings.switches.no_hp_readout_guard {
        args.push("--no-hp-readout-guard".into());
    }
    if settings.switches.no_stone_scale_fix {
        args.push("--no-stone-scale-fix".into());
    }
    if settings.switches.no_bio_castle_approach {
        args.push("--no-bio-castle-approach".into());
    }
    if settings.switches.heal_numerals {
        args.push("--heal-numerals".into());
    }
    // `--flag=value`, so a negative AP is never read as a flag.
    let mut kv = |flag: &str, v: String| args.push(format!("--{flag}={v}").into());
    if let Some(ap) = settings
        .switches
        .spirit_ap
        .filter(|&v| v != SPIRIT_AP_RETAIL)
    {
        kv("spirit-ap", ap.to_string());
    }
    if let Some(ap) = settings
        .switches
        .damage_ap
        .filter(|&v| v != DAMAGE_AP_RETAIL)
    {
        kv("damage-ap", ap.to_string());
    }
    if let Some(p) = settings.switches.seru_catch_pct {
        kv("seru-catch-rate", p.to_string());
    }
    if let Some(m) = settings
        .switches
        .enemy_attack_permille
        .filter(|&v| v != SCALE_RETAIL)
    {
        kv("enemy-attack-count", (f64::from(m) / 1000.0).to_string());
    }
    if let Some(m) = settings
        .switches
        .enemy_stat_permille
        .filter(|&v| v != SCALE_RETAIL)
    {
        kv("enemy-stat-scale", (f64::from(m) / 1000.0).to_string());
    }
    if settings.switches.equipment_drops {
        args.push("--equipment-drops".into());
    }
    if settings.switches.save_anywhere {
        args.push("--save-anywhere".into());
    }
    if settings.switches.action_movement {
        args.push("--action-movement".into());
    }
    args
}

/// [`play_args_with`] starting on the save in `save_file` instead of the
/// title screen: the Recent page's *Continue*.
pub fn play_args_continuing(
    info: &DiscInfo,
    settings: &LauncherSettings,
    save_file: &Path,
) -> Vec<std::ffi::OsString> {
    let mut args = play_args_with(info, settings);
    args.retain(|a| a != "--boot-ui");
    args.push("--resume-save".into());
    args.push(save_file.into());
    args
}

/// The file extensions of the memory-card containers the game mounts
/// (`legaia_save::emu::detect`): raw `.mcr` / `.mcd` / `.srm`, DexDrive
/// `.gme`, single-save `.mcs`.
pub const CARD_EXTENSIONS: [&str; 5] = ["mcr", "mcd", "srm", "gme", "mcs"];

/// Whether `path` names a memory-card container by its extension (a dropped
/// file is routed by this before it is read).
pub fn is_card_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| CARD_EXTENSIONS.iter().any(|c| c.eq_ignore_ascii_case(e)))
}

/// Whether `path` names an exported session save (`.lgsf`, the file the
/// play window's *Export session* writes and `--resume-save` reads) by its
/// extension.
pub fn is_session_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("lgsf"))
}

/// Check a session save the launcher was handed: it parses as an LGSF file
/// and names the scene it resumes in, so `--resume-save` can land it without
/// `--scene`. Answers that scene.
pub fn inspect_session(path: &Path) -> std::result::Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read it ({e})"))?;
    let (_, resume) = legaia_save::SaveFile::parse_with_resume(&bytes).map_err(|e| {
        log::info!("launcher: {}: {e:#}", path.display());
        String::from("not a session save the game wrote")
    })?;
    if resume.scene.is_empty() {
        return Err("it names no scene to resume in".into());
    }
    Ok(resume.scene)
}

/// A memory card the launcher checked ([`inspect_card`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardInfo {
    /// The card file, absolute (the game runs in the data directory).
    pub path: PathBuf,
    /// The container format's label (`mcr`, `gme`, `mcs`).
    pub format: &'static str,
    /// How many Legend of Legaia saves the game would list on it: the
    /// blocks `MountedCard::save_at` resumes.
    pub saves: usize,
}

/// Mount `path` the way the game will (`MountedCard::open`) and count the
/// saves its load screen would list. The error is a sentence for the help
/// box.
pub fn inspect_card(path: &Path) -> std::result::Result<CardInfo, String> {
    if !path.exists() {
        return Err(format!("There is no file at {}.", path.display()));
    }
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    // The reader's first clause, as a sentence: its advice ("expected a raw
    // .mcr ...") is the launcher's own line under it.
    let card = legaia_save::emu::MountedCard::open(&path).map_err(|e| {
        let root = e.root_cause().to_string();
        let head = root
            .split(" - ")
            .next()
            .and_then(|h| h.split(". ").next())
            .unwrap_or(&root)
            .trim_end_matches('.');
        let mut s = head.chars();
        let first = s.next().map(|c| c.to_uppercase().collect::<String>());
        format!("{}{}.", first.unwrap_or_default(), s.as_str())
    })?;
    let saves = (0..15u8).filter(|&c| card.save_at(c).is_some()).count();
    Ok(CardInfo {
        path,
        format: card.view.format.label(),
        saves,
    })
}

/// The game's own memory card's file in its save directory; the window
/// mounts it in port 1. The launcher's Recent page lists the saves on it.
pub const PORT_ONE_CARD_FILE: &str = "memcard1.mcr";
/// The save directory the launcher starts the game with, relative to
/// [`data_dir`].
pub const SAVES_DIR: &str = "saves";

/// The game's own card, relative to [`data_dir`] (the game's working
/// directory).
pub fn own_card_path() -> PathBuf {
    Path::new(SAVES_DIR).join(PORT_ONE_CARD_FILE)
}

/// The game's quick-save slot (`Page Up` in the game), where a launcher-run
/// game writes it: the saves folder of the data directory.
pub fn quick_save_path() -> PathBuf {
    Path::new(SAVES_DIR).join(legaia_engine_session::quick_save::QUICK_SAVE_FILE)
}

/// The quick-save slot, when it holds a game that can be continued: the
/// place it was written in (the banner name, else the scene) and how long
/// ago (`"5 min ago"`), for the Recent page.
pub fn quick_save_summary(path: &Path) -> Option<(String, String)> {
    let bytes = std::fs::read(path).ok()?;
    let (_, resume) = legaia_save::SaveFile::parse_with_resume(&bytes).ok()?;
    if resume.scene.is_empty() {
        return None;
    }
    let place = if resume.location.is_empty() {
        resume.scene
    } else {
        resume.location
    };
    let age = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map_or_else(String::new, |d| {
            legaia_engine_session::quick_save::age_words(d.as_secs())
        });
    Some((place, age))
}

/// One save on a card, as the launcher's Recent page lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveRow {
    /// The card the save is on.
    pub card: PathBuf,
    /// The block's grid cell on that card (`MountedCard::save_at`).
    pub cell: u8,
    /// The number the save's filename carries, what the game's load screen
    /// shows it under (`None` for a save filed under no number).
    pub number: Option<usize>,
    /// The party leader's display name.
    pub name: String,
    pub level: u8,
    /// Where the save was written (the banner name, else the scene label).
    pub location: String,
    pub play_time_seconds: u32,
}

impl SaveRow {
    /// `H:MM:SS`, or empty for a save that kept no play time.
    pub fn play_time(&self) -> String {
        if self.play_time_seconds == 0 {
            return String::new();
        }
        let t = self.play_time_seconds;
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    }
}

/// Every Legend of Legaia save on the card at `path`, in grid order. A card
/// that does not mount lists nothing.
pub fn list_saves(path: &Path) -> Vec<SaveRow> {
    let Ok(card) = legaia_save::emu::MountedCard::open(path) else {
        return Vec::new();
    };
    // Another game's file on the same card reads as a nonsense party.
    let Ok(saves) = card.view.saves(&card.bytes) else {
        return Vec::new();
    };
    saves
        .iter()
        .filter(|s| s.is_legaia())
        .filter_map(|s| {
            let cell = s.block.checked_sub(1)?;
            let (sf, resume) = card.save_at(cell)?;
            let leader = sf.leader_summary()?;
            let location = if resume.location.is_empty() {
                resume.scene.clone()
            } else {
                resume.location.clone()
            };
            Some(SaveRow {
                card: path.to_path_buf(),
                cell,
                number: card.save_number_of_block(cell + 1),
                name: leader.name,
                level: leader.level,
                location,
                play_time_seconds: sf.ext_v2.play_time_seconds,
            })
        })
        .collect()
}

/// Write the save in `cell` of the card at `card` to `dest` as the LGSF file
/// `--resume-save` reads: what the Recent page's *Continue* starts the game
/// on, leaving the card itself alone.
pub fn write_continue_file(card: &Path, cell: u8, dest: &Path) -> Result<()> {
    let card = legaia_save::emu::MountedCard::open(card)
        .with_context(|| format!("mount {}", card.display()))?;
    let (sf, resume) = card
        .save_at(cell)
        .with_context(|| format!("no save in block {}", cell + 1))?;
    std::fs::write(dest, sf.write_with_resume(&resume))
        .with_context(|| format!("write {}", dest.display()))
}

/// An expansion pack the launcher checked ([`inspect_expansion`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpansionInfo {
    /// The pack folder or `.lxpack` file, as the game is given it.
    pub path: PathBuf,
    pub id: String,
    pub name: String,
    /// The label for narrow places: the manifest's `short_name`, else its
    /// name (`PackManifest::short_label`).
    pub short_name: String,
    pub version: String,
    /// `authors`, joined.
    pub authors: String,
    /// The manifest's description.
    pub description: String,
    /// The pack format the pack is written in, and the oldest engine it
    /// needs.
    pub schema: u32,
    pub min_engine: Option<String>,
    /// The cover image's path in the pack, when it has one.
    pub cover: Option<String>,
    /// The validator's errors (`file: field: message`); a pack with any is
    /// not playable.
    pub errors: Vec<String>,
    /// How many warnings the validator raised.
    pub warnings: usize,
    /// The party the pack plays as (`party.toml`), as the line a library
    /// shows before boot (`Plays as Gi (Vahn), ...`); `None` for the retail
    /// party.
    pub party: Option<String>,
}

impl ExpansionInfo {
    /// The pack loads: the validator found no error.
    pub fn playable(&self) -> bool {
        self.errors.is_empty()
    }

    /// `Name 0.1.0 by Authors`.
    pub fn summary(&self) -> String {
        let mut s = format!("{} {}", self.name, self.version);
        if !self.authors.is_empty() {
            s.push_str(" by ");
            s.push_str(&self.authors);
        }
        s
    }
}

/// Where a chosen file names an expansion pack: an `.lxpack` bundle, a
/// pack folder, or the `pack.toml` inside one (a file dialog picks files,
/// so choosing a folder's manifest means the folder). `None` for anything
/// else.
pub fn expansion_pack_path(chosen: &Path) -> Option<PathBuf> {
    let is = |p: &Path, ext: &str| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext));
    if chosen.is_dir() {
        return chosen
            .join("pack.toml")
            .is_file()
            .then(|| chosen.to_path_buf());
    }
    if is(chosen, "lxpack") {
        return Some(chosen.to_path_buf());
    }
    if chosen
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("pack.toml"))
    {
        return chosen.parent().map(Path::to_path_buf);
    }
    None
}

/// Read and validate the pack at `path` (a folder or an `.lxpack`) the way
/// the game will: `Err` when it cannot be read at all, else its manifest
/// and every validator error.
pub fn inspect_expansion(path: &Path) -> std::result::Result<ExpansionInfo, String> {
    use legaia_expansion_format::validate::{Severity, validate_files};
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    // A bundle goes through the import gates the browser library uses, so a
    // damaged, newer-format or unsafe `.lxpack` says which.
    let files = if path.is_dir() {
        legaia_expansion_format::read_dir_files(&path).map_err(|e| format!("{e:#}"))?
    } else {
        let bytes = std::fs::read(&path).map_err(|e| format!("reading {}: {e}", path.display()))?;
        legaia_expansion_format::share::import_bundle(&bytes)
            .map_err(|e| e.message)?
            .files
    };
    let issues = validate_files(&files, None);
    let errors: Vec<String> = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| {
            if i.field.is_empty() {
                format!("{}: {}", i.path, i.message)
            } else {
                format!("{}: {}: {}", i.path, i.field, i.message)
            }
        })
        .collect();
    let warnings = issues.len() - errors.len();
    let pack = legaia_expansion_format::ExpansionPack::from_files(&files);
    let (id, name, short_name, version, authors, description, schema, min_engine, cover) =
        match &pack {
            Ok(p) => (
                p.manifest.id.clone(),
                p.manifest.name.clone(),
                p.manifest.short_label().to_string(),
                p.manifest.version.clone(),
                p.manifest.authors.join(", "),
                p.manifest.description.clone(),
                p.manifest.schema,
                p.manifest.min_engine.clone(),
                p.manifest
                    .cover
                    .clone()
                    .filter(|c| files.contains_key(c.as_str())),
            ),
            Err(_) => Default::default(),
        };
    let party = pack
        .as_ref()
        .ok()
        .and_then(|p| p.party.summary())
        .map(|s| s.line);
    let mut errors = errors;
    if let Err(e) = pack
        && errors.is_empty()
    {
        errors.push(format!("{e:#}"));
    }
    Ok(ExpansionInfo {
        path,
        id,
        name,
        short_name,
        version,
        authors,
        description,
        schema,
        min_engine,
        cover,
        errors,
        warnings,
        party,
    })
}

/// The folder installed expansion packs live in: `packs/` under the data
/// directory ([`data_dir`]). A pack is an `.lxpack` file or a pack folder
/// dropped there; `legaia-engine packs` lists them and `--expansion <id>`
/// finds one by its id.
pub fn packs_dir() -> Option<PathBuf> {
    data_dir().map(|d| d.join(PACKS_DIR))
}

/// [`packs_dir`]'s name under the data directory.
pub const PACKS_DIR: &str = "packs";

/// Every expansion pack in `dir` ([`expansion_pack_path`] accepts each
/// entry), checked, in file-name order. A pack that cannot be read at all
/// comes back as `Err((path, why))`. An absent directory is an empty list.
pub fn scan_packs(dir: &Path) -> Vec<std::result::Result<ExpansionInfo, (PathBuf, String)>> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter_map(|p| expansion_pack_path(&p).filter(|q| q == &p))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| inspect_expansion(&p).map_err(|e| (p, e)))
        .collect()
}

/// The packs that ship with the game: the release archive's `packs/`
/// folder beside it (`legaia_app_theme::release_layout::find_bundled_packs`,
/// walked up from the running executable). A `cargo build` finds the
/// checkout's own `packs/`. `None` when there is none.
pub fn bundled_packs_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let exe = exe.canonicalize().unwrap_or(exe);
    legaia_app_theme::release_layout::find_bundled_packs(&exe)
}

/// Every folder packs are found in, most personal first: the installed
/// packs folder ([`packs_dir`]), then the bundled one
/// ([`bundled_packs_dir`]). A folder named twice is listed once.
pub fn pack_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for d in [packs_dir(), bundled_packs_dir()].into_iter().flatten() {
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// Every pack in `dirs` ([`scan_packs`] over each, in order). A pack id
/// found in an earlier folder hides the same id in a later one, so an
/// installed copy of a pack outranks the copy the game ships with.
pub fn discover_packs(
    dirs: &[PathBuf],
) -> Vec<std::result::Result<ExpansionInfo, (PathBuf, String)>> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for d in dirs {
        for r in scan_packs(d) {
            if let Ok(info) = &r {
                if seen.contains(&info.id) {
                    continue;
                }
                seen.push(info.id.clone());
            }
            out.push(r);
        }
    }
    out
}

/// What `--expansion NAME` names: the path itself when it exists, else the
/// pack in the first of `dirs` whose manifest id is `NAME` (or whose file or
/// folder is called `NAME` / `NAME.lxpack`). `None` when nothing matches.
pub fn resolve_pack(name: &Path, dirs: &[PathBuf]) -> Option<PathBuf> {
    if name.exists() {
        return Some(name.to_path_buf());
    }
    let id = name.to_str()?;
    if !legaia_expansion_format::manifest::is_valid_pack_id(id) {
        return None;
    }
    dirs.iter().find_map(|dir| resolve_in(id, dir))
}

fn resolve_in(id: &str, dir: &Path) -> Option<PathBuf> {
    for candidate in [dir.join(id), dir.join(format!("{id}.lxpack"))] {
        if candidate.exists() && expansion_pack_path(&candidate).is_some() {
            return Some(candidate);
        }
    }
    scan_packs(dir)
        .into_iter()
        .flatten()
        .find(|i| i.id == id)
        .map(|i| i.path)
}

/// Install the `.lxpack` bundle at `bundle` (checked by
/// [`inspect_expansion`] as `id`) into the packs folder `dir` as
/// `<id>.lxpack`, so it stays playable after the download is moved or
/// deleted and the Mods page lists it. A newer copy of the same pack
/// replaces the older one. A bundle already in one of `installed_dirs`, or a
/// pack folder (a creator's working copy, read where it is so their edits
/// show), is left where it is: `Ok(None)`. Returns the installed path.
pub fn install_pack_bundle(
    bundle: &Path,
    id: &str,
    dir: &Path,
    installed_dirs: &[PathBuf],
) -> std::result::Result<Option<PathBuf>, String> {
    let is_bundle = bundle.is_file()
        && bundle
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lxpack"));
    let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let here = canon(bundle);
    if !is_bundle
        || installed_dirs
            .iter()
            .any(|d| here.parent() == Some(canon(d).as_path()))
        || !legaia_expansion_format::manifest::is_valid_pack_id(id)
    {
        return Ok(None);
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let dest = dir.join(format!("{id}.lxpack"));
    let part = dir.join(format!("{id}.lxpack.part"));
    std::fs::copy(bundle, &part)
        .and_then(|_| std::fs::rename(&part, &dest))
        .map_err(|e| {
            let _ = std::fs::remove_file(&part);
            format!("could not copy the pack into {}: {e}", dir.display())
        })?;
    Ok(Some(dest))
}

/// Check that the packs at `paths` (in the player's order) play together:
/// [`legaia_expansion_format::stack::compose`] over their trees. The report's
/// `order` is the load order; its `errors` say why they cannot play together.
pub fn check_pack_set(paths: &[PathBuf]) -> legaia_expansion_format::stack::StackReport {
    let mut trees = Vec::new();
    for p in paths {
        match legaia_expansion_format::read_files(p) {
            Ok(t) => trees.push(t),
            Err(e) => {
                return legaia_expansion_format::stack::StackReport {
                    errors: vec![format!("{}: {e:#}", p.display())],
                    ..Default::default()
                };
            }
        }
    }
    match legaia_expansion_format::stack::compose(trees) {
        Ok((_, r)) | Err(r) => r,
    }
}

/// Delete an installed pack (an `.lxpack` file or a pack folder) from the
/// packs folder `dir`. A pack anywhere else - the copy the game ships with, a
/// creator's working folder - is not this launcher's to delete.
pub fn remove_installed_pack(path: &Path, dir: &Path) -> std::result::Result<(), String> {
    let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    if canon(path).parent() != Some(canon(dir).as_path()) {
        return Err(format!(
            "{} is not in the packs folder; only installed packs are removed here",
            path.display()
        ));
    }
    let r = if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    r.map_err(|e| format!("could not remove {}: {e}", path.display()))
}

/// A patched disc copy in the patched-discs folder ([`patched_dir`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchedCopy {
    /// The `.cue` the launcher plays.
    pub cue: PathBuf,
    /// The image beside it.
    pub bin: PathBuf,
    /// The image's size in bytes.
    pub bytes: u64,
}

/// Every patched copy in `dir` (a `.cue` with its `.bin`), by name. Leftover
/// `.part` files from an interrupted copy are listed too, as copies with no
/// cue of their own, so they can be cleaned up.
pub fn patched_copies(dir: &Path) -> Vec<PatchedCopy> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PatchedCopy> = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext.eq_ignore_ascii_case("bin") || ext.eq_ignore_ascii_case("part") {
            let cue = if ext.eq_ignore_ascii_case("bin") {
                p.with_extension("cue")
            } else {
                p.clone()
            };
            let bytes = e.metadata().map(|m| m.len()).unwrap_or(0);
            out.push(PatchedCopy { cue, bin: p, bytes });
        }
    }
    out.sort_by(|a, b| a.cue.cmp(&b.cue));
    out
}

/// Delete one patched copy: its image and its cue. Only files inside `dir`.
pub fn remove_patched_copy(copy: &PatchedCopy, dir: &Path) -> std::result::Result<(), String> {
    for p in [&copy.bin, &copy.cue] {
        if p.parent() != Some(dir) {
            return Err(format!("{} is not in {}", p.display(), dir.display()));
        }
    }
    std::fs::remove_file(&copy.bin)
        .map_err(|e| format!("could not remove {}: {e}", copy.bin.display()))?;
    if copy.cue != copy.bin {
        let _ = std::fs::remove_file(&copy.cue);
    }
    Ok(())
}

/// `bytes` in the units a player reads (`470 MB`, `1.4 GB`).
pub fn size_label(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{:.0} MB", mb.max(1.0))
    }
}

/// The folder [`Patch::apply`] writes patched disc copies into:
/// `patched/` under the data directory ([`data_dir`]).
pub fn patched_dir() -> Option<PathBuf> {
    data_dir().map(|d| d.join(PATCHED_DIR))
}

/// [`patched_dir`]'s name under the data directory.
pub const PATCHED_DIR: &str = "patched";

const SPIRIT_AP_RETAIL: i16 = legaia_engine_core::world::SPIRIT_AP_RETAIL;
const DAMAGE_AP_RETAIL: i16 = legaia_engine_core::world::DAMAGE_AP_RETAIL;
const SCALE_RETAIL: u16 = legaia_engine_core::world::SCALE_RETAIL;
type Tweaks = legaia_engine_session::session_switches::GameplayTweaks;

/// Step an optional slider value through `steps` (retail first); landing on
/// retail stores `None`, so the default writes nothing.
fn step_opt<T: PartialEq + Copy>(v: &mut Option<T>, steps: &[T], dir: i8) {
    let next = Tweaks::step_in(steps, v.unwrap_or(steps[0]), dir);
    *v = (next != steps[0]).then_some(next);
}

/// The EXP rate the launcher starts from and never passes: retail's `1x`.
const EXP_RATE_RETAIL: u16 = legaia_engine_core::world::EXP_RATE_RETAIL;
const GOLD_RATE_RETAIL: u16 = legaia_engine_core::world::GOLD_RATE_RETAIL;
/// One press of the Master volume row, in percent.
const MASTER_VOLUME_STEP: u8 = 5;

/// The game's options file, cwd-relative the way `play-window` reads it; the
/// launcher runs in [`data_dir`], so this is the per-user one.
pub const OPTIONS_FILE: &str = "legaia-options.toml";
/// The game's key-binding file, beside [`OPTIONS_FILE`].
pub const INPUT_FILE: &str = "legaia-input.toml";
/// The name a crash of the game or its launcher is filed under
/// ([`legaia_app_theme::crash_report`]), in [`data_dir`].
pub const CRASH_PROGRAM: &str = "legaia-engine";
/// The log a launcher-started game writes, in [`data_dir`].
pub const GAME_LOG: &str = "legaia-engine-game.log";
/// Where a phone's interrupted game is kept, beside the options: the system
/// may end an app that left the screen, and this is what Play then continues
/// (`window::mobile`). Gone once the player leaves the game by choice.
pub const INTERRUPTED_SAVE: &str = "interrupted.lgsf";
/// A desktop game the launcher started keeps the same recent copy of itself
/// a phone keeps (`window::mobile`), here: each new copy is written to
/// [`INTERRUPTED_SAVE`] as it is taken ([`publish_crash_copy`]), so a crash
/// that ends the process outright (a driver fault, a segfault) still leaves
/// it, and a panic on any thread writes the copy held once more before the
/// process ends ([`write_crash_copy`]). The launcher offers to continue it.
static CRASH_COPY: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);

/// Hold `copy` as the game to keep (`None`: there is no game to keep, as at
/// the title screen) and, when it differs from the copy held, write it to
/// [`INTERRUPTED_SAVE`] in the working directory (the launcher's data
/// directory) whole or not at all.
pub fn publish_crash_copy(copy: Option<Vec<u8>>) {
    let Ok(mut held) = CRASH_COPY.lock() else {
        return;
    };
    if *held == copy {
        return;
    }
    if let Some(bytes) = copy.as_deref()
        && let Err(e) = store_interrupted(bytes)
    {
        log::warn!("could not keep the running game: {e}");
    }
    *held = copy;
}

/// The interrupted games other games were started over, in the working
/// directory: this, a number, `.lgsf`.
const SET_ASIDE_PREFIX: &str = "interrupted-";

/// Before a game starts on `resume` (`None`: at the title): the game in
/// [`INTERRUPTED_SAVE`], unless it is the one to resume, is renamed so the
/// new game's copy does not replace it. A set-aside game that is resumed
/// becomes the interrupted one again. Returns the file to resume.
pub fn set_aside_interrupted(resume: Option<&Path>) -> std::io::Result<Option<PathBuf>> {
    set_aside_in(Path::new(""), resume)
}

fn set_aside_in(dir: &Path, resume: Option<&Path>) -> std::io::Result<Option<PathBuf>> {
    let current = dir.join(INTERRUPTED_SAVE);
    let name = resume.and_then(Path::file_name).and_then(|n| n.to_str());
    if name == Some(INTERRUPTED_SAVE) {
        return Ok(resume.map(Path::to_path_buf));
    }
    // One that cannot be continued is not worth a row.
    if current.is_file() && inspect_session(&current).is_ok() {
        set_aside_file(dir, &current)?;
    }
    match resume {
        Some(p) if name.is_some_and(is_set_aside) => {
            std::fs::rename(p, &current)?;
            Ok(Some(std::path::absolute(&current).unwrap_or(current)))
        }
        _ => Ok(resume.map(Path::to_path_buf)),
    }
}

/// The game the player quit, as it stood: what *Resume game* continues the
/// next time. [`INTERRUPTED_SAVE`] is the same copy for a game that stopped
/// by itself, and goes first when both are there.
pub const LEFT_OFF_SAVE: &str = "left-off.lgsf";

/// The player quits a game: `copy` becomes [`LEFT_OFF_SAVE`] in the working
/// directory. The copy there before is an earlier point of the same game,
/// unless it was played longer than `copy`: then it is another game, or a
/// later point of this one, and it is set aside like an interrupted game.
pub fn keep_left_off(copy: &[u8]) -> std::io::Result<()> {
    keep_left_off_in(Path::new(""), copy)
}

fn keep_left_off_in(dir: &Path, copy: &[u8]) -> std::io::Result<()> {
    let played = |bytes: &[u8]| {
        legaia_save::SaveFile::parse_with_resume(bytes)
            .ok()
            .map(|(sf, _)| sf.ext_v2.play_time_seconds)
    };
    let file = dir.join(LEFT_OFF_SAVE);
    if let Ok(before) = std::fs::read(&file)
        && played(&before) > played(copy)
    {
        set_aside_file(dir, &file)?;
    }
    legaia_app_theme::settings_file::write_atomic(&file, copy)
}

/// [`LEFT_OFF_SAVE`] in the working directory, while it can be continued.
pub fn left_off_game() -> Option<PathBuf> {
    let file = Path::new(LEFT_OFF_SAVE);
    inspect_session(file).ok()?;
    Some(std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf()))
}

/// Move the kept game `file` to the set-aside ones the Recent page lists.
pub fn set_aside_kept(file: &Path) -> std::io::Result<()> {
    set_aside_file(file.parent().unwrap_or(Path::new("")), file)
}

fn set_aside_file(dir: &Path, file: &Path) -> std::io::Result<()> {
    let free = (1u32..)
        .map(|n| dir.join(format!("{SET_ASIDE_PREFIX}{n}.lgsf")))
        .find(|p| !p.exists())
        .expect("a free number");
    std::fs::rename(file, &free)?;
    log::info!("set {} aside as {}", file.display(), free.display());
    Ok(())
}

fn is_set_aside(name: &str) -> bool {
    name.strip_prefix(SET_ASIDE_PREFIX)
        .and_then(|n| n.strip_suffix(".lgsf"))
        .is_some_and(|n| n.parse::<u32>().is_ok())
}

fn set_aside_files(dir: &Path) -> Vec<PathBuf> {
    let read = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let mut files: Vec<_> = std::fs::read_dir(read)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(is_set_aside))
        .map(|e| dir.join(e.file_name()))
        .collect();
    // The last one interrupted first.
    files.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
    files
}

/// The set-aside games that can be continued, newest first: file, place and
/// age ([`quick_save_summary`]).
pub fn set_aside_games() -> Vec<(PathBuf, String, String)> {
    set_aside_files(Path::new(""))
        .into_iter()
        .filter_map(|p| quick_save_summary(&p).map(|(place, age)| (p, place, age)))
        .collect()
}

/// An ironman run's party fell: every copy of the run in the working
/// directory goes with its saves, the running game's own included, on disk
/// and as the panic hook holds it. From then on a game that is killed
/// before the title comes back leaves nothing to resume.
pub fn erase_set_aside_run(run_id: u64) {
    // A save outside an ironman run reads as run 0.
    if run_id == 0 {
        return;
    }
    let of_the_run = |bytes: &[u8]| {
        legaia_save::SaveFile::parse_with_resume(bytes).is_ok_and(|(sf, _)| {
            legaia_engine_menu_runtime::card_write::ironman_run_id(&sf) == run_id
        })
    };
    if let Ok(mut held) = CRASH_COPY.lock()
        && held.as_deref().is_some_and(of_the_run)
    {
        *held = None;
    }
    let mut files = set_aside_files(Path::new(""));
    files.extend([INTERRUPTED_SAVE, LEFT_OFF_SAVE].map(PathBuf::from));
    for p in files {
        if std::fs::read(&p).is_ok_and(|b| of_the_run(&b)) {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// Write `bytes` to [`INTERRUPTED_SAVE`] through a temporary file and a
/// rename, so a crash mid-write leaves the previous copy.
fn store_interrupted(bytes: &[u8]) -> std::io::Result<()> {
    let tmp = format!("{INTERRUPTED_SAVE}.tmp");
    std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, INTERRUPTED_SAVE))
}

/// From the panic hook: write the held copy to [`INTERRUPTED_SAVE`] again,
/// in case the file was removed under it. Never blocks: a copy being
/// replaced on the panicking thread is skipped.
pub fn write_crash_copy() {
    let Ok(held) = CRASH_COPY.try_lock() else {
        return;
    };
    let Some(bytes) = held.as_deref() else {
        return;
    };
    match store_interrupted(bytes) {
        Ok(()) => eprintln!("kept the running game in {INTERRUPTED_SAVE}"),
        Err(e) => eprintln!("could not keep the running game: {e}"),
    }
}

/// Stands while a game runs in the launcher's own process.
const RUN_MARKER: &str = "game-running";
/// Stands beside it while that game is off the screen, where the system ending
/// it is ordinary.
const AWAY_MARKER: &str = "game-away";

/// A game starts in this process.
pub fn begin_run() {
    let _ = std::fs::write(RUN_MARKER, b"");
    let _ = std::fs::remove_file(AWAY_MARKER);
}

/// The running game left the screen, or is back on it.
pub fn run_away(away: bool) {
    let _ = if away {
        std::fs::write(AWAY_MARKER, b"")
    } else {
        std::fs::remove_file(AWAY_MARKER)
    };
}

/// The game ended and says so itself.
pub fn end_run() {
    let _ = std::fs::remove_file(RUN_MARKER);
    let _ = std::fs::remove_file(AWAY_MARKER);
}

/// Whether the last game in this process's place ended without a word while
/// it was on the screen: a crash. Asked once.
pub fn take_unfinished_run() -> bool {
    let running = Path::new(RUN_MARKER).exists();
    let away = Path::new(AWAY_MARKER).exists();
    end_run();
    running && !away
}

/// A row *No enhancements* holds: its help's last sentence on both
/// option lists ([`OptionRow::faint_reason`]).
pub const RETAIL_HOLDS_ROW: &str = "Off while No enhancements is on.";

/// One row of the launcher's option list: a game option (persisted in
/// [`OPTIONS_FILE`], the same value the in-game key toggles) or a launch
/// switch (persisted in [`LauncherSettings`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionRow {
    /// One switch over the rows below: Enhanced, Original or Custom.
    Preset,
    /// One switch over the picture-filter rows: Crisp, Smooth, Scanlines,
    /// CRT, LCD or Custom (`legaia_engine_session::picture_preset`).
    Picture,
    Fullscreen,
    WindowSize,
    /// Show the picture at a whole multiple of 320x240 only, black around it.
    WholeStepScale,
    /// Widescreen: the 3D view's shape (`OptionsState::view_aspect`).
    Aspect,
    /// The internal render resolution (`OptionsState::render_scale`).
    RenderScale,
    /// Step the picture down where the graphics card cannot keep up
    /// (`OptionsState::auto_quality`).
    AutoQuality,
    /// Scripted scenes at 4:3 while the rest is widened.
    PillarboxCutscenes,
    /// Where the HUD, dialogue and menus sit in widescreen
    /// (`OptionsState::ui_layout`).
    UiLayout,
    /// A `ui_layout.toml` whose rules replace the Wide and Wide Large
    /// presets' (`OptionsState::ui_layout_file`, `--ui-layout-file`): Cross
    /// chooses one, Left or Delete goes back to the built-in presets.
    UiLayoutFile,
    /// The last pass over the presented picture: sharp-bilinear,
    /// scanlines, CRT or LCD (`OptionsState::display_filter`).
    DisplayFilter,
    Theme,
    EnhancedLighting,
    TimeOfDay,
    LampShadows,
    SeeThroughWalls,
    GroundFog,
    Bloom,
    /// Temporal anti-aliasing: off, TAA or DLSS (`OptionsState::temporal_aa`).
    TemporalAa,
    /// How many pixels temporal AA draws the 3D with
    /// (`OptionsState::temporal_aa_quality`).
    TemporalAaQuality,
    AmbientOcclusion,
    /// Spatial anti-aliasing (`OptionsState::spatial_aa`).
    SpatialAa,
    /// Contrast-adaptive sharpening (`OptionsState::sharpen`).
    Sharpen,
    /// The colour-grade preset (`OptionsState::color_grade`).
    ColorGrade,
    TextureFilter,
    PsxRender,
    CameraDistance,
    PreciseMovement,
    ActionMovement,
    ReduceFlashing,
    /// Cross speeds a long cast up, Triangle skips it
    /// (`OptionsState::cast_speed_controls`).
    CastSpeed,
    MasterVolume,
    /// Every sound off (`OptionsState::muted`, the play window's `F2`).
    Mute,
    MusicVolume,
    SfxVolume,
    MonoDownmix,
    /// Hold the game still while its window is not focused.
    PauseOnFocusLoss,
    /// How far the controller's stick goes before it holds a direction.
    StickDeadZone,
    /// The on-screen controls of a touch device (`OptionsState::touch_*`):
    /// when they show, whether a touch or a controller changes that, how
    /// they look and feel. Listed only where a platform with a touch screen
    /// is installed ([`option_rows`]).
    TouchControls,
    TouchReturn,
    TouchHideOnPad,
    TouchOpacity,
    TouchSize,
    TouchVibration,
    EntryPulse,
    SmoothMotion,
    SkipLoadPauses,
    InstantControls,
    SmartMonsters,
    ArtsSavedList,
    ShinySeru,
    FleeExp,
    ExpRate,
    GoldRate,
    FortressFix,
    TetsuSparFix,
    EnemyItemCursorFix,
    JewelFix,
    HpReadoutGuard,
    StoneScaleFix,
    BioCastleApproach,
    HealNumerals,
    BonusDrop,
    SaveAnywhere,
    SpiritAp,
    DamageAp,
    SeruCatchRate,
    EnemyAttacks,
    EnemyStats,
    RetailTileCrop,
    RetailObjectWindow,
    /// The PAL console's 50 Hz clock (`OptionsState::pal_clock`). Listed only
    /// while a PAL disc is the one in use ([`set_pal_disc`]).
    PalClock,
    Retail,
}

/// The option rows in screen order, with the heading each group starts
/// under (`Some` on a group's first row).
pub const OPTION_ROWS: [(Option<&str>, OptionRow); 68] = [
    (Some("Start here"), OptionRow::Preset),
    (None, OptionRow::Picture),
    (Some("Window"), OptionRow::Fullscreen),
    (None, OptionRow::WindowSize),
    (None, OptionRow::WholeStepScale),
    (None, OptionRow::Aspect),
    (None, OptionRow::RenderScale),
    (None, OptionRow::AutoQuality),
    (None, OptionRow::UiLayout),
    (None, OptionRow::UiLayoutFile),
    (None, OptionRow::PillarboxCutscenes),
    (None, OptionRow::Theme),
    (Some("Graphics"), OptionRow::PsxRender),
    (None, OptionRow::TextureFilter),
    (None, OptionRow::TemporalAa),
    (None, OptionRow::TemporalAaQuality),
    (None, OptionRow::SpatialAa),
    (None, OptionRow::Sharpen),
    (None, OptionRow::ColorGrade),
    (None, OptionRow::DisplayFilter),
    (Some("Lighting"), OptionRow::EnhancedLighting),
    (None, OptionRow::TimeOfDay),
    (None, OptionRow::LampShadows),
    (None, OptionRow::Bloom),
    (None, OptionRow::AmbientOcclusion),
    (None, OptionRow::GroundFog),
    (Some("Camera and motion"), OptionRow::CameraDistance),
    (None, OptionRow::SeeThroughWalls),
    (None, OptionRow::SmoothMotion),
    (None, OptionRow::EntryPulse),
    (Some("Play"), OptionRow::PreciseMovement),
    (None, OptionRow::ActionMovement),
    (None, OptionRow::InstantControls),
    (None, OptionRow::SkipLoadPauses),
    (None, OptionRow::CastSpeed),
    (None, OptionRow::SmartMonsters),
    (None, OptionRow::ArtsSavedList),
    (None, OptionRow::HealNumerals),
    (None, OptionRow::ReduceFlashing),
    (None, OptionRow::PauseOnFocusLoss),
    (None, OptionRow::StickDeadZone),
    (Some("Gameplay tweaks"), OptionRow::ShinySeru),
    (None, OptionRow::FleeExp),
    (None, OptionRow::BonusDrop),
    (None, OptionRow::SaveAnywhere),
    (None, OptionRow::FortressFix),
    (None, OptionRow::TetsuSparFix),
    (None, OptionRow::EnemyItemCursorFix),
    (None, OptionRow::JewelFix),
    (None, OptionRow::HpReadoutGuard),
    (None, OptionRow::StoneScaleFix),
    (None, OptionRow::BioCastleApproach),
    (Some("Battle tuning"), OptionRow::ExpRate),
    (None, OptionRow::GoldRate),
    (None, OptionRow::EnemyStats),
    (None, OptionRow::EnemyAttacks),
    (None, OptionRow::SpiritAp),
    (None, OptionRow::DamageAp),
    (None, OptionRow::SeruCatchRate),
    (Some("Sound"), OptionRow::MasterVolume),
    (None, OptionRow::Mute),
    (None, OptionRow::MusicVolume),
    (None, OptionRow::SfxVolume),
    (None, OptionRow::MonoDownmix),
    (Some("Original game"), OptionRow::RetailTileCrop),
    (None, OptionRow::RetailObjectWindow),
    (None, OptionRow::PalClock),
    (None, OptionRow::Retail),
];

/// The section the on-screen controls' rows make where they are listed.
pub const TOUCH_SECTION: &str = "Touch controls";

/// The touch rows, in screen order.
pub const TOUCH_ROWS: [OptionRow; 6] = [
    OptionRow::TouchControls,
    OptionRow::TouchReturn,
    OptionRow::TouchHideOnPad,
    OptionRow::TouchOpacity,
    OptionRow::TouchSize,
    OptionRow::TouchVibration,
];

/// Whether the disc in use is a PAL one (French, German, Italian or
/// Spanish): the launcher sets it as its disc changes, the play window as
/// its session opens. It lists [`OptionRow::PalClock`].
static PAL_DISC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Note whether the disc in use is a PAL one ([`PAL_DISC`]).
pub fn set_pal_disc(pal: bool) {
    PAL_DISC.store(pal, std::sync::atomic::Ordering::Relaxed);
}

/// Whether [`set_pal_disc`] last said the disc in use is a PAL one.
pub fn pal_disc() -> bool {
    PAL_DISC.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether `row` is listed with the disc in use: [`OptionRow::PalClock`] on
/// a PAL disc only.
pub fn row_listed(row: OptionRow) -> bool {
    row != OptionRow::PalClock || pal_disc()
}

/// The option rows of this host: [`OPTION_ROWS`] on a desktop. Where a
/// [`platform`](crate::platform) is installed the window rows go, since the
/// system owns the window, and the touch rows come in after *Start here*.
/// The PAL row is left out unless the disc in use is a PAL one
/// ([`row_listed`]).
pub fn option_rows() -> &'static [(Option<&'static str>, OptionRow)] {
    host_rows(pal_disc())
}

/// Every option row of this host, the PAL row with them whatever the disc:
/// what a reset walks, so a row the disc in use does not list cannot keep a
/// stale value.
pub fn every_option_row() -> &'static [(Option<&'static str>, OptionRow)] {
    host_rows(true)
}

fn host_rows(pal: bool) -> &'static [(Option<&'static str>, OptionRow)] {
    type Rows = std::sync::OnceLock<Vec<(Option<&'static str>, OptionRow)>>;
    static LISTS: [Rows; 4] = [const { Rows::new() }; 4];
    let mobile = crate::platform::get().is_some();
    LISTS[usize::from(mobile) * 2 + usize::from(pal)].get_or_init(|| {
        let rows = if mobile {
            mobile_rows(&OPTION_ROWS)
        } else {
            OPTION_ROWS.to_vec()
        };
        rows.into_iter()
            .filter(|&(_, r)| pal || r != OptionRow::PalClock)
            .collect()
    })
}

/// `rows` as a phone or handheld lists them.
pub fn mobile_rows(
    rows: &[(Option<&'static str>, OptionRow)],
) -> Vec<(Option<&'static str>, OptionRow)> {
    let mut out = Vec::with_capacity(rows.len() + TOUCH_ROWS.len());
    let mut pending = None;
    for &(h, row) in rows {
        if h == Some("Window") {
            out.extend(
                TOUCH_ROWS
                    .iter()
                    .enumerate()
                    .map(|(i, r)| ((i == 0).then_some(TOUCH_SECTION), *r)),
            );
        }
        // The layout file is chosen from a file dialog, which a phone's
        // option list has no way to open.
        if matches!(
            row,
            OptionRow::Fullscreen | OptionRow::WindowSize | OptionRow::UiLayoutFile
        ) {
            pending = h.or(pending);
            continue;
        }
        out.push((h.or(pending.take()), row));
    }
    out
}

/// The heading over `row` in [`OPTION_ROWS`].
pub fn group_of(row: OptionRow) -> &'static str {
    if TOUCH_ROWS.contains(&row) {
        return TOUCH_SECTION;
    }
    let mut group = "";
    for (heading, r) in OPTION_ROWS {
        if let Some(h) = heading {
            group = h;
        }
        if r == row {
            return group;
        }
    }
    ""
}

/// The headings of [`OPTION_ROWS`] in screen order.
pub fn sections() -> impl Iterator<Item = &'static str> {
    option_rows().iter().filter_map(|(h, _)| *h)
}

/// Where a section jump from row `cur` of `rows` lands: the first row of the
/// section after, or (`dir` negative) of this one, and from there of the one
/// before. Past either end it wraps. `None`: the list has no focus yet, and
/// the jump goes to its first or last section.
pub fn section_step(rows: &[OptionRow], cur: Option<usize>, dir: i32) -> usize {
    let starts: Vec<usize> = (0..rows.len())
        .filter(|&i| i == 0 || group_of(rows[i]) != group_of(rows[i - 1]))
        .collect();
    let (Some(&first), Some(&last)) = (starts.first(), starts.last()) else {
        return 0;
    };
    match (cur, dir < 0) {
        (None, false) => first,
        (None, true) => last,
        (Some(c), false) => starts.iter().copied().find(|&s| s > c).unwrap_or(first),
        (Some(c), true) => starts
            .iter()
            .rev()
            .copied()
            .find(|&s| s < c)
            .unwrap_or(last),
    }
}

/// Put every row of section `name` back on its default; the rows that moved.
pub fn reset_section(
    name: &str,
    opts: &mut legaia_engine_menus::options::OptionsState,
    s: &mut LauncherSettings,
) -> Vec<OptionRow> {
    let mut changed = Vec::new();
    for &(_, row) in every_option_row() {
        if group_of(row) == name && !row.is_default(opts, s) {
            row.reset(opts, s);
            changed.push(row);
        }
    }
    changed
}

/// Every option row back on its default (the launcher's *All options back
/// to default*), returning the rows that were off it: a row another row's
/// reset carries back (the *Look and feel* preset sets the retail switches)
/// counts too. The sweep repeats until nothing moves.
pub fn reset_all(
    opts: &mut legaia_engine_menus::options::OptionsState,
    s: &mut LauncherSettings,
) -> Vec<OptionRow> {
    let off: Vec<OptionRow> = every_option_row()
        .iter()
        .map(|&(_, row)| row)
        .filter(|row| !row.is_default(opts, s))
        .collect();
    for _ in 0..4 {
        let mut moved = false;
        for &(_, row) in every_option_row() {
            if !row.is_default(opts, s) {
                row.reset(opts, s);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    off
}

/// The row typed text `query` finds in [`OPTION_ROWS`]: a label that starts
/// with it, else a label with a word that does, else one that holds it, else
/// a row whose help does. Looks from row `from` on and wraps.
pub fn find_option(query: &str, from: usize) -> Option<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    let n = option_rows().len();
    let from_here = || (0..n).map(move |i| (from + i) % n);
    let label = |i: usize| option_rows()[i].1.label().to_lowercase();
    from_here()
        .find(|&i| label(i).starts_with(&q))
        .or_else(|| {
            from_here().find(|&i| {
                label(i)
                    .split([' ', '-'])
                    .any(|w| w.starts_with(q.as_str()))
            })
        })
        .or_else(|| from_here().find(|&i| label(i).contains(&q)))
        .or_else(|| from_here().find(|&i| option_rows()[i].1.help().to_lowercase().contains(&q)))
}

/// What a player types who knows what is wrong and not which setting it is,
/// with the settings that bear on it. A word finds its line from its first
/// three letters on.
const PROBLEM_WORDS: [(&[&str], &[OptionRow]); 11] = [
    (
        &[
            "slowly",
            "slowness",
            "laggy",
            "fps",
            "framerate",
            "frames",
            "performance",
            "stuttering",
            "choppy",
            "faster",
        ],
        &[
            OptionRow::RenderScale,
            OptionRow::AutoQuality,
            OptionRow::TemporalAa,
            OptionRow::EnhancedLighting,
            OptionRow::LampShadows,
            OptionRow::Bloom,
            OptionRow::AmbientOcclusion,
            OptionRow::GroundFog,
        ],
    ),
    (
        &["blurry", "blurred", "fuzzy", "soft", "sharper"],
        &[
            OptionRow::Picture,
            OptionRow::WholeStepScale,
            OptionRow::RenderScale,
            OptionRow::TextureFilter,
            OptionRow::TemporalAa,
            OptionRow::Sharpen,
        ],
    ),
    (
        &[
            "jaggies",
            "jagged",
            "pixelated",
            "pixels",
            "blocky",
            "aliasing",
        ],
        &[
            OptionRow::RenderScale,
            OptionRow::PsxRender,
            OptionRow::TextureFilter,
            OptionRow::TemporalAa,
            OptionRow::SpatialAa,
        ],
    ),
    (
        &["wobbly", "wobbling", "shaking", "jittery"],
        &[OptionRow::PsxRender, OptionRow::SmoothMotion],
    ),
    (
        &[
            "bars",
            "borders",
            "black",
            "stretched",
            "widescreen",
            "cropped",
        ],
        &[
            OptionRow::WholeStepScale,
            OptionRow::Aspect,
            OptionRow::PillarboxCutscenes,
        ],
    ),
    (
        &[
            "darker",
            "brighter",
            "brightness",
            "gamma",
            "contrast",
            "washed",
        ],
        &[
            OptionRow::ColorGrade,
            OptionRow::DisplayFilter,
            OptionRow::EnhancedLighting,
            OptionRow::TimeOfDay,
            OptionRow::AmbientOcclusion,
        ],
    ),
    (
        &[
            "size", "smaller", "bigger", "tiny", "larger", "text", "font", "scale", "hud",
        ],
        &[OptionRow::WindowSize, OptionRow::UiLayout],
    ),
    (
        &[
            "louder", "loudness", "quieter", "audio", "silent", "speakers",
        ],
        &[
            OptionRow::MasterVolume,
            OptionRow::Mute,
            OptionRow::MusicVolume,
            OptionRow::SfxVolume,
            OptionRow::MonoDownmix,
        ],
    ),
    (
        &["zoom", "closer", "fov"],
        &[OptionRow::CameraDistance, OptionRow::Aspect],
    ),
    (
        &["controller", "gamepad", "joystick", "drifting", "analog"],
        &[
            OptionRow::PreciseMovement,
            OptionRow::InstantControls,
            OptionRow::StickDeadZone,
        ],
    ),
    (
        &["difficulty", "harder", "easier", "grinding", "grindy"],
        &[
            OptionRow::SmartMonsters,
            OptionRow::ExpRate,
            OptionRow::GoldRate,
            OptionRow::EnemyStats,
            OptionRow::EnemyAttacks,
        ],
    ),
];

fn problem_names(word: &str, row: OptionRow) -> bool {
    word.len() >= 3
        && PROBLEM_WORDS
            .iter()
            .any(|(words, rows)| rows.contains(&row) && words.iter().any(|w| w.starts_with(word)))
}

/// Where the launcher keeps what `query` asks for, when it is not among the
/// settings: the keys, the languages and the saves have pages of their own.
pub fn page_for(query: &str) -> Option<&'static str> {
    const PAGES: [(&[&str], &str); 3] = [
        (
            &[
                "keyboard", "keys", "buttons", "bindings", "rebind", "remap", "controls",
            ],
            "The keys and buttons are on the Controls page.",
        ),
        (
            &[
                "languages",
                "translation",
                "french",
                "german",
                "italian",
                "spanish",
                "portuguese",
                "polish",
                "mods",
                "patches",
                "expansion",
                "randomizer",
            ],
            "Languages, patches and expansion packs are on the Mods page.",
        ),
        (
            &["saves", "savegame", "continue", "discs", "iso", "memory"],
            "Your saves, discs and memory cards are on the Recent page.",
        ),
    ];
    let query = query.trim().to_lowercase();
    PAGES
        .iter()
        .find(|(words, _)| {
            query
                .split_whitespace()
                .any(|q| q.len() >= 3 && words.iter().any(|w| w.starts_with(q)))
        })
        .map(|&(_, says)| says)
}

/// The rows of [`option_rows`] every word of `query` names, in list order:
/// those with each word at the start of a word of their name or their
/// section's, or among the [`PROBLEM_WORDS`] they answer; else those whose
/// help holds them all as well. What the launcher's list shows while a
/// player types.
pub fn matching_options(query: &str) -> Vec<OptionRow> {
    let mut words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    // "too dark", "game is slow": what is wrong is in the other words.
    if words.len() > 1 {
        words
            .retain(|w| !["the", "too", "is", "it", "game", "runs", "looks"].contains(&w.as_str()));
    }
    if words.is_empty() {
        return Vec::new();
    }
    let named = |row: &OptionRow| {
        let name = format!("{} {}", row.label(), group_of(*row)).to_lowercase();
        words.iter().all(|w| {
            name.split([' ', '-'])
                .any(|part| part.starts_with(w.as_str()))
                || problem_names(w, *row)
        })
    };
    let rows = || option_rows().iter().map(|(_, r)| *r);
    let hits: Vec<OptionRow> = rows().filter(named).collect();
    if !hits.is_empty() {
        return hits;
    }
    rows()
        .filter(|row| {
            let text = format!("{} {} {}", row.label(), group_of(*row), row.help()).to_lowercase();
            words.iter().all(|w| text.contains(w.as_str()))
        })
        .collect()
}

/// The options and launch switches the original game plays with: the
/// options under `OptionsState::pin_retail`, the switches at
/// `WorldToggles::pin_retail`'s values. [`OptionRow::original_value`] and
/// [`hotkey_original_state`] both read this one pair.
fn original_state() -> (legaia_engine_menus::options::OptionsState, LauncherSettings) {
    let mut opts = legaia_engine_menus::options::OptionsState::default();
    opts.pin_retail();
    let mut s = LauncherSettings::default();
    let w = &mut s.switches;
    // The original's picture is the PlayStation's own.
    w.psx_render = true;
    w.no_entry_pulse = true;
    w.set_pacing(&legaia_engine_session::session_switches::Pacing::retail());
    w.smart_monsters = false;
    w.arts_saved_list = false;
    w.no_shiny_seru = true;
    w.flee_exp = false;
    w.exp_rate_permille = None;
    w.gold_rate_permille = None;
    w.no_fortress_encounter_fix = true;
    w.no_tetsu_spar_fix = true;
    w.no_enemy_item_cursor_fix = true;
    w.jewel_fix = false;
    w.no_hp_readout_guard = true;
    w.no_stone_scale_fix = true;
    w.no_bio_castle_approach = true;
    w.heal_numerals = false;
    w.spirit_ap = None;
    w.damage_ap = None;
    w.seru_catch_pct = None;
    w.enemy_attack_permille = None;
    w.enemy_stat_permille = None;
    w.equipment_drops = false;
    w.save_anywhere = false;
    w.action_movement = false;
    (opts, s)
}

/// The original game's state of a play-window hotkey, in the words the
/// hotkey panel shows (`options_hotkey_state`): `Some("off")` for the
/// see-through walls, `None` for a key whose row has no original
/// counterpart ([`OptionRow::original_value`]) or no row at all.
pub fn hotkey_original_state(hotkey: legaia_engine_session::hotkeys::HostHotkey) -> Option<String> {
    OptionRow::for_hotkey(hotkey)?.original_value()?;
    legaia_engine_session::hotkeys::options_hotkey_state(&original_state().0, hotkey)
}

const TIMES_OF_DAY: [&str; 4] = ["auto", "day", "dusk", "night"];

/// `OptionsState::window_scale`'s range
/// (`legaia_engine_render::window::WindowSetup::SCALES`).
const WINDOW_SCALES: (u8, u8) = (2, 6);

/// The widest window *Match window* opens: an ultrawide screen's window
/// stays a 21:9 strip rather than a band across the whole desk.
const WINDOW_MAX_RATIO: f64 = 21.0 / 9.0;

/// The screen's shape (width over height) a window would open on, as the
/// launcher last read it, in thousandths; `0` when unknown. The *Window
/// size* row names the size [`game_window_size`] gives on it.
static SCREEN_RATIO_MILLI: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The *Window size* step this screen starts on, 0 for the option's own.
static SCREEN_WINDOW_SCALE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Note the screen's shape for the *Window size* row's value, and the step a
/// first start takes on it ([`first_start_window_scale`]), which is the
/// row's default there: a size nobody chose must not read as changed.
pub fn set_screen(width: u32, height: u32, scale_factor: f64) {
    set_screen_ratio(width, height);
    let step = first_start_window_scale((width, height), scale_factor).unwrap_or(0);
    SCREEN_WINDOW_SCALE.store(step, std::sync::atomic::Ordering::Relaxed);
}

/// The options of a first start on this screen.
fn first_start_options() -> legaia_engine_menus::options::OptionsState {
    let mut o = legaia_engine_menus::options::OptionsState::default();
    let step = SCREEN_WINDOW_SCALE.load(std::sync::atomic::Ordering::Relaxed);
    if step != 0 {
        o.window_scale = step;
    }
    o
}

/// Note the screen's shape for the *Window size* row's value.
pub fn set_screen_ratio(width: u32, height: u32) {
    if width > 0 && height > 0 {
        let milli = (f64::from(width) / f64::from(height) * 1000.0).round() as u32;
        SCREEN_RATIO_MILLI.store(milli, std::sync::atomic::Ordering::Relaxed);
    }
}

fn screen_ratio() -> Option<f64> {
    match SCREEN_RATIO_MILLI.load(std::sync::atomic::Ordering::Relaxed) {
        0 => None,
        m => Some(f64::from(m) / 1000.0),
    }
}

/// The game window's inner size (logical points) for the *Window size*
/// row's `scale`: that many steps of the PlayStation's 240 lines tall, as
/// wide as the *Aspect* row draws the picture - the fixed shape, or under
/// *Match window* the shape of the screen (`screen_ratio`, held between 4:3
/// and 21:9; 4:3 when unknown). So the widescreen default shows in a window
/// too, and a 4:3 picture still opens a 4:3 window.
pub fn game_window_size(
    scale: u8,
    aspect: legaia_engine_camera::widescreen::ViewAspect,
    screen_ratio: Option<f64>,
) -> [u32; 2] {
    let four_three = f64::from(legaia_engine_camera::widescreen::ORIGINAL_ASPECT);
    let ratio = aspect
        .fixed_ratio()
        .map(f64::from)
        .or(screen_ratio)
        .unwrap_or(four_three)
        .clamp(four_three, WINDOW_MAX_RATIO.max(four_three));
    let k = u32::from(scale.clamp(WINDOW_SCALES.0, WINDOW_SCALES.1));
    let h = 240 * k;
    // Exactly 320 per step at 4:3, whatever the float rounding.
    let w = if (ratio - four_three).abs() < 1e-3 {
        320 * k
    } else {
        (f64::from(h) * ratio).round() as u32
    };
    [w, h]
}

/// The *Window size* step of a first start on a monitor of `physical` pixels
/// at desktop scale `scale_factor`, `None` to leave the default. The default
/// 720 lines are a ninth of a 4K screen the desktop leaves at 100%, so a
/// large unscaled monitor (the one the launcher opens doubled on) takes the
/// tallest step within seven tenths of it.
pub fn first_start_window_scale(physical: (u32, u32), scale_factor: f64) -> Option<u8> {
    legaia_app_theme::placement::large_unscaled(physical, scale_factor).then(|| {
        let steps = physical.1 * 7 / 10 / 240;
        (steps as u8).clamp(WINDOW_SCALES.0, WINDOW_SCALES.1)
    })
}

/// The *Aspect* the game will draw at: `--retail` pins the original 4:3.
fn effective_aspect(
    opts: &legaia_engine_menus::options::OptionsState,
    s: &LauncherSettings,
) -> legaia_engine_camera::widescreen::ViewAspect {
    if s.switches.retail {
        legaia_engine_camera::widescreen::ViewAspect::Original
    } else {
        opts.view_aspect
    }
}

fn on_off(b: bool) -> String {
    if b { "On" } else { "Off" }.into()
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Which preset the rows add up to: the shared answer both play hosts give
/// (`legaia_engine_session::look_and_feel`, the play page's *Look and feel*
/// selector), which `preset_is_the_shared_look_and_feel` holds to the rows'
/// own [`OptionRow::in_preset`].
fn preset_of(
    opts: &legaia_engine_menus::options::OptionsState,
    s: &LauncherSettings,
) -> &'static str {
    legaia_engine_session::look_and_feel::look_and_feel(opts, &s.switches).label()
}

/// The *Aspect* row's value as shown.
fn aspect_label(a: legaia_engine_camera::widescreen::ViewAspect) -> &'static str {
    match a {
        legaia_engine_camera::widescreen::ViewAspect::MatchWindow => "Match window",
        legaia_engine_camera::widescreen::ViewAspect::Original => "4:3 (original)",
        other => other.label(),
    }
}

/// The *Temporal AA* row's value as shown: DLSS names why it cannot run
/// on this build and machine, and resolves with TAA then.
fn temporal_aa_label(t: legaia_engine_camera::temporal_aa::TemporalAa) -> String {
    use legaia_engine_camera::temporal_aa::TemporalAa;
    match (t, legaia_engine_render::dlss_unavailable_reason()) {
        (TemporalAa::Dlss, Some(why)) => format!("DLSS (unavailable: {why})"),
        (t, _) => t.display().to_string(),
    }
}

/// A music or effect bus level (`0..=10`) as a percentage, the scale the
/// *Master volume* row beside it uses.
fn bus_level_label(level: u8) -> String {
    format!("{}%", u32::from(level) * 10)
}

/// The *UI layout file* row's value as shown: the file's name, or `None`
/// for the built-in presets.
pub fn ui_layout_file_label(path: Option<&str>) -> String {
    match path {
        Some(p) => Path::new(p)
            .file_name()
            .map_or_else(|| p.to_string(), |n| n.to_string_lossy().into_owned()),
        None => "None".to_string(),
    }
}

/// Read and check the layout file at `path` (`--ui-layout-file`'s rules):
/// the file, or what is wrong with it in a line a status bar can show.
pub fn read_ui_layout_file(
    path: &Path,
) -> std::result::Result<legaia_engine_ui::ui_layout::LayoutFile, String> {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let text = std::fs::read_to_string(path).map_err(|e| format!("{name}: {e}"))?;
    legaia_engine_ui::ui_layout::LayoutFile::from_toml(&text).map_err(|e| format!("{name}: {e}"))
}

/// Install the saved layout file (`OptionsState::ui_layout_file`) for this
/// process, or lift it: what a play window opened from the launcher, and
/// the `F12` row, do. A file that no longer reads is lifted, with a log
/// line, so a moved file never stops the game.
pub fn install_saved_ui_layout_file(path: Option<&str>) -> std::result::Result<(), String> {
    let file = match path {
        Some(p) => match read_ui_layout_file(Path::new(p)) {
            Ok(f) => Some(f),
            Err(e) => {
                legaia_engine_ui::ui_layout::install_layout_file(None);
                return Err(e);
            }
        },
        None => None,
    };
    legaia_engine_ui::ui_layout::install_layout_file(file);
    Ok(())
}

/// The *Resolution* row's value as shown.
fn render_scale_label(r: legaia_engine_camera::widescreen::RenderScale) -> &'static str {
    match r {
        legaia_engine_camera::widescreen::RenderScale::Window => "Window",
        legaia_engine_camera::widescreen::RenderScale::Native => "Native 240p",
        other => other.label(),
    }
}

impl OptionRow {
    /// Whether the preset speaks for the row: everything but the window and
    /// the sound levels, which are the player's machine and not a look.
    pub fn in_preset(self) -> bool {
        // The layout file is the player's own content, as a pack is, and
        // no preset chooses or clears it.
        !matches!(self, Self::Preset | Self::UiLayoutFile)
            && (self.overridden_by_retail() || matches!(self, Self::PsxRender | Self::Retail))
    }

    /// The row's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Preset => "Look and feel",
            Self::Picture => "Picture",
            Self::Fullscreen => "Fullscreen",
            Self::WindowSize => "Window size",
            Self::WholeStepScale => "Pixel-exact scaling",
            Self::Aspect => "Aspect",
            Self::RenderScale => "Resolution",
            Self::PillarboxCutscenes => "Pillarbox cutscenes",
            Self::UiLayout => "UI layout",
            Self::UiLayoutFile => "UI layout file",
            Self::DisplayFilter => "Display filter",
            Self::Theme => "Menu colours",
            Self::EnhancedLighting => "Enhanced lighting",
            Self::TimeOfDay => "Time of day",
            Self::LampShadows => "Lamp shadows",
            Self::SeeThroughWalls => "See-through walls",
            Self::GroundFog => "Ground fog",
            Self::Bloom => "Bloom",
            Self::AmbientOcclusion => "Ambient occlusion",
            Self::TemporalAa => "Temporal AA",
            Self::TemporalAaQuality => "Upscale quality",
            Self::SpatialAa => "Anti-aliasing",
            Self::Sharpen => "Sharpening",
            Self::ColorGrade => "Colour grade",
            Self::TextureFilter => "Texture filter",
            Self::PsxRender => "PlayStation pixel look",
            Self::CameraDistance => "Camera distance",
            Self::PreciseMovement => "Free-angle movement",
            Self::ActionMovement => "Action movement",
            Self::ReduceFlashing => "Reduce flashing",
            Self::MasterVolume => "Master volume",
            Self::Mute => "Mute",
            Self::MusicVolume => "Music volume",
            Self::SfxVolume => "Sound effects volume",
            Self::MonoDownmix => "Mono output",
            Self::PauseOnFocusLoss => "Pause when not focused",
            Self::AutoQuality => "Automatic quality",
            Self::CastSpeed => "Cast speed controls",
            Self::StickDeadZone => "Stick dead zone",
            Self::TouchControls => "On-screen controls",
            Self::TouchReturn => "Show them on touch",
            Self::TouchHideOnPad => "Hide them for a controller",
            Self::TouchOpacity => "Controls opacity",
            Self::TouchSize => "Controls size",
            Self::TouchVibration => "Vibrate on touch",
            Self::EntryPulse => "Living ground pulse",
            Self::SmoothMotion => "Smooth motion",
            Self::SkipLoadPauses => "Skip loading pauses",
            Self::InstantControls => "Instant controls",
            Self::SmartMonsters => "Smarter monsters",
            Self::ArtsSavedList => "Saved-chain Arts list",
            Self::ShinySeru => "Shiny Seru",
            Self::FleeExp => "Run-away EXP",
            Self::ExpRate => "EXP rate",
            Self::GoldRate => "Gold rate",
            Self::FortressFix => "Fortress battles fix",
            Self::TetsuSparFix => "Tetsu spar order fix",
            Self::EnemyItemCursorFix => "Enemy items aim at enemies",
            Self::JewelFix => "Boss casts respect jewels",
            Self::HpReadoutGuard => "Battle freeze guard",
            Self::StoneScaleFix => "Stoned foes keep their size",
            Self::BioCastleApproach => "Bio Castle from any side",
            Self::HealNumerals => "Heal numbers",
            Self::BonusDrop => "Bonus equipment drops",
            Self::SaveAnywhere => "Save anywhere",
            Self::SpiritAp => "Spirit AP",
            Self::DamageAp => "AP from damage",
            Self::SeruCatchRate => "Seru catch rate",
            Self::EnemyAttacks => "Enemy attack count",
            Self::EnemyStats => "Enemy strength",
            Self::RetailTileCrop => "Original ground culling",
            Self::RetailObjectWindow => "Original prop culling",
            Self::PalClock => "PAL speed (50 Hz)",
            Self::Retail => "No enhancements",
        }
    }

    /// One or two sentences on what the row does, for the help line.
    pub fn help(self) -> &'static str {
        match self {
            Self::Preset => {
                "Enhanced: the port's choices. Original: No enhancements and PlayStation pixel \
                 look, both on. Delete: back to Enhanced."
            }
            Self::Picture => {
                "Every Graphics filter at once: Crisp (all off), Smooth (temporal AA, \
                 xBR, sharpening), Scanlines, CRT or LCD."
            }
            Self::Fullscreen => {
                "Fill the screen with a borderless window. In game: F11 or Alt+Enter."
            }
            Self::WindowSize => {
                "The game window when not fullscreen: steps of 240 lines, as \
                 wide as Aspect's picture. Dragging its edge still resizes it."
            }
            Self::WholeStepScale => {
                "Hold the picture to a whole multiple of 320x240, black around it: 960 \
                 lines on a 1080p screen. Off: the picture reaches the edges."
            }
            Self::Aspect => {
                "Widescreen: more of the world at the sides. Match window fills the \
                 window; a fixed shape may leave side bars."
            }
            Self::RenderScale => {
                "Pixels the picture is drawn with: the window's size, or the \
                 PlayStation's 240 lines (Native) and whole steps of it."
            }
            Self::PillarboxCutscenes => {
                "Play scripted scenes at 4:3 with black bars while the rest of the game \
                 stays widened. The bars ease in as a scene starts and out after."
            }
            Self::DisplayFilter => {
                "The picture's last pass: crisp pixels at any size, TV scanlines, \
                 a CRT or an LCD grid."
            }
            Self::UiLayout if offers_touch_layout() => {
                "The HUD, menus and boxes in widescreen. Auto: kept 4:3 while the \
                 touch controls show, clear of your thumbs; Wide Large with a controller."
            }
            Self::UiLayout => {
                "The HUD, menus and boxes in widescreen: kept 4:3, moved out to \
                 the edges, or moved and drawn larger."
            }
            Self::UiLayoutFile => {
                "Your own layout file in place of Wide and Wide Large. Enter: choose \
                 a .toml file. Left: back to the built-in layouts."
            }
            Self::Theme => {
                "The colours of the launcher, the game's settings and Legaia Explorer: \
                 follow your desktop, or always light or dark."
            }
            Self::EnhancedLighting => {
                "A time-of-day mood, real light at lamps and glowing props. Off draws the \
                 game's own baked shading. In game: I."
            }
            Self::TimeOfDay => {
                "The mood enhanced lighting uses: Auto follows the scene, or force day, \
                 dusk or night. In game: F8."
            }
            Self::LampShadows => "Shadows cast by the enhanced lamp lights. In game: Y.",
            Self::SeeThroughWalls => {
                "Walls between the camera and you fade, except in cutscenes. In \
                 game: F4."
            }
            Self::GroundFog => "A low drifting mist in misty and night scenes. In game: F9.",
            Self::Bloom => "Bright lights and lit windows glow softly. In game: F10.",
            Self::TemporalAa => {
                "Smooths jagged edges and shimmering foliage over several frames. DLSS \
                 needs an NVIDIA RTX card and a DLSS build. In game: Ins."
            }
            Self::TemporalAaQuality => {
                "Pixels temporal AA draws the 3D with before it upsamples: Native \
                 keeps every pixel, the lower steps run faster."
            }
            Self::AmbientOcclusion => {
                "Soft contact shadows where walls meet floors and under characters. \
                 In game: Home."
            }
            Self::SpatialAa => {
                "Smooths jagged edges of the 3D picture: FXAA is light, SMAA keeps \
                 more detail. The HUD is never touched."
            }
            Self::Sharpen => {
                "Crisper 3D detail, strongest at 100%. Most useful at a lower \
                 Resolution or with anti-aliasing on."
            }
            Self::ColorGrade => {
                "A colour look for the 3D picture: Vivid, Warm, Cool, or CRT gamma \
                 (the darker midtones of a TV of the day)."
            }
            Self::TextureFilter => {
                "Smooth 3D textures: Bilinear blends softly, xBR smooths only \
                 jagged edges. Text stays sharp."
            }
            Self::PsxRender => {
                "The PlayStation's own 320x240 picture, magnified, with its wobbling \
                 vertices and dithering. Off draws clean edges."
            }
            Self::CameraDistance => {
                "How far the field camera sits behind your character. Retail is the \
                 original framing. In game: T."
            }
            Self::PreciseMovement => {
                "Walk at any angle (on by default). Off keeps the original eight \
                 directions. In game: R."
            }
            Self::ReduceFlashing => {
                "Softens fast-flashing light effects (a photosensitivity guard). Off shows \
                 them exactly as the original does."
            }
            Self::MasterVolume => "Overall output level, 0 to 100%; 100% is the full mix.",
            Self::Mute => {
                "Silence music, effects, voices and movies; the levels are kept for \
                 when it is off. Remembered between games. In game: F2."
            }
            Self::MusicVolume => "Music level, 0 to 100%; 80% is the original mix.",
            Self::SfxVolume => "Sound effect level, 0 to 100%; 80% is the original mix.",
            Self::StickDeadZone => {
                "How far a controller's stick moves before it walks or moves a cursor. \
                 Higher ignores a worn stick's drift; lower answers a lighter push."
            }
            Self::TouchControls => {
                "Auto shows the buttons while no controller is in use. Always and Never keep \
                 them on or off. Hold three fingers still on the screen for these settings."
            }
            Self::TouchReturn => {
                "With Auto, touching the screen brings the buttons back after a controller \
                 hid them. They also come back when the last controller disconnects."
            }
            Self::TouchHideOnPad => {
                "With Auto, the buttons hide as soon as a controller or built-in button is \
                 used, and while a controller is connected."
            }
            Self::TouchOpacity => "How see-through the on-screen buttons are.",
            Self::TouchSize => "How big the on-screen buttons are. They shrink on a small screen.",
            Self::TouchVibration => "A short tick under each on-screen button you press.",
            Self::CastSpeed => {
                "During a magic cast, Cross doubles its speed and Triangle skips to the hit \
                 and then to the next turn. Damage and results are the same."
            }
            Self::PauseOnFocusLoss if crate::platform::get().is_some() => {
                "Hold the game and its music still while a notification or another app is \
                 over it. The game always stops when you leave the app."
            }
            Self::AutoQuality => {
                "Where the picture runs slow for a while, turn the heaviest effects off \
                 until you close the game. Your settings stay as they are."
            }
            Self::PauseOnFocusLoss => {
                "Hold the game and its music still while you are in another window. Off (the \
                 default) keeps it running, for streaming."
            }
            Self::MonoDownmix => {
                "Mix everything, voices and movies included, down to one channel for \
                 a single speaker. In-game Monaural is the original's own mono mode."
            }
            Self::SmoothMotion => {
                "Cameras, walking and the map screen move every frame. Off steps them \
                 15 to 30 times a second, as the original does."
            }
            Self::SkipLoadPauses => {
                "Skips the black loading holds around menus, shops, doors and the end \
                 of a battle, which the original waits through."
            }
            Self::InstantControls => {
                "Your character answers a button on the frame you press it. Off acts \
                 on it a frame late, as the original does."
            }
            Self::EntryPulse => {
                "Keeps the living-flesh ground of a few scenes rolling, which the original \
                 leaves still. Applies from the next scene you enter."
            }
            Self::SmartMonsters => {
                "Monsters aim single-target attacks at your weakest party member, not at \
                 random. Harder than the original."
            }
            Self::ArtsSavedList => {
                "In battle, Arts opens a list of your saved combos to pick from, \
                 instead of entering each press."
            }
            Self::ShinySeru => {
                "Now and then a Seru appears shiny: stronger, and its magic hits harder \
                 once caught."
            }
            Self::FleeExp => {
                "Running away from a battle still earns a little experience. The \
                 original gives nothing for fleeing."
            }
            Self::ExpRate => "Multiplies the experience every monster gives; 1x is the original.",
            Self::GoldRate => "Multiplies the gold every monster gives; 1x is the original.",
            Self::FortressFix => {
                "Fixes Jette's fortress having no battles and a dead Door of Light after \
                 escaping the floating castle with under a minute left."
            }
            Self::TetsuSparFix => {
                "Sparring with Tetsu before Mei measures you still counts, so the hunters \
                 come home. In the original the game cannot go on."
            }
            Self::EnemyItemCursorFix => {
                "The Point Card and Lippian Flute aim only at monsters. In the original \
                 one press can turn them on your party."
            }
            Self::JewelFix => {
                "Elemental jewels and guards protect against the bosses' signature \
                 attacks too, which the original lets through."
            }
            Self::BonusDrop => {
                "Now and then a won battle also gives a random piece of equipment, on \
                 top of the normal drop."
            }
            Self::SaveAnywhere => {
                "The pause menu's Save works everywhere, not only on the world map \
                 and at save points as in the original."
            }
            Self::ActionMovement => {
                "A faster, platformer-style walk in towns and dungeons: Square jumps \
                 (twice in the air), R2 dashes."
            }
            Self::SpiritAp => {
                "How much AP the Spirit command charges; 32 is the original. Negative \
                 values make Spirit drain the gauge."
            }
            Self::DamageAp => {
                "AP gained when a monster hurts you, per whole health bar lost; 100 is \
                 the original. Negative values make hits drain AP."
            }
            Self::SeruCatchRate => {
                "One catch chance for every Seru you can capture. Original keeps each \
                 Seru's own chance."
            }
            Self::EnemyAttacks => {
                "Multiplies how many hits monsters land with their normal attacks; a \
                 monster always keeps at least one."
            }
            Self::EnemyStats => {
                "Multiplies every monster's health and combat stats. Experience, gold \
                 and drops stay as they are."
            }
            Self::HealNumerals => {
                "Show the amount, in green, over a character healed in battle. The \
                 original only counts the HP figure up."
            }
            Self::StoneScaleFix => {
                "After Iota's attack, a monster turned to stone stands back at full size. \
                 The original leaves it shrunk to a sliver."
            }
            Self::BioCastleApproach => {
                "Walking into the Bio Castle from any side takes you in. The \
                 original opens its door from the west only."
            }
            Self::HpReadoutGuard => {
                "Stops a rare original bug where a battle freezes with the camera \
                 circling forever after a party member's HP gauge stops counting."
            }
            Self::RetailTileCrop => {
                "Draw only the ground the PlayStation's camera would see, as the original \
                 does. Off draws the whole map."
            }
            Self::RetailObjectWindow => {
                "Hide props outside the camera's area, as the original does. Off draws \
                 every prop in the map."
            }
            Self::PalClock => {
                "Play at the European PlayStation's 50 Hz pace: a sixth slower, music \
                 in time. Off plays at the USA speed."
            }
            Self::Retail => {
                "Play as the original does: every enhancement off, your settings kept for \
                 later. The picture stays sharp; PlayStation pixel look is its own row."
            }
        }
    }

    /// Whether the row lives in the game's options file (else in
    /// [`LauncherSettings`]).
    pub fn is_game_option(self) -> bool {
        !matches!(
            self,
            Self::Preset
                | Self::PsxRender
                | Self::Retail
                | Self::EntryPulse
                | Self::SmoothMotion
                | Self::SkipLoadPauses
                | Self::InstantControls
                | Self::SmartMonsters
                | Self::ArtsSavedList
                | Self::ActionMovement
                | Self::ShinySeru
                | Self::FleeExp
                | Self::ExpRate
                | Self::GoldRate
                | Self::FortressFix
                | Self::TetsuSparFix
                | Self::EnemyItemCursorFix
                | Self::JewelFix
                | Self::HpReadoutGuard
                | Self::StoneScaleFix
                | Self::BioCastleApproach
                | Self::HealNumerals
                | Self::BonusDrop
                | Self::SaveAnywhere
                | Self::SpiritAp
                | Self::DamageAp
                | Self::SeruCatchRate
                | Self::EnemyAttacks
                | Self::EnemyStats
        )
    }

    /// Whether `--retail` overrides the row for the session (its value is
    /// kept, but has no effect while [`OptionRow::Retail`] is on).
    pub fn overridden_by_retail(self) -> bool {
        !matches!(
            self,
            Self::Preset
                | Self::Retail
                | Self::PsxRender
                | Self::MasterVolume
                | Self::Mute
                | Self::MusicVolume
                | Self::SfxVolume
                | Self::MonoDownmix
                | Self::PauseOnFocusLoss
                | Self::StickDeadZone
                | Self::TouchControls
                | Self::TouchReturn
                | Self::TouchHideOnPad
                | Self::TouchOpacity
                | Self::TouchSize
                | Self::TouchVibration
                | Self::Fullscreen
                | Self::WindowSize
                | Self::WholeStepScale
                | Self::RenderScale
                | Self::AutoQuality
                | Self::TemporalAaQuality
                | Self::Theme
                | Self::PalClock
        )
    }

    /// The row's value as shown.
    pub fn value(
        self,
        opts: &legaia_engine_menus::options::OptionsState,
        s: &LauncherSettings,
    ) -> String {
        match self {
            Self::Preset => preset_of(opts, s).to_string(),
            Self::Picture => legaia_engine_session::picture_preset::picture_preset(opts)
                .label()
                .to_string(),
            Self::Fullscreen => on_off(opts.fullscreen),
            Self::Theme => opts.ui_theme.name().to_string(),
            Self::WindowSize => {
                let [w, h] =
                    game_window_size(opts.window_scale, effective_aspect(opts, s), screen_ratio());
                format!("{w}x{h}")
            }
            Self::WholeStepScale => on_off(opts.integer_scale),
            Self::Aspect => aspect_label(opts.view_aspect).to_string(),
            Self::RenderScale => render_scale_label(opts.render_scale).to_string(),
            Self::AutoQuality => on_off(opts.auto_quality),
            Self::PillarboxCutscenes => on_off(opts.pillarbox_cutscenes),
            Self::UiLayout if opts.ui_layout_follows_touch() => "Auto".to_string(),
            Self::UiLayout => opts.ui_layout.title().to_string(),
            Self::UiLayoutFile => ui_layout_file_label(opts.ui_layout_file.as_deref()),
            Self::DisplayFilter => opts.display_filter.title().to_string(),
            Self::EnhancedLighting => on_off(opts.enhanced_lighting),
            Self::TimeOfDay => capitalise(&opts.lighting_time_of_day),
            Self::LampShadows => on_off(opts.light_shadows),
            Self::SeeThroughWalls => on_off(opts.occlusion_fade),
            Self::GroundFog => on_off(opts.volumetric_fog),
            Self::Bloom => on_off(opts.bloom),
            Self::AmbientOcclusion => on_off(opts.ssao),
            Self::TemporalAa => temporal_aa_label(opts.temporal_aa),
            // DLAA is DLSS's name for its native-resolution mode: a build
            // without DLSS anti-aliases natively with its own temporal AA.
            Self::TemporalAaQuality => match opts.temporal_aa_quality {
                legaia_engine_camera::temporal_aa::UpscaleQuality::Native
                    if !cfg!(feature = "dlss") =>
                {
                    "Native".to_string()
                }
                q => q.display().to_string(),
            },
            Self::SpatialAa => opts.spatial_aa.title().to_string(),
            Self::Sharpen => {
                if opts.sharpen == 0 {
                    "Off".to_string()
                } else {
                    format!("{}%", opts.sharpen)
                }
            }
            Self::ColorGrade => opts.color_grade.title().to_string(),
            Self::TextureFilter => opts.texture_filter.title().to_string(),
            Self::PsxRender => on_off(s.switches.psx_render),
            Self::CameraDistance => capitalise(opts.camera_distance.label()),
            Self::PreciseMovement => on_off(opts.precise_movement),
            Self::ReduceFlashing => on_off(opts.reduce_flashing),
            Self::MasterVolume => format!("{}%", opts.master_volume),
            Self::Mute => on_off(opts.muted),
            Self::MusicVolume => bus_level_label(opts.bgm_volume),
            Self::SfxVolume => bus_level_label(opts.sfx_volume),
            Self::MonoDownmix => on_off(opts.downmix_mono),
            Self::PauseOnFocusLoss => on_off(opts.pause_on_focus_loss),
            Self::CastSpeed => on_off(opts.cast_speed_controls),
            Self::StickDeadZone => format!("{}%", opts.stick_dead_zone),
            Self::TouchControls => opts.touch_controls.label().to_string(),
            Self::TouchReturn => on_off(opts.touch_return),
            Self::TouchHideOnPad => on_off(opts.touch_hide_on_pad),
            Self::TouchOpacity => format!("{}%", opts.touch_opacity),
            Self::TouchSize => format!("{}%", opts.touch_size),
            Self::TouchVibration => on_off(opts.touch_vibration),
            Self::EntryPulse => on_off(!s.switches.no_entry_pulse),
            Self::SmoothMotion => on_off(!s.switches.no_smooth_motion),
            Self::SkipLoadPauses => on_off(!s.switches.load_pauses),
            Self::InstantControls => on_off(!s.switches.no_instant_controls),
            Self::SmartMonsters => on_off(s.switches.smart_monsters),
            Self::ArtsSavedList => on_off(s.switches.arts_saved_list),
            Self::ShinySeru => on_off(!s.switches.no_shiny_seru),
            Self::FleeExp => on_off(s.switches.flee_exp),
            Self::ExpRate => {
                legaia_engine_session::session_switches::GameplayTweaks::exp_rate_label(
                    s.switches.exp_rate_permille.unwrap_or(EXP_RATE_RETAIL),
                )
            }
            Self::GoldRate => {
                legaia_engine_session::session_switches::GameplayTweaks::exp_rate_label(
                    s.switches.gold_rate_permille.unwrap_or(GOLD_RATE_RETAIL),
                )
            }
            Self::FortressFix => on_off(!s.switches.no_fortress_encounter_fix),
            Self::TetsuSparFix => on_off(!s.switches.no_tetsu_spar_fix),
            Self::EnemyItemCursorFix => on_off(!s.switches.no_enemy_item_cursor_fix),
            Self::JewelFix => on_off(s.switches.jewel_fix),
            Self::HpReadoutGuard => on_off(!s.switches.no_hp_readout_guard),
            Self::StoneScaleFix => on_off(!s.switches.no_stone_scale_fix),
            Self::BioCastleApproach => on_off(!s.switches.no_bio_castle_approach),
            Self::HealNumerals => on_off(s.switches.heal_numerals),
            Self::BonusDrop => on_off(s.switches.equipment_drops),
            Self::SaveAnywhere => on_off(s.switches.save_anywhere),
            Self::ActionMovement => on_off(s.switches.action_movement),
            Self::SpiritAp => s.switches.spirit_ap.unwrap_or(SPIRIT_AP_RETAIL).to_string(),
            Self::DamageAp => s.switches.damage_ap.unwrap_or(DAMAGE_AP_RETAIL).to_string(),
            Self::SeruCatchRate => Tweaks::catch_rate_label(s.switches.seru_catch_pct),
            Self::EnemyAttacks => {
                Tweaks::exp_rate_label(s.switches.enemy_attack_permille.unwrap_or(SCALE_RETAIL))
            }
            Self::EnemyStats => {
                Tweaks::exp_rate_label(s.switches.enemy_stat_permille.unwrap_or(SCALE_RETAIL))
            }
            Self::RetailTileCrop => on_off(opts.retail_view_window),
            Self::RetailObjectWindow => on_off(opts.retail_static_window),
            Self::PalClock => on_off(opts.pal_clock),
            Self::Retail => on_off(s.switches.retail),
        }
    }

    /// The row's value in the original game, as [`Self::value`] shows it:
    /// the options under `OptionsState::pin_retail` and the launch switches
    /// under `WorldToggles::pin_retail`'s values. `None` for a row the
    /// original has no counterpart for (the window, the volumes, the
    /// enhanced lighting's time of day, the *No enhancements* switch
    /// itself).
    pub fn original_value(self) -> Option<String> {
        match self {
            Self::Preset
            | Self::UiLayoutFile
            | Self::Fullscreen
            | Self::WindowSize
            | Self::WholeStepScale
            | Self::RenderScale
            | Self::AutoQuality
            | Self::TemporalAaQuality
            | Self::Theme
            | Self::TimeOfDay
            | Self::MasterVolume
            | Self::Mute
            | Self::MusicVolume
            | Self::SfxVolume
            | Self::MonoDownmix
            | Self::PauseOnFocusLoss
            | Self::StickDeadZone
            | Self::TouchControls
            | Self::TouchReturn
            | Self::TouchHideOnPad
            | Self::TouchOpacity
            | Self::TouchSize
            | Self::TouchVibration
            // The original's pace is the disc's: 60 Hz on the USA disc that
            // No enhancements plays as, 50 on a PAL one.
            | Self::PalClock
            | Self::Retail => None,
            _ => {
                let (opts, s) = original_state();
                Some(self.value(&opts, &s))
            }
        }
    }

    /// The row a play-window hotkey toggles (`F4` See-through walls, `I`
    /// Enhanced lighting, ...), so the hotkey panel reads the same
    /// original value the launcher shows.
    pub fn for_hotkey(hotkey: legaia_engine_session::hotkeys::HostHotkey) -> Option<OptionRow> {
        use legaia_engine_session::hotkeys::HostHotkey as H;
        Some(match hotkey {
            H::OcclusionFade => Self::SeeThroughWalls,
            H::TimeOfDay => Self::TimeOfDay,
            H::VolumetricFog => Self::GroundFog,
            H::EnhancedLighting => Self::EnhancedLighting,
            H::LightShadows => Self::LampShadows,
            H::CameraDistance => Self::CameraDistance,
            H::PreciseMovement => Self::PreciseMovement,
            H::Bloom => Self::Bloom,
            H::AmbientOcclusion => Self::AmbientOcclusion,
            H::TemporalAa => Self::TemporalAa,
            H::AudioMute => Self::Mute,
            H::DiagRows
            | H::DebugCamera
            | H::CheatMaxAp
            | H::CheatEncounters
            | H::ReloadPack
            | H::Screenshot
            | H::QuickSave
            | H::QuickLoad => {
                return None;
            }
        })
    }

    /// The play window's key for the row as a player reads it (`I`, `F9`,
    /// `F11` for the fullscreen row), or `None` for a row no key reaches.
    /// The `F12` settings page letters it beside the row's label, so the
    /// key is learned where the setting is.
    pub fn hotkey_label(self) -> Option<&'static str> {
        if self == Self::Fullscreen {
            return Some("F11");
        }
        legaia_engine_session::hotkeys::HOST_HOTKEYS
            .iter()
            .find(|(h, _)| Self::for_hotkey(*h) == Some(self))
            .map(|(h, _)| h.key_label())
    }

    /// Whether the row shows a value the original game does not have (an
    /// enhancement, a fix or a tweak switched on). `false` for a row with
    /// no original counterpart.
    pub fn departs_from_original(
        self,
        opts: &legaia_engine_menus::options::OptionsState,
        s: &LauncherSettings,
    ) -> bool {
        self.original_value()
            .is_some_and(|o| o != self.value(opts, s))
    }

    /// Why the row has no effect with the other rows as they are (temporal
    /// AA's upscale quality while temporal AA is off, the lamp rows under
    /// plain lighting, the clean-picture rows under the PlayStation pixel
    /// look), or `None` while it acts. Both option lists draw such a row
    /// faint and add the reason to its help; its value still steps, so it is
    /// set for when it applies.
    pub fn inactive_reason(
        self,
        opts: &legaia_engine_menus::options::OptionsState,
        s: &LauncherSettings,
    ) -> Option<&'static str> {
        if s.switches.psx_render
            && matches!(
                self,
                Self::TemporalAa
                    | Self::TemporalAaQuality
                    | Self::SpatialAa
                    | Self::TextureFilter
                    | Self::RenderScale
                    | Self::AutoQuality
            )
        {
            return Some("No effect under the PlayStation pixel look.");
        }
        use legaia_engine_touch::visibility::Show;
        match self {
            Self::TouchReturn | Self::TouchHideOnPad if opts.touch_controls != Show::Auto => {
                Some("Only with On-screen controls on Auto.")
            }
            Self::TouchOpacity | Self::TouchSize | Self::TouchVibration
                if opts.touch_controls == Show::Never =>
            {
                Some("No effect while On-screen controls is Never.")
            }
            Self::TemporalAaQuality if !opts.temporal_aa.is_on() => {
                Some("No effect while Temporal AA is Off.")
            }
            Self::TimeOfDay | Self::LampShadows if !opts.enhanced_lighting => {
                Some("No effect while Enhanced lighting is Off.")
            }
            _ => None,
        }
    }

    /// Why the row reads faint, if it does: held by *No enhancements*
    /// (`retail`, the row [`Self::overridden_by_retail`]), else switched off
    /// by another row ([`Self::inactive_reason`]). Both option lists put it
    /// after the row's help, in the same words.
    pub fn faint_reason(
        self,
        opts: &legaia_engine_menus::options::OptionsState,
        s: &LauncherSettings,
    ) -> Option<&'static str> {
        if s.switches.retail && self.overridden_by_retail() {
            Some(RETAIL_HOLDS_ROW)
        } else {
            self.inactive_reason(opts, s)
        }
    }

    /// The row's value on a first start: the game's own option default, or
    /// the launch switch's, as [`Self::value`] shows it.
    pub fn default_value(self) -> String {
        self.value(&first_start_options(), &LauncherSettings::default())
    }

    /// Whether the row shows its first-start value.
    pub fn is_default(
        self,
        opts: &legaia_engine_menus::options::OptionsState,
        s: &LauncherSettings,
    ) -> bool {
        // The size's text also follows *Aspect*.
        if self == Self::WindowSize {
            return opts.window_scale == first_start_options().window_scale;
        }
        self.value(opts, s) == self.default_value()
    }

    /// Put the row back on its first-start value, leaving every other row
    /// as it is.
    pub fn reset(
        self,
        opts: &mut legaia_engine_menus::options::OptionsState,
        s: &mut LauncherSettings,
    ) {
        let o = first_start_options();
        let d = PersistedSwitches::default();
        let w = &mut s.switches;
        match self {
            Self::Preset => {
                legaia_engine_session::look_and_feel::reset_to_enhanced(opts, &mut s.switches)
            }
            Self::Picture => legaia_engine_session::picture_preset::apply_picture_preset(
                opts,
                legaia_engine_session::picture_preset::picture_preset(&o),
            ),
            Self::Fullscreen => opts.fullscreen = o.fullscreen,
            Self::Theme => opts.ui_theme = o.ui_theme,
            Self::WindowSize => opts.window_scale = o.window_scale,
            Self::WholeStepScale => opts.integer_scale = o.integer_scale,
            Self::Aspect => opts.view_aspect = o.view_aspect,
            Self::RenderScale => opts.render_scale = o.render_scale,
            Self::PillarboxCutscenes => opts.pillarbox_cutscenes = o.pillarbox_cutscenes,
            Self::UiLayout => {
                opts.ui_layout = o.ui_layout;
                opts.ui_layout_auto = o.ui_layout_auto;
            }
            Self::UiLayoutFile => opts.ui_layout_file = o.ui_layout_file,
            Self::DisplayFilter => opts.display_filter = o.display_filter,
            Self::EnhancedLighting => opts.enhanced_lighting = o.enhanced_lighting,
            Self::TimeOfDay => opts.lighting_time_of_day = o.lighting_time_of_day,
            Self::LampShadows => opts.light_shadows = o.light_shadows,
            Self::SeeThroughWalls => opts.occlusion_fade = o.occlusion_fade,
            Self::GroundFog => opts.volumetric_fog = o.volumetric_fog,
            Self::Bloom => opts.bloom = o.bloom,
            Self::AmbientOcclusion => opts.ssao = o.ssao,
            Self::TemporalAa => opts.temporal_aa = o.temporal_aa,
            Self::TemporalAaQuality => opts.temporal_aa_quality = o.temporal_aa_quality,
            Self::SpatialAa => opts.spatial_aa = o.spatial_aa,
            Self::Sharpen => opts.sharpen = o.sharpen,
            Self::ColorGrade => opts.color_grade = o.color_grade,
            Self::TextureFilter => opts.texture_filter = o.texture_filter,
            Self::PsxRender => w.psx_render = d.psx_render,
            Self::CameraDistance => opts.camera_distance = o.camera_distance,
            Self::PreciseMovement => opts.precise_movement = o.precise_movement,
            Self::ReduceFlashing => opts.reduce_flashing = o.reduce_flashing,
            Self::MasterVolume => opts.master_volume = o.master_volume,
            Self::Mute => opts.muted = o.muted,
            Self::MusicVolume => opts.bgm_volume = o.bgm_volume,
            Self::SfxVolume => opts.sfx_volume = o.sfx_volume,
            Self::MonoDownmix => opts.downmix_mono = o.downmix_mono,
            Self::PauseOnFocusLoss => opts.pause_on_focus_loss = o.pause_on_focus_loss,
            Self::AutoQuality => opts.auto_quality = o.auto_quality,
            Self::CastSpeed => opts.cast_speed_controls = o.cast_speed_controls,
            Self::StickDeadZone => opts.stick_dead_zone = o.stick_dead_zone,
            Self::TouchControls => opts.touch_controls = o.touch_controls,
            Self::TouchReturn => opts.touch_return = o.touch_return,
            Self::TouchHideOnPad => opts.touch_hide_on_pad = o.touch_hide_on_pad,
            Self::TouchOpacity => opts.touch_opacity = o.touch_opacity,
            Self::TouchSize => opts.touch_size = o.touch_size,
            Self::TouchVibration => opts.touch_vibration = o.touch_vibration,
            Self::EntryPulse => w.no_entry_pulse = d.no_entry_pulse,
            Self::SmoothMotion => w.no_smooth_motion = d.no_smooth_motion,
            Self::SkipLoadPauses => w.load_pauses = d.load_pauses,
            Self::InstantControls => w.no_instant_controls = d.no_instant_controls,
            Self::SmartMonsters => w.smart_monsters = d.smart_monsters,
            Self::ArtsSavedList => w.arts_saved_list = d.arts_saved_list,
            Self::ShinySeru => w.no_shiny_seru = d.no_shiny_seru,
            Self::FleeExp => w.flee_exp = d.flee_exp,
            Self::ExpRate => w.exp_rate_permille = d.exp_rate_permille,
            Self::GoldRate => w.gold_rate_permille = d.gold_rate_permille,
            Self::FortressFix => w.no_fortress_encounter_fix = d.no_fortress_encounter_fix,
            Self::TetsuSparFix => w.no_tetsu_spar_fix = d.no_tetsu_spar_fix,
            Self::EnemyItemCursorFix => w.no_enemy_item_cursor_fix = d.no_enemy_item_cursor_fix,
            Self::JewelFix => w.jewel_fix = d.jewel_fix,
            Self::HpReadoutGuard => w.no_hp_readout_guard = d.no_hp_readout_guard,
            Self::StoneScaleFix => w.no_stone_scale_fix = d.no_stone_scale_fix,
            Self::BioCastleApproach => w.no_bio_castle_approach = d.no_bio_castle_approach,
            Self::HealNumerals => w.heal_numerals = d.heal_numerals,
            Self::BonusDrop => w.equipment_drops = d.equipment_drops,
            Self::SaveAnywhere => w.save_anywhere = d.save_anywhere,
            Self::ActionMovement => w.action_movement = d.action_movement,
            Self::SpiritAp => w.spirit_ap = d.spirit_ap,
            Self::DamageAp => w.damage_ap = d.damage_ap,
            Self::SeruCatchRate => w.seru_catch_pct = d.seru_catch_pct,
            Self::EnemyAttacks => w.enemy_attack_permille = d.enemy_attack_permille,
            Self::EnemyStats => w.enemy_stat_permille = d.enemy_stat_permille,
            Self::RetailTileCrop => opts.retail_view_window = o.retail_view_window,
            Self::RetailObjectWindow => opts.retail_static_window = o.retail_static_window,
            Self::PalClock => opts.pal_clock = o.pal_clock,
            Self::Retail => w.retail = d.retail,
        }
    }

    /// Step the row's value: `dir >= 0` forward, `dir < 0` back. A switch
    /// flips either way, a volume clamps to `0..=10`, a list wraps.
    pub fn adjust(
        self,
        opts: &mut legaia_engine_menus::options::OptionsState,
        s: &mut LauncherSettings,
        dir: i8,
    ) {
        let step = |v: u8| -> u8 {
            if dir < 0 {
                v.saturating_sub(1)
            } else {
                v.saturating_add(1)
                    .min(legaia_engine_menus::options::VOLUME_MAX)
            }
        };
        match self {
            // Original is the session switch, so the rows under it keep their
            // values: stepping away finds a Custom mix where it was left.
            Self::Preset => {
                legaia_engine_session::look_and_feel::toggle_original(&mut s.switches);
            }
            Self::Picture => {
                legaia_engine_session::picture_preset::step_picture_preset(opts, dir);
            }
            Self::Fullscreen => opts.fullscreen ^= true,
            Self::WholeStepScale => opts.integer_scale ^= true,
            Self::Aspect => opts.view_aspect = opts.view_aspect.stepped(dir),
            Self::RenderScale => opts.render_scale = opts.render_scale.stepped(dir),
            Self::PillarboxCutscenes => opts.pillarbox_cutscenes ^= true,
            Self::UiLayout => opts.step_ui_layout(dir, offers_touch_layout()),
            // Forward is the host's file dialog (`choose_ui_layout_file`);
            // back lets the file go.
            Self::UiLayoutFile if dir < 0 => opts.ui_layout_file = None,
            Self::UiLayoutFile => {}
            Self::DisplayFilter => opts.display_filter = opts.display_filter.stepped(dir),
            Self::TextureFilter => opts.texture_filter = opts.texture_filter.stepped(dir),
            Self::Theme => opts.ui_theme = opts.ui_theme.stepped(dir),
            Self::WindowSize => {
                let (lo, hi) = WINDOW_SCALES;
                let cur = opts.window_scale.clamp(lo, hi);
                // Wraps, like the other lists.
                opts.window_scale = if dir < 0 {
                    if cur == lo { hi } else { cur - 1 }
                } else if cur == hi {
                    lo
                } else {
                    cur + 1
                };
            }
            Self::EnhancedLighting => opts.enhanced_lighting ^= true,
            Self::TimeOfDay => {
                let cur = TIMES_OF_DAY
                    .iter()
                    .position(|t| t.eq_ignore_ascii_case(&opts.lighting_time_of_day))
                    .unwrap_or(0);
                let n = TIMES_OF_DAY.len();
                let next = if dir < 0 {
                    (cur + n - 1) % n
                } else {
                    (cur + 1) % n
                };
                opts.lighting_time_of_day = TIMES_OF_DAY[next].to_string();
            }
            Self::LampShadows => opts.light_shadows ^= true,
            Self::SeeThroughWalls => opts.occlusion_fade ^= true,
            Self::GroundFog => opts.volumetric_fog ^= true,
            Self::Bloom => opts.bloom ^= true,
            Self::SpatialAa => opts.spatial_aa = opts.spatial_aa.stepped(dir),
            Self::Sharpen => {
                opts.sharpen = legaia_engine_camera::post_fx::step_sharpen(opts.sharpen, dir)
            }
            Self::ColorGrade => opts.color_grade = opts.color_grade.stepped(dir),
            Self::AmbientOcclusion => opts.ssao ^= true,
            Self::TemporalAa => opts.temporal_aa = opts.temporal_aa.stepped(dir),
            Self::TemporalAaQuality => {
                opts.temporal_aa_quality = opts.temporal_aa_quality.stepped(dir)
            }
            Self::PsxRender => s.switches.psx_render ^= true,
            Self::CameraDistance => {
                // A three-step cycle: back one is forward two.
                let c = opts.camera_distance.cycle();
                opts.camera_distance = if dir < 0 { c.cycle() } else { c };
            }
            Self::PreciseMovement => opts.precise_movement ^= true,
            Self::ReduceFlashing => opts.reduce_flashing ^= true,
            Self::MasterVolume => {
                use legaia_engine_menus::options::MASTER_VOLUME_MAX;
                let v = opts.master_volume.min(MASTER_VOLUME_MAX);
                opts.master_volume = if dir < 0 {
                    v.saturating_sub(MASTER_VOLUME_STEP)
                } else {
                    v.saturating_add(MASTER_VOLUME_STEP).min(MASTER_VOLUME_MAX)
                };
            }
            Self::MusicVolume => opts.bgm_volume = step(opts.bgm_volume),
            Self::SfxVolume => opts.sfx_volume = step(opts.sfx_volume),
            Self::Mute => opts.muted ^= true,
            Self::MonoDownmix => opts.downmix_mono ^= true,
            Self::PauseOnFocusLoss => opts.pause_on_focus_loss ^= true,
            Self::AutoQuality => opts.auto_quality ^= true,
            Self::CastSpeed => opts.cast_speed_controls ^= true,
            Self::StickDeadZone => opts.step_stick_dead_zone(dir),
            Self::TouchControls => opts.touch_controls = opts.touch_controls.step(dir),
            Self::TouchReturn => opts.touch_return ^= true,
            Self::TouchHideOnPad => opts.touch_hide_on_pad ^= true,
            Self::TouchOpacity => opts.step_touch_opacity(dir),
            Self::TouchSize => opts.step_touch_size(dir),
            Self::TouchVibration => opts.touch_vibration ^= true,
            Self::EntryPulse => s.switches.no_entry_pulse ^= true,
            Self::SmoothMotion => s.switches.no_smooth_motion ^= true,
            Self::SkipLoadPauses => s.switches.load_pauses ^= true,
            Self::InstantControls => s.switches.no_instant_controls ^= true,
            Self::SmartMonsters => s.switches.smart_monsters ^= true,
            Self::ArtsSavedList => s.switches.arts_saved_list ^= true,
            Self::ShinySeru => s.switches.no_shiny_seru ^= true,
            Self::FleeExp => s.switches.flee_exp ^= true,
            Self::ExpRate => {
                let next = legaia_engine_session::session_switches::GameplayTweaks::step_exp_rate(
                    s.switches.exp_rate_permille.unwrap_or(EXP_RATE_RETAIL),
                    dir,
                );
                s.switches.exp_rate_permille = (next != EXP_RATE_RETAIL).then_some(next);
            }
            Self::GoldRate => {
                let next = legaia_engine_session::session_switches::GameplayTweaks::step_gold_rate(
                    s.switches.gold_rate_permille.unwrap_or(GOLD_RATE_RETAIL),
                    dir,
                );
                s.switches.gold_rate_permille = (next != GOLD_RATE_RETAIL).then_some(next);
            }
            Self::FortressFix => s.switches.no_fortress_encounter_fix ^= true,
            Self::TetsuSparFix => s.switches.no_tetsu_spar_fix ^= true,
            Self::EnemyItemCursorFix => s.switches.no_enemy_item_cursor_fix ^= true,
            Self::JewelFix => s.switches.jewel_fix ^= true,
            Self::HpReadoutGuard => s.switches.no_hp_readout_guard ^= true,
            Self::StoneScaleFix => s.switches.no_stone_scale_fix ^= true,
            Self::BioCastleApproach => s.switches.no_bio_castle_approach ^= true,
            Self::HealNumerals => s.switches.heal_numerals ^= true,
            Self::BonusDrop => s.switches.equipment_drops ^= true,
            Self::SaveAnywhere => s.switches.save_anywhere ^= true,
            Self::ActionMovement => s.switches.action_movement ^= true,
            Self::SpiritAp => step_opt(&mut s.switches.spirit_ap, &Tweaks::SPIRIT_AP_STEPS, dir),
            Self::DamageAp => step_opt(&mut s.switches.damage_ap, &Tweaks::DAMAGE_AP_STEPS, dir),
            Self::SeruCatchRate => {
                let next =
                    Tweaks::step_in(&Tweaks::CATCH_RATE_STEPS, s.switches.seru_catch_pct, dir);
                s.switches.seru_catch_pct = next;
            }
            Self::EnemyAttacks => step_opt(
                &mut s.switches.enemy_attack_permille,
                &Tweaks::ENEMY_ATTACK_RATES,
                dir,
            ),
            Self::EnemyStats => step_opt(
                &mut s.switches.enemy_stat_permille,
                &Tweaks::ENEMY_STAT_RATES,
                dir,
            ),
            Self::RetailTileCrop => opts.retail_view_window ^= true,
            Self::RetailObjectWindow => opts.retail_static_window ^= true,
            Self::PalClock => opts.pal_clock ^= true,
            Self::Retail => s.switches.retail ^= true,
        }
    }
}

/// The retail dialog font of the disc at `bin`, so the launcher can letter
/// its screen the way the game does: the font TIM inside `PROT.DAT` and the
/// advance table in the boot executable (the same two reads a `--disc` boot
/// makes). `None` when either is unreachable; the launcher then keeps its
/// built-in font. Read at runtime from the user's disc; nothing is written.
pub fn disc_font(bin: &Path) -> Option<legaia_font::Font> {
    let mut raw = psx_iso::raw::RawDisc::open(bin).ok()?;
    let volume = psx_iso::iso9660::read_volume(&mut raw).ok()?;
    let files = psx_iso::iso9660::walk_files(&mut raw, &volume.root).ok()?;
    let find = |name: &str| {
        files
            .iter()
            .find(|(p, _)| {
                let p = p.trim_start_matches(['/', '\\']);
                let p = p.split(';').next().unwrap_or(p);
                p.eq_ignore_ascii_case(name)
            })
            .map(|(_, rec)| rec.clone())
    };
    let prot = find("PROT.DAT")?;
    let sector = psx_iso::raw::USER_DATA_SIZE as u64;
    // The executable in USA coordinates: a mapped PAL build's width table is
    // then read at the address the font reader knows.
    let raw = std::cell::RefCell::new(raw);
    let scus = legaia_prot::build_map::usa_executable(&|name| {
        let rec = find(name).ok_or_else(|| anyhow::anyhow!("{name} is not on the disc"))?;
        let mut out = Vec::new();
        raw.borrow_mut()
            .read_user_data(rec.lba, rec.size.div_ceil(sector as u32), &mut out)?;
        out.truncate(rec.size as usize);
        Ok(out)
    })
    .ok()?;
    let mut raw = raw.into_inner();
    let start = legaia_font::FONT_TIM_PROT_DAT_OFFSET;
    let end = start + legaia_font::FONT_TIM_LEN as u64;
    let first = start / sector;
    let count = end.div_ceil(sector) - first;
    let mut buf = Vec::new();
    raw.read_user_data(prot.lba + first as u32, count as u32, &mut buf)
        .ok()?;
    let skip = (start - first * sector) as usize;
    let tim = buf.get(skip..skip + legaia_font::FONT_TIM_LEN)?;
    let font = legaia_font::Font::from_disc_with_accents(tim, &scus).ok()?;
    // The launcher letters itself in the menu face: on a PAL disc that is
    // the build's first advance table, not the one at the NA address.
    Some(
        match legaia_prot::build_map::BuildMap::menu_face_widths(&scus) {
            Some(widths) => font.with_widths(widths),
            None => font,
        },
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as Pb;

    /// Set on the copy of this test program [`portable_child`] runs as.
    #[cfg(target_os = "linux")]
    const PORTABLE_CHILD: &str = "LEGAIA_TEST_PORTABLE_CHILD";

    /// Starting another game keeps the interrupted one, however many times
    /// it happens; resuming one takes it back and leaves the others.
    #[test]
    fn an_interrupted_game_outlives_the_next_one() {
        use super::*;
        let dir = tempfile::tempdir().unwrap();
        let current = dir.path().join(INTERRUPTED_SAVE);
        let save = |scene: &str| {
            let resume = legaia_save::SaveResume {
                scene: scene.into(),
                ..Default::default()
            };
            legaia_save::SaveFile::default().write_with_resume(&resume)
        };
        let start = |resume: Option<&Path>| set_aside_in(dir.path(), resume).unwrap();
        // Nothing to keep; then Resume game, which leaves it in place.
        assert_eq!(start(None), None);
        std::fs::write(&current, save("town01")).unwrap();
        assert_eq!(start(Some(&current)), Some(current.clone()));
        assert!(set_aside_files(dir.path()).is_empty());
        // The title screen, and a second game interrupted in its turn.
        assert_eq!(start(None), None);
        assert!(!current.exists());
        std::fs::write(&current, save("map01")).unwrap();
        assert_eq!(start(None), None);
        let kept = set_aside_files(dir.path());
        assert_eq!(kept.len(), 2);
        // Back to the first, with a third in the way.
        std::fs::write(&current, save("map02")).unwrap();
        let first = dir.path().join("interrupted-1.lgsf");
        let resumed = start(Some(&first)).unwrap();
        assert_eq!(inspect_session(&resumed).as_deref(), Ok("town01"));
        assert_eq!(resumed.file_name(), current.file_name());
        let mut scenes: Vec<_> = set_aside_files(dir.path())
            .iter()
            .map(|p| inspect_session(p).unwrap())
            .collect();
        scenes.sort();
        assert_eq!(scenes, ["map01", "map02"]);
    }

    /// Quitting again moves the copy on; quitting a game played for less
    /// time puts the longer one aside instead of writing over it.
    #[test]
    fn a_quit_game_outlives_a_shorter_one() {
        use super::*;
        let dir = tempfile::tempdir().unwrap();
        let quit = |scene: &str, seconds: u32| {
            let resume = legaia_save::SaveResume {
                scene: scene.into(),
                ..Default::default()
            };
            let mut sf = legaia_save::SaveFile::default();
            sf.ext_v2.play_time_seconds = seconds;
            keep_left_off_in(dir.path(), &sf.write_with_resume(&resume)).unwrap();
        };
        let left = dir.path().join(LEFT_OFF_SAVE);
        quit("town01", 100);
        quit("map01", 200);
        assert!(set_aside_files(dir.path()).is_empty());
        assert_eq!(inspect_session(&left).as_deref(), Ok("map01"));
        quit("town01", 60);
        assert_eq!(inspect_session(&left).as_deref(), Ok("town01"));
        let kept = set_aside_files(dir.path());
        assert_eq!(kept.len(), 1);
        assert_eq!(inspect_session(&kept[0]).as_deref(), Ok("map01"));
    }

    /// The child half of the test below, in a folder of its own: the crash
    /// copy is one per process and goes to the working directory.
    #[test]
    fn fallen_run_child() {
        use super::*;
        if std::env::var_os(FALLEN_RUN_CHILD).is_none() {
            return;
        }
        let game = |run_id: u64| {
            let mut sf = legaia_save::SaveFile::default();
            if run_id != 0 {
                let run = legaia_engine_run_rules::save::RunSave {
                    run_id,
                    ..Default::default()
                };
                sf.ext_v2.run_rules = run.encode();
            }
            let bytes = sf.write_with_resume(&legaia_save::SaveResume {
                scene: "town01".into(),
                ..Default::default()
            });
            let (back, _) = legaia_save::SaveFile::parse_with_resume(&bytes).unwrap();
            assert_eq!(
                legaia_engine_menu_runtime::card_write::ironman_run_id(&back),
                run_id
            );
            bytes
        };
        let there = |name: &str| Path::new(name).exists();
        // The party of run 7 falls while the launcher's folder also holds
        // another run and a game without the rule.
        std::fs::write("interrupted-1.lgsf", game(7)).unwrap();
        std::fs::write("interrupted-2.lgsf", game(8)).unwrap();
        std::fs::write("interrupted-3.lgsf", game(0)).unwrap();
        std::fs::write(LEFT_OFF_SAVE, game(7)).unwrap();
        publish_crash_copy(Some(game(7)));
        assert!(there(INTERRUPTED_SAVE));
        erase_set_aside_run(7);
        // The process may be killed from here on, or panic.
        assert!(!there(INTERRUPTED_SAVE), "the fallen run is offered again");
        write_crash_copy();
        assert!(!there(INTERRUPTED_SAVE), "a panic wrote the fallen run");
        assert!(!there("interrupted-1.lgsf") && !there(LEFT_OFF_SAVE));
        assert!(there("interrupted-2.lgsf") && there("interrupted-3.lgsf"));
        // Another run's copies stay, held and on disk; so do those of a
        // game without the rule, whatever is asked.
        for (kept, fell) in [(8, 7), (0, 7), (0, 0)] {
            std::fs::write(LEFT_OFF_SAVE, game(kept)).unwrap();
            publish_crash_copy(Some(game(kept)));
            erase_set_aside_run(fell);
            assert!(there(INTERRUPTED_SAVE) && there(LEFT_OFF_SAVE));
            std::fs::remove_file(INTERRUPTED_SAVE).unwrap();
            write_crash_copy();
            assert_eq!(std::fs::read(INTERRUPTED_SAVE).unwrap(), game(kept));
        }
        std::fs::write("done", "").unwrap();
    }

    const FALLEN_RUN_CHILD: &str = "LEGAIA_FALLEN_RUN_CHILD";

    /// Once an ironman run's party fell nothing of it is left to resume,
    /// even if the game is killed before the title comes back.
    #[test]
    fn a_fallen_run_leaves_no_copy() {
        let dir = tempfile::tempdir().unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "launcher::tests::fallen_run_child"])
            .env(FALLEN_RUN_CHILD, "1")
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(
            out.status.success() && dir.path().join("done").exists(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
    }

    /// Every file the game keeps on its own account, written the way it
    /// writes it: only [`portable_mode_writes_nothing_outside_its_folder`]
    /// runs it, from a program folder of its own.
    #[test]
    #[cfg(target_os = "linux")]
    fn portable_child() {
        use super::*;
        if std::env::var_os(PORTABLE_CHILD).is_none() {
            return;
        }
        let root = portable::root().expect("portable").to_path_buf();
        let data = data_dir().unwrap();
        let settings = settings_path().unwrap();
        let mut s = LauncherSettings::default();
        s.remember_disc(&root.join("discs/Legaia.bin"));
        s.save(&settings).unwrap();
        let text = std::fs::read_to_string(&settings).unwrap();
        assert!(text.contains("disc = \"discs/Legaia.bin\""), "{text}");
        assert_eq!(LauncherSettings::load(&settings).unwrap(), s);
        let put = |p: PathBuf| {
            assert!(p.is_absolute(), "{}", p.display());
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, b"x").unwrap();
        };
        std::env::set_current_dir(&data).unwrap();
        for own in [
            OPTIONS_FILE,
            INPUT_FILE,
            GAME_LOG,
            INTERRUPTED_SAVE,
            LEFT_OFF_SAVE,
        ] {
            put(data.join(own));
        }
        put(data.join(SAVES_DIR).join("memcard1.mcr"));
        put(packs_dir().unwrap().join("a.lxpack"));
        put(patched_dir().unwrap().join("a.bin"));
        put(legaia_engine_session::party_override::cache_dir_in(&data).join("a"));
        put(pipeline_cache_dir().unwrap().join("a"));
        put(crate::window::player_screenshot::screenshot_dir().join("a.png"));
        put(crate::window::netplay::NetRemembered::path().unwrap());
        put(crate::window_placement::path().unwrap());
        put(explorer_settings_path().unwrap());
        assert_eq!(saves_left_behind(), None);
    }

    /// With `portable.txt` beside the programs, what the game writes stays
    /// in the program folder: this test program, as the `legaia-engine` of an
    /// unpacked archive, writes one of everything with an empty home folder,
    /// which is empty still afterwards.
    #[test]
    #[cfg(target_os = "linux")]
    fn portable_mode_writes_nothing_outside_its_folder() {
        use legaia_app_theme::portable::{DATA_DIR, MARKER};
        let top = tempfile::tempdir().unwrap();
        let (root, home) = (top.path().join("Legaia"), top.path().join("home"));
        let tools = root.join(legaia_app_theme::release_layout::TOOLS_DIR);
        std::fs::create_dir_all(&tools).unwrap();
        std::fs::create_dir(&home).unwrap();
        std::fs::write(root.join(MARKER), b"").unwrap();
        let exe = tools.join("legaia-engine");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let mut cmd = std::process::Command::new(&exe);
        cmd.args(["--exact", "launcher::tests::portable_child"])
            .env(PORTABLE_CHILD, "1")
            .env("HOME", &home)
            .current_dir(&root);
        for (var, _) in std::env::vars_os() {
            let name = var.to_string_lossy();
            if name.starts_with("XDG_") || name.starts_with("LEGAIA_ENGINE_") {
                cmd.env_remove(&var);
            }
        }
        let out = cmd.output().unwrap();
        let log = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{log}");
        assert!(log.contains("1 passed"), "the child ran nothing: {log}");
        let names = |d: &std::path::Path| {
            let mut v: Vec<_> = std::fs::read_dir(d)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            v.sort();
            v
        };
        assert_eq!(names(&home), Vec::<String>::new());
        assert_eq!(names(top.path()), ["Legaia", "home"]);
        assert_eq!(
            names(&root),
            [
                tools.file_name().unwrap().to_str().unwrap(),
                DATA_DIR,
                MARKER
            ]
        );
        assert_eq!(names(&tools), ["legaia-engine"]);
        assert_eq!(
            names(&root.join(DATA_DIR)),
            ["cache", "legaia-engine", "legaia-explorer", "screenshots"]
        );
    }

    /// The desktop programs ask the platform for a per-user folder only in
    /// the functions that ask [`legaia_app_theme::portable`] first (and in
    /// the search for other emulators' cards, which reads). A new file kept
    /// in the platform folder directly would leave a portable folder.
    #[test]
    fn per_user_folders_are_asked_for_in_one_place() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    let n = [
                        "config",
                        "data",
                        "data_local",
                        "cache",
                        "state",
                        "preference",
                    ]
                    .iter()
                    .map(|k| text.matches(&format!("dirs::{k}_dir")).count())
                    .sum::<usize>();
                    if n > 0 {
                        out.push(format!("{} {n}", p.file_name().unwrap().to_string_lossy()));
                    }
                }
            }
        }
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut found = Vec::new();
        for c in [
            "engine-shell",
            "explorer",
            "asset-viewer",
            "updater",
            "app-theme",
        ] {
            walk(&crates.join(c).join("src"), &mut found);
        }
        found.sort();
        assert_eq!(
            found,
            // config_dir, per_user_data_dir, pipeline_cache_dir, the two in
            // card_finder_places and explorer_settings_path; Explorer's two
            // engine folders and its settings file; the asset viewer's crash
            // report and pipeline cache (main.rs), and its remembered window
            // (remember.rs).
            [
                "launch.rs 2",
                "launcher.rs 6",
                "main.rs 2",
                "remember.rs 1",
                "settings.rs 1"
            ],
            "ask portable::dir first, then add the place here"
        );
    }

    #[test]
    fn saves_made_before_portable_mode_are_pointed_at() {
        let top = tempfile::tempdir().unwrap();
        let (old, new) = (top.path().join("old"), top.path().join("new"));
        let left = || super::saves_left_in(&old, &new);
        assert_eq!(left(), None);
        std::fs::create_dir_all(old.join("saves")).unwrap();
        assert_eq!(left(), None, "an empty folder is nothing left behind");
        std::fs::write(old.join("saves/memcard1.mcr"), b"x").unwrap();
        assert_eq!(left(), Some(old.join("saves")));
        std::fs::create_dir_all(new.join("saves")).unwrap();
        std::fs::write(new.join("saves/memcard1.mcr"), b"y").unwrap();
        assert_eq!(left(), None, "the portable folder has saves of its own");
    }

    /// The *Window size* step opens at the shape *Aspect* draws: 4:3 steps
    /// for the original picture or an unknown screen, the screen's own shape
    /// under *Match window* (held to 21:9), a fixed shape otherwise.
    #[test]
    fn game_window_follows_the_aspect() {
        use legaia_engine_camera::widescreen::ViewAspect as A;
        let size = super::game_window_size;
        assert_eq!(size(3, A::Original, Some(16.0 / 9.0)), [960, 720]);
        assert_eq!(size(3, A::MatchWindow, None), [960, 720]);
        assert_eq!(size(3, A::MatchWindow, Some(16.0 / 9.0)), [1280, 720]);
        assert_eq!(size(2, A::MatchWindow, Some(16.0 / 10.0)), [768, 480]);
        assert_eq!(size(3, A::MatchWindow, Some(32.0 / 9.0)), [1680, 720]);
        // A portrait screen never narrows the window below 4:3.
        assert_eq!(size(3, A::MatchWindow, Some(0.5)), [960, 720]);
        assert_eq!(size(4, A::Wide16x9, None), [1707, 960]);
        assert_eq!(size(9, A::Original, None), [1920, 1440], "the step clamps");
    }

    /// A first start opens a window a player can read on a large monitor
    /// left at 100%, and the default everywhere else.
    #[test]
    fn a_first_start_sizes_the_game_to_a_large_unscaled_monitor() {
        use super::first_start_window_scale as first;
        assert_eq!(first((1920, 1080), 1.0), None);
        assert_eq!(first((3840, 2160), 2.0), None, "the desktop scales it");
        assert_eq!(first((2560, 1440), 1.0), Some(4));
        assert_eq!(first((3840, 2160), 1.0), Some(6));
        assert_eq!(first((5120, 2880), 1.0), Some(6), "the widest step");
    }

    /// The launcher sees the game's window-up line however the pipe cuts
    /// the stream, and not before the whole line has come.
    #[test]
    fn window_up_watch_finds_the_line_across_reads() {
        let text = format!("[INFO] log line\n{}\nmore\n", super::WINDOW_UP_LINE);
        let bytes = text.as_bytes();
        let at = text.find(super::WINDOW_UP_LINE).unwrap();
        for cut in [1, 3, 7, at + 5, bytes.len()] {
            let mut w = super::WindowUpWatch::default();
            let seen = bytes.chunks(cut).map(|c| w.feed(c)).collect::<Vec<_>>();
            let first = seen.iter().position(|&b| b).expect("seen");
            assert!(
                (first + 1) * cut >= at + super::WINDOW_UP_LINE.len(),
                "cut {cut}"
            );
        }
        let mut w = super::WindowUpWatch::default();
        assert!(!w.feed(b"legaia-engine: game window"));
        assert!(!w.feed(b" down\n"));
    }

    #[test]
    fn find_disc_prefers_named_files_and_a_cue_over_its_bin() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("Other.bin"), b"x").unwrap();
        let sub = root.join("Legend of Legaia (USA)");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("disc.bin"), b"x").unwrap();
        std::fs::write(sub.join("disc.cue"), b"x").unwrap();
        let accept_all = |p: &Path| {
            Ok(DiscInfo {
                path: p.to_path_buf(),
                bin: p.to_path_buf(),
                executable: USA_EXECUTABLE.into(),
                text: DiscText::Release,
            })
        };
        let found = find_disc(&[root.to_path_buf()], accept_all).expect("found");
        assert_eq!(found.path.file_name().unwrap(), "disc.cue");
        let none = find_disc(&[root.to_path_buf()], |p| {
            Err(DiscProblem::Missing(p.to_path_buf()))
        });
        assert_eq!(none, None);
        assert_eq!(find_disc(&[Pb::from("/does/not/exist")], accept_all), None);
    }

    /// A folder of dumps where a PAL release sorts first still offers the
    /// USA disc, by its executable, not by its file name.
    #[test]
    fn find_disc_prefers_the_usa_disc_to_a_pal_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for n in ["France", "Germany", "Italy", "Spain"] {
            for ext in ["bin", "cue"] {
                std::fs::write(root.join(format!("Legend of Legaia ({n}).{ext}")), b"x").unwrap();
            }
        }
        std::fs::write(root.join("Legend of Legaia.bin"), b"x").unwrap();
        let by_name = |p: &Path| {
            let pal = ["France", "Germany", "Italy", "Spain"]
                .iter()
                .any(|n| p.to_string_lossy().contains(n));
            Ok(DiscInfo {
                path: p.to_path_buf(),
                bin: p.to_path_buf(),
                executable: if pal {
                    "SLES_000.00".into()
                } else {
                    USA_EXECUTABLE.into()
                },
                text: DiscText::Release,
            })
        };
        let found = find_disc(&[root.to_path_buf()], by_name).expect("found");
        assert_eq!(found.path.file_name().unwrap(), "Legend of Legaia.bin");
    }

    /// A remembered disc that moved turns up under its own name in a
    /// searched folder or one of its subfolders, whatever it is called.
    #[test]
    fn find_moved_disc_looks_for_the_same_name() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let sub = root.join("games");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("my dump.bin"), b"x").unwrap();
        let accept_all = |p: &Path| {
            Ok(DiscInfo {
                path: p.to_path_buf(),
                bin: p.to_path_buf(),
                executable: USA_EXECUTABLE.into(),
                text: DiscText::Release,
            })
        };
        let missing = Pb::from("/gone/my dump.bin");
        let found = find_moved_disc(&missing, &[root.to_path_buf()], accept_all).expect("found");
        assert_eq!(found.path, sub.join("my dump.bin"));
        let other = Pb::from("/gone/other.bin");
        assert_eq!(
            find_moved_disc(&other, &[root.to_path_buf()], accept_all),
            None
        );
        let refused = find_moved_disc(&missing, &[root.to_path_buf()], |p| {
            Err(DiscProblem::Missing(p.to_path_buf()))
        });
        assert_eq!(refused, None);
    }

    #[test]
    fn disc_finder_lists_folders_then_disc_images() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for f in [
            "zeta.CUE",
            "alpha.bin",
            // Folds into alpha.bin's row: one disc, one row.
            "alpha.cue",
            "notes.txt",
            ".hidden.bin",
            "save.mcr",
        ] {
            std::fs::write(root.join(f), b"x").unwrap();
        }
        for d in ["Games", "apps", ".cache"] {
            std::fs::create_dir(root.join(d)).unwrap();
        }
        let got: Vec<(String, FolderEntryKind)> = list_disc_folder(root)
            .unwrap()
            .into_iter()
            .map(|e| (e.name, e.kind))
            .collect();
        use FolderEntryKind::*;
        assert_eq!(
            got,
            [
                ("apps".to_string(), Folder),
                ("Games".to_string(), Folder),
                ("alpha.bin".to_string(), File),
                ("zeta.CUE".to_string(), File),
            ]
        );
        assert!(list_disc_folder(Path::new("/does/not/exist")).is_err());
        // The finder opens beside the remembered disc when its folder is there.
        let disc = root.join("alpha.bin");
        assert_eq!(disc_finder_start(Some(&disc)).as_deref(), Some(root));
    }

    #[test]
    fn explorer_discs_are_tried_on_a_first_run() {
        let json = r#"{"last_source": "/g/Legaia.cue",
            "recent": ["/g/extracted", "/g/Legaia.cue", "/h/other.BIN", 3]}"#;
        assert_eq!(
            explorer_discs_from_json(json),
            [Pb::from("/g/Legaia.cue"), Pb::from("/h/other.BIN")]
        );
        assert!(explorer_discs_from_json("not json").is_empty());
        let only_other = |p: &Path| {
            if p.ends_with("other.BIN") {
                Ok(DiscInfo {
                    path: p.to_path_buf(),
                    bin: p.to_path_buf(),
                    executable: USA_EXECUTABLE.into(),
                    text: DiscText::Release,
                })
            } else {
                Err(DiscProblem::Missing(p.to_path_buf()))
            }
        };
        let found = explorer_disc(Some(json), only_other).expect("found");
        assert_eq!(found.path, Pb::from("/h/other.BIN"));
        assert_eq!(explorer_disc(None, only_other), None);
    }

    #[test]
    fn continuing_replaces_the_title_with_the_save() {
        let info = DiscInfo {
            path: "/g/l.bin".into(),
            bin: "/g/l.bin".into(),
            executable: USA_EXECUTABLE.into(),
            text: DiscText::Release,
        };
        let s = LauncherSettings::default();
        let args = play_args_continuing(&info, &s, Path::new("/d/continue.lgsf"));
        assert!(!args.iter().any(|a| a == "--boot-ui"), "{args:?}");
        let i = args.iter().position(|a| a == "--resume-save").unwrap();
        assert_eq!(args[i + 1], "/d/continue.lgsf");
    }

    #[test]
    fn a_save_row_times_its_play_and_a_bad_card_lists_nothing() {
        let row = SaveRow {
            card: "c".into(),
            cell: 0,
            number: Some(1),
            name: "Vahn".into(),
            level: 5,
            location: "Rim Elm".into(),
            play_time_seconds: 3661,
        };
        assert_eq!(row.play_time(), "1:01:01");
        assert_eq!(
            SaveRow {
                play_time_seconds: 0,
                ..row
            }
            .play_time(),
            ""
        );
        assert!(list_saves(Path::new("/does/not/exist.mcr")).is_empty());
    }

    use super::*;

    /// A disc image cut short by a copy is named for that, with what to do,
    /// wherever the cut falls; the whole image passes. Disc-gated; the copies
    /// are scratch files.
    #[test]
    fn an_image_cut_short_is_named_incomplete() {
        let Some(bin) = std::env::var_os("LEGAIA_DISC_BIN").filter(|v| !v.is_empty()) else {
            eprintln!("[skip] LEGAIA_DISC_BIN not set");
            return;
        };
        let bin = PathBuf::from(bin);
        assert!(validate_disc(&bin).is_ok(), "the whole disc passes");
        let dir = tempfile::tempdir().unwrap();
        let bytes = std::fs::read(&bin).unwrap();
        // 8 MiB stops before the file list ends; nine tenths is past it.
        for (len, expect) in [
            (8 * 1024 * 1024, "the file ends too early"),
            (bytes.len() / 10 * 9, "holds only"),
        ] {
            let copy = dir.path().join("cut.bin");
            std::fs::write(&copy, &bytes[..len]).unwrap();
            match validate_disc(&copy) {
                Err(DiscProblem::Unreadable { reason, fix, .. }) => {
                    assert!(reason.contains(expect), "{len} bytes: {reason}");
                    assert!(fix.is_some_and(|f| f.contains("copying or downloading")));
                }
                other => panic!("{len} bytes: {other:?}"),
            }
        }
    }

    /// Stepping the preset to Original and back leaves a mix where it was,
    /// `Delete` restores Enhanced, and the window and sound rows stay out.
    #[test]
    fn preset_row_steps_keep_a_mix_and_reset_restores_enhanced() {
        use legaia_engine_menus::options::OptionsState;
        let mut o = OptionsState::default();
        let mut s = LauncherSettings::default();
        let value = |o: &_, s: &_| OptionRow::Preset.value(o, s);
        assert_eq!(value(&o, &s), "Enhanced");
        OptionRow::Preset.adjust(&mut o, &mut s, 1);
        assert_eq!(value(&o, &s), "Original");
        assert!(s.switches.retail && s.switches.psx_render);
        OptionRow::Preset.adjust(&mut o, &mut s, 1);
        assert_eq!(value(&o, &s), "Enhanced");

        o.bgm_volume = 3;
        o.window_scale = 4;
        assert_eq!(value(&o, &s), "Enhanced", "levels and size are no look");
        o.bloom ^= true;
        assert_eq!(value(&o, &s), "Custom");
        OptionRow::Preset.adjust(&mut o, &mut s, 1);
        assert_eq!(value(&o, &s), "Original");
        OptionRow::Preset.adjust(&mut o, &mut s, -1);
        assert_eq!(value(&o, &s), "Custom", "the mix is still there");

        s.switches.smart_monsters = true;
        OptionRow::Preset.reset(&mut o, &mut s);
        assert_eq!(value(&o, &s), "Enhanced");
        assert_eq!((o.bgm_volume, o.window_scale), (3, 4));
        assert!(!s.switches.smart_monsters);
    }

    /// The shared preset speaks for exactly the rows [`OptionRow::in_preset`]
    /// names: each such row moved alone reads Custom, every other row moved
    /// alone leaves Enhanced, and the shared reset puts each preset row back
    /// on its own default.
    #[test]
    fn preset_is_the_shared_look_and_feel() {
        use legaia_engine_menus::options::OptionsState;
        for (_, row) in OPTION_ROWS {
            if matches!(row, OptionRow::Preset | OptionRow::Retail) {
                continue;
            }
            let mut o = OptionsState::default();
            let mut s = LauncherSettings::default();
            row.adjust(&mut o, &mut s, 1);
            if row.is_default(&o, &s) {
                row.adjust(&mut o, &mut s, -1);
            }
            let want = if row.in_preset() {
                "Custom"
            } else {
                "Enhanced"
            };
            assert_eq!(OptionRow::Preset.value(&o, &s), want, "{}", row.label());
            OptionRow::Preset.reset(&mut o, &mut s);
            if row.in_preset() {
                assert!(
                    row.is_default(&o, &s),
                    "{}: the reset restores it",
                    row.label()
                );
            }
        }
    }

    /// A patch goes onto the chosen disc, or - when that is a patched copy -
    /// onto the newest remembered disc outside the patched folder.
    #[test]
    fn a_disc_patch_goes_onto_the_unpatched_disc() {
        let patched = Path::new("/data/patched");
        let mut s = LauncherSettings::default();
        assert_eq!(own_disc(&s, Some(patched), |p| Ok(ok_info(p))), None);
        s.remember_disc(Path::new("/g/retail.cue"));
        let base = own_disc(&s, Some(patched), |p| Ok(ok_info(p))).unwrap();
        assert_eq!(base.path, Path::new("/g/retail.cue"));
        s.remember_disc(Path::new("/data/patched/seed1.cue"));
        let base = own_disc(&s, Some(patched), |p| Ok(ok_info(p))).unwrap();
        assert_eq!(base.path, Path::new("/g/retail.cue"), "not the seed's copy");
        // A remembered original that no longer validates is skipped.
        let none = own_disc(&s, Some(patched), |p| {
            Err(DiscProblem::Missing(p.to_path_buf()))
        });
        assert_eq!(none, None);
    }

    /// A downloaded bundle is copied into the packs folder by its id; one
    /// already there, and a pack folder, stay where they are.
    #[test]
    fn a_pack_bundle_installs_into_the_packs_folder() {
        let dl = tempfile::tempdir().unwrap();
        let packs = tempfile::tempdir().unwrap();
        let bundle = dl.path().join("Harbor Tales v2.lxpack");
        std::fs::write(&bundle, b"bundle").unwrap();
        let dirs = vec![packs.path().to_path_buf()];
        let got = install_pack_bundle(&bundle, "harbor_tales", packs.path(), &dirs)
            .unwrap()
            .expect("installed");
        assert_eq!(got, packs.path().join("harbor_tales.lxpack"));
        assert_eq!(std::fs::read(&got).unwrap(), b"bundle");
        assert_eq!(
            install_pack_bundle(&got, "harbor_tales", packs.path(), &dirs).unwrap(),
            None,
            "already installed"
        );
        let folder = dl.path().join("work");
        std::fs::create_dir(&folder).unwrap();
        assert_eq!(
            install_pack_bundle(&folder, "work", packs.path(), &dirs).unwrap(),
            None,
            "a folder is read in place"
        );
    }

    /// The patched folder lists each copy with its size (a leftover `.part`
    /// too) and removes one with its cue; nothing outside the folder goes.
    #[test]
    fn patched_copies_list_and_remove_inside_their_folder() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join("seed 1.bin"), vec![0u8; 3000]).unwrap();
        std::fs::write(d.join("seed 1.cue"), b"FILE").unwrap();
        std::fs::write(d.join("seed 2.bin.part"), vec![0u8; 10]).unwrap();
        let copies = patched_copies(d);
        assert_eq!(copies.len(), 2);
        assert_eq!(copies[0].bytes, 3000);
        assert_eq!(copies[0].cue, d.join("seed 1.cue"));
        remove_patched_copy(&copies[0], d).unwrap();
        assert!(!d.join("seed 1.bin").exists() && !d.join("seed 1.cue").exists());
        remove_patched_copy(&copies[1], d).unwrap();
        assert!(patched_copies(d).is_empty());
        let other = tempfile::tempdir().unwrap();
        let stray = PatchedCopy {
            cue: other.path().join("x.cue"),
            bin: other.path().join("x.bin"),
            bytes: 0,
        };
        assert!(remove_patched_copy(&stray, d).is_err());
        assert_eq!(size_label(466_714_416), "445 MB");
        assert_eq!(size_label(3 * 466_714_416), "1.3 GB");
    }

    /// An installed pack is removed from the packs folder; one elsewhere is
    /// refused.
    #[test]
    fn only_installed_packs_are_removed() {
        let packs = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let p = packs.path().join("a.lxpack");
        std::fs::write(&p, b"x").unwrap();
        let q = elsewhere.path().join("b.lxpack");
        std::fs::write(&q, b"x").unwrap();
        assert!(remove_installed_pack(&q, packs.path()).is_err());
        assert!(q.exists());
        remove_installed_pack(&p, packs.path()).unwrap();
        assert!(!p.exists());
    }

    /// Two pack folders that override one scene's encounters under no
    /// shared id: the set check the Mods page shows refuses them and names
    /// the scene and both packs.
    #[test]
    fn the_set_check_names_a_clash_by_target() {
        let dir = tempfile::tempdir().unwrap();
        let mut paths = Vec::new();
        for id in ["a", "b"] {
            let p = dir.path().join(id);
            std::fs::create_dir(&p).unwrap();
            std::fs::write(
                p.join("pack.toml"),
                format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\n"),
            )
            .unwrap();
            std::fs::write(
                p.join("battle.toml"),
                "[[encounters]]\nscene = \"town01\"\nformations = []\n",
            )
            .unwrap();
            paths.push(p);
        }
        let r = check_pack_set(&paths);
        assert!(!r.ok());
        assert_eq!(r.clashes.len(), 1);
        assert!(
            r.errors[0].contains("the encounters of scene \"town01\""),
            "{:?}",
            r.errors
        );
    }

    /// A pack set rides as repeated `--expansion`, in order.
    #[test]
    fn a_pack_set_rides_as_repeated_expansion_flags() {
        let info = ok_info(Path::new("/g/l.bin"));
        let mut s = LauncherSettings::default();
        s.set_enabled_packs(vec!["/p/a.lxpack".into(), "/p/b.lxpack".into()]);
        let a = play_args_with(&info, &s);
        let flags: Vec<_> = a
            .iter()
            .enumerate()
            .filter(|(_, x)| *x == "--expansion")
            .map(|(i, _)| a[i + 1].clone())
            .collect();
        assert_eq!(flags, ["/p/a.lxpack", "/p/b.lxpack"]);
        let text = toml::to_string(&s).unwrap();
        assert_eq!(toml::from_str::<LauncherSettings>(&text).unwrap(), s);
    }

    fn ok_info(p: &Path) -> DiscInfo {
        DiscInfo {
            path: p.to_path_buf(),
            bin: p.to_path_buf(),
            executable: USA_EXECUTABLE.into(),
            text: DiscText::Release,
        }
    }

    /// The hotkey panel's original states are the launcher rows': one
    /// value, in the panel's words.
    #[test]
    fn hotkey_original_states_match_their_rows() {
        use legaia_engine_session::hotkeys::{HOST_HOTKEYS, HostHotkey};
        let mut marked = 0;
        for (hk, _) in HOST_HOTKEYS {
            match (
                OptionRow::for_hotkey(hk).and_then(OptionRow::original_value),
                hotkey_original_state(hk),
            ) {
                (Some(row), Some(key)) => {
                    assert!(row.eq_ignore_ascii_case(&key), "{hk:?}: {row} vs {key}");
                    marked += 1;
                }
                (None, None) => {}
                other => panic!("{hk:?}: {other:?}"),
            }
        }
        assert_eq!(
            hotkey_original_state(HostHotkey::OcclusionFade).as_deref(),
            Some("off")
        );
        assert_eq!(hotkey_original_state(HostHotkey::TimeOfDay), None);
        assert_eq!(hotkey_original_state(HostHotkey::AudioMute), None);
        assert!(marked >= 6);
    }

    /// Every row with an original counterpart reads as the original under
    /// the retail pins both halves use (`OptionsState::pin_retail`, the
    /// `--retail` tweaks), so the launcher's "original" marking agrees
    /// with what *No enhancements* plays.
    #[test]
    fn original_values_are_the_retail_pins() {
        use legaia_engine_menus::options::OptionsState;
        let mut o = OptionsState::default();
        o.pin_retail();
        assert!(o.retail_deviations().is_empty());
        let t = legaia_engine_session::session_switches::GameplayTweaks::retail();
        for (_, row) in OPTION_ROWS {
            let Some(orig) = row.original_value() else {
                continue;
            };
            if row.is_game_option() {
                assert_eq!(
                    orig,
                    row.value(&o, &LauncherSettings::default()),
                    "{}",
                    row.label()
                );
            }
        }
        // The tweak rows' original is the tweak set `--retail` installs.
        let shown = |row: OptionRow| row.original_value().unwrap();
        assert_eq!(shown(OptionRow::ShinySeru), on_off(t.shiny_seru));
        assert_eq!(shown(OptionRow::FleeExp), on_off(t.flee_exp));
        assert_eq!(
            shown(OptionRow::FortressFix),
            on_off(t.fortress_encounter_fix)
        );
        assert_eq!(shown(OptionRow::JewelFix), on_off(t.jewel_fix));
        assert_eq!(shown(OptionRow::HpReadoutGuard), on_off(t.hp_readout_guard));
        assert_eq!(shown(OptionRow::StoneScaleFix), on_off(t.stone_scale_fix));
        assert_eq!(
            shown(OptionRow::BioCastleApproach),
            on_off(t.bio_castle_approach)
        );
        assert_eq!(shown(OptionRow::HealNumerals), on_off(t.heal_numerals));
        assert_eq!(shown(OptionRow::BonusDrop), on_off(t.bonus_drop));
        assert_eq!(shown(OptionRow::SaveAnywhere), on_off(t.save_anywhere));
        assert_eq!(shown(OptionRow::ActionMovement), on_off(t.action_movement));
        assert_eq!(shown(OptionRow::PsxRender), "On");
        assert_eq!(shown(OptionRow::EnhancedLighting), "Off");
        assert_eq!(shown(OptionRow::RetailTileCrop), "On");
        // The shipped defaults keep the enhancements on: those rows read
        // as departing from the original on a first start.
        let (d, s) = (OptionsState::default(), LauncherSettings::default());
        assert!(OptionRow::EnhancedLighting.departs_from_original(&d, &s));
        assert!(!OptionRow::SmartMonsters.departs_from_original(&d, &s));
        assert!(!OptionRow::WindowSize.departs_from_original(&d, &s));
    }

    #[test]
    fn first_run_prompts_not_set() {
        let d = decide(Ok(LauncherSettings::default()), |p| Ok(ok_info(p)));
        assert_eq!(d, LaunchDecision::Prompt(DiscProblem::NotSet));
    }

    #[test]
    fn valid_saved_disc_plays() {
        let s = LauncherSettings {
            disc: Some("/games/legaia.bin".into()),
            ..Default::default()
        };
        let d = decide(Ok(s), |p| Ok(ok_info(p)));
        assert_eq!(
            d,
            LaunchDecision::Play(ok_info(Path::new("/games/legaia.bin")))
        );
    }

    #[test]
    fn invalid_saved_disc_reprompts_with_reason() {
        let s = LauncherSettings {
            disc: Some("/games/other.bin".into()),
            ..Default::default()
        };
        let d = decide(Ok(s), |p| {
            Err(DiscProblem::WrongDisc {
                path: p.to_path_buf(),
                reason: "boots SLUS_000.01".into(),
                fix: None,
            })
        });
        match d {
            LaunchDecision::Prompt(DiscProblem::WrongDisc { path, .. }) => {
                assert_eq!(path, Path::new("/games/other.bin"))
            }
            other => panic!("expected a WrongDisc prompt, got {other:?}"),
        }
    }

    #[test]
    fn bad_settings_reprompts() {
        let bad = DiscProblem::BadSettings {
            path: SETTINGS_FILE.into(),
            why: "garbage".into(),
            kept: None,
        };
        let d = decide(Err(bad), |p| Ok(ok_info(p)));
        assert!(matches!(
            d,
            LaunchDecision::Prompt(DiscProblem::BadSettings { .. })
        ));
    }

    #[test]
    fn missing_path_is_missing_not_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("gone.bin");
        assert_eq!(validate_disc(&p), Err(DiscProblem::Missing(p.clone())));
        // Through `decide` with the real validator: the remembered-but-moved case.
        let s = LauncherSettings {
            disc: Some(p.clone()),
            ..Default::default()
        };
        assert_eq!(
            decide(Ok(s), validate_disc),
            LaunchDecision::Prompt(DiscProblem::Moved(p))
        );
    }

    #[test]
    fn non_disc_file_is_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("notes.bin");
        std::fs::write(&p, vec![0u8; 4096]).unwrap();
        assert!(matches!(
            validate_disc(&p),
            Err(DiscProblem::Unreadable { .. })
        ));
        assert!(matches!(
            validate_disc(dir.path()),
            Err(DiscProblem::Unreadable { .. })
        ));
    }

    #[test]
    fn cue_pointing_at_missing_bin_is_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let cue = dir.path().join("game.cue");
        std::fs::write(&cue, "FILE \"game.bin\" BINARY\n  TRACK 01 MODE2/2352\n").unwrap();
        match validate_disc(&cue) {
            Err(DiscProblem::Unreadable { reason, fix, .. }) => {
                assert!(reason.contains("\"game.bin\""), "{reason}");
                assert!(fix.is_some());
            }
            other => panic!("expected Unreadable, got {other:?}"),
        }
    }

    #[test]
    fn settings_round_trip_and_missing_file_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("nested").join(SETTINGS_FILE);
        assert_eq!(
            LauncherSettings::load(&f).unwrap(),
            LauncherSettings::default()
        );
        let info = ok_info(Path::new("/games/Legend of Legaia (USA).cue"));
        remember(&f, &info).unwrap();
        let back = LauncherSettings::load(&f).unwrap();
        assert_eq!(back.disc.as_deref(), Some(info.path.as_path()));
    }

    #[test]
    fn recent_discs_keep_newest_first_without_repeats() {
        let mut s = LauncherSettings::default();
        for i in 0..(RECENT_DISCS_MAX + 2) {
            s.remember_disc(Path::new(&format!("/g/{i}.bin")));
        }
        assert_eq!(s.recent_discs.len(), RECENT_DISCS_MAX);
        assert_eq!(s.recent_discs[0], Path::new("/g/7.bin"));
        // Choosing an older disc again moves it up instead of repeating it.
        s.remember_disc(Path::new("/g/4.bin"));
        assert_eq!(s.recent_discs[0], Path::new("/g/4.bin"));
        assert_eq!(s.recent_discs.len(), RECENT_DISCS_MAX);
        assert_eq!(
            s.recent_discs
                .iter()
                .filter(|p| p.ends_with("4.bin"))
                .count(),
            1
        );
        assert!(s.other_recent_discs().all(|p| p != Path::new("/g/4.bin")));
        // The list round-trips through the settings file beside the switches.
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join(SETTINGS_FILE);
        s.switches.retail = true;
        s.save(&f).unwrap();
        assert_eq!(LauncherSettings::load(&f).unwrap(), s);
        // A settings file from before the list still loads.
        std::fs::write(&f, "disc = \"/g/old.bin\"\n").unwrap();
        assert!(LauncherSettings::load(&f).unwrap().recent_discs.is_empty());
    }

    #[test]
    fn recent_cards_step_forward_then_hand_over_to_the_file_dialog() {
        let mut s = LauncherSettings::default();
        for n in 0..8 {
            s.remember_card(Path::new(&format!("/c/{n}.mcr")));
        }
        assert_eq!(s.recent_cards.len(), RECENT_CARDS_MAX);
        assert_eq!(s.card.as_deref(), Some(Path::new("/c/7.mcr")));
        assert_eq!(s.other_recent_cards(), RECENT_CARDS_MAX - 1);
        // Re-choosing an older card moves it up without a repeat.
        s.remember_card(Path::new("/c/5.mcr"));
        assert_eq!(s.recent_cards[0], Path::new("/c/5.mcr"));
        assert_eq!(s.recent_cards.len(), RECENT_CARDS_MAX);
        // `/c/4.mcr` no longer mounts.
        let inspect = |p: &Path| {
            if p == Path::new("/c/4.mcr") {
                Err("gone".to_string())
            } else {
                Ok(CardInfo {
                    path: p.to_path_buf(),
                    format: "mcr",
                    saves: 0,
                })
            }
        };
        let mut seen = Vec::new();
        while let Some(next) = next_recent_card(&s, inspect) {
            seen.push(next.path.clone());
            s.card = Some(next.path);
        }
        let names: Vec<_> = seen
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["/c/7.mcr", "/c/6.mcr", "/c/3.mcr", "/c/2.mcr"]);
        // Stepping kept the order; with the card removed the walk starts at
        // the newest again.
        assert_eq!(s.recent_cards[0], Path::new("/c/5.mcr"));
        s.card = None;
        assert_eq!(
            next_recent_card(&s, inspect).unwrap().path,
            Path::new("/c/5.mcr")
        );
        assert_eq!(s.other_recent_cards(), RECENT_CARDS_MAX);
        // An old settings file without the key loads with an empty list.
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("launcher.toml");
        std::fs::write(&f, "card = \"/c/old.mcr\"\n").unwrap();
        let old = LauncherSettings::load(&f).unwrap();
        assert!(old.recent_cards.is_empty());
        assert!(next_recent_card(&old, inspect).is_none());
        // Choosing another card keeps the old one on the list.
        let mut old = old;
        old.remember_card(Path::new("/c/new.mcr"));
        assert_eq!(
            old.recent_cards,
            [Path::new("/c/new.mcr"), Path::new("/c/old.mcr")]
        );
    }

    #[test]
    fn next_recent_disc_skips_dead_entries_and_wraps() {
        let mut s = LauncherSettings::default();
        for p in ["/g/a.bin", "/g/gone.bin", "/g/b.bin", "/g/cur.bin"] {
            s.remember_disc(Path::new(p));
        }
        let validate = |p: &Path| {
            if p.ends_with("gone.bin") {
                Err(DiscProblem::Missing(p.to_path_buf()))
            } else {
                Ok(ok_info(p))
            }
        };
        // Newest first: cur, b, gone, a. Stepping walks on from the current
        // disc, skips the one that is gone, and wraps.
        let first = next_recent_disc(&s, validate).unwrap();
        assert_eq!(first.path, Path::new("/g/b.bin"));
        s.disc = Some(first.path.clone());
        let second = next_recent_disc(&s, validate).unwrap();
        assert_eq!(second.path, Path::new("/g/a.bin"));
        s.disc = Some(second.path.clone());
        let wrapped = next_recent_disc(&s, validate).unwrap();
        assert_eq!(wrapped.path, Path::new("/g/cur.bin"));
        // A remembered disc that is gone steps to the newest good one.
        s.disc = Some("/g/gone.bin".into());
        assert_eq!(
            next_recent_disc(&s, validate).unwrap().path,
            Path::new("/g/cur.bin")
        );
        // Nothing else that validates: nothing to offer.
        let mut lone = LauncherSettings::default();
        lone.remember_disc(Path::new("/g/cur.bin"));
        assert!(next_recent_disc(&lone, validate).is_none());
    }

    #[test]
    fn malformed_settings_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join(SETTINGS_FILE);
        let broken = "disc = \"/games/legaia.bin\"\nrecent_discs = [not toml\n";
        std::fs::write(&f, broken).unwrap();
        assert!(LauncherSettings::load(&f).is_err());
        // `remember` refuses rather than writing a fresh file over it.
        assert!(remember(&f, &ok_info(Path::new("/g/new.bin"))).is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), broken);
        let opened = open_settings(&f);
        assert!(opened.keep_file);
        let kept = dir.path().join("launcher.toml.broken");
        let problem = match decide(opened.settings, |p| Ok(ok_info(p))) {
            LaunchDecision::Prompt(p @ DiscProblem::BadSettings { .. }) => p,
            other => panic!("expected BadSettings, got {other:?}"),
        };
        // The old file is kept whole under the name the message gives, and
        // the settings the launcher now saves land beside it.
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), broken);
        let text = problem.to_string();
        assert!(text.contains(&kept.display().to_string()), "{text}");
        assert!(text.contains("line 2"), "{text}");
        assert!(!text.contains('\n'), "{text}");
        remember(&f, &ok_info(Path::new("/g/new.bin"))).unwrap();
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), broken);
        // A good file and no file open as they are.
        assert!(matches!(open_settings(&f).settings, Ok(s) if s.disc.is_some()));
        let none = open_settings(&dir.path().join("absent.toml"));
        assert!(matches!(none.settings, Ok(s) if s == LauncherSettings::default()));
    }

    #[test]
    fn play_args_boot_the_title_screen_on_the_bin() {
        let info = DiscInfo {
            path: "/g/l.cue".into(),
            bin: "/g/l.bin".into(),
            executable: USA_EXECUTABLE.into(),
            text: DiscText::Release,
        };
        let a = play_args(&info);
        assert_eq!(a[0], "play-window");
        assert_eq!(a[2], "/g/l.bin");
        assert!(a.iter().any(|s| s == "--boot-ui"));
    }

    /// The packs folder: every pack in it is listed with its metadata, and
    /// `--expansion <id>` finds one by id.
    #[test]
    fn the_packs_folder_lists_and_resolves_by_id() {
        let tmp = std::env::temp_dir().join(format!("legaia-packs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let sample_pack = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/sample"));
        let files = legaia_expansion_format::read_dir_files(sample_pack).unwrap();
        let bundle = legaia_expansion_format::bundle::write_bundle(&files).unwrap();
        std::fs::write(tmp.join("renamed.lxpack"), &bundle).unwrap();
        std::fs::write(tmp.join("broken.lxpack"), b"LXPACK\x1a\n junk").unwrap();
        std::fs::write(tmp.join("notes.txt"), b"not a pack").unwrap();
        let list = scan_packs(&tmp);
        assert_eq!(list.len(), 2, "{list:?}");
        let err = list[0].as_ref().unwrap_err();
        assert!(err.0.ends_with("broken.lxpack"));
        let ok = list[1].as_ref().unwrap();
        assert_eq!((ok.id.as_str(), ok.schema), ("sample", 3));
        assert_eq!(ok.short_name, "Sample", "the button's label");
        assert_eq!(ok.cover.as_deref(), Some("assets/cover.png"));
        assert!(ok.playable(), "{:?}", ok.errors);
        let dirs = [tmp.clone()];
        assert_eq!(
            resolve_pack(Path::new("sample"), &dirs),
            Some(tmp.join("renamed.lxpack"))
        );
        assert_eq!(resolve_pack(Path::new("nope"), &dirs), None);
        assert!(scan_packs(&tmp.join("absent")).is_empty());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// The installed packs folder and the bundled one are searched in that
    /// order: the game's own sample pack resolves by id with nothing installed,
    /// and an installed copy of the same id hides it.
    #[test]
    fn bundled_packs_resolve_behind_installed_ones() {
        let tmp = std::env::temp_dir().join(format!("legaia-packdirs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let (installed, bundled) = (tmp.join("installed"), tmp.join("bundled"));
        std::fs::create_dir_all(&installed).unwrap();
        std::fs::create_dir_all(&bundled).unwrap();
        let sample_pack = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/sample"));
        let files = legaia_expansion_format::read_dir_files(sample_pack).unwrap();
        let bundle = legaia_expansion_format::bundle::write_bundle(&files).unwrap();
        std::fs::write(bundled.join("sample.lxpack"), &bundle).unwrap();
        let dirs = [installed.clone(), bundled.clone()];
        assert_eq!(
            resolve_pack(Path::new("sample"), &dirs),
            Some(bundled.join("sample.lxpack"))
        );
        let list = discover_packs(&dirs);
        assert_eq!(list.len(), 1);
        assert_eq!(
            list[0].as_ref().unwrap().path,
            bundled.join("sample.lxpack")
        );

        std::fs::write(installed.join("mine.lxpack"), &bundle).unwrap();
        assert_eq!(
            resolve_pack(Path::new("sample"), &dirs),
            Some(installed.join("mine.lxpack"))
        );
        let list = discover_packs(&dirs);
        assert_eq!(list.len(), 1, "the bundled copy is hidden");
        assert_eq!(
            list[0].as_ref().unwrap().path,
            installed.join("mine.lxpack")
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// The remembered expansion pack rides the play args as `--expansion`,
    /// beside `--retail` too, and round-trips through the settings file.
    #[test]
    fn the_expansion_pack_rides_the_play_args_and_round_trips() {
        let info = ok_info(Path::new("/g/l.bin"));
        let s = LauncherSettings {
            expansion: Some("/packs/sample.lxpack".into()),
            switches: PersistedSwitches {
                retail: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let a = play_args_with(&info, &s);
        let at = a
            .iter()
            .position(|x| x == "--expansion")
            .expect("--expansion");
        assert_eq!(a[at + 1], "/packs/sample.lxpack");
        assert!(a.iter().any(|x| x == "--retail"));
        let text = toml::to_string(&s).unwrap();
        assert!(text.contains("expansion"));
        assert_eq!(toml::from_str::<LauncherSettings>(&text).unwrap(), s);
        // No pack writes no key.
        let none = toml::to_string(&LauncherSettings::default()).unwrap();
        assert!(!none.contains("expansion"));
    }

    #[test]
    fn the_memory_card_rides_the_play_args_with_retail_too() {
        let info = ok_info(Path::new("/g/l.bin"));
        let s = LauncherSettings {
            card: Some("/cards/epsxe000.mcr".into()),
            switches: PersistedSwitches {
                retail: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let a = play_args_with(&info, &s);
        let at = a.iter().position(|x| x == "--card").expect("--card");
        assert_eq!(a[at + 1], "/cards/epsxe000.mcr");
        let text = toml::to_string(&s).unwrap();
        assert_eq!(toml::from_str::<LauncherSettings>(&text).unwrap(), s);
        assert!(
            !toml::to_string(&LauncherSettings::default())
                .unwrap()
                .contains("card")
        );
        // The `play-window` parser takes what the launcher hands it.
        assert!(a.iter().any(|x| x == "--retail"));
    }

    #[test]
    fn card_files_are_recognised_and_inspected_through_the_game_reader() {
        assert!(is_card_file(Path::new("/c/Legaia.MCR")));
        assert!(is_card_file(Path::new("/c/slot.gme")));
        assert!(!is_card_file(Path::new("/c/legaia.bin")));
        let dir = tempfile::tempdir().unwrap();
        // A freshly formatted raw card: mounts, holds no saves.
        let blank = dir.path().join("blank.mcr");
        let mut bytes = vec![0u8; 128 * 1024];
        bytes[..2].copy_from_slice(b"MC");
        std::fs::write(&blank, &bytes).unwrap();
        let info = inspect_card(&blank).expect("a formatted card mounts");
        assert_eq!((info.format, info.saves), ("mcr", 0));
        assert!(info.path.is_absolute());
        // Not a card: refused with the reader's reason, as a sentence.
        let junk = dir.path().join("junk.mcr");
        std::fs::write(&junk, vec![7u8; 4096]).unwrap();
        let why = inspect_card(&junk).unwrap_err();
        assert_eq!(why, "Unrecognised save container (4096 bytes).");
        assert!(inspect_card(&dir.path().join("gone.mcr")).is_err());
    }

    /// A dropped `.lgsf` is a session save; the launcher takes one only when
    /// it parses and names the scene `--resume-save` lands in.
    #[test]
    fn session_files_are_recognised_and_need_a_scene() {
        assert!(is_session_file(Path::new("/s/run.LGSF")));
        assert!(!is_session_file(Path::new("/s/run.mcr")));
        let dir = tempfile::tempdir().unwrap();
        let sf = legaia_save::SaveFile::default();
        let with_scene = dir.path().join("a.lgsf");
        let resume = legaia_save::SaveResume {
            scene: "town01".into(),
            location: String::new(),
        };
        std::fs::write(&with_scene, sf.write_with_resume(&resume)).unwrap();
        assert_eq!(inspect_session(&with_scene).as_deref(), Ok("town01"));
        let bare = dir.path().join("b.lgsf");
        std::fs::write(&bare, sf.write_with_resume(&Default::default())).unwrap();
        assert!(inspect_session(&bare).unwrap_err().contains("no scene"));
        let junk = dir.path().join("c.lgsf");
        std::fs::write(&junk, b"not a save").unwrap();
        assert!(
            inspect_session(&junk)
                .unwrap_err()
                .contains("not a session save")
        );
    }

    /// A chosen file names a pack as a bundle, a folder or its manifest; the
    /// committed sample pack inspects clean.
    #[test]
    fn expansion_choices_resolve_and_sample_pack_inspects_clean() {
        let sample_pack = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/sample"));
        assert_eq!(
            expansion_pack_path(sample_pack).as_deref(),
            Some(sample_pack)
        );
        assert_eq!(
            expansion_pack_path(&sample_pack.join("pack.toml")).as_deref(),
            Some(sample_pack)
        );
        assert_eq!(
            expansion_pack_path(Path::new("/x/y.LXPACK")).as_deref(),
            Some(Path::new("/x/y.LXPACK"))
        );
        assert_eq!(expansion_pack_path(Path::new("/x/game.bin")), None);
        let info = inspect_expansion(sample_pack).expect("reads");
        assert!(info.playable(), "{:?}", info.errors);
        assert_eq!(info.id, "sample");
        assert!(info.summary().starts_with("Sample Expansion Pack 0."));
        // A pack with an error is not playable, and says why.
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("pack.toml"),
            "id = \"Bad Id\"\nname = \"x\"\nversion = \"1\"\n",
        )
        .unwrap();
        let bad = inspect_expansion(dir.path()).expect("reads");
        assert!(!bad.playable());
    }

    #[test]
    fn launch_switches_ride_the_play_args_and_round_trip() {
        let info = ok_info(Path::new("/g/l.bin"));
        let off = LauncherSettings::default();
        assert_eq!(play_args_with(&info, &off), play_args(&info));
        let on = LauncherSettings {
            switches: PersistedSwitches {
                psx_render: true,
                retail: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let a = play_args_with(&info, &on);
        assert!(a.iter().any(|s| s == "--psx-render"));
        assert!(a.iter().any(|s| s == "--retail"));
        // Off switches are not written; on ones are read back.
        assert_eq!(toml::to_string(&off).unwrap().trim(), "");
        let back: LauncherSettings = toml::from_str(&toml::to_string(&on).unwrap()).unwrap();
        assert_eq!(back, on);
        // A pre-switch file (disc only) still loads.
        let old: LauncherSettings = toml::from_str("disc = \"/g/l.bin\"").unwrap();
        assert!(!old.switches.psx_render && !old.switches.retail);
        // A file stored while the heal numerals shipped on keeps its retired
        // opt-out key; it loads, and the numerals stay off.
        let old: LauncherSettings =
            toml::from_str("disc = \"/g/l.bin\"\nno_heal_numerals = true").unwrap();
        assert!(!old.switches.heal_numerals);
        // The two gameplay switches ride the args, unless `--retail` holds
        // them off (clap refuses them beside it).
        let port = LauncherSettings {
            switches: PersistedSwitches {
                no_entry_pulse: true,
                smart_monsters: true,
                arts_saved_list: true,
                no_smooth_motion: true,
                load_pauses: true,
                no_instant_controls: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let a = play_args_with(&info, &port);
        let pacing = [
            "--no-smooth-motion",
            "--load-pauses",
            "--no-instant-controls",
        ];
        assert!(a.iter().any(|s| s == "--no-entry-pulse"));
        assert!(a.iter().any(|s| s == "--smart-monsters"));
        assert!(a.iter().any(|s| s == "--arts-saved-list"));
        for flag in pacing {
            assert!(a.iter().any(|s| s == flag), "{flag}");
        }
        let a = play_args_with(
            &info,
            &LauncherSettings {
                switches: PersistedSwitches {
                    retail: true,
                    ..port.switches
                },
                ..port
            },
        );
        assert!(a.iter().any(|s| s == "--retail"));
        assert!(!a.iter().any(|s| s == "--no-entry-pulse"
            || s == "--smart-monsters"
            || s == "--arts-saved-list"
            || pacing.contains(&s.to_str().unwrap_or(""))));
    }

    /// The settings file holds the switches at the top level in the one
    /// layout the play page stores them in (`PersistedSwitches`), so a file
    /// written before the switches moved into that type still loads, and
    /// the page's JSON form reads the same values.
    #[test]
    fn stored_switches_are_the_shared_layout() {
        let mut s = LauncherSettings {
            disc: Some("/g/l.bin".into()),
            ..Default::default()
        };
        let mut o = legaia_engine_menus::options::OptionsState::default();
        for (_, row) in OPTION_ROWS {
            if !row.is_game_option() {
                row.adjust(&mut o, &mut s, 1);
            }
        }
        let text = toml::to_string(&s).unwrap();
        let shared: PersistedSwitches = toml::from_str(&text).unwrap();
        assert_eq!(shared, s.switches);
        assert_ne!(shared, PersistedSwitches::default());
        let json = serde_json::to_string(&s.switches).unwrap();
        let page: PersistedSwitches = serde_json::from_str(&json).unwrap();
        assert_eq!(page, s.switches);
        let old: LauncherSettings = toml::from_str(
            "disc = \"/g/l.bin\"\nsmart_monsters = true\nexp_rate_permille = 2000\n",
        )
        .unwrap();
        assert!(old.switches.smart_monsters);
        assert_eq!(old.switches.tweaks().exp_rate_permille, 2000);
    }

    /// The gameplay-tweak rows: each stored value becomes its `play-window`
    /// flag, the defaults write nothing, the EXP rate cycles through the
    /// engine's list, and `--retail` holds them all off.
    #[test]
    fn gameplay_tweak_rows_ride_the_args() {
        use legaia_engine_menus::options::OptionsState;
        let info = ok_info(Path::new("/g/l.bin"));
        let mut o = OptionsState::default();
        let mut s = LauncherSettings::default();
        assert_eq!(OptionRow::ShinySeru.value(&o, &s), "On");
        assert_eq!(OptionRow::FortressFix.value(&o, &s), "On");
        assert_eq!(OptionRow::FleeExp.value(&o, &s), "Off");
        assert_eq!(OptionRow::ExpRate.value(&o, &s), "1x");
        assert_eq!(OptionRow::GoldRate.value(&o, &s), "1x");
        let plain = play_args_with(&info, &s);
        OptionRow::ShinySeru.adjust(&mut o, &mut s, 1);
        OptionRow::FleeExp.adjust(&mut o, &mut s, 1);
        OptionRow::ExpRate.adjust(&mut o, &mut s, 1);
        OptionRow::GoldRate.adjust(&mut o, &mut s, 1);
        OptionRow::GoldRate.adjust(&mut o, &mut s, 1);
        OptionRow::FortressFix.adjust(&mut o, &mut s, 1);
        OptionRow::JewelFix.adjust(&mut o, &mut s, 1);
        assert_eq!(OptionRow::HpReadoutGuard.value(&o, &s), "On");
        OptionRow::HpReadoutGuard.adjust(&mut o, &mut s, 1);
        assert_eq!(OptionRow::HealNumerals.value(&o, &s), "Off");
        assert!(!plain.iter().any(|a| a == "--heal-numerals"));
        OptionRow::HealNumerals.adjust(&mut o, &mut s, 1);
        assert_eq!(OptionRow::HealNumerals.value(&o, &s), "On");
        assert!(
            play_args_with(&info, &s)
                .iter()
                .any(|a| a == "--heal-numerals")
        );
        assert_eq!(OptionRow::SpiritAp.value(&o, &s), "32");
        assert_eq!(OptionRow::SeruCatchRate.value(&o, &s), "Original");
        for row in [
            OptionRow::BonusDrop,
            OptionRow::SaveAnywhere,
            OptionRow::ActionMovement,
            OptionRow::SpiritAp,
            OptionRow::DamageAp,
            OptionRow::SeruCatchRate,
            OptionRow::EnemyAttacks,
            OptionRow::EnemyStats,
        ] {
            row.adjust(&mut o, &mut s, 1);
        }
        assert_eq!(OptionRow::SpiritAp.value(&o, &s), "48");
        assert_eq!(OptionRow::EnemyStats.value(&o, &s), "1.25x");
        assert_eq!(OptionRow::SeruCatchRate.value(&o, &s), "25%");
        assert_eq!(OptionRow::ExpRate.value(&o, &s), "1.5x");
        assert!(!OptionRow::ExpRate.is_game_option());
        assert_eq!(OptionRow::GoldRate.value(&o, &s), "2x");
        assert!(!OptionRow::GoldRate.is_game_option());
        let a = play_args_with(&info, &s);
        for flag in [
            "--no-shiny-seru",
            "--flee-exp",
            "--exp-rate",
            "--gold-rate",
            "--no-fortress-encounter-fix",
            "--jewel-fix",
            "--no-hp-readout-guard",
            "--spirit-ap=48",
            "--damage-ap=150",
            "--seru-catch-rate=25",
            "--enemy-attack-count=1.5",
            "--enemy-stat-scale=1.25",
            "--equipment-drops",
            "--save-anywhere",
            "--action-movement",
        ] {
            assert!(a.iter().any(|x| x == flag), "{flag}");
            assert!(!plain.iter().any(|x| x == flag), "{flag} off by default");
        }
        assert!(a.iter().any(|x| x == "1.5"));
        assert!(a.iter().any(|x| x == "2"));
        // Back to 1x writes no rate.
        OptionRow::ExpRate.adjust(&mut o, &mut s, -1);
        assert_eq!(s.switches.exp_rate_permille, None);
        OptionRow::GoldRate.adjust(&mut o, &mut s, -1);
        OptionRow::GoldRate.adjust(&mut o, &mut s, -1);
        assert_eq!(s.switches.gold_rate_permille, None);
        let retail = LauncherSettings {
            switches: PersistedSwitches {
                retail: true,
                ..s.switches
            },
            ..s
        };
        let a = play_args_with(&info, &retail);
        assert!(!a.iter().any(|x| x == "--flee-exp"
            || x == "--jewel-fix"
            || x == "--heal-numerals"
            || x == "--gold-rate"));
    }

    /// The play page's control for each launcher row, `None` where a browser
    /// has nothing to set. Exhaustive, so a new row cannot land without an
    /// answer for the page.
    fn page_twin(row: OptionRow) -> Option<&'static str> {
        use OptionRow::*;
        Some(match row {
            // The page's canvas takes the size its layout gives it, and its
            // menus the site's theme.
            WindowSize | Theme => return None,
            // The page's own step-down is always armed, and is undone with
            // the button on its note.
            AutoQuality => return None,
            // The page's on-screen pad has its own switch beside the canvas,
            // shown by the pointer the browser reports.
            TouchControls | TouchReturn | TouchHideOnPad | TouchOpacity | TouchSize
            | TouchVibration => return None,
            TemporalAaQuality => "play-temporal-aa-quality",
            SmoothMotion => "play-smooth-motion",
            SkipLoadPauses => "play-skip-load-pauses",
            InstantControls => "play-instant-controls",
            WholeStepScale => "play-integer-scale",
            Aspect => "play-view-aspect",
            RenderScale => "play-render-scale",
            PillarboxCutscenes => "play-pillarbox-cutscenes",
            UiLayout => "play-ui-layout",
            UiLayoutFile => "play-ui-layout-file",
            DisplayFilter => "play-display-filter",
            // The page's Look and feel selector, over the same shared preset.
            Preset => "play-look-and-feel",
            Picture => "play-picture",
            Fullscreen => "play-fullscreen",
            EnhancedLighting => "play-dyn-light",
            TimeOfDay => "play-time-of-day",
            LampShadows => "play-dyn-shadows",
            SeeThroughWalls => "play-see-through",
            GroundFog => "play-ground-fog",
            Bloom => "play-bloom",
            AmbientOcclusion => "play-ssao",
            TemporalAa => "play-temporal-aa",
            SpatialAa => "play-spatial-aa",
            Sharpen => "play-sharpen",
            ColorGrade => "play-color-grade",
            TextureFilter => "play-texture-filter",
            PsxRender => "play-psx-render",
            CameraDistance => "play-camera-distance",
            PreciseMovement => "play-precise-move",
            ReduceFlashing => "play-reduce-flashing",
            MasterVolume => "play-volume",
            // The page's mute is the site's Sound button in its header
            // (`audio-toggle.js`), which `set_audio_muted` keeps in step.
            Mute => return None,
            MusicVolume => "play-bgm-volume",
            SfxVolume => "play-sfx-volume",
            MonoDownmix => "play-downmix-mono",
            PauseOnFocusLoss => "play-pause-on-blur",
            CastSpeed => "play-cast-speed",
            StickDeadZone => "play-stick-dead-zone",
            EntryPulse => "play-entry-pulse",
            SmartMonsters => "play-smart-monsters",
            ArtsSavedList => "play-arts-saved-list",
            ShinySeru => "play-shiny-seru",
            FleeExp => "play-flee-exp",
            ExpRate => "play-exp-rate",
            GoldRate => "play-gold-rate",
            FortressFix => "play-fortress-fix",
            TetsuSparFix => "play-tetsu-spar-fix",
            EnemyItemCursorFix => "play-enemy-item-cursor-fix",
            JewelFix => "play-jewel-fix",
            HpReadoutGuard => "play-hp-readout-guard",
            StoneScaleFix => "play-stone-scale-fix",
            BioCastleApproach => "play-bio-castle-approach",
            HealNumerals => "play-heal-numerals",
            BonusDrop => "play-bonus-drop",
            SaveAnywhere => "play-save-anywhere",
            ActionMovement => "play-action-movement",
            SpiritAp => "play-spirit-ap",
            DamageAp => "play-damage-ap",
            SeruCatchRate => "play-seru-catch-rate",
            EnemyAttacks => "play-enemy-attacks",
            EnemyStats => "play-enemy-stats",
            RetailTileCrop => "play-retail-view-window",
            RetailObjectWindow => "play-retail-static-window",
            PalClock => "play-pal-clock",
            Retail => "play-retail-mode",
        })
    }

    /// The page's *Upscale quality* options are the launcher's, in its order,
    /// under the wording of a build without DLSS: a browser never has it, so
    /// `Native` does not name DLAA there.
    #[test]
    fn the_pages_upscale_quality_names_no_dlss_mode() {
        use legaia_engine_camera::temporal_aa::UpscaleQuality;
        let page = include_str!("../../../site/_content/play.html");
        let select = page
            .split_once("id=\"play-temporal-aa-quality\"")
            .and_then(|(_, rest)| rest.split_once("</select>"))
            .map(|(options, _)| options)
            .expect("the page's Upscale quality selector");
        let shown: Vec<&str> = select
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("<option"))
            .collect();
        let expected: Vec<String> = UpscaleQuality::ALL
            .iter()
            .map(|q| {
                let name = match q {
                    UpscaleQuality::Native => "Native",
                    q => q.display(),
                };
                format!("<option value=\"{}\">{name}</option>", q.label())
            })
            .collect();
        assert_eq!(shown, expected);
    }

    /// Every card container the window mounts by extension is one the
    /// browser pages' import pickers offer and their format sniff names: a
    /// RetroArch `.srm` (a raw 128 KiB card) dropped on the launcher once
    /// had no way onto the play page.
    #[test]
    fn the_pages_import_every_card_the_window_mounts() {
        let pages = [
            (
                "play.html",
                include_str!("../../../site/_content/play.html"),
            ),
            (
                "legaia-saves.js",
                include_str!("../../../site/js/legaia-saves.js"),
            ),
            (
                "minigame-saves.js",
                include_str!("../../../site/js/minigame-saves.js"),
            ),
        ];
        for (name, src) in pages {
            for ext in CARD_EXTENSIONS {
                assert!(
                    src.contains(&format!(".{ext},")) || src.contains(&format!(".{ext}'")),
                    "{name}: no import picker offers .{ext}"
                );
            }
        }
        let play = pages[0].1;
        let sniffs: Vec<&str> = play
            .match_indices("/\\.(")
            .map(|(i, _)| {
                let rest = &play[i + 4..];
                &rest[..rest.find(')').unwrap_or(0)]
            })
            .collect();
        assert!(!sniffs.is_empty(), "play.html: no extension sniff found");
        for sniff in sniffs {
            for ext in CARD_EXTENSIONS {
                assert!(
                    sniff.split('|').any(|e| e == ext),
                    "play.html: the sniff ({sniff}) does not name .{ext}"
                );
            }
        }
    }

    /// Every launcher row has its control on the browser play page, and every
    /// launch-switch row (the ones this file remembers) is one the page
    /// remembers too: its value lives in `PersistedSwitches`, which both
    /// hosts store. A row that changes only `LauncherSettings` and leaves
    /// `PersistedSwitches` alone would be a switch the page forgets.
    #[test]
    fn every_launcher_row_has_a_play_page_twin() {
        let page = include_str!("../../../site/_content/play.html");
        for (_, row) in OPTION_ROWS {
            if let Some(id) = page_twin(row) {
                assert!(
                    page.contains(&format!("id=\"{id}\"")),
                    "{}: the play page has no #{id}",
                    row.label()
                );
            }
            if !row.is_game_option() && row != OptionRow::WindowSize && row != OptionRow::Fullscreen
            {
                let mut o = legaia_engine_menus::options::OptionsState::default();
                let mut s = LauncherSettings::default();
                row.adjust(&mut o, &mut s, 1);
                assert_ne!(
                    s.switches,
                    PersistedSwitches::default(),
                    "{}: a launch switch outside the shared stored set",
                    row.label()
                );
            }
        }
    }

    /// Every launcher row's label is the play page's label for its twin: the
    /// visible text of the `<label>` or settings row (`<li>`) the control
    /// sits in holds the row's label, so one setting reads the same on both
    /// hosts.
    #[test]
    fn every_launcher_row_label_is_its_play_page_label() {
        let page = include_str!("../../../site/_content/play.html");
        for (_, row) in OPTION_ROWS {
            let Some(id) = page_twin(row) else { continue };
            let at = page.find(&format!("id=\"{id}\"")).expect("the twin");
            let from = page[..at]
                .rfind("<label")
                .max(page[..at].rfind("<li"))
                .unwrap_or(0);
            let to = [page[at..].find("</label>"), page[at..].find("</li>")]
                .into_iter()
                .flatten()
                .min()
                .map_or(page.len(), |n| at + n);
            // The visible text only: a title attribute naming the launcher's
            // row is not the page's label.
            let mut text = String::new();
            let mut in_tag = false;
            for c in page[from..to].chars() {
                match c {
                    '<' => in_tag = true,
                    '>' => in_tag = false,
                    c if !in_tag => text.push(c),
                    _ => {}
                }
            }
            assert!(
                text.contains(row.label()),
                "#{id} is not labelled {:?} on the play page",
                row.label()
            );
        }
    }

    /// `Delete` on a row: every row, moved off its first-start value, comes
    /// back to it, and resetting one row leaves the others alone.
    #[test]
    fn every_row_resets_to_its_default_alone() {
        use legaia_engine_menus::options::OptionsState;
        for (_, row) in OPTION_ROWS {
            // The preset's reset is every row's: its own test has it. The
            // layout file steps through a host's file dialog
            // (`ui_layout_file_row_names_clears_and_resets`).
            if matches!(row, OptionRow::Preset | OptionRow::UiLayoutFile) {
                continue;
            }
            let mut o = OptionsState::default();
            let mut s = LauncherSettings::default();
            assert!(row.is_default(&o, &s), "{}", row.label());
            row.adjust(&mut o, &mut s, 1);
            if row.is_default(&o, &s) {
                // A volume already at its top clamps: step it down instead.
                row.adjust(&mut o, &mut s, -1);
            }
            assert!(
                !row.is_default(&o, &s),
                "{}: one step moves it",
                row.label()
            );
            // Another row moved too: the reset must not touch it.
            let other = if row == OptionRow::Bloom {
                OptionRow::GroundFog
            } else {
                OptionRow::Bloom
            };
            other.adjust(&mut o, &mut s, 1);
            row.reset(&mut o, &mut s);
            assert!(row.is_default(&o, &s), "{}: reset", row.label());
            assert!(
                !other.is_default(&o, &s),
                "{}: reset {}",
                row.label(),
                other.label()
            );
        }
    }

    /// The options file's master-volume default is the audio crate's
    /// desktop default (the two crates do not share a dependency edge).
    #[test]
    fn master_volume_default_matches_the_audio_crate() {
        assert_eq!(
            legaia_engine_menus::options::MASTER_VOLUME_DEFAULT,
            legaia_engine_audio::DESKTOP_MASTER_VOLUME_DEFAULT
        );
    }

    /// A row's key, as the `F12` page letters it, is the key its help names
    /// (`In game: I.`), and a row whose help names none has no key.
    #[test]
    fn a_rows_key_is_the_key_its_help_names() {
        for (_, row) in OPTION_ROWS {
            let named = row
                .help()
                .split("In game: ")
                .nth(1)
                .map(|t| t.split([' ', '.']).next().unwrap_or(""));
            assert_eq!(row.hotkey_label(), named, "{row:?}");
        }
        assert_eq!(OptionRow::GroundFog.hotkey_label(), Some("F9"));
        assert_eq!(OptionRow::EnhancedLighting.hotkey_label(), Some("I"));
        assert_eq!(OptionRow::PsxRender.hotkey_label(), None);
    }

    #[test]
    fn section_jumps_visit_every_section_and_wrap() {
        let rows: Vec<OptionRow> = OPTION_ROWS.iter().map(|(_, r)| *r).collect();
        let count = sections().count();
        for dir in [1, -1] {
            let mut at = section_step(&rows, None, dir);
            let start = at;
            let mut seen = Vec::new();
            for _ in 0..count {
                assert!(OPTION_ROWS[at].0.is_some(), "a section's first row");
                seen.push(group_of(rows[at]));
                at = section_step(&rows, Some(at), dir);
            }
            assert_eq!(at, start, "wraps after the last section");
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen.len(), count, "every section once");
        }
        // From inside a section, back goes to its own first row first.
        let music = rows.iter().position(|r| *r == OptionRow::MusicVolume);
        let back = section_step(&rows, music, -1);
        assert_eq!(rows[back], OptionRow::MasterVolume);
    }

    #[test]
    fn a_section_resets_alone() {
        let (mut opts, mut s): (legaia_engine_menus::options::OptionsState, LauncherSettings) =
            Default::default();
        let defaults = opts.clone();
        opts.bgm_volume = 3;
        opts.master_volume = 90;
        opts.bloom = !opts.bloom;
        let moved = reset_section("Sound", &mut opts, &mut s);
        assert_eq!(moved, [OptionRow::MasterVolume, OptionRow::MusicVolume]);
        assert_eq!(opts.bgm_volume, defaults.bgm_volume);
        assert_eq!(opts.master_volume, defaults.master_volume);
        assert_ne!(opts.bloom, defaults.bloom, "another section's row");
        assert!(reset_section("Sound", &mut opts, &mut s).is_empty());
    }

    #[test]
    fn every_option_resets_at_once() {
        let (mut opts, mut s): (legaia_engine_menus::options::OptionsState, LauncherSettings) =
            Default::default();
        // Every row stepped off its start, the preset last (it moves others).
        for &(_, row) in OPTION_ROWS.iter().rev() {
            row.adjust(&mut opts, &mut s, 1);
        }
        assert!(
            OPTION_ROWS.iter().any(|(_, r)| !r.is_default(&opts, &s)),
            "the steps moved something"
        );
        let disc = Some(PathBuf::from("/games/legaia.bin"));
        s.disc = disc.clone();
        let off: Vec<OptionRow> = OPTION_ROWS
            .iter()
            .map(|&(_, r)| r)
            .filter(|r| !r.is_default(&opts, &s))
            .collect();
        assert_eq!(reset_all(&mut opts, &mut s), off, "every row that was off");
        for &(_, row) in OPTION_ROWS.iter() {
            assert!(
                row.is_default(&opts, &s),
                "{row:?} reads {}",
                row.value(&opts, &s)
            );
        }
        assert_eq!(s.disc, disc, "the disc is not an option");
        assert!(reset_all(&mut opts, &mut s).is_empty());
    }

    #[test]
    fn typed_text_finds_a_row_by_its_name_then_its_help() {
        let found = |q: &str, from| find_option(q, from).map(|i| OPTION_ROWS[i].1);
        assert_eq!(found("mus", 0), Some(OptionRow::MusicVolume));
        assert_eq!(found("Volume", 0), Some(OptionRow::MasterVolume));
        // Looking on from a row finds the next one, and wraps.
        let music = find_option("mus", 0).unwrap();
        assert_eq!(found("volume", music + 1), Some(OptionRow::SfxVolume));
        // A word only the help says.
        assert_eq!(found("photosens", 0), Some(OptionRow::ReduceFlashing));
        assert_eq!(found("zzzz", 0), None);
        assert_eq!(found("  ", 0), None);
    }

    /// The words of a complaint list the settings that answer it, from the
    /// first letters on, and what has a page of its own is said to.
    #[test]
    fn typed_complaints_find_their_settings() {
        for (query, wants) in [
            ("slow", OptionRow::AutoQuality),
            ("lag", OptionRow::RenderScale),
            ("fps", OptionRow::AmbientOcclusion),
            ("blurry", OptionRow::Sharpen),
            ("black bars", OptionRow::Aspect),
            ("too dark", OptionRow::ColorGrade),
            ("text size", OptionRow::UiLayout),
            ("quiet", OptionRow::MasterVolume),
            ("controller", OptionRow::StickDeadZone),
        ] {
            let found = matching_options(query);
            assert!(found.contains(&wants), "{query}: {found:?}");
            assert!(found.len() <= 9, "{query}: {found:?}");
        }
        // A setting's own name is not diluted by them.
        assert_eq!(matching_options("mute"), [OptionRow::Mute]);
        for query in ["language", "remap", "savegame"] {
            assert!(matching_options(query).is_empty(), "{query}");
            assert!(page_for(query).is_some(), "{query}");
        }
        assert_eq!(page_for("zzzz"), None);
    }

    #[test]
    fn every_volume_row_reads_as_a_percentage() {
        let (opts, s) = Default::default();
        for row in [
            OptionRow::MasterVolume,
            OptionRow::MusicVolume,
            OptionRow::SfxVolume,
        ] {
            let v = row.value(&opts, &s);
            assert!(v.ends_with('%'), "{row:?}: {v}");
        }
        assert_eq!(OptionRow::MusicVolume.value(&opts, &s), "80%");
    }

    /// The *UI layout file* row shows the chosen file's name, and Left and
    /// `Delete` let it go; forward is the host's dialog and changes nothing
    /// here.
    #[test]
    fn ui_layout_file_row_names_clears_and_resets() {
        use legaia_engine_menus::options::OptionsState;
        let row = OptionRow::UiLayoutFile;
        let mut o = OptionsState::default();
        let mut s = LauncherSettings::default();
        assert_eq!(row.default_value(), "None");
        o.ui_layout_file = Some("/layouts/mine.toml".into());
        assert_eq!(row.value(&o, &s), "mine.toml");
        row.adjust(&mut o, &mut s, 1);
        assert_eq!(row.value(&o, &s), "mine.toml", "forward is the dialog's");
        row.adjust(&mut o, &mut s, -1);
        assert!(row.is_default(&o, &s));
        o.ui_layout_file = Some("/layouts/mine.toml".into());
        row.reset(&mut o, &mut s);
        assert_eq!(o, OptionsState::default());
        assert!(!row.in_preset());
    }

    #[test]
    fn option_rows_step_and_wrap() {
        use legaia_engine_camera::camera_distance::CameraDistance;
        use legaia_engine_menus::options::OptionsState;
        let mut o = OptionsState::default();
        let mut s = LauncherSettings::default();
        // Every row changes its shown value when stepped either way, and a
        // switch / list returns to the start after a full cycle.
        for (_, row) in OPTION_ROWS {
            // Chosen through a file dialog, not stepped
            // (`ui_layout_file_row_names_clears_and_resets`).
            if row == OptionRow::UiLayoutFile {
                continue;
            }
            let before = row.value(&o, &s);
            row.adjust(&mut o, &mut s, 1);
            assert_ne!(row.value(&o, &s), before, "{row:?} forward");
            row.adjust(&mut o, &mut s, -1);
            assert_eq!(row.value(&o, &s), before, "{row:?} back");
            assert!(!row.label().is_empty() && !row.help().is_empty());
        }
        assert_eq!(o, OptionsState::default());
        // Camera distance cycles three ways; volumes clamp.
        o.camera_distance = CameraDistance::Retail;
        OptionRow::CameraDistance.adjust(&mut o, &mut s, -1);
        assert_eq!(o.camera_distance, CameraDistance::Farther);
        o.bgm_volume = 10;
        OptionRow::MusicVolume.adjust(&mut o, &mut s, 1);
        assert_eq!(o.bgm_volume, 10);
        o.sfx_volume = 0;
        OptionRow::SfxVolume.adjust(&mut o, &mut s, -1);
        assert_eq!(o.sfx_volume, 0);
        o.master_volume = 100;
        OptionRow::MasterVolume.adjust(&mut o, &mut s, 1);
        assert_eq!(o.master_volume, 100);
        o.master_volume = 0;
        OptionRow::MasterVolume.adjust(&mut o, &mut s, -1);
        assert_eq!(o.master_volume, 0);
        o.master_volume = legaia_engine_menus::options::MASTER_VOLUME_DEFAULT;
        // The two launch switches live in the launcher's file, not the game's.
        assert!(!OptionRow::PsxRender.is_game_option());
        assert!(!OptionRow::Retail.is_game_option());
        assert!(OptionRow::GroundFog.is_game_option());
    }

    /// The disc's own font loads (disc-gated: skips and passes without
    /// `LEGAIA_DISC_BIN`).
    #[test]
    fn real_disc_font_loads() {
        let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from) else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset");
            return;
        };
        if !disc.exists() {
            eprintln!("[skip] LEGAIA_DISC_BIN does not exist");
            return;
        }
        let font = disc_font(&disc).expect("the retail dialog font builds from the disc");
        // Proportional: an 'i' is narrower than an 'M'.
        assert!(font.advance_of(b'i') < font.advance_of(b'M'));
        eprintln!("[ran] dialog font from {}", disc.display());
    }

    /// The real disc validates (disc-gated: skips and passes without
    /// `LEGAIA_DISC_BIN`).
    #[test]
    fn real_disc_validates() {
        let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from) else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset");
            return;
        };
        if !disc.exists() {
            eprintln!("[skip] LEGAIA_DISC_BIN does not exist");
            return;
        }
        let info = validate_disc(&disc).expect("retail disc validates");
        assert_eq!(info.executable, USA_EXECUTABLE);
        assert_eq!(info.bin, disc);
        eprintln!("[ran] {} validates ({})", disc.display(), info.executable);
        // Sibling dumps, when present: a `.cue` resolves to its `.bin`. The
        // USA disc and a mapped PAL build validate, each under its own
        // executable; any other release reads fine but is refused as the
        // release it is.
        let Some(dir) = disc.parent() else { return };
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("cue") {
                continue;
            }
            match validate_disc(&p) {
                Ok(i) => {
                    assert_eq!(i.path, p);
                    assert_eq!(i.version().executable(), i.executable);
                    assert_eq!(i.is_experimental(), i.executable != USA_EXECUTABLE);
                    eprintln!("[ran] {} -> {}", p.display(), i.bin.display());
                }
                Err(e @ DiscProblem::WrongDisc { .. }) => eprintln!("[ran] refused: {e}"),
                // A release of the game the engine does not run is named as
                // that release, never as another disc.
                Err(e @ DiscProblem::OtherRelease { version, .. }) => {
                    assert!(!version.plays(), "{e}");
                    eprintln!("[ran] refused: {e}");
                }
                Err(e) => panic!("{}: unexpected {e:?}", p.display()),
            }
        }
    }

    /// A French, German or Italian disc validates as an experimental build,
    /// its dialog font builds, and it is no base for a USA disc patch
    /// (disc-gated: skips and passes without `LEGAIA_PAL_DISC_BIN`).
    #[test]
    fn a_mapped_pal_disc_validates_as_experimental() {
        let Some(disc) = std::env::var_os("LEGAIA_PAL_DISC_BIN")
            .map(PathBuf::from)
            .filter(|p| p.is_file())
        else {
            eprintln!("[skip] LEGAIA_PAL_DISC_BIN unset");
            return;
        };
        let info = validate_disc(&disc).expect("a mapped PAL disc validates");
        assert_ne!(info.executable, USA_EXECUTABLE);
        assert!(info.is_experimental());
        assert!(info.version().is_pal());
        assert!(info.version().support_note().contains(&info.executable));
        let font = disc_font(&disc).expect("the PAL dialog font builds from the disc");
        assert!(font.advance_of(b'i') < font.advance_of(b'M'));
        // e-acute: a cell the USA width table leaves empty.
        assert!(font.advance_of(0x82) > 1);
        // Its own text is not a translation, and a pack for the USA disc is
        // refused by the release's name.
        assert_eq!(info.text, DiscText::Release);
        let dir = tempfile::tempdir().unwrap();
        let pack = dir.path().join("fr.yaml");
        std::fs::write(&pack, patch::tests::PACK).unwrap();
        let refused = Patch::read(&pack)
            .unwrap()
            .apply(std::slice::from_ref(&info), dir.path(), |_| {})
            .expect_err("no USA pack on a PAL base");
        assert!(refused.why.contains(info.version().name()), "{refused:?}");
    }
}

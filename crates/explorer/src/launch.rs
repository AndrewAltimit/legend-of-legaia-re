//! Starting the game (`legaia-engine play-window`) on the open disc, and
//! showing the user where things went: opening a folder in the platform's
//! file manager.
//!
//! The game is a separate program shipped in the same release folder
//! (`docs/tooling/releases.md`), so Explorer starts it as a child process
//! rather than linking the engine. The child runs `legaia-engine launch --disc
//! <bin>`, which expands to the argument list the engine's own launcher boots,
//! its remembered switches and expansion pack included, and runs in the same
//! per-user data folder (`launcher::data_dir`), so saves, key bindings
//! and options are shared with a game started by double-clicking it. Its log
//! goes to a file in that folder, which the error line names when the game
//! exits with a failure. A game that dies in the X11 startup race (`SIGSEGV`
//! before its event loop opens) is started once more ([`Game::poll`]).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::library::{Library, Source};
use legaia_app_theme::portable;

/// The engine binary's file name on this platform.
pub fn engine_file_name() -> String {
    legaia_app_theme::release_layout::engine_file_name()
}

/// The engine binary that belongs with `explorer_exe`
/// (`legaia_app_theme::release_layout::find_engine`): in the release
/// archive's `command-line-tools` folder beside Explorer, or above the macOS
/// `Legaia Explorer.app/Contents/MacOS/` - or, in a `target/<profile>`
/// build, in the same folder.
pub fn find_engine(explorer_exe: &Path) -> Option<PathBuf> {
    legaia_app_theme::release_layout::find_engine(explorer_exe)
}

/// The per-user folder the game keeps its saves, key bindings and options
/// in, the one its own launcher runs it from: `$LEGAIA_ENGINE_DATA_DIR`,
/// else the program folder's own when it is portable, else `<platform data dir>/legaia-engine`.
pub fn engine_data_dir() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_ENGINE_DATA_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| portable::dir("legaia-engine"))
        .or_else(|| dirs::data_dir().map(|d| d.join("legaia-engine")))
}

/// The engine's launcher settings file, `launcher.toml` in its config
/// folder: `$LEGAIA_ENGINE_CONFIG_DIR`, else the program folder's own when it
/// is portable, else `<platform config
/// dir>/legaia-engine` (`legaia_engine_shell::launcher::settings_path`).
pub fn engine_launcher_settings() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_ENGINE_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| portable::dir("legaia-engine"))
        .or_else(|| dirs::config_dir().map(|d| d.join("legaia-engine")))
        .map(|d| d.join("launcher.toml"))
}

/// Record `disc` as the disc the game boots, the way the engine's own disc
/// picker does (`launcher::remember`): the `disc` key of `settings`, so a
/// later double-click on the game starts on it without asking. Only that
/// key is written; any other key in the file is kept as it was. A file that
/// exists but does not parse is left alone (the game re-asks for the disc
/// in that case anyway) and reported as an error.
pub fn record_disc_for_engine(settings: &Path, disc: &Path) -> anyhow::Result<()> {
    use anyhow::Context;
    let mut table = match std::fs::read_to_string(settings) {
        Ok(text) => text
            .parse::<toml::Table>()
            .with_context(|| format!("{} does not parse; left as it is", settings.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => toml::Table::new(),
        Err(e) => return Err(e).with_context(|| format!("reading {}", settings.display())),
    };
    let stored = portable::root().map_or(disc.to_path_buf(), |r| portable::stored_path(r, disc));
    let disc = stored
        .to_str()
        .with_context(|| format!("{} is not valid UTF-8", disc.display()))?;
    if table.get("disc").and_then(|v| v.as_str()) == Some(disc) {
        return Ok(());
    }
    table.insert("disc".into(), toml::Value::String(disc.to_string()));
    if let Some(dir) = settings.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    legaia_app_theme::settings_file::write_atomic(settings, toml::to_string(&table)?.as_bytes())
        .with_context(|| format!("writing {}", settings.display()))
}

/// The game's options file, `legaia-options.toml` in its data folder
/// ([`engine_data_dir`]), which holds the launcher's *Menu colours* row
/// (`ui_theme`) among the rest.
pub fn engine_options_file() -> Option<PathBuf> {
    engine_data_dir().map(|d| d.join("legaia-options.toml"))
}

/// The game's *Menu colours* choice in its options file's text: the theme
/// Explorer and the game share. `None` when the file does not parse or does
/// not name one this build knows.
pub fn engine_theme_from_options(text: &str) -> Option<crate::settings::Theme> {
    let table = text.parse::<toml::Table>().ok()?;
    table.get("ui_theme")?.clone().try_into().ok()
}

/// The game's theme ([`engine_theme_from_options`] over
/// [`engine_options_file`]), when the file is there.
pub fn engine_theme() -> Option<crate::settings::Theme> {
    engine_theme_from_options(&std::fs::read_to_string(engine_options_file()?).ok()?)
}

/// Write `theme` as the game's *Menu colours* row (`ui_theme` in
/// `options`), so the launcher, the game's `F12` panel and Explorer keep one
/// light or dark choice. Only that key is written; a file that exists but
/// does not parse is left alone and reported, as [`record_disc_for_engine`]
/// does.
pub fn record_theme_for_engine(
    options: &Path,
    theme: crate::settings::Theme,
) -> anyhow::Result<()> {
    use anyhow::Context;
    let mut table = match std::fs::read_to_string(options) {
        Ok(text) => text
            .parse::<toml::Table>()
            .with_context(|| format!("{} does not parse; left as it is", options.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => toml::Table::new(),
        Err(e) => return Err(e).with_context(|| format!("reading {}", options.display())),
    };
    let value = toml::Value::try_from(theme)?;
    if table.get("ui_theme") == Some(&value) {
        return Ok(());
    }
    table.insert("ui_theme".into(), value);
    if let Some(dir) = options.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    legaia_app_theme::settings_file::write_atomic(options, toml::to_string(&table)?.as_bytes())
        .with_context(|| format!("writing {}", options.display()))
}

/// The disc the game itself boots, from its launcher file's text
/// (`launcher.toml`'s `disc` key, which [`record_disc_for_engine`] and the
/// game's own disc picker write): what Explorer's start page offers on a
/// first run, so a disc chosen in the game is not hunted for again.
/// Anything that does not parse, or names no disc, gives `None`.
pub fn engine_disc_from_settings(text: &str) -> Option<PathBuf> {
    let table = text.parse::<toml::Table>().ok()?;
    let disc = table.get("disc")?.as_str()?.trim();
    (!disc.is_empty()).then(|| PathBuf::from(disc))
}

/// The game's disc ([`engine_disc_from_settings`] over
/// [`engine_launcher_settings`]) when its file is still there and it is not
/// already one of `recent`.
pub fn engine_disc_offer(recent: &[PathBuf]) -> Option<PathBuf> {
    let text = std::fs::read_to_string(engine_launcher_settings()?).ok()?;
    // A portable folder's file names a disc inside the folder relative to it.
    engine_disc_from_settings(&text)
        .map(|d| portable::root().map_or(d.clone(), |r| portable::loaded_path(r, &d)))
        .filter(|d| d.is_file() && !recent.contains(d))
}

/// The folders a first run looks in for a disc: the program's own folder,
/// then Downloads, Desktop, Documents and the home folder (the game
/// launcher's first-run search, `launcher::disc_search_dirs`).
pub fn disc_search_dirs() -> Vec<PathBuf> {
    let home = dirs::home_dir();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|e| portable::program_folder(&e));
    let mut out: Vec<PathBuf> = [
        exe_dir,
        dirs::download_dir().or_else(|| home.as_ref().map(|h| h.join("Downloads"))),
        dirs::desktop_dir().or_else(|| home.as_ref().map(|h| h.join("Desktop"))),
        dirs::document_dir().or_else(|| home.as_ref().map(|h| h.join("Documents"))),
        home.clone(),
    ]
    .into_iter()
    .flatten()
    .collect();
    out.dedup();
    out
}

/// A disc image named for the game in the usual folders
/// ([`disc_search_dirs`], `legaia_app_theme::folder_list::find_dumps`), for
/// a first run with nothing to open again: offered on the start page,
/// never opened unasked.
pub fn found_disc_offer() -> Option<PathBuf> {
    pick_offer(legaia_app_theme::folder_list::find_dumps(
        &disc_search_dirs(),
        8,
    ))
}

/// The disc opened last (`gone`, no longer where it was) under its own name
/// in the usual folders ([`disc_search_dirs`]), as the game's launcher finds
/// its remembered disc (`legaia_app_theme::folder_list::find_moved`): a dump
/// moved into another folder is offered back on the start page, never
/// opened unasked. Only a disc image is looked for; an extracted
/// folder that moved is not.
pub fn moved_disc_offer(gone: &std::path::Path) -> Option<PathBuf> {
    use legaia_app_theme::folder_list;
    if !folder_list::has_extension(gone, folder_list::DISC_IMAGES) {
        return None;
    }
    folder_list::find_moved(gone, &disc_search_dirs(), |p| Some(p.to_path_buf()))
}

/// The dump to offer among `found` (a `.cue` ahead of its `.bin`, as
/// `find_dumps` sorts them): one named for the USA release first, the disc
/// Play boots, then the rest in order.
pub fn pick_offer(found: Vec<PathBuf>) -> Option<PathBuf> {
    let usa = |p: &PathBuf| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.to_ascii_lowercase().contains("usa"))
    };
    let mut found: Vec<PathBuf> = found.into_iter().filter(|p| p.is_file()).collect();
    found.sort_by_key(|p| !usa(p));
    found.into_iter().next()
}

/// The log file a Explorer-started game writes into.
pub const GAME_LOG: &str = "legaia-explorer-game.log";

/// The disc the game can boot from the open source, or why it cannot - a
/// sentence for the Play button's hover text.
pub fn playable_disc(lib: &Library) -> Result<PathBuf, String> {
    let Source::Disc(bin) = &lib.source else {
        return Err("The game boots from a disc image; open the .bin or .cue, \
                    not an extracted folder."
            .into());
    };
    exe_plays(lib.exe.as_deref())?;
    match &lib.program_problem {
        Some(why) => Err(why.clone()),
        None => Ok(bin.clone()),
    }
}

/// Whether a disc booting `exe` starts the game: the USA build, or one the
/// engine runs through a relocation map (the French, German, Italian and Spanish
/// discs, as the game's launcher takes them), else why not.
fn exe_plays(exe: Option<&str>) -> Result<(), String> {
    use legaia_prot::{DiscVersion, PLAYABLE_RELEASES};
    match exe {
        Some(exe) => match DiscVersion::from_executable(exe) {
            Some(v) if v.plays() => Ok(()),
            Some(v) => Err(format!(
                "The game does not run the release for {} ({}). {PLAYABLE_RELEASES}",
                v.name(),
                v.serial()
            )),
            None => Err(format!(
                "This disc boots {exe}, which is not a Legend of Legaia release. \
                 {PLAYABLE_RELEASES}"
            )),
        },
        None => Err(format!(
            "This disc has no readable SYSTEM.CNF. {PLAYABLE_RELEASES}"
        )),
    }
}

/// The engine's argument list for `bin`: the title screen on that disc,
/// with whatever its launcher remembers. The engine expands `launch` into the
/// full `play-window` list itself, so a switch added to the launcher reaches a
/// game started from here with nothing to change in this program.
pub fn play_args(bin: &Path) -> Vec<std::ffi::OsString> {
    vec!["launch".into(), "--disc".into(), bin.as_os_str().to_owned()]
}

/// The engine's argument list for its launcher screen with `bin` chosen, as
/// if the disc were dropped on it (the hidden `--open`): the display and
/// gameplay options, the key table, saves and memory cards, then its own
/// Play. What *Game options* runs, so a player who starts from Explorer
/// reaches the options without finding the other program.
pub fn launcher_args(bin: &Path) -> Vec<std::ffi::OsString> {
    vec!["--open".into(), bin.as_os_str().to_owned()]
}

/// A game Explorer started.
pub struct Game {
    child: Child,
    /// Where its log goes, when a log file could be created.
    pub log: Option<PathBuf>,
    engine: PathBuf,
    args: Vec<std::ffi::OsString>,
    data_dir: Option<PathBuf>,
    /// The startup race was already retried once.
    relaunched: bool,
}

/// The line `play-window` logs once its event loop exists
/// (`legaia_engine_capture::EVENT_LOOP_OPEN_MARKER`, repeated here
/// because Explorer does not link the capture crate). A game that dies of
/// `SIGSEGV` before writing it died inside `winit`'s `EventLoop::new`, in
/// libXi's first-use race against XInput2 raw events: pointer motion on the
/// display at the wrong moment (`docs/tooling/host-drift.md`). Explorer starts
/// such a game once more.
pub const EVENT_LOOP_OPEN_MARKER: &str = "play-window: event loop open";

/// The error line's reason when the game died in the startup race twice.
pub const STARTUP_RACE_FAILURE: &str = "the game crashed twice while opening its window, \
     inside the X11 input library (libXi). Moving the mouse while the game starts can \
     trigger this; start it again.";

impl Game {
    /// Start `engine` on `bin`. The working directory is `data_dir` (the
    /// engine's data folder, [`engine_data_dir`]; created when missing);
    /// stdout and stderr go to [`GAME_LOG`] inside it.
    pub fn start(engine: &Path, bin: &Path, data_dir: Option<&Path>) -> anyhow::Result<Self> {
        Self::start_with(engine, play_args(bin), data_dir)
    }

    /// Start `engine` with `args` (the game, [`play_args`], or its launcher
    /// screen, [`launcher_args`]), as [`Self::start`] does.
    pub fn start_with(
        engine: &Path,
        args: Vec<std::ffi::OsString>,
        data_dir: Option<&Path>,
    ) -> anyhow::Result<Self> {
        let (child, log) = spawn(engine, &args, data_dir, false)?;
        Ok(Self {
            child,
            log,
            engine: engine.to_path_buf(),
            args,
            data_dir: data_dir.map(Path::to_path_buf),
            relaunched: false,
        })
    }

    /// `None` while the game runs; its exit once it has ended (an error
    /// reading the status counts as a failed exit). A failure is one
    /// sentence in the launcher's own words (`legaia_game_exit`). A first death in the X11
    /// startup race ([`EVENT_LOOP_OPEN_MARKER`]) starts the game once more
    /// and reads as still running; a second one is reported with
    /// [`STARTUP_RACE_FAILURE`].
    pub fn poll(&mut self) -> Option<Result<(), String>> {
        let status = match self.child.try_wait() {
            Ok(None) => return None,
            Ok(Some(status)) => status,
            Err(e) => return Some(Err(e.to_string())),
        };
        if status.success() {
            return Some(Ok(()));
        }
        let headline = legaia_app_theme::game_exit::exit_headline(&status);
        if !died_in_startup_race(&status, self.log.as_deref()) {
            return Some(Err(headline));
        }
        let headline = headline.trim_end_matches('.').to_string();
        if self.relaunched {
            return Some(Err(format!("{headline}: {STARTUP_RACE_FAILURE}")));
        }
        self.relaunched = true;
        if let Some(log) = &self.log
            && let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(log)
        {
            use std::io::Write;
            let _ = writeln!(
                f,
                "[explorer] the game died of SIGSEGV before its window opened \
                 (libXi startup race); starting it once more"
            );
        }
        match spawn(&self.engine, &self.args, self.data_dir.as_deref(), true) {
            Ok((child, _)) => {
                self.child = child;
                None
            }
            Err(e) => Some(Err(format!("{headline}; restarting it failed: {e:#}"))),
        }
    }
}

/// Start `engine` with `args` in `data_dir`, its output in [`GAME_LOG`]
/// there: a fresh file, or appended to on a relaunch.
fn spawn(
    engine: &Path,
    args: &[std::ffi::OsString],
    data_dir: Option<&Path>,
    append: bool,
) -> anyhow::Result<(Child, Option<PathBuf>)> {
    use anyhow::Context;
    let mut cmd = Command::new(engine);
    cmd.args(args).stdin(Stdio::null());
    let mut log = None;
    if let Some(dir) = data_dir
        && std::fs::create_dir_all(dir).is_ok()
    {
        cmd.current_dir(dir);
        let path = dir.join(GAME_LOG);
        let file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(&path);
        if let Ok(f) = file {
            let err = f.try_clone().ok();
            cmd.stdout(f);
            if let Some(e) = err {
                cmd.stderr(e);
            }
            log = Some(path);
        }
    }
    #[cfg(windows)]
    {
        // legaia-engine.exe is a console program; started from this
        // GUI program it would open a console window of its own.
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let child = cmd
        .spawn()
        .with_context(|| format!("starting {}", engine.display()))?;
    Ok((child, log))
}

/// A game killed by `SIGSEGV` whose log never reached
/// [`EVENT_LOOP_OPEN_MARKER`]. With no log to read, any `SIGSEGV` counts.
fn died_in_startup_race(status: &std::process::ExitStatus, log: Option<&Path>) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        const SIGSEGV: i32 = 11;
        status.signal() == Some(SIGSEGV)
            && !log
                .and_then(|l| std::fs::read_to_string(l).ok())
                .is_some_and(|t| t.contains(EVENT_LOOP_OPEN_MARKER))
    }
    #[cfg(not(unix))]
    {
        let _ = (status, log);
        false
    }
}

/// Open `dir` in the platform's file manager.
pub fn open_folder(dir: &Path) -> std::io::Result<()> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(program)
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

/// The output folder the Extract view proposes when none was chosen yet:
/// a folder beside the disc image, named after it.
pub fn suggested_out_dir(bin: &Path) -> Option<PathBuf> {
    let stem = bin.file_stem()?.to_string_lossy();
    Some(bin.parent()?.join(format!("{stem} - extracted")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::USA_EXE;

    #[test]
    fn the_releases_the_engine_maps_play_too() {
        assert_eq!(exe_plays(Some(USA_EXE)), Ok(()));
        // France, Germany, Italy and Spain start through their relocation
        // maps.
        for exe in ["SCES_019.44", "SCES_019.45", "SCES_019.46", "SCES_019.47"] {
            assert_eq!(exe_plays(Some(exe)), Ok(()), "{exe}");
        }
        let europe = exe_plays(Some("SCES_017.52")).unwrap_err();
        assert!(europe.contains("(SCES-01752)"), "{europe}");
        assert!(europe.ends_with(legaia_prot::PLAYABLE_RELEASES), "{europe}");
        let other = exe_plays(Some("SLUS_000.01")).unwrap_err();
        assert!(other.contains("not a Legend of Legaia release"), "{other}");
        assert!(exe_plays(None).is_err());
    }

    /// Held by every test that writes a script and runs it. A `fork` on
    /// another test thread while a script is still open for writing hands
    /// the child that write descriptor until it `exec`s, and running the
    /// script then fails with `ETXTBSY` ("Text file busy").
    #[cfg(unix)]
    static SCRIPT_SPAWN: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[cfg(unix)]
    fn script_spawn_lock() -> std::sync::MutexGuard<'static, ()> {
        SCRIPT_SPAWN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[test]
    fn finds_the_engine_in_the_release_layout_or_a_build_folder() {
        use legaia_app_theme::release_layout::TOOLS_DIR;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert_eq!(find_engine(&root.join("Legaia Explorer")), None);
        // The release archive: the engine in the command-line folder.
        let tools = root.join(TOOLS_DIR);
        std::fs::create_dir(&tools).unwrap();
        let engine = tools.join(engine_file_name());
        std::fs::write(&engine, b"").unwrap();
        assert_eq!(
            find_engine(&root.join("Legaia Explorer")),
            Some(engine.clone())
        );
        let bundled = root
            .join("Legaia Explorer.app")
            .join("Contents")
            .join("MacOS")
            .join("legaia-explorer");
        assert_eq!(find_engine(&bundled), Some(engine));
        // A cargo build: every binary side by side.
        let beside = root.join(engine_file_name());
        std::fs::write(&beside, b"").unwrap();
        assert_eq!(find_engine(&root.join("legaia-explorer")), Some(beside));
    }

    #[test]
    fn play_args_go_through_the_engines_launcher() {
        let a = play_args(Path::new("/g/legaia.bin"));
        assert_eq!(a, ["launch", "--disc", "/g/legaia.bin"]);
    }

    #[test]
    fn the_options_open_the_engines_launcher_on_the_disc() {
        let a = launcher_args(Path::new("/g/legaia.cue"));
        assert_eq!(a, ["--open", "/g/legaia.cue"]);
    }

    #[test]
    fn suggests_a_folder_beside_the_disc() {
        assert_eq!(
            suggested_out_dir(Path::new("/games/Legend of Legaia (USA).bin")),
            Some(PathBuf::from("/games/Legend of Legaia (USA) - extracted"))
        );
    }

    /// A game that fails is reported as a failed exit, its output in the
    /// log file, run in the data folder with the play arguments.
    #[cfg(unix)]
    #[test]
    fn a_failing_game_reports_its_exit_and_log() {
        use std::os::unix::fs::PermissionsExt;
        let _spawn = script_spawn_lock();
        let dir = tempfile::tempdir().unwrap();
        let engine = dir.path().join(engine_file_name());
        std::fs::write(
            &engine,
            "#!/bin/sh\necho \"args $*\"\necho \"cwd $(pwd)\"\necho boom >&2\nexit 3\n",
        )
        .unwrap();
        std::fs::set_permissions(&engine, std::fs::Permissions::from_mode(0o755)).unwrap();
        let data = dir.path().join("data");
        let mut game = Game::start(&engine, Path::new("/g/l.bin"), Some(&data)).unwrap();
        let res = loop {
            if let Some(r) = game.poll() {
                break r;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        assert_eq!(res, Err("The game quit with error code 3.".to_string()));
        let log = game.log.clone().unwrap();
        assert_eq!(log, data.join(GAME_LOG));
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(text.contains("args launch --disc /g/l.bin"), "{text}");
        assert!(text.contains(&format!("cwd {}", data.display())), "{text}");
        assert!(text.trim_end().ends_with("boom"), "{text}");
    }

    /// Poll `game` until it ends.
    #[cfg(unix)]
    fn wait(game: &mut Game) -> Result<(), String> {
        loop {
            if let Some(r) = game.poll() {
                return r;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// A game that dies of SIGSEGV before its event loop opens is started
    /// once more; a second such death is reported as the startup race, and
    /// a SIGSEGV after the marker is an ordinary failure with no relaunch.
    #[cfg(unix)]
    #[test]
    fn a_startup_race_death_is_relaunched_once() {
        use std::os::unix::fs::PermissionsExt;
        let _spawn = script_spawn_lock();
        let dir = tempfile::tempdir().unwrap();
        let engine = dir.path().join(engine_file_name());
        let data = dir.path().join("data");
        let write_engine = |body: &str| {
            std::fs::write(&engine, format!("#!/bin/sh\necho launched\n{body}")).unwrap();
            std::fs::set_permissions(&engine, std::fs::Permissions::from_mode(0o755)).unwrap();
        };

        write_engine("kill -SEGV $$\n");
        let mut game = Game::start(&engine, Path::new("/g/l.bin"), Some(&data)).unwrap();
        let err = wait(&mut game).unwrap_err();
        assert!(err.contains(STARTUP_RACE_FAILURE), "{err}");
        let text = std::fs::read_to_string(game.log.as_ref().unwrap()).unwrap();
        assert_eq!(text.matches("launched").count(), 2, "{text}");
        assert!(text.contains("[explorer]"), "{text}");

        write_engine(&format!("echo '{EVENT_LOOP_OPEN_MARKER}'\nkill -SEGV $$\n"));
        let mut game = Game::start(&engine, Path::new("/g/l.bin"), Some(&data)).unwrap();
        let err = wait(&mut game).unwrap_err();
        assert!(!err.contains(STARTUP_RACE_FAILURE), "{err}");
        let text = std::fs::read_to_string(game.log.as_ref().unwrap()).unwrap();
        assert_eq!(text.matches("launched").count(), 1, "{text}");
    }

    /// The game's disc is read off its launcher file; a file without one,
    /// or that does not parse, offers nothing.
    #[test]
    fn reads_the_games_disc_from_its_launcher_file() {
        assert_eq!(
            engine_disc_from_settings("disc = \"/g/Legaia.cue\"\nrecent_discs = []\n"),
            Some(PathBuf::from("/g/Legaia.cue"))
        );
        assert_eq!(engine_disc_from_settings("recent_discs = []\n"), None);
        assert_eq!(engine_disc_from_settings("disc = \"\"\n"), None);
        assert_eq!(engine_disc_from_settings("not = = toml"), None);
    }

    /// The engine's launcher file gains the disc and keeps every other key;
    /// a file that does not parse is not overwritten.
    #[test]
    fn records_the_disc_for_the_engine_without_clobbering() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("cfg").join("launcher.toml");
        record_disc_for_engine(&file, Path::new("/g/Legaia.cue")).unwrap();
        let t: toml::Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
        assert_eq!(t["disc"].as_str(), Some("/g/Legaia.cue"));
        std::fs::write(
            &file,
            "disc = \"/old.bin\"\nfuture_key = 7\n[extra]\nx = true\n",
        )
        .unwrap();
        record_disc_for_engine(&file, Path::new("/g/new.bin")).unwrap();
        let t: toml::Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
        assert_eq!(t["disc"].as_str(), Some("/g/new.bin"));
        assert_eq!(t["future_key"].as_integer(), Some(7));
        assert_eq!(t["extra"]["x"].as_bool(), Some(true));
        std::fs::write(&file, "not = = toml").unwrap();
        assert!(record_disc_for_engine(&file, Path::new("/g/new.bin")).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "not = = toml");
    }
    /// The theme is the game's `ui_theme` row, spelled as its options file
    /// spells it (`legaia_engine_menus::options::UiTheme`, lowercase); the
    /// write keeps every other row, and a file that does not parse is left
    /// alone.
    #[test]
    fn shares_the_theme_with_the_games_options_file() {
        use crate::settings::Theme;
        assert_eq!(
            engine_theme_from_options("bloom = true\nui_theme = \"light\"\n"),
            Some(Theme::Light)
        );
        assert_eq!(engine_theme_from_options("ui_theme = \"Sepia\"\n"), None);
        assert_eq!(engine_theme_from_options("bloom = true\n"), None);
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("data").join("legaia-options.toml");
        record_theme_for_engine(&file, Theme::Dark).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(engine_theme_from_options(&text), Some(Theme::Dark));
        std::fs::write(&file, "ssao = false\nui_theme = \"system\"\n").unwrap();
        record_theme_for_engine(&file, Theme::Light).unwrap();
        let t: toml::Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
        assert_eq!(t["ui_theme"].as_str(), Some("light"));
        assert_eq!(t["ssao"].as_bool(), Some(false));
        std::fs::write(&file, "not = = toml").unwrap();
        assert!(record_theme_for_engine(&file, Theme::Light).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "not = = toml");
    }
}

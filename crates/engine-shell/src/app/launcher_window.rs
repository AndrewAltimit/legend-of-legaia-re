//! The launcher: what `legaia-engine` does when started with no subcommand
//! (a double-click, a desktop shortcut, the macOS app, `Legend of
//! Legaia.exe`).
//!
//! The pure half - remembered disc path, validation, re-prompt reasons, the
//! option rows - is [`crate::launcher`]. This module is the
//! window: one screen drawn with the engine's own text overlay, so it needs
//! nothing the game does not already link.
//!
//! - **Disc card.** The disc in use and whether it is ready, or why not
//!   (first run, moved, unreadable, another region). *Choose disc...* opens
//!   the native file dialog (`rfd`); dropping a file on the window or typing
//!   a path also works, for desktops without a file-dialog portal. A disc
//!   that validates is remembered, and from then on the screen letters
//!   itself in the game's own font, read from that disc. The last few
//!   discs are kept (`LauncherSettings::recent_discs`); right-click or
//!   Shift+Enter on *Choose disc* steps to the next that still validates.
//! - **Options.** The engine's enhancement knobs the game remembers
//!   (written to its own `legaia-options.toml`, the value the in-game keys
//!   toggle) and the launch switches with no option behind them
//!   (`--psx-render`, `--retail`, `--no-entry-pulse`, `--smart-monsters`,
//!   the gameplay tweaks, kept in `launcher.toml`), in nine groups (window,
//!   graphics, lighting, camera and motion, play, gameplay tweaks, battle
//!   tuning, sound, the original game) under the *Look and feel* and
//!   *Picture* presets. A row another row switches off (the upscale quality
//!   with temporal AA off) reads faint and its help says why. The list
//!   scrolls when it is longer than the panel: focus keeps the selected row
//!   in view, and a bar
//!   on the panel's edge shows where the view is. Every row says what it
//!   does in the help box; a value the original game does not have reads
//!   green, the original's own dim (`OptionRow::original_value`).
//! - **Controls.** The current key bindings (`legaia-input.toml`), so a
//!   player sees them before the game starts.
//! - **Disc finder.** A controller cannot work the desktop's file dialog,
//!   so Cross on *Choose disc* lists folders and `.bin` / `.cue` files on
//!   the Recent page instead ([`launcher::list_disc_folder`]); the keyboard
//!   reaches it as the Recent page's *Find a disc on this computer...*.
//!   While a controller was pressed last, choosing a memory card or an
//!   expansion pack past the remembered ones opens the same finder on those
//!   files ([`FinderTarget`]) rather than the file dialog. A
//!   first run also tries the discs Legaia Explorer opened
//!   ([`launcher::explorer_disc`]) before it searches the usual folders.
//! - **Recent.** The remembered discs, the saves on the game's own card and
//!   on card 2, and the remembered memory cards, as one list: a disc or card
//!   is picked or forgotten, a save starts the game on it
//!   (`--resume-save`, without the title screen).
//! - **Saves folder** opens the data directory; its second action (or a
//!   dropped `.mcr` / `.mcd` / `.srm` / `.gme` / `.mcs`) mounts an emulator memory
//!   card as the save screen's card 2 (`--card`, `LauncherSettings::card`):
//!   first the cards used here before, in turn
//!   (`LauncherSettings::recent_cards`), then a file dialog.
//! - **Play** starts the game in a child process (winit allows one event
//!   loop per process, and the launcher holds it) and closes the window.
//!   A dropped session save (`.lgsf`) makes the next Play continue it
//!   (`--resume-save`); Delete on Play forgets it. While Play would continue
//!   a game (that one, or an interrupted one) it reads *Resume game* and a
//!   *Title screen* button stands beside it. An interrupted game that is not
//!   the one started is set aside ([`launcher::set_aside_interrupted`]) and
//!   listed on the Recent page.
//!   A clean exit ends the launcher; a player who leaves the game for the
//!   launcher (`BACK_TO_LAUNCHER_EXIT`) gets the window back, and so does a
//!   failure, with the end of the game's log (`legaia-engine-game.log`).
//!
//! A controller works the screen as the game's menus do: the D-pad or left
//! stick moves, Cross activates, Triangle is the right-click, Circle goes
//! back a level (the finder to its page, a page to the options), Square is `Delete` (an option back on its default, a
//! remembered disc or card forgotten), Start plays, L1 / R1 page the
//! options; while a controller was pressed last the help box names its
//! buttons where the help says `Enter`, `Delete` or `Esc`.
//!
//! The screen is keyboard-first: arrows move, Enter activates, Left / Right
//! change a value, Tab jumps between the columns, Page Up / Page Down / Home
//! / End move through the option list, Delete puts the focused option back
//! on its default (a changed row carries a blue dot), Esc goes back a level
//! as Circle does and quits from the options; the mouse
//! hovers, clicks (right-click steps a value back, middle-click restores the
//! default) and its wheel scrolls the option list.
//!
//! The game runs with its working directory set to [`launcher::data_dir`],
//! so key bindings, options and saves always land in the same per-user
//! place. `LEGAIA_LAUNCHER_DIRECT=1` skips the screen and boots a remembered
//! disc that still validates straight away, in this process.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::desktop::{Answer, FileQuestion};
use crate::launcher::OPTION_ROWS;
use crate::launcher::{
    self, DiscInfo, DiscProblem, ExpansionInfo, LaunchDecision, LauncherSettings, OptionRow,
};
use crate::platform::Pick;
use crate::window_placement;
use anyhow::{Context, Result};
use legaia_engine_menus::key_rebind::{
    KeyRebindEvent, KeyRebindInput, KeyRebindPhase, KeyRebindSession,
};
use legaia_engine_menus::options::OptionsState;
use legaia_engine_render::window::EngineWindow;
use legaia_engine_render::{RenderTarget, TextOverlay, UploadedFontAtlas};
use legaia_engine_system::input::Mapping;
use legaia_engine_ui::TextDraw;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};
use winit::window::WindowId;

#[path = "launcher_window/checking.rs"]
mod checking;
#[path = "launcher_window/controllers.rs"]
mod controllers;
#[path = "launcher_window/mobile.rs"]
mod mobile;
#[path = "launcher_window/patching.rs"]
mod patching;
#[path = "launcher_window/prepare.rs"]
pub(crate) mod prepare;
#[path = "launcher_window/start_page.rs"]
mod start_page;
#[path = "launcher_window/step_writer.rs"]
mod step_writer;

/// Debug aid: when set, the launcher writes its first frame to this PNG and
/// exits (lets a headless check see the screen without a human).
const SCREENSHOT_ENV: &str = "LEGAIA_LAUNCHER_SCREENSHOT";
/// With [`SCREENSHOT_ENV`]: open the right panel on `controls`, `controllers`
/// (two example controllers) or `recent`,
/// or the finder for a disc (`finder`), a memory card (`card-finder`) or an
/// expansion pack (`pack-finder`).
const PANEL_ENV: &str = "LEGAIA_LAUNCHER_PANEL";
/// With [`SCREENSHOT_ENV`]: focus option row N (0-based, clamped), so a
/// capture can show the list scrolled.
const FOCUS_ENV: &str = "LEGAIA_LAUNCHER_FOCUS_ROW";
/// With [`SCREENSHOT_ENV`]: open the window at this logical size (`WxH`),
/// so a capture can show the screen on a large or odd-sized window.
const SIZE_ENV: &str = "LEGAIA_LAUNCHER_SIZE";
/// Skip the screen when the remembered disc is good (the older behaviour).
const DIRECT_ENV: &str = "LEGAIA_LAUNCHER_DIRECT";
const TITLE: &str = "Legend of Legaia";
/// The help box's first line over a refused disc while the one in use stays.
const KEPT_DISC_HEADLINE: &str = "Disc not changed:";
/// The help box's last line after a failed game: the report on the clipboard
/// (a click on the box does it too), or the file itself.
const COPY_REPORT_HINT: &str = "Ctrl+C: copy  Ctrl+L: open";
/// The header's key reminder ([`header_right`]): the keys that work the
/// screen.
const KEY_HINT: &str = "Arrows, Enter, Tab, Esc";
/// The Mods page's question after a first Delete on a removable row
/// ([`LauncherApp::confirm_remove`]); `Esc` takes it back.
const REMOVE_AGAIN: &str = "Press Delete again to remove";
/// A step past either end of any list (`Home`, `End`).
const WHOLE_LIST: i32 = 1 << 20;
/// What the launcher says after the player answered no to the system
/// installer's question.
const UPDATE_DECLINED: &str = "Not updated. Press Update to try again.";
/// The option list's last row ([`Item::OptReset`]), and the same row armed.
const OPT_RESET_LABEL: &str = "All options back to default";
const OPT_RESET_ARMED: &str = "Press again: every option to default";
/// The help box over [`OPT_RESET_LABEL`].
const OPT_RESET_HELP: &str = "Put every option above back on its first-start value. Keys, \
     the disc and saves stay. Asks once more first.";
/// The disc finder's row to the folder above.
const FINDER_UP: &str = "Up one folder";
/// A file dialog that came back empty sooner than this never appeared (a
/// desktop with no file-dialog portal and no `zenity`), so the launcher's own
/// finder opens in its place, as Legaia Explorer's in-app browser does. A
/// dialog the player cancelled takes longer than this to close.
const DIALOG_NEVER_SHOWN: std::time::Duration = std::time::Duration::from_millis(250);

/// The patches the file dialog lists ([`launcher::PATCH_EXTENSIONS`]); its
/// filter minds the case on Linux.
const PATCH_DIALOG: &[&str] = &[
    "ppf", "xdelta", "xdelta3", "vcdiff", "yaml", "yml", "PPF", "XDELTA",
];

/// What the finder lists for the disc: images, and the patches that go onto
/// one ([`launcher::PATCH_EXTENSIONS`]).
const DISC_AND_PATCH_FILES: &[&str] = &[
    "bin", "cue", "img", "iso", "mdf", "chd", "pbp", "ecm", "ppf", "xdelta", "xdelta3", "vcdiff",
    "yaml", "yml",
];

/// What the finder on the Recent page was opened to pick: the list a
/// controller works where the desktop's file dialog wants a mouse or a
/// keyboard. Cross on *Choose disc* opens it for the disc; with a
/// controller in hand, the memory card and expansion pack choosers that
/// would open the file dialog open it too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum FinderTarget {
    #[default]
    Disc,
    Card,
    Expansion,
}

/// What the open file dialog was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// One of the kinds the launcher's own finder lists too.
    Finder(FinderTarget),
    /// The *UI layout file* row.
    UiLayout,
}

/// The status line while the desktop's file dialog is open.
const ASKING: &str = "Choose the file in the window that opened.";

/// What Esc does while the file dialog for `what` is open.
fn asking_hint(what: Asked) -> &'static str {
    match what {
        Asked::Finder(_) => "No such window? Esc looks for the file here instead.",
        Asked::UiLayout => "No such window? Esc goes back.",
    }
}

impl FinderTarget {
    /// The heading over the folder listing.
    fn heading(self) -> &'static str {
        match self {
            Self::Disc => "Find your disc",
            Self::Card => "Find a memory card",
            Self::Expansion => "Find an expansion pack",
        }
    }

    /// The file extensions the listing shows.
    fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Disc => DISC_AND_PATCH_FILES,
            Self::Card => &launcher::CARD_EXTENSIONS,
            Self::Expansion => &["lxpack", "toml"],
        }
    }

    /// A file row's value column and its help line.
    fn file_row(self) -> (&'static str, &'static str) {
        match self {
            Self::Disc => (
                "Disc image",
                "Check this file and use it when it is the game's disc. A .cue and its .bin \
                 are the same disc; either works.",
            ),
            Self::Card => (
                "Memory card",
                "Mount this emulator memory card as the save screen's card 2.",
            ),
            Self::Expansion => (
                "Expansion",
                "Load this expansion pack: an .lxpack file, or the pack.toml in a pack folder.",
            ),
        }
    }

    /// What a folder row's help adds after "Open the folder NAME.".
    fn folder_hint(self) -> &'static str {
        match self {
            Self::Disc => "The disc image is a .bin or .cue file",
            Self::Card => "An emulator's memory cards are .mcr, .mcd, .srm, .gme or .mcs files",
            Self::Expansion => "A pack is an .lxpack file, or a folder with a pack.toml",
        }
    }

    /// What the line under an empty folder says.
    fn empty_line(self) -> &'static str {
        match self {
            Self::Disc => "No folders or disc images here.",
            Self::Card => "No folders or memory cards here.",
            Self::Expansion => "No folders or expansion packs here.",
        }
    }
}

/// The help box's last line while a controller was used last: what the
/// buttons labelled `cross` and `circle` do on this screen (the D-pad moves,
/// as the keyboard's arrows do; Start's Play is in the Play button's help).
fn pad_key_hint(cross: &str, circle: &str) -> String {
    format!("{cross} OK, {circle} back")
}

/// Run the launcher. Returns the argument list to run in-process (only
/// under [`DIRECT_ENV`] with a good remembered disc), or `None` when the
/// launcher already finished - the user quit, or the game ran in a child
/// process.
///
/// `opened` is a file the player opened the game with (`--open`, from the
/// `Legend of Legaia` program's "Open with" or a drop on its icon): the
/// window takes it as if it were dropped on it, once it is open.
pub(crate) fn run(opened: Option<PathBuf>) -> Result<Option<Vec<OsString>>> {
    run_after(opened, None)
}

/// [`run`], with what the game that ran before in this process left to say:
/// how it failed, when it did. Only a platform host comes back here.
pub(crate) fn run_after(
    opened: Option<PathBuf>,
    failure: Option<String>,
) -> Result<Option<Vec<OsString>>> {
    console::detach_if_double_clicked();
    // Portable, in a folder nothing can be written to: neither running
    // without saves nor quietly using the per-user folder is what the
    // player asked for, so say it and stop.
    if let Some(why) = legaia_app_theme::portable::trouble() {
        eprintln!("{why}");
        if std::env::var_os(SCREENSHOT_ENV).is_none() {
            crate::desktop::error_box(TITLE, &why);
        }
        crate::window::exit_process(legaia_app_theme::game_exit::ALREADY_REPORTED_EXIT);
    }
    // What an earlier update set aside, no longer in use.
    if let Ok(exe) = std::env::current_exe()
        && crate::platform::get().is_none()
    {
        legaia_updater::cleanup(&exe);
    }
    // Resolved now: the launcher moves into the data directory below.
    let opened = opened.map(|p| std::path::absolute(&p).unwrap_or(p));
    let mut settings_file = launcher::settings_path();
    let loaded = match settings_file.as_deref() {
        Some(f) => {
            let opened = launcher::open_settings(f);
            if !opened.keep_file {
                // Neither readable nor movable: run on the defaults and
                // leave the file as it is rather than write over it.
                settings_file = None;
            }
            opened.settings
        }
        None => Ok(LauncherSettings::default()),
    };
    let settings = loaded.as_ref().cloned().unwrap_or_default();
    legaia_engine_render::profile::startup("launcher: settings read");
    let decision = launcher::decide(loaded, launcher::validate_disc);
    legaia_engine_render::profile::startup("launcher: disc checked");
    enter_data_dir();
    if let LaunchDecision::Play(info) = &decision
        && opened.is_none()
        && std::env::var_os(DIRECT_ENV).is_some_and(|v| !v.is_empty() && v != "0")
    {
        log::info!("launcher: booting {} directly", info.bin.display());
        let mut args = vec![OsString::from("legaia-engine")];
        args.extend(launcher::play_args_with(info, &settings));
        return Ok(Some(args));
    }
    let (disc, problem) = match decision {
        LaunchDecision::Play(info) => (Some(info), None),
        LaunchDecision::Prompt(p) => {
            log::info!("launcher: {p}");
            (None, Some(p))
        }
    };
    let mut app = LauncherApp::new(disc, problem, settings, settings_file);
    legaia_engine_render::profile::startup("launcher: state built");
    app.opened = opened;
    if crate::platform::get().is_some() {
        app.adopt_last_run(failure);
        let mut lease = crate::platform::LoopLease::take()?;
        crate::platform::run_app(&mut lease, &mut app)?;
        if let Some(why) = app.win.open_error.take() {
            anyhow::bail!(
                "{}",
                legaia_app_theme::game_exit::window_failure_message(&why)
            );
        }
        return Ok(app.mobile.launch.take());
    }
    app.adopt_last_crash();
    app.offer_kept_game();
    app.open_start_page();
    let event_loop = match picker_event_loop() {
        Ok(l) => l,
        Err(e) => no_window(&format!("{e:#}")),
    };
    event_loop
        .run_app(&mut app)
        .context("launcher event loop")?;
    app.drop_patching();
    app.stop_checking();
    if let Some(why) = app.win.open_error.take() {
        no_window(&why);
    }
    Ok(None)
}

/// The launcher's window could not open, so it has no screen to say that on,
/// and started by a double-click it has no terminal either: without this the
/// program just ends and nothing has happened. Tell the player in a message
/// box and end as a failure.
fn no_window(why: &str) -> ! {
    let text = legaia_app_theme::game_exit::window_failure_message(why);
    eprintln!("{text}");
    if std::env::var_os(SCREENSHOT_ENV).is_none() {
        crate::desktop::error_box(TITLE, &text);
    }
    crate::window::exit_process(legaia_app_theme::game_exit::ALREADY_REPORTED_EXIT);
}

/// `legaia-engine launch --disc <disc>`: the `play-window` argument list a
/// *Play* in this launcher would use on `disc`, every switch and the pack in
/// `launcher.toml` included. Legaia Explorer's *Play* goes through here, so a
/// game started from either program is the same game. A settings file that
/// does not parse plays on the defaults, the way the launcher window treats it.
///
/// The disc becomes the launcher's disc and the newest of its recent ones
/// ([`LauncherSettings::remember_disc`]), as a *Play* in the launcher makes
/// it: the disc played before stays one Shift+Enter away there.
pub(crate) fn launch_args(disc: &Path) -> Result<Vec<OsString>> {
    if let Some(why) = legaia_app_theme::portable::trouble() {
        anyhow::bail!("{why}");
    }
    let settings_file = launcher::settings_path();
    let loaded = settings_file.as_deref().and_then(|f| {
        LauncherSettings::load(f)
            .inspect_err(|e| log::warn!("launch: {} ignored: {e:#}", f.display()))
            .ok()
    });
    let info = launcher::validate_disc(disc).map_err(|p| anyhow::anyhow!("{p}"))?;
    // A settings file that does not parse is left alone (the launcher window
    // re-prompts on it); only a readable or absent one is updated.
    let settings = match (settings_file.as_deref(), loaded) {
        (Some(f), Some(mut s)) => {
            s.remember_disc(&info.path);
            if let Err(e) = s.save(f) {
                log::warn!(
                    "launch: could not remember the disc in {} ({e:#})",
                    f.display()
                );
            }
            s
        }
        (_, s) => s.unwrap_or_default(),
    };
    let mut args = vec![OsString::from("legaia-engine")];
    args.extend(launcher::play_args_with(&info, &settings));
    Ok(args)
}

/// Make the per-user data directory the working directory.
fn enter_data_dir() {
    let Some(dir) = launcher::data_dir() else {
        return;
    };
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::env::set_current_dir(&dir)) {
        log::warn!(
            "launcher: cannot use {} as the data directory ({e}); staying in the current one",
            dir.display()
        );
    } else {
        log::info!("launcher: data directory {}", dir.display());
    }
}

/// The console window a double-click on `legaia-engine.exe` brings with it.
///
/// The engine is a console program (its CLI subcommands need the ordinary
/// terminal contract), so Explorer gives a double-clicked copy a console
/// window of its own. When this process is that console's only user - no
/// shell shares it - the launcher frees it, and starts the game child with
/// `CREATE_NO_WINDOW` so it does not get a fresh one. Started from a
/// terminal, the console is shared and stays, so the log still prints. The
/// release archive's `Legend of Legaia.exe` (`legaia-launch`) avoids even the
/// brief flash this leaves; docs/tooling/releases.md has the reasoning.
mod console {
    #[cfg(windows)]
    static DETACHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    #[cfg(windows)]
    pub(super) fn detach_if_double_clicked() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
            fn FreeConsole() -> i32;
        }
        if std::env::var_os("LEGAIA_KEEP_CONSOLE").is_some() {
            return;
        }
        let mut pids = [0u32; 2];
        // SAFETY: the buffer holds `pids.len()` entries; the call writes at
        // most that many and returns the total attached-process count.
        let attached = unsafe { GetConsoleProcessList(pids.as_mut_ptr(), pids.len() as u32) };
        // SAFETY: plain Win32 call with no arguments.
        if attached == 1 && unsafe { FreeConsole() } != 0 {
            DETACHED.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    #[cfg(windows)]
    pub(super) fn no_window_if_detached(cmd: &mut std::process::Command) {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if DETACHED.load(std::sync::atomic::Ordering::Relaxed) {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
    }

    #[cfg(not(windows))]
    pub(super) fn detach_if_double_clicked() {}

    #[cfg(not(windows))]
    pub(super) fn no_window_if_detached(_cmd: &mut std::process::Command) {}
}

/// Build the launcher's event loop.
///
/// On a Wayland session that also offers XWayland the launcher opens as an
/// X11 client, because winit 0.30 has no drag-and-drop on Wayland
/// ([`legaia_app_theme::drop_backend`]); Legaia Explorer makes the same
/// choice. The game itself runs in a fresh process on the default backend.
/// `LEGAIA_LAUNCHER_WAYLAND=1` keeps the launcher native (no drop; the file
/// dialog and the typed path still work).
fn picker_event_loop() -> Result<EventLoop<()>> {
    crate::platform::note_window_opened();
    let mut builder = EventLoop::builder();
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    if legaia_app_theme::drop_backend::prefer_x11_for_drop_from_env(
        legaia_app_theme::drop_backend::LAUNCHER_KEEP_WAYLAND,
    ) {
        use winit::platform::x11::EventLoopBuilderExtX11;
        log::info!(
            "launcher: Wayland session - opening the launcher through XWayland so drops work"
        );
        builder.with_x11();
    }
    legaia_app_theme::startup_guard::guarded(|| builder.build()).context("create event loop")
}

// --- Palette -----------------------------------------------------------
//
// The shared dark palette (`legaia_app_theme`), which Explorer's dark theme
// draws in too.

use legaia_app_theme::Role;

const INK: Role = Role::Ink;
const DIM: Role = Role::InkDim;
const FAINT: Role = Role::InkFaint;
const ACCENT: Role = Role::Accent;
const GOOD: Role = Role::Good;
const WARN: Role = Role::Warn;
const ON_ACCENT: Role = Role::OnAccent;
const BODY: Role = Role::Ground;
const BAND: Role = Role::Band;
const CARD: Role = Role::Card;
const FOCUS: Role = Role::Hover;
/// The band under the focused option row: a shade every value ink holds AA
/// on, where the button's focus fill left a default value under 4.5:1.
const ROW_FOCUS: Role = Role::FocusFill;
const BUTTON: Role = Role::Raised;
const PRIMARY_FOCUS: Role = Role::AccentFillFocus;
/// The ring round the button with keyboard or controller focus: the gold
/// Explorer rings its focused control in, a hue no fill uses, so it never
/// reads as the *Update* button's resting ring beside it.
const FOCUS_RING: Role = Role::Focus;
const RULE: Role = Role::Rule;
const KEY: Role = legaia_app_theme::chrome::KEY;

/// Virtual stage the screen is laid out on; scaled up by an integer factor
/// (2x in the 960x720 window, 4x on a 2x HiDPI display) and centred.
const STAGE_W: i32 = 480;
/// The launcher's last frame once Play is pressed on a mobile screen.
const STARTING: &str = "Starting the game...";
const STAGE_H: i32 = 360;
/// How many stage rows the header band may give up so a window a little
/// short of a whole step keeps it ([`header_squeeze`]). A 960x720 window
/// on a 768-pixel-tall screen comes back about 700 tall once the window
/// manager's title bar and panel are paid for; without the give it fell to
/// 1x, a quarter of the window.
const HEADER_GIVE: i32 = 11;
/// The header band's height on an unsqueezed stage.
const HEADER_H: i32 = 44;
const PAD: i32 = 14;
/// The two columns.
const LEFT_X: i32 = PAD;
const LEFT_W: i32 = 170;
const RIGHT_X: i32 = LEFT_X + LEFT_W + 10;
const RIGHT_W: i32 = STAGE_W - PAD - RIGHT_X;
/// The most stage columns a wide window adds beside the base stage: up to a
/// 16:9 stage (`640 x 360`). The left column takes [`left_extra`] of them,
/// so the help text wraps less, and the option panel the rest, at most
/// [`RIGHT_EXTRA_MAX`].
const MAX_EXTRA_W: i32 = 160;
/// The steps a window under two whole steps tries, largest first, as
/// `(numerator, denominator)`: a 640x480 window takes `4/3` rather than
/// drawing the launcher at 1x in its middle. The font's pixels come out a
/// mix of one and two surface pixels wide at these, which stays legible
/// where 1x is small.
const FRACTIONAL_STEPS: [(i32, i32); 3] = [(3, 2), (4, 3), (5, 4)];

/// The most of `extra_w` the option panel takes. Its values are
/// right-aligned and its labels left, so every column it gains is air
/// between a label and its value: at a third of a 16:9 stage's extra the
/// two sat a panel's width apart on a wide window. The rest goes to the
/// left column, where the help text wraps less.
const RIGHT_EXTRA_MAX: i32 = 48;

/// The columns of `extra_w` ([`Stage::extra_w`]) the left column takes: a
/// third of them, and all but [`RIGHT_EXTRA_MAX`] on a wide window.
const fn left_extra(extra_w: i32) -> i32 {
    let rest = extra_w - RIGHT_EXTRA_MAX;
    if rest > extra_w / 3 {
        rest
    } else {
        extra_w / 3
    }
}
const COLUMNS_Y: i32 = 108;
const BUTTON_H: i32 = 17;
const BUTTON_PITCH: i32 = 20;
const ROW_PITCH: i32 = 13;
/// The option list's inset from the panel's top and bottom edges.
const LIST_INSET: i32 = 5;
/// How many option-list lines (rows and group headings) the panel shows on
/// the base stage; a taller window shows more ([`option_lines_shown`]).
const VISIBLE_LINES: usize = option_lines_shown(0);
/// The option list's length in lines: its rows, its group headings and the
/// closing *All options back to default* row.
/// The PAL speed row is not counted: listed on a PAL disc alone, it is the
/// one line a whole-list window scrolls for there.
const OPTION_LINES: usize = {
    let mut n = OPTION_ROWS.len();
    let mut i = 0;
    while i < OPTION_ROWS.len() {
        if OPTION_ROWS[i].0.is_some() {
            n += 1;
        }
        i += 1;
    }
    n
};
/// The most stage rows a tall window adds under the base stage: enough to
/// show the whole option list, past which the extra would only be empty
/// panel.
const MAX_EXTRA_H: i32 = (OPTION_LINES - VISIBLE_LINES) as i32 * ROW_PITCH;

/// How many list lines the right panel shows on a stage `extra` rows taller
/// than the base one.
const fn visible_lines(extra: i32) -> usize {
    ((STAGE_H + extra - PAD - COLUMNS_Y - 2 * LIST_INSET) / ROW_PITCH) as usize
}

/// [`visible_lines`] of the option list, whose first line is the search and
/// filter row ([`Item::OptFilter`]), which does not scroll.
const fn option_lines_shown(extra: i32) -> usize {
    visible_lines(extra) - 1
}

/// One line of the option list: a group heading or a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Heading(&'static str),
    Row(OptionRow),
    /// The list's last line: every option back on its default
    /// ([`Item::OptReset`]).
    ResetAll,
}

/// The option list's lines in screen order, `rows` of them listed: each
/// group's heading over its first listed row. `whole`: the list is not a
/// search's result, so it ends on the row that resets everything.
fn option_lines(rows: &[OptionRow], whole: bool) -> Vec<Line> {
    let mut v = Vec::with_capacity(rows.len() + 10);
    let mut group = "";
    for &row in rows {
        let g = launcher::group_of(row);
        if g != group {
            group = g;
            v.push(Line::Heading(g));
        }
        v.push(Line::Row(row));
    }
    if whole {
        v.push(Line::ResetAll);
    }
    v
}

/// The first visible line that keeps line `idx` in view from `scroll`,
/// together with its group heading when `idx` opens a group, and one line
/// of what comes next on the side the list is moving: a row walked to at
/// the panel's edge shows the row beyond it, so the list visibly goes on
/// (it stopped flush on the focused row, which read as the end).
fn scroll_to_reveal(lines: &[Line], scroll: usize, idx: usize, shown: usize) -> usize {
    let top = if idx > 0 && matches!(lines[idx - 1], Line::Heading(_)) {
        idx - 1
    } else {
        idx
    };
    let max = lines.len().saturating_sub(shown);
    let s = if top <= scroll && scroll > 0 {
        top.saturating_sub(1)
    } else if idx + 1 >= scroll + shown {
        (idx + 2).saturating_sub(shown)
    } else {
        scroll
    };
    s.min(max)
}

/// How long after the last letter of a search Space still types a space
/// rather than pressing the focused row ([`LauncherApp::find_typed`]).
const FIND_IDLE: Duration = Duration::from_secs(2);

/// The rows of help text the section index leaves free above it, in stage
/// pixels: four lines, what an option's help and its note take in a wide box.
const INDEX_TEXT_ROOM: i32 = 6 + 4 * 12 + 3;

/// The least width a column of the section index takes: its longest name
/// and the changed count.
const INDEX_COLUMN_W: i32 = 130;

/// What the *UI layout* row's previews take above the index as well.
const UI_PREVIEW_ROOM: i32 = 60;

/// The help box's section index as laid out ([`LauncherApp::section_index`]).
struct SectionIndex {
    /// The stage row its heading band starts on.
    top: i32,
    /// Each section's click rectangle, in list order.
    rows: Vec<(Rect, &'static str)>,
    /// The key hint under the rows, wrapped.
    hints: Vec<String>,
}

/// The help box while a disc path is typed or pasted into the window.
const TYPED_PATH_HELP: &str = "Enter checks the typed path and uses the disc there. \
     Backspace edits it, Esc clears it, Ctrl+V pastes.";

/// The disc card's headline while a path is typed with no disc in use.
const TYPED_PATH_HEAD: &str = "Type the path of your disc image";

/// The disc card's line with no disc chosen. The card holds two lines of it;
/// that no game data ships is on the *Choose disc* help.
const FIRST_RUN_CARD: &str =
    "Use your own .bin or .cue dump: click Choose disc, drop the file here, or paste its path.";

/// The *Choose disc* help on the first run. The disc card above says how to
/// choose.
const FIRST_RUN_HELP: &str = "Pick your disc image (.bin or .cue), translated or modded too. No game data is included. Ctrl+O.";

/// The line under *Disc ready* for a build the engine runs through a
/// relocation map: the help box's short form of
/// [`legaia_prot::DiscVersion::support_note`].
const MAPPED_DISC_NOTE: &str =
    "Plays in the disc's own language. The port's own menus are in English.";

/// The colour legend the first run's *Choose disc* help ends on, in the ink
/// it names: the option list marks a value the original game does not have
/// green, and nothing else on the screen says so.
const FIRST_RUN_LEGEND: &str = "Green option values: not in the original game.";

/// A focusable control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Play,
    /// The *Title screen* button beside *Play*, while *Play* would continue
    /// a game instead: the way to a new one. It does not exist otherwise.
    Title,
    Online,
    ChooseDisc,
    /// The button that shows the options in the right column.
    Options,
    Expansion,
    Panel,
    DataFolder,
    Quit,
    Opt(OptionRow),
    /// A row of the Controls page: the rebind session's row with this index.
    Bind(u8),
    /// The Controls page's last row: every key back on its default.
    BindReset,
    /// The option list's last row: every option back on its default.
    OptReset,
    /// The line over the option list: the text being looked for, and
    /// whether every setting is listed or the changed ones alone.
    OptFilter,
    /// The Controls page's way to the device page ([`mobile`]).
    Device,
    /// The button that opens the Recent page.
    Recent,
    /// A row of the Recent page: an index into [`LauncherApp::recent`].
    RecentRow(usize),
    /// The *Update* button beside *Play online*, while a newer release is
    /// on offer ([`legaia_updater`]): Down from *Play online* reaches it. It
    /// does not exist otherwise.
    Update,
}

/// Under a row *No enhancements* holds, when a player tries to change it.
const HELD_ROW_FIX: &str =
    "To change it, set Look and feel to Enhanced, or No enhancements to Off.";

/// The playable packs, read on a thread of their own: a pack is checked file
/// by file, which would hold the first picture up by a quarter of a second.
/// Whoever reads the list first waits for it.
type PackList = Arc<LazyLock<Vec<ExpansionInfo>>>;

fn find_packs() -> PackList {
    let packs: PackList = Arc::new(LazyLock::new(|| {
        launcher::discover_packs(&launcher::pack_dirs())
            .into_iter()
            .flatten()
            .filter(ExpansionInfo::playable)
            .collect()
    }));
    let ahead = packs.clone();
    std::thread::spawn(move || {
        LazyLock::force(&ahead);
    });
    packs
}

/// *Title screen*'s help while there is an interrupted game.
const TITLE_HELP: &str = "Start at the title screen, for a new game or a save on your card. The \
                          interrupted game is kept: it moves to the Continue page.";
/// *Title screen*'s help while *Play* continues the game the player quit.
const TITLE_HELP_LEFT_OFF: &str = "Start at the title screen, for a new game or a save on your \
                                   card. The game you quit stays on the Continue page.";
/// Delete on *Play* put the game the player quit away.
const PUT_AWAY: &str = "Play starts at the title screen again. The game is on the Continue \
                        page.";
/// The next game to be put away takes the place of the oldest.
fn kept_full() -> String {
    format!(
        "The Continue page holds {} kept games. The next one replaces the oldest: delete those \
         you do not need.",
        launcher::KEPT_MAX
    )
}
/// The game to resume was taken away meanwhile (a second launcher).
const KEPT_GONE: &str = "That kept game is not there any more, so nothing was started.";
/// The quit game's help on the Recent page.
const LEFT_OFF_HELP: &str = "The game as it was when you last quit. Enter continues it. Delete, \
                             twice, deletes it.";
/// A set-aside game's help on the Recent page.
const SET_ASIDE_HELP: &str = "A game you left, or that stopped, before you started another. Enter \
                              continues it where it was. Delete, twice, deletes it.";

const BUTTONS: [Item; 9] = [
    Item::Play,
    Item::Online,
    Item::ChooseDisc,
    Item::Options,
    Item::Expansion,
    Item::Panel,
    Item::Recent,
    Item::DataFolder,
    Item::Quit,
];

/// What the right column shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Panel {
    Options,
    Controls,
    Recent,
    /// The Mods page: the installed packs (on in load order, then off), the
    /// patched disc copies, and the ways to add or remove either.
    Mods,
    /// The device page of a phone or handheld ([`mobile`]).
    Device,
    /// A first start with no disc: how to get and choose one
    /// ([`start_page`]).
    Start,
}

/// What a row of the Recent page acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum RecentKind {
    /// A remembered disc image: Enter uses it.
    Disc(PathBuf),
    /// A remembered memory card: Enter mounts it (or takes it out).
    Card(PathBuf),
    /// Open the file dialog for a new memory card.
    NewCard,
    /// A save on a card: Enter starts the game on it.
    Save(launcher::SaveRow),
    /// The game's quick-save slot: Enter starts the game on it.
    QuickSave(PathBuf),
    /// An interrupted game another one was started over
    /// ([`launcher::set_aside_interrupted`]): Enter continues it.
    SetAside(PathBuf),
    /// A line that does nothing (the empty note under a heading).
    Note,
    /// The Recent page's way into the disc finder.
    FindDisc,
    /// Read the whole disc in use for damage ([`checking`]).
    CheckDisc,
    /// The start page: a page of the project's site.
    OpenUrl(&'static str),
    /// The start page: the options.
    ShowOptions,
    /// The disc finder: a folder to open (or the one above).
    Folder(PathBuf),
    /// The finder: a file to try as what it was opened for
    /// ([`FinderTarget`]): a `.bin` / `.cue` as the disc, a memory card, an
    /// expansion pack.
    FinderFile(PathBuf),
    /// The Mods page: an installed pack. Enter turns it on or off,
    /// Shift+Up / Shift+Down moves an enabled one in the order, Delete
    /// removes an installed one (asked twice).
    Pack(PathBuf),
    /// The Mods page: open the file dialog for another pack.
    AddPack,
    /// The Mods page: open the packs folder in the file manager.
    OpenPacksFolder,
    /// The Mods page: a patched disc copy. Enter plays it, Delete removes
    /// it (asked twice).
    PatchedDisc(launcher::PatchedCopy),
    /// The Mods page: back to the player's own unpatched disc.
    OwnDisc(PathBuf),
    /// The Mods page: a language pack that came with the game. Enter plays
    /// the game in it.
    Language(launcher::LanguageOffer),
    /// The Mods page: remove every patched copy not in use (asked twice).
    RemoveUnusedPatched,
    /// The Mods page: Legaia Explorer's Randomize view on the player's own
    /// disc.
    Randomize,
    /// The device page's actions ([`mobile`]).
    ShareReport,
    CopyReport,
    DownloadPage,
}

/// One row of the Recent page.
#[derive(Clone)]
struct RecentEntry {
    label: String,
    value: String,
    value_ink: Role,
    help: String,
    kind: RecentKind,
}

impl RecentEntry {
    /// A line with no action.
    fn note(text: &str) -> Self {
        Self {
            label: text.to_string(),
            value: String::new(),
            value_ink: DIM,
            help: String::new(),
            kind: RecentKind::Note,
        }
    }
}

/// One line of the Recent page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecentLine {
    Heading(&'static str),
    Row(usize),
}

/// A line of the help box with its ink.
type Message = (String, Role);

/// A game the launcher started.
struct Running {
    child: std::process::Child,
    log: Option<PathBuf>,
    pumps: Vec<std::thread::JoinHandle<()>>,
    /// The game printed [`launcher::WINDOW_UP_LINE`]: its window shows a
    /// frame, so the launcher's *Starting the game...* frame can go.
    window_up: Arc<std::sync::atomic::AtomicBool>,
    /// When the game was started, for [`STARTING_HOLD`].
    started: Instant,
}

/// The longest the launcher's *Starting the game...* frame stays up when the
/// game never says its window is up (an older engine beside a newer
/// launcher, a window that fails to open): past it the launcher hides as it
/// always did.
const STARTING_HOLD: Duration = Duration::from_secs(20);

struct LauncherApp {
    win: EngineWindow,
    /// The open file dialog's answer to come, and what it was asked for.
    asking: Option<(Receiver<Answer>, Asked)>,
    /// The patched copy being made ([`patching`]).
    patching: Option<patching::PatchJob>,
    /// When the last patch run ended: an `Esc` meant to stop it that comes
    /// a moment late does not quit the launcher.
    patch_ended: Option<Instant>,
    /// The disc being read for damage, and what the last read found
    /// ([`checking`]).
    checking: Option<checking::CheckJob>,
    checked: Option<checking::Checked>,
    /// When a missing disc was last looked for.
    moved_looked: Instant,
    font: legaia_font::Font,
    /// Whether [`Self::font`] is the disc's own (vs the built-in one).
    disc_font: bool,
    /// Rows a line is lifted for the font ([`launcher::capital_drop`]).
    row_lift: i32,
    atlas: Option<UploadedFontAtlas>,
    /// Atlas rows from a glyph to its shadowless copy (`0` when the whole
    /// atlas is shadowless).
    plain_dy: u32,
    solid: (u32, u32, u32, u32),
    disc: Option<DiscInfo>,
    problem: Option<DiscProblem>,
    /// The disc *Choose disc*'s second action (right-click, Shift+Enter)
    /// switches to: the next remembered disc that still validates
    /// ([`launcher::next_recent_disc`]).
    recent_offer: Option<DiscInfo>,
    /// A disc image found in the usual folders on a first run
    /// ([`launcher::find_disc`]), offered until a disc is chosen.
    found_disc: Option<DiscInfo>,
    /// The Recent page's rows and lines ([`Self::build_recent`]), rebuilt
    /// each time the page opens or a row changes something.
    recent: Vec<RecentEntry>,
    recent_lines: Vec<RecentLine>,
    /// The Recent page's first visible line.
    recent_scroll: usize,
    /// The folder the disc finder shows on the Recent page, while it is
    /// open ([`Self::open_finder`]): the list a controller works, where the
    /// desktop's file dialog wants a mouse or a keyboard.
    finder: Option<PathBuf>,
    /// What [`Self::finder`] was opened to pick.
    finder_for: FinderTarget,
    /// The page the finder was opened from, where `Esc` / Circle returns.
    finder_from: Panel,
    /// The controller pressed last, by the labels on its buttons; `None`
    /// once a key or the mouse was used. The key reminder and the "press
    /// to play" lines name its buttons while it is set.
    pad_last: Option<legaia_engine_system::gamepad::GlyphSet>,
    /// A dropped session save (`.lgsf`) the next *Play* continues
    /// (`--resume-save`), once; Delete on *Play* forgets it.
    pending_session: Option<PathBuf>,
    /// The set-aside game a first Delete asked about; the second deletes it.
    delete_armed: Option<PathBuf>,
    /// The enabled pack set's check ([`launcher::check_pack_set`]): its load
    /// order, and why it cannot play when it cannot. `None` with fewer than
    /// two packs on.
    set_report: Option<legaia_expansion_format::stack::StackReport>,
    /// A removal on the Mods page waiting for its second Delete: the path
    /// it would remove.
    pending_remove: Option<PathBuf>,
    /// The remembered expansion pack, checked ([`launcher::inspect_expansion`]),
    /// or why it could not be read.
    expansion: Option<Result<ExpansionInfo, String>>,
    /// The playable packs found in the installed and bundled packs folders
    /// ([`launcher::discover_packs`]), for the Mods page, which lists them
    /// under the packs already on.
    packs: PackList,
    /// Writes what the option rows change ([`step_writer`]).
    writer: step_writer::StepWriter,
    /// The remembered memory card, checked ([`launcher::inspect_card`]), or
    /// why it cannot be mounted.
    card: Option<Result<launcher::CardInfo, String>>,
    settings: LauncherSettings,
    settings_file: Option<PathBuf>,
    options: OptionsState,
    /// The palette the screen draws in ([`Self::resolve_theme`]).
    dark: bool,
    focus: Item,
    /// Where Tab left each column ([`Self::switch_column`]): the button,
    /// and the option or key row, focused when the other column was
    /// entered, so Tab back returns to the same place.
    left_at: (Item, Option<Item>),
    panel: Panel,
    /// The option list's first visible line (see [`option_lines`]).
    opt_scroll: usize,
    /// A message that outranks the focused row's help (an error, a result).
    status: Option<Vec<Message>>,
    /// The typed path was tried and failed: the next character or paste
    /// starts over rather than adding to it.
    typed_tried: bool,
    /// The help-box text a file dragged over the window replaced
    /// ([`drop_hint`]), put back if the drag leaves without a drop.
    hover_saved: Option<Option<Vec<Message>>>,
    /// The last failed game's report, for Ctrl+C.
    failure_report: Option<String>,
    /// The file it is about, for Ctrl+L: what a crash left, else the log.
    failure_file: Option<PathBuf>,
    /// The process compiling the game's graphics ahead of *Play*, while it
    /// runs ([`prepare`]), and how far it was when last asked, in percent.
    preparing: Option<(prepare::Preparing, u8)>,
    clipboard: crate::desktop::Clipboard,
    /// Path typed into the window (fallback when no file dialog is available).
    typed: String,
    /// A file the game was opened with (`--open`), taken as a drop once the
    /// window is open ([`Self::open_path`]).
    opened: Option<PathBuf>,
    modifiers: ModifiersState,
    /// Last cursor position, in surface pixels.
    cursor: Option<(f64, f64)>,
    /// The letters typed to find a setting ([`Self::find_typed`]), and when
    /// the last one was: after [`FIND_IDLE`] the next letter starts over.
    find: String,
    find_at: Instant,
    /// The next letter starts a new search: a key or a click used the list
    /// since the last one.
    find_done: bool,
    /// The player was told that the game cannot be saved
    /// ([`saves_problem`]): the next Play starts it.
    unsaved_ok: bool,
    /// The rows that were off their default when the list was set to show
    /// the changed settings alone; `None` lists every setting. A row put
    /// back stays listed until then, so it does not vanish under the hand.
    changed_only: Option<Vec<OptionRow>>,
    /// The section of the help box's index under the cursor
    /// ([`Self::section_index`]).
    hover_section: Option<&'static str>,
    /// The `<` beside the focused option's value, as last laid out: a click
    /// on it steps the value back.
    back_arrow: std::cell::Cell<Option<Rect>>,
    /// Whether a mounted memory card holds a save: the *Recent* button then
    /// reads *Continue* ([`Self::refresh_saves`]).
    has_saves: bool,
    game: Option<Running>,
    /// When the window last opened (input settles for a moment after).
    opened_at: Instant,
    screenshot: Option<PathBuf>,
    /// The connected controllers, opened with the window (none in a
    /// scripted capture): the D-pad moves the focus, Cross activates, as in
    /// the game's own menus ([`Self::pad_input`]).
    pad: Option<crate::window::GamepadHost>,
    /// The controllers connected now and what each holds, for the Controls
    /// page's last row and the page it opens ([`controllers`]).
    controllers: Vec<legaia_engine_controllers::watch::ControllerStatus>,
    /// A held controller direction's auto-repeat.
    nav_repeat: NavRepeat,
    /// A button held on the controllers page ([`controllers::Hold`]).
    pad_hold: controllers::Hold,
    /// The Controls page's table and the key it may be waiting for. Read from
    /// [`launcher::INPUT_FILE`] when the page opens; every bound key is
    /// written straight back, the same file the game's Key Config writes.
    rebind: KeyRebindSession,
    /// *All keys and buttons back to default* was pressed once: the next
    /// press resets, as on the game's `F12` Keys page. Leaving the row
    /// disarms it.
    reset_armed: bool,
    /// A newer release on GitHub and its install ([`legaia_updater`]): the
    /// header's *Update* button.
    updater: legaia_updater::Checker,
    /// Whether the updater was busy at the last idle ([`Self::poll_update`]).
    update_busy: bool,
    /// The on-screen controls and the platform's input ([`mobile`]).
    touch: crate::touch_host::TouchHost,
    mobile: mobile::MobileState,
    /// A frame reached the window since it opened (logged once).
    drawn: bool,
    /// The next frame on the screen starts the graphics preparation: the
    /// first, and the first after a stay in the background.
    prepare_due: bool,
    /// Play was pressed: the window's last frame says the game is starting,
    /// and stays up until the game draws its own (a mobile screen keeps the
    /// launcher's surface for the game; a desktop launcher hides its window
    /// once the game says its window is up, [`Running::window_up`]).
    starting: bool,
}

impl LauncherApp {
    fn new(
        disc: Option<DiscInfo>,
        problem: Option<DiscProblem>,
        settings: LauncherSettings,
        settings_file: Option<PathBuf>,
    ) -> Self {
        let options = OptionsState::load_or_default(Path::new(launcher::OPTIONS_FILE));
        let panel_env = std::env::var(PANEL_ENV).ok();
        let panel = match panel_env.as_deref() {
            Some("controls") => Panel::Controls,
            Some("recent") => Panel::Recent,
            Some("mods") => Panel::Mods,
            Some("controllers") => Panel::Device,
            _ => Panel::Options,
        };
        let focus = if disc.is_some() {
            Item::Play
        } else {
            Item::ChooseDisc
        };
        let mut app = Self {
            win: EngineWindow::new(),
            font: legaia_font::Font::placeholder(),
            disc_font: false,
            row_lift: 0,
            atlas: None,
            plain_dy: 0,
            solid: (0, 0, 1, 1),
            disc: None,
            problem,
            recent_offer: None,
            found_disc: None,
            recent: Vec::new(),
            recent_lines: Vec::new(),
            recent_scroll: 0,
            finder: None,
            finder_for: FinderTarget::Disc,
            finder_from: Panel::Options,
            pad_last: None,
            pending_session: None,
            delete_armed: None,
            set_report: None,
            pending_remove: None,
            expansion: settings
                .expansion
                .as_deref()
                .map(launcher::inspect_expansion),
            packs: find_packs(),
            writer: step_writer::StepWriter::start(),
            card: settings.card.as_deref().map(launcher::inspect_card),
            settings,
            settings_file,
            dark: true,
            options,
            focus,
            left_at: (focus, None),
            panel,
            opt_scroll: 0,
            status: None,
            typed_tried: false,
            hover_saved: None,
            failure_report: None,
            failure_file: None,
            preparing: None,
            clipboard: Default::default(),
            typed: String::new(),
            opened: None,
            modifiers: ModifiersState::empty(),
            cursor: None,
            find: String::new(),
            find_at: Instant::now(),
            find_done: false,
            unsaved_ok: false,
            changed_only: None,
            hover_section: None,
            back_arrow: Default::default(),
            has_saves: false,
            game: None,
            opened_at: Instant::now(),
            rebind: KeyRebindSession::new(Mapping::load_or_default(Path::new(
                launcher::INPUT_FILE,
            ))),
            reset_armed: false,
            screenshot: std::env::var_os(SCREENSHOT_ENV).map(PathBuf::from),
            // A scripted capture does not look (its screenshot must not
            // depend on GitHub) unless it is told which release to look as
            // ([`legaia_updater::AS_VERSION_ENV`]), to picture the button.
            // A platform host (the Android app) updates through its own
            // installer, when it offers one.
            updater: match crate::platform::get() {
                Some(p) => p
                    .update_host()
                    .map_or_else(legaia_updater::Checker::off, |h| {
                        legaia_updater::Checker::start_on(h)
                    }),
                None if std::env::var_os(SCREENSHOT_ENV).is_some()
                    && std::env::var_os(legaia_updater::AS_VERSION_ENV).is_none() =>
                {
                    legaia_updater::Checker::off()
                }
                None => legaia_updater::Checker::start(),
            },
            update_busy: false,
            touch: Default::default(),
            mobile: Default::default(),
            drawn: false,
            prepare_due: true,
            starting: false,
            asking: None,
            patching: None,
            patch_ended: None,
            checking: None,
            checked: None,
            moved_looked: Instant::now(),
            pad: None,
            controllers: controllers::for_capture(panel_env.as_deref()),
            nav_repeat: NavRepeat::default(),
            pad_hold: Default::default(),
        };
        app.set_disc(disc);
        app.refresh_recent_offer();
        app.refresh_saves();
        app.recheck_pack_set();
        // No disc in use - the first run, a remembered disc that is no
        // longer where it was, one that no longer opens (overwritten, cut
        // short, another region's), or a settings file that would not read:
        // a player who already has a good dump need not hunt for it. A disc used before is offered instead when one is remembered;
        // a remembered disc that broke keeps its reason in the help box
        // beside the one found ([`found_instead_status`]).
        let moved = match &app.problem {
            Some(DiscProblem::Missing(p) | DiscProblem::Moved(p)) => Some(p.clone()),
            _ => None,
        };
        // The last disc is gone and another used before is still there: Play
        // takes it, as it takes one found in a folder, rather than waiting
        // greyed out for a second press on *Choose disc*.
        if app.disc.is_none() && moved.is_some() {
            app.found_disc = app.recent_offer.take();
            if app.found_disc.is_some() {
                app.focus = Item::Play;
                app.left_at = (Item::Play, None);
            }
        }
        if app.disc.is_none() && app.recent_offer.is_none() && app.found_disc.is_none() {
            // The moved disc under its own name first; then a disc opened in
            // Legaia Explorer, whatever its file is called; then a dump named
            // for the game in the usual folders.
            let explorer =
                launcher::explorer_settings_path().and_then(|f| std::fs::read_to_string(f).ok());
            let dirs = launcher::disc_search_dirs();
            app.found_disc = moved
                .as_deref()
                .and_then(|m| launcher::find_moved_disc(m, &dirs, launcher::validate_disc))
                .or_else(|| launcher::explorer_disc(explorer.as_deref(), launcher::validate_disc))
                .or_else(|| launcher::find_disc(&dirs, launcher::validate_disc));
            if let Some(found) = &app.found_disc {
                log::info!("launcher: found a disc image at {}", found.path.display());
                // Play takes the found disc and starts: the first run is one
                // press from a fresh install to the game.
                app.focus = Item::Play;
                app.left_at = (Item::Play, None);
            }
        }
        // A disc on offer (found, or used before) is a disc the player has:
        // the screen letters itself in its font already, so the first run
        // looks as every later one does.
        if app.disc.is_none()
            && let Some(offer) = app.found_disc.as_ref().or(app.recent_offer.as_ref())
            && let Some(font) = launcher::disc_font(&offer.bin)
        {
            app.row_lift = launcher::capital_drop(&font);
            app.font = font;
            app.disc_font = true;
            app.solid = legaia_engine_ui::font_solid_src(&app.font).unwrap_or((0, 0, 1, 1));
        }
        // After the search: a list page that opens first lists the disc it
        // found.
        if app.list_page() {
            app.build_recent();
        }
        let offer = app
            .disc
            .is_none()
            .then_some(app.recent_offer.as_ref())
            .flatten();
        app.status = match (&app.problem, offer) {
            // The moved disc turned up: the help box explains Play on it
            // (the focused row), not the path that is gone.
            (Some(DiscProblem::Missing(_) | DiscProblem::Moved(_)), None)
                if app.found_disc.is_some() =>
            {
                None
            }
            // The remembered disc broke, and a good one turned up: say what
            // was wrong with the old one, and that Play takes the new one.
            (Some(p), None) if app.found_disc.is_some() && *p != DiscProblem::NotSet => app
                .found_disc
                .as_ref()
                .map(|found| found_instead_status(p, found)),
            (Some(p), _) => Some(problem_status(p, offer)),
            (None, Some(o)) => Some(vec![(recent_offer_line(o), GOOD)]),
            (None, None) => None,
        }
        .filter(|m| !m.is_empty());
        // Made portable after playing: the saves so far stay where they were,
        // and an empty Continue would read as if they were lost.
        if app.status.is_none()
            && let Some(old) = launcher::saves_left_behind()
        {
            log::info!("launcher: earlier saves stay in {}", old.display());
            app.status = Some(saves_left_status(&old));
        }
        // A remembered pack set that cannot play says why on open.
        if app.status.is_none() {
            app.status = app.clash_status();
        }
        // An earlier start that crashed in the GPU driver's shader compiler
        // left a workaround in force (`legaia_engine_render::gpu_guard`).
        if app.status.is_none() {
            app.status = legaia_engine_render::gpu_workaround_notice().map(|n| vec![(n, DIM)]);
        }
        match panel_env.as_deref() {
            Some("finder") => app.open_finder(),
            Some("card-finder") => app.open_finder_for(FinderTarget::Card),
            Some("pack-finder") => app.open_finder_for(FinderTarget::Expansion),
            _ => {}
        }
        if let Some(n) = std::env::var(FOCUS_ENV)
            .ok()
            .and_then(|v| v.trim().parse::<i32>().ok())
        {
            app.focus = Item::Play;
            app.step_option(n + 1);
        }
        app
    }

    /// Adopt `disc` (or none) and letter the screen in its font.
    fn set_disc(&mut self, disc: Option<DiscInfo>) {
        let font = disc.as_ref().and_then(|d| launcher::disc_font(&d.bin));
        self.disc_font = font.is_some();
        self.row_lift = font.as_ref().map_or(0, launcher::capital_drop);
        self.font = font.unwrap_or_else(legaia_font::Font::placeholder);
        self.solid = legaia_engine_ui::font_solid_src(&self.font).unwrap_or((0, 0, 1, 1));
        self.disc = disc;
        self.atlas = None;
        self.upload_font();
        self.note_pal_disc();
    }

    /// List the PAL speed row while the disc Play takes is a PAL one: the
    /// disc in use, else the one on offer (`launcher::set_pal_disc`).
    fn note_pal_disc(&self) {
        let disc = self
            .disc
            .as_ref()
            .or(self.found_disc.as_ref())
            .or(self.recent_offer.as_ref());
        launcher::set_pal_disc(disc.is_some_and(|d| d.version().is_pal()));
    }

    fn upload_font(&mut self) {
        if self.atlas.is_some() {
            return;
        }
        // Black letter shadows smear into dark ink: on a light card, and on
        // the dark palette's one accent fill (the focused Play). The light
        // palette draws every glyph from the shadowless atlas; the dark one
        // stacks that atlas under the shadowed one, and text on that fill
        // samples the lower copy ([`Canvas::plain_dy`]).
        let plain = self.font.atlas_rgba_without_shadow();
        let (w, h) = self.font.atlas_dimensions();
        let (pixels, rows) = if self.dark {
            let mut both = self.font.atlas_rgba().to_vec();
            both.extend_from_slice(&plain);
            self.plain_dy = h;
            (both, h * 2)
        } else {
            self.plain_dy = 0;
            (plain, h)
        };
        if let Some(r) = self.win.renderer() {
            // The palette as written: the console's 5-bit tint, right for the
            // game's own menus, moved every surface here off the shade the
            // other programs and the site draw.
            r.set_ui_psx_tint(false);
            let uploaded = r.upload_font_atlas(&pixels, w, rows);
            match uploaded {
                Ok(a) => self.atlas = Some(a),
                Err(e) => log::error!("launcher font upload: {e:#}"),
            }
        }
    }

    /// Pick the palette from the *Menu colours* row and the desktop.
    fn resolve_theme(&mut self) {
        use winit::window::Theme;
        let window_dark = self
            .win
            .window
            .as_deref()
            .and_then(|w| w.theme())
            .map(|t| t == Theme::Dark);
        self.dark =
            legaia_app_theme::resolve_dark(self.options.ui_theme.forced_dark(), window_dark);
    }

    fn save_settings(&mut self) {
        self.writer.flush();
        if let Some(f) = &self.settings_file
            && let Err(e) = self.settings.save(f)
        {
            log::warn!("launcher: could not save settings ({e:#})");
            self.status = Some(vec![(format!("Could not save the settings: {e:#}"), WARN)]);
        }
    }

    fn save_options(&mut self) {
        self.writer.flush();
        if let Err(e) = self.options.save(Path::new(launcher::OPTIONS_FILE)) {
            self.status = Some(vec![(format!("Could not save the options: {e:#}"), WARN)]);
        }
    }

    /// Recompute [`Self::recent_offer`] after the disc or the list changed.
    fn refresh_recent_offer(&mut self) {
        self.recent_offer = launcher::next_recent_disc(&self.settings, launcher::validate_disc);
    }

    /// *Choose disc*'s second action: switch to the next remembered disc
    /// that still validates. The list keeps its order while stepping, so
    /// repeated steps visit each disc; *Play* moves the one played to the
    /// head.
    fn step_recent_disc(&mut self) {
        let Some(info) = self.recent_offer.take() else {
            self.status = Some(vec![(
                "No other disc has been chosen here yet. Choose disc... adds one; the last \
                 few are remembered."
                    .into(),
                DIM,
            )]);
            self.win.request_redraw();
            return;
        };
        log::info!("launcher: switched to recent disc {}", info.path.display());
        self.settings.disc = Some(info.path.clone());
        self.save_settings();
        self.problem = None;
        self.typed.clear();
        let name = name_in_text(&info.path);
        self.set_disc(Some(info));
        self.refresh_recent_offer();
        self.focus = Item::Play;
        self.status = Some(vec![(
            format!(
                "Disc ready: {name}, chosen before. Press {} to play.",
                self.play_key()
            ),
            GOOD,
        )]);
        self.win.request_redraw();
    }

    /// Take a dropped (or `--open`ed) file: an expansion pack, a memory
    /// card, a disc patch, a session save, else a disc image.
    fn open_path(&mut self, path: &Path) {
        if launcher::expansion_pack_path(path).is_some() {
            self.try_expansion(path);
        } else if launcher::is_disc_patch_file(path) {
            self.try_patch(path);
        } else if launcher::is_card_file(path) {
            self.try_card(path);
        } else if launcher::is_session_file(path) {
            self.try_session(path);
        } else {
            self.try_disc(path);
        }
    }

    /// A dropped session save: checked, then held for the next *Play*,
    /// which starts the game on it instead of the title screen - what the
    /// play page's Import does with the same file.
    fn try_session(&mut self, path: &Path) {
        let name = name_in_text(path);
        match launcher::inspect_session(path) {
            Ok(scene) => {
                self.typed.clear();
                log::info!("launcher: session save {} ({scene})", path.display());
                self.pending_session =
                    Some(std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()));
                self.status = Some(vec![
                    (
                        format!(
                            "Session ready: {name}. Press {} to continue it.",
                            self.play_key()
                        ),
                        GOOD,
                    ),
                    ("Delete on Play forgets it.".into(), DIM),
                ]);
                self.focus = Item::Play;
            }
            Err(why) => {
                log::warn!("launcher: session save {}: {why}", path.display());
                self.status = Some(vec![(format!("{name} cannot be continued: {why}."), WARN)]);
            }
        }
        self.win.request_redraw();
    }

    fn try_disc(&mut self, path: &Path) {
        match launcher::validate_disc(path) {
            Ok(info) => {
                self.settings.remember_disc(&info.path);
                self.save_settings();
                if let Some(f) = &self.settings_file {
                    log::info!("launcher: remembered {} in {}", path.display(), f.display());
                }
                self.problem = None;
                self.typed.clear();
                let note = info.is_mapped_build().then(|| MAPPED_DISC_NOTE.to_string());
                self.set_disc(Some(info));
                self.refresh_recent_offer();
                self.focus = Item::Play;
                let mut status = vec![(
                    format!("Disc ready. Press {} to play.", self.play_key()),
                    GOOD,
                )];
                status.extend(note.map(|n| (n, ACCENT)));
                self.status = Some(status);
                if self.panel == Panel::Start {
                    self.panel = Panel::Options;
                }
                self.check_disc(false);
            }
            Err(p) => {
                log::warn!("launcher: {p}");
                let kept = self.disc.is_some();
                if !kept {
                    self.problem = Some(p.clone());
                }
                self.status = Some(refused_status(&p, kept));
            }
        }
        self.win.request_redraw();
    }

    /// Ctrl+V: the clipboard's text into the disc path line. A file manager's
    /// "copy as path" brings its quotes, which `clean_typed_path` takes off.
    fn paste_path(&mut self) {
        match self.clipboard.get_text() {
            Ok(t) if !t.trim().is_empty() => {
                if std::mem::take(&mut self.typed_tried) {
                    self.typed.clear();
                }
                self.typed
                    .extend(t.trim().chars().filter(|c| !c.is_control()));
                self.status = None;
            }
            Ok(_) | Err(_) => {
                self.status = Some(vec![("The clipboard holds no text to paste.".into(), DIM)]);
            }
        }
    }

    /// Ctrl+C after a failed game: the report for a bug report.
    fn copy_failure_report(&mut self) {
        let Some(report) = self.failure_report.clone() else {
            return;
        };
        let done = self.clipboard.set_text(&report);
        self.status = Some(vec![match done {
            Ok(()) => (
                "Report copied. Paste it into your bug report before closing this window.".into(),
                GOOD,
            ),
            Err(e) => (format!("Could not copy the report: {e}"), WARN),
        }]);
    }

    /// Ctrl+L after a failed game: open the file that says why.
    fn open_failure_file(&mut self) {
        let Some(file) = &self.failure_file else {
            return;
        };
        if let Err(e) = open_folder(file) {
            self.status = Some(vec![(format!("Could not open the report: {e}"), WARN)]);
        }
    }

    /// A crash nobody was told about: the launcher's own, or that of a game
    /// started without it.
    fn adopt_last_crash(&mut self) {
        let Some((file, text)) = take_crash_file() else {
            return;
        };
        let mut msg: Vec<Message> =
            vec![("The game stopped with an error last time.".into(), WARN)];
        if let Some(name) = file.file_name() {
            msg.push((
                format!("{} in the saves folder.", name.to_string_lossy()),
                FAINT,
            ));
        }
        if let Some(why) = legaia_app_theme::game_exit::crash_detail(&text) {
            msg.push((why, DIM));
        }
        self.failure_report = Some(legaia_app_theme::game_exit::with_crash_file(
            String::new(),
            &text,
        ));
        self.failure_file = Some(file);
        self.status = Some(msg);
    }

    fn browse(&mut self) {
        if let Some(p) = crate::platform::get() {
            p.pick_file(Pick::Disc);
            return;
        }
        let folder = self
            .settings
            .disc
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .filter(|d| d.is_dir())
            .or_else(|| launcher::packs_dir().filter(|d| d.is_dir()));
        let dialog = FileQuestion {
            title: "Choose your Legend of Legaia disc image, or a disc patch",
            filters: &[
                (
                    "PlayStation disc image",
                    legaia_app_theme::folder_list::DISC_DIALOG,
                ),
                ("Disc patch or translation", PATCH_DIALOG),
            ],
            folder: folder.as_deref(),
            parent: self.win.window.as_deref(),
        };
        let answer = dialog.ask_in_background();
        self.wait_for_file(answer, Asked::Finder(FinderTarget::Disc));
    }

    /// The desktop's file dialog is open: say so until it answers
    /// ([`Self::poll_asking`]).
    fn wait_for_file(&mut self, answer: Receiver<Answer>, what: Asked) {
        self.asking = Some((answer, what));
        self.status = Some(vec![
            (ASKING.into(), ACCENT),
            (asking_hint(what).into(), DIM),
        ]);
        self.win.request_redraw();
    }

    /// Take the file dialog's answer once it has one.
    fn poll_asking(&mut self, evl: &ActiveEventLoop) {
        let Some((answer, what)) = &self.asking else {
            return;
        };
        let what = *what;
        let (picked, took) = match answer.try_recv() {
            Ok(a) => a,
            Err(TryRecvError::Empty) => {
                evl.set_control_flow(ControlFlow::WaitUntil(
                    Instant::now() + Duration::from_millis(50),
                ));
                return;
            }
            // The dialog could not even be asked for.
            Err(TryRecvError::Disconnected) => (None, Duration::ZERO),
        };
        evl.set_control_flow(ControlFlow::Wait);
        self.asking = None;
        self.status = None;
        match (picked, what) {
            (Some(p), Asked::Finder(FinderTarget::Disc)) => self.open_path(&p),
            (Some(p), Asked::Finder(FinderTarget::Expansion)) => self.try_expansion(&p),
            (Some(p), Asked::Finder(FinderTarget::Card)) => self.try_card(&p),
            (Some(p), Asked::UiLayout) => self.use_ui_layout_file(&p),
            (None, Asked::Finder(t)) if took < DIALOG_NEVER_SHOWN => self.dialog_fallback(t),
            (None, Asked::Finder(FinderTarget::Disc)) => {
                self.status = Some(vec![(
                    "No file chosen. You can also drag the .bin onto this window, or type or \
                     paste its full path (Ctrl+V) and press Enter."
                        .into(),
                    DIM,
                )]);
            }
            (None, _) => {}
        }
        self.win.request_redraw();
    }

    /// Esc while the file dialog is open: stop waiting for it, and go on in
    /// this window's own finder. A dialog behind another window, or one the
    /// desktop never showed, is no dead end.
    fn stop_asking(&mut self) {
        let Some((_, what)) = self.asking.take() else {
            return;
        };
        self.status = None;
        if let Asked::Finder(t) = what {
            self.open_finder_for(t);
        }
        self.win.request_redraw();
    }

    /// Adopt the expansion pack `chosen` names (a folder, its `pack.toml`, or
    /// an `.lxpack`) when it validates; a pack with errors is shown and not
    /// remembered.
    fn try_expansion(&mut self, chosen: &Path) {
        let Some(path) = launcher::expansion_pack_path(chosen) else {
            self.status = Some(vec![(
                format!(
                    "{} is not an expansion pack: choose an .lxpack file, or the pack.toml in a pack folder.",
                    chosen.display()
                ),
                WARN,
            )]);
            self.win.request_redraw();
            return;
        };
        match launcher::inspect_expansion(&path) {
            Ok(mut info) if info.playable() => {
                self.typed.clear();
                log::info!(
                    "launcher: expansion pack {} at {}",
                    info.summary(),
                    path.display()
                );
                let mut msg = vec![(format!("Expansion pack: {}", info.summary()), GOOD)];
                // A bundle from elsewhere (a download) is installed into the
                // packs folder, so it outlives the download and the button
                // steps to it next time.
                if let Some(dir) = launcher::packs_dir() {
                    match launcher::install_pack_bundle(
                        &info.path,
                        &info.id,
                        &dir,
                        &launcher::pack_dirs(),
                    ) {
                        Ok(Some(installed)) => {
                            log::info!("launcher: installed {}", installed.display());
                            msg.push((format!("Installed in {}.", short_folder(&dir)), DIM));
                            info.path = installed;
                            self.packs = find_packs();
                        }
                        Ok(None) => {}
                        Err(e) => msg.push((
                            format!("Not installed, so it plays from where it is: {e}"),
                            DIM,
                        )),
                    }
                }
                if info.warnings > 0 {
                    msg.push((launcher::pack_warnings_line(info.warnings), DIM));
                }
                // Into the set: in place of the same pack (a newer copy),
                // else after the packs already on.
                let mut set = self.settings.enabled_packs();
                let same = set
                    .iter()
                    .position(|p| launcher::inspect_expansion(p).is_ok_and(|i| i.id == info.id));
                match same {
                    Some(i) => set[i] = info.path.clone(),
                    None => set.push(info.path.clone()),
                }
                self.status = Some(msg);
                self.apply_pack_set(set);
            }
            Ok(info) => {
                log::warn!("launcher: expansion pack at {} has errors", path.display());
                let n = info.errors.len();
                let mut msg = vec![(
                    format!(
                        "{} was not added: it has {n} error{}.",
                        name_in_text(&path),
                        if n == 1 { "" } else { "s" }
                    ),
                    WARN,
                )];
                msg.extend(info.errors.iter().take(2).map(|e| (e.clone(), DIM)));
                msg.push((PACK_ERRORS_FIX.into(), DIM));
                self.status = Some(msg);
            }
            Err(e) => {
                log::warn!("launcher: expansion pack {}: {e}", path.display());
                self.status = Some(pack_unread_status(&path, &e));
            }
        }
        self.win.request_redraw();
    }

    /// Play without an expansion pack from now on.
    fn clear_expansion(&mut self) {
        if !self.settings.enabled_packs().is_empty() {
            self.apply_pack_set(Vec::new());
            self.status = Some(vec![("No expansion pack is on.".into(), DIM)]);
            if self.panel == Panel::Mods {
                self.build_recent();
            }
        }
        self.win.request_redraw();
    }

    fn browse_expansion(&mut self) {
        if let Some(p) = crate::platform::get() {
            p.pick_file(Pick::Expansion);
            return;
        }
        // A controller cannot work the file dialog: the finder instead.
        if self.pad_last.is_some() {
            self.open_finder_for(FinderTarget::Expansion);
            return;
        }
        let folder = self
            .settings
            .expansion
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .filter(|d| d.is_dir())
            .or_else(|| launcher::packs_dir().filter(|d| d.is_dir()));
        let dialog = FileQuestion {
            title: "Choose an expansion pack (.lxpack, or pack.toml in a pack folder)",
            filters: &[("Expansion pack", &["lxpack", "LXPACK", "toml", "TOML"])],
            folder: folder.as_deref(),
            parent: self.win.window.as_deref(),
        };
        let answer = dialog.ask_in_background();
        self.wait_for_file(answer, Asked::Finder(FinderTarget::Expansion));
    }

    /// Start the game and close the window while it runs.
    /// Start the game; `online` opens its Multiplayer screen once the
    /// field is up (`--multiplayer`).
    fn play(&mut self, evl: &ActiveEventLoop, online: bool, resume: Option<&Path>) {
        // Play on a first run takes the disc found in the usual folders, as
        // *Use this disc* would: one press from a fresh install to the game.
        if self.uses_found_disc()
            && let Some(found) = self.found_disc.clone()
        {
            self.try_disc(&found.path);
        }
        let Some(info) = self.disc.clone() else {
            self.status = Some(vec![(
                "Choose your Legend of Legaia disc image first.".into(),
                WARN,
            )]);
            self.focus = Item::ChooseDisc;
            return;
        };
        // Unplugged or moved since it was chosen: said here, before a game
        // window opens and fails.
        if !info.bin.is_file() {
            let gone = DiscProblem::Moved(info.path.clone());
            self.status = Some(problem_message(&gone));
            self.problem = Some(gone);
            self.disc = None;
            self.focus = Item::ChooseDisc;
            return;
        }
        if let Some(problem) = self.expansion_problem() {
            self.status = Some(vec![(problem, WARN)]);
            self.focus = Item::Expansion;
            return;
        }
        if let Some(Err(why)) = &self.card {
            self.status = Some(vec![
                ("Card 2 cannot be used:".into(), WARN),
                (why.clone(), WARN),
                (CARD_FIX.into(), DIM),
            ]);
            self.focus = Item::DataFolder;
            return;
        }
        // A game that cannot be saved is found out hours later. Said once:
        // a second Play starts it all the same.
        if !self.unsaved_ok
            && let Some(lines) = saves_problem()
        {
            self.status = Some(lines);
            self.unsaved_ok = true;
            return;
        }
        self.unsaved_ok = false;
        if let Some(Err(why)) = resume.map(launcher::inspect_session) {
            log::warn!("launcher: nothing to resume: {why}");
            self.pending_session = None;
            self.offer_kept_game();
            self.status = Some(vec![(KEPT_GONE.into(), WARN)]);
            self.refresh_saves();
            if self.panel != Panel::Options {
                self.build_recent();
            }
            return;
        }
        // An interrupted game that is not the one started stays: the new
        // game's own copy would be written over it.
        let resume = match launcher::set_aside_interrupted(resume) {
            Ok(resume) => resume,
            Err(e) => {
                log::warn!("launcher: could not set the interrupted game aside: {e}");
                self.status = Some(vec![(
                    format!(
                        "The interrupted game could not be kept ({e}), so nothing was started."
                    ),
                    WARN,
                )]);
                return;
            }
        };
        let resume = resume.as_deref();
        self.pending_session = None;
        // The disc played becomes the newest of the remembered ones.
        if self.settings.recent_discs.first() != Some(&info.path) {
            self.settings.remember_disc(&info.path);
            self.save_settings();
            self.refresh_recent_offer();
        }
        self.stop_checking();
        // The game reads them as it starts.
        self.writer.flush();
        if crate::platform::get().is_some() {
            self.stop_preparing();
            self.play_in_process(&info, online, resume, evl);
            return;
        }
        // An earlier game's, so it is not taken for this one's.
        let _ = take_crash_file();
        self.stop_preparing();
        // The controllers are the game's until it ends (`open_window` takes
        // them back). Before the start: gilrs opens a device so that a program
        // started meanwhile would keep it open too.
        self.pad = None;
        match spawn_game(&info, &self.settings, online, resume) {
            Ok(g) => {
                log::info!("launcher: game started on {}", info.bin.display());
                self.game = Some(g);
                self.status = None;
                self.failure_report = None;
                self.failure_file = None;
                // The window stays, saying the game is starting, until the
                // game's own window shows a frame (`poll_game`): a slow
                // first start no longer leaves the screen empty.
                self.starting = true;
                self.win.request_redraw();
                evl.set_control_flow(ControlFlow::WaitUntil(
                    Instant::now() + Duration::from_millis(250),
                ));
            }
            Err(e) => {
                self.pad = crate::window::GamepadHost::open();
                self.status = Some(vec![(format!("Could not start the game: {e:#}"), WARN)]);
            }
        }
    }

    // --- The Mods page --------------------------------------------------

    /// Make `set` the packs played with, in order: remember it, check the
    /// first pack (the button names it) and the set as a whole.
    fn apply_pack_set(&mut self, set: Vec<PathBuf>) {
        self.settings.set_enabled_packs(set);
        self.expansion = self
            .settings
            .expansion
            .as_deref()
            .map(launcher::inspect_expansion);
        self.recheck_pack_set();
        self.save_settings();
        if self.panel == Panel::Mods && self.finder.is_none() {
            self.build_recent();
        }
        if let Some(msg) = self.clash_status() {
            self.status = Some(msg);
        }
    }

    /// Check the enabled set again (two packs or more).
    fn recheck_pack_set(&mut self) {
        let set = self.settings.enabled_packs();
        self.set_report = (set.len() > 1).then(|| launcher::check_pack_set(&set));
    }

    /// Enter on a pack row: on (at the end of the order) or off.
    fn toggle_pack(&mut self, path: &Path) {
        let mut set = self.settings.enabled_packs();
        if let Some(i) = set.iter().position(|p| p == path) {
            set.remove(i);
            let name =
                launcher::inspect_expansion(path).map_or_else(|_| file_name_of(path), |i| i.name);
            self.status = Some(vec![(format!("{name} is off."), DIM)]);
            self.apply_pack_set(set);
        } else {
            self.try_expansion(path);
        }
    }

    /// Shift+Up / Shift+Down (L2 / R2 on a controller) on an enabled pack's
    /// row: move it in the order.
    /// Returns whether it moved.
    fn move_pack(&mut self, dir: i32) -> bool {
        let Item::RecentRow(row) = self.focus else {
            return false;
        };
        let Some(RecentKind::Pack(path)) = self.recent.get(row).map(|e| e.kind.clone()) else {
            return false;
        };
        let mut set = self.settings.enabled_packs();
        let Some(i) = set.iter().position(|p| *p == path) else {
            return false;
        };
        let j = i as i32 + dir;
        if j < 0 || j as usize >= set.len() {
            return true;
        }
        set.swap(i, j as usize);
        self.apply_pack_set(set);
        self.build_recent();
        // Keep the focus on the pack that moved.
        self.focus_row_of(&RecentKind::Pack(path));
        true
    }

    /// Whether the question of [`Self::confirm_remove`] is on the screen.
    fn asks_removal(&self) -> bool {
        self.pending_remove.is_some()
            && self.status.as_ref().is_some_and(|m| {
                m.first()
                    .is_some_and(|(line, _)| line.starts_with(REMOVE_AGAIN))
            })
    }

    /// The first Delete on a removable row asks, the second removes. A
    /// question that has left the help box since is asked again.
    fn confirm_remove(&mut self, path: &Path, what: String) -> bool {
        if self.asks_removal() && self.pending_remove.as_deref() == Some(path) {
            self.pending_remove = None;
            return true;
        }
        self.pending_remove = Some(path.to_path_buf());
        self.status = Some(vec![(format!("{REMOVE_AGAIN} {what}."), WARN)]);
        false
    }

    /// Delete on a pack row: remove an installed pack (asked twice).
    fn remove_pack(&mut self, path: &Path) {
        if let Some(dir) = launcher::packs_dir() {
            self.remove_pack_in(path, &dir);
        }
    }

    /// [`Self::remove_pack`] with the packs folder named. Nothing is deleted
    /// before the second press.
    fn remove_pack_in(&mut self, path: &Path, dir: &Path) {
        if !path.exists() {
            // Gone already: only the list still names it.
            self.drop_pack(path);
            self.status = Some(vec![(
                format!(
                    "{} is gone from the disk and off the list.",
                    file_name_of(path)
                ),
                DIM,
            )]);
            return;
        }
        let inside = path
            .parent()
            .is_some_and(|p| p.canonicalize().ok() == dir.canonicalize().ok());
        if !inside {
            self.status = Some(vec![(
                format!(
                    "{} is not in the packs folder (it came with the game, or is a pack folder of your own), so it is not removed here. Enter turns it off.",
                    file_name_of(path)
                ),
                DIM,
            )]);
            return;
        }
        if !self.confirm_remove(
            path,
            format!("{} from the packs folder", file_name_of(path)),
        ) {
            return;
        }
        match launcher::remove_installed_pack(path, dir) {
            Ok(()) => {
                self.drop_pack(path);
                self.status = Some(vec![(format!("Removed {}.", file_name_of(path)), DIM)]);
            }
            Err(e) => self.status = Some(vec![(e, WARN)]),
        }
    }

    /// A pack that is no longer on the disk leaves the enabled set and the
    /// list.
    fn drop_pack(&mut self, path: &Path) {
        let mut set = self.settings.enabled_packs();
        set.retain(|p| p != path);
        self.packs = find_packs();
        self.apply_pack_set(set);
    }

    /// Delete on a patched copy's row: remove it (asked twice); never the
    /// one in use.
    fn remove_patched(&mut self, copy: &launcher::PatchedCopy) {
        let Some(dir) = launcher::patched_dir() else {
            return;
        };
        if self.disc.as_ref().is_some_and(|d| d.path == copy.cue) {
            self.status = Some(vec![(
                "This patched disc is in use. Switch to another disc first.".into(),
                DIM,
            )]);
            return;
        }
        let what = format!(
            "the patched copy {} ({})",
            file_name_of(&copy.bin),
            launcher::size_label(copy.bytes)
        );
        if !self.confirm_remove(&copy.bin, what) {
            return;
        }
        self.status = Some(vec![match launcher::remove_patched_copy(copy, &dir) {
            Ok(()) => {
                self.forget_disc_path(&copy.cue);
                (format!("Removed {}.", file_name_of(&copy.bin)), DIM)
            }
            Err(e) => (e, WARN),
        }]);
    }

    /// Remove every patched copy not in use (asked twice).
    fn remove_unused_patched(&mut self) {
        let Some(dir) = launcher::patched_dir() else {
            return;
        };
        let unused = self.unused_patched(&dir);
        if unused.is_empty() {
            return;
        }
        let total: u64 = unused.iter().map(|c| c.bytes).sum();
        let what = format!(
            "{} patched cop{} ({})",
            unused.len(),
            if unused.len() == 1 { "y" } else { "ies" },
            launcher::size_label(total)
        );
        if !self.confirm_remove(&dir, what.clone()) {
            return;
        }
        let mut failed = Vec::new();
        for c in &unused {
            match launcher::remove_patched_copy(c, &dir) {
                Ok(()) => self.forget_disc_path(&c.cue),
                Err(e) => failed.push(e),
            }
        }
        self.status = Some(if failed.is_empty() {
            vec![(format!("Removed {what}."), DIM)]
        } else {
            failed.into_iter().map(|e| (e, WARN)).collect()
        });
    }

    /// The patched copies in `dir` other than the disc in use.
    fn unused_patched(&self, dir: &Path) -> Vec<launcher::PatchedCopy> {
        launcher::patched_copies(dir)
            .into_iter()
            .filter(|c| !self.disc.as_ref().is_some_and(|d| d.path == c.cue))
            .collect()
    }

    /// A removed patched copy leaves the remembered discs.
    fn forget_disc_path(&mut self, path: &Path) {
        self.settings.recent_discs.retain(|p| p != path);
        if self.settings.disc.as_deref() == Some(path) {
            self.settings.disc = None;
        }
        self.save_settings();
        self.refresh_recent_offer();
    }

    /// The Mods page's *Open packs folder*: made if it is not there yet.
    fn open_packs_folder(&mut self) {
        let Some(dir) = launcher::packs_dir() else {
            self.status = Some(vec![(
                "No data folder is known on this system.".into(),
                WARN,
            )]);
            return;
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.status = Some(vec![(
                format!("Could not make {}: {e}", dir.display()),
                WARN,
            )]);
            return;
        }
        self.status = Some(vec![match open_folder(&dir) {
            Ok(()) => (
                format!(
                    "Packs are in {}. Copy an .lxpack or a pack folder there.",
                    dir.display()
                ),
                DIM,
            ),
            Err(e) => (
                format!("Could not open a file manager on {}: {e}", dir.display()),
                WARN,
            ),
        }]);
    }

    /// Start Legaia Explorer on its Randomize view, with the player's own
    /// disc: a seed goes onto the original, never onto a patched copy.
    fn open_randomizer(&mut self) {
        let Some(program) = launcher::explorer_program() else {
            return;
        };
        let own = launcher::own_disc(
            &self.settings,
            launcher::patched_dir().as_deref(),
            launcher::validate_disc,
        );
        let mut cmd = std::process::Command::new(program);
        cmd.arg("--randomize")
            .args(own.map(|d| d.path))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        self.status = Some(vec![match cmd.spawn() {
            Ok(_) => (
                "Opening Legaia Explorer. Once the game is made, press Play it there.".into(),
                DIM,
            ),
            Err(e) => (format!("Legaia Explorer could not start: {e}."), WARN),
        }]);
    }

    /// The Mods page's rows.
    fn build_mods(&mut self) {
        self.recheck_pack_set();
        let mut rows = Vec::new();
        let mut lines = Vec::new();
        let mut row = |entry: RecentEntry, lines: &mut Vec<RecentLine>| {
            lines.push(RecentLine::Row(rows.len()));
            rows.push(entry);
        };
        let enabled = self.settings.enabled_packs();
        let installed_dir = launcher::packs_dir();
        let installed = |p: &Path| {
            installed_dir.as_deref().is_some_and(|d| {
                p.parent().and_then(|x| x.canonicalize().ok()) == d.canonicalize().ok()
            })
        };
        let order = self
            .set_report
            .as_ref()
            .filter(|r| r.ok())
            .map(|r| r.order.clone());
        lines.push(RecentLine::Heading("Expansion packs on"));
        if enabled.is_empty() {
            row(RecentEntry::note("None: play without a pack."), &mut lines);
        }
        for (i, path) in enabled.iter().enumerate() {
            let info = launcher::inspect_expansion(path);
            let set_bad = self.set_report.as_ref().is_some_and(|r| !r.ok());
            let (label, ink) = match &info {
                Ok(i) if i.playable() && set_bad => (format!("{} {}", i.name, i.version), WARN),
                Ok(i) if i.playable() => (format!("{} {}", i.name, i.version), GOOD),
                Ok(i) => (format!("{} (has errors)", i.name), WARN),
                Err(_) => (file_name_of(path), WARN),
            };
            let loads_at = info
                .as_ref()
                .ok()
                .and_then(|inf| order.as_ref()?.iter().position(|id| *id == inf.id))
                .map(|n| format!(", loads {}", n + 1))
                .unwrap_or_default();
            row(
                RecentEntry {
                    label,
                    value: format!("On {}", i + 1),
                    value_ink: ink,
                    help: format!(
                        "Enter turns it off. Shift+Up / Shift+Down moves it in your order (a pack another one requires always loads first{loads_at}).{} {}",
                        if installed(path) {
                            " Delete removes it from the packs folder."
                        } else {
                            ""
                        },
                        path.display()
                    ),
                    kind: RecentKind::Pack(path.clone()),
                },
                &mut lines,
            );
            // The party the pack plays as, before the game boots with it;
            // in a set only the last carrier's applies.
            if let Ok(inf) = &info
                && let Some(party) = &inf.party
            {
                let dropped = self.set_report.as_ref().is_some_and(|r| {
                    r.warnings.iter().any(|w| {
                        w.starts_with("only one party applies")
                            && w.ends_with(&format!("replaces {}'s", inf.id))
                    })
                });
                let note = if dropped {
                    format!("{party} - not applied: a later pack's party is")
                } else {
                    party.clone()
                };
                row(RecentEntry::note(&note), &mut lines);
            }
        }
        if let Some(r) = self.set_report.as_ref().filter(|r| !r.ok()) {
            for e in r.errors.iter().take(3) {
                row(RecentEntry::note(&format!("Clash: {e}")), &mut lines);
            }
        }
        // A set that plays, but where one pack changes what another one
        // already changed (an add-on's encounters over its base's).
        if let Some(r) = self.set_report.as_ref().filter(|r| r.ok()) {
            for c in r.clashes.iter().take(3) {
                row(
                    RecentEntry::note(&format!("Override: {}", c.line())),
                    &mut lines,
                );
            }
        }
        lines.push(RecentLine::Heading("Installed, off"));
        let off: Vec<&ExpansionInfo> = self
            .packs
            .iter()
            .filter(|p| {
                !enabled
                    .iter()
                    .any(|e| *e == p.path || same_file(e, &p.path))
            })
            .collect();
        if off.is_empty() {
            row(RecentEntry::note("No other packs installed."), &mut lines);
        }
        for p in off {
            let party = p
                .party
                .as_ref()
                .map(|l| format!(" {l} when on."))
                .unwrap_or_default();
            row(
                RecentEntry {
                    label: format!("{} {}", p.name, p.version),
                    value: "Off".into(),
                    value_ink: DIM,
                    help: format!(
                        "Enter turns it on, after the packs already on.{party}{} {}",
                        if installed(&p.path) {
                            " Delete removes it from the packs folder."
                        } else {
                            " It came with the game."
                        },
                        p.path.display()
                    ),
                    kind: RecentKind::Pack(p.path.clone()),
                },
                &mut lines,
            );
        }
        // A phone has no window to drop a file on and no file manager that
        // reaches the app's own folder: its picker is the way in.
        let phone = crate::platform::get().is_some();
        row(
            RecentEntry {
                label: "Add a pack...".into(),
                value: String::new(),
                value_ink: DIM,
                help: if phone {
                    mobile::ADD_PACK_HELP
                } else {
                    "Choose an .lxpack (it is installed in the packs folder) or the pack.toml in a pack folder. Dropping either on this window works too."
                }
                .into(),
                kind: RecentKind::AddPack,
            },
            &mut lines,
        );
        if !phone {
            row(
                RecentEntry {
                    label: "Open packs folder".into(),
                    value: String::new(),
                    value_ink: DIM,
                    help: format!(
                        "Copy an .lxpack or a pack folder here and it is listed. {}",
                        installed_dir
                            .as_ref()
                            .map(|d| d.display().to_string())
                            .unwrap_or_default()
                    ),
                    kind: RecentKind::OpenPacksFolder,
                },
                &mut lines,
            );
        }
        let languages = self.language_rows();
        if !languages.is_empty() {
            lines.push(RecentLine::Heading(patching::LANGUAGE_HEADING));
            for l in languages {
                row(l, &mut lines);
            }
        }
        lines.push(RecentLine::Heading("Disc patches"));
        // Only where the program that makes one is: the release folder has
        // it, a phone does not.
        if !phone && launcher::explorer_program().is_some() {
            row(
                RecentEntry {
                    label: "Make a randomized game...".into(),
                    value: String::new(),
                    value_ink: DIM,
                    help: "Opens Legaia Explorer to shuffle items, monsters and more, for this \
                           port or an emulator. For this port alone, NEW GAME has a Random page \
                           too."
                        .into(),
                    kind: RecentKind::Randomize,
                },
                &mut lines,
            );
        }
        let patched_dir = launcher::patched_dir();
        let copies = patched_dir
            .as_deref()
            .map(launcher::patched_copies)
            .unwrap_or_default();
        let in_use_patched = self.disc.as_ref().is_some_and(|d| {
            patched_dir
                .as_deref()
                .is_some_and(|p| d.path.starts_with(p))
        });
        if in_use_patched
            && let Some(own) = launcher::own_disc(
                &self.settings,
                patched_dir.as_deref(),
                launcher::validate_disc,
            )
        {
            row(
                RecentEntry {
                    label: "Your own disc".into(),
                    value: "Unpatched".into(),
                    value_ink: INK,
                    help: format!(
                        "Enter plays your disc without a patch. {}",
                        own.path.display()
                    ),
                    kind: RecentKind::OwnDisc(own.path),
                },
                &mut lines,
            );
        }
        if copies.is_empty() {
            row(
                RecentEntry::note(if phone {
                    mobile::NO_PATCHES
                } else {
                    "None: drop a .ppf or .xdelta here."
                }),
                &mut lines,
            );
        }
        let mut unused = 0u64;
        let mut unused_n = 0usize;
        for c in &copies {
            let in_use = self.disc.as_ref().is_some_and(|d| d.path == c.cue);
            if !in_use {
                unused += c.bytes;
                unused_n += 1;
            }
            row(
                RecentEntry {
                    label: file_name_of(&c.bin),
                    value: if in_use {
                        "In use".into()
                    } else {
                        launcher::size_label(c.bytes)
                    },
                    value_ink: if in_use { GOOD } else { DIM },
                    help: if in_use {
                        format!("The disc Play starts. {}", c.bin.display())
                    } else {
                        format!(
                            "Enter plays this patched copy. Delete removes it ({}). {}",
                            launcher::size_label(c.bytes),
                            c.bin.display()
                        )
                    },
                    kind: RecentKind::PatchedDisc(c.clone()),
                },
                &mut lines,
            );
        }
        if unused_n > 0 {
            row(
                RecentEntry {
                    label: format!(
                        "Remove {unused_n} unused cop{}",
                        if unused_n == 1 { "y" } else { "ies" }
                    ),
                    value: launcher::size_label(unused),
                    value_ink: WARN,
                    help: "Delete every patched copy except the one in use, to free the space (Enter twice). Your own disc is never touched."
                        .into(),
                    kind: RecentKind::RemoveUnusedPatched,
                },
                &mut lines,
            );
        }
        self.recent = rows;
        self.recent_lines = lines;
        self.recent_scroll = 0;
        // The page opened on a set that cannot play: say why at once.
        if self.status.is_none() {
            self.status = self.clash_status();
        }
    }

    /// The help box's lines for an enabled set that cannot play, if it
    /// cannot.
    fn clash_status(&self) -> Option<Vec<Message>> {
        let r = self.set_report.as_ref().filter(|r| !r.ok())?;
        let mut msg = vec![("These packs cannot play together:".to_string(), WARN)];
        msg.extend(r.errors.iter().take(4).map(|e| (e.clone(), DIM)));
        Some(msg)
    }

    /// Why the remembered expansion pack cannot be played, if it cannot.
    fn expansion_problem(&self) -> Option<String> {
        match self.expansion.as_ref()? {
            Ok(info) if info.playable() => None,
            Ok(info) => Some(format!(
                "The expansion pack has {} error(s): {} Choose it again or clear it (Delete).",
                info.errors.len(),
                info.errors.first().cloned().unwrap_or_default()
            )),
            Err(e) => Some(format!(
                "The expansion pack cannot be read ({e}). Choose it again or clear it (Delete)."
            )),
        }
    }

    /// Close the window while the loop still runs. Dropped after `run_app`
    /// returns instead, the X11 destroy request is never flushed and a
    /// frozen window stays on screen behind the game (seen under Xvfb).
    fn close_window(&mut self) {
        self.atlas = None;
        self.remember_placement();
        if let Some(w) = self.win.window.as_deref() {
            w.set_visible(false);
        }
        self.win.renderer = None;
        self.win.window = None;
    }

    /// Remember where the window is, for the next start
    /// (`window_placement`); a screenshot run leaves the file alone.
    fn remember_placement(&self) {
        if self.screenshot.is_none()
            && let Some(w) = self.win.window.as_deref()
        {
            window_placement::remember(window_placement::Which::Launcher, w);
        }
    }

    fn open_window(&mut self, evl: &ActiveEventLoop) {
        // A game that ends while the *Starting the game...* frame is still
        // up comes back to the window it never left.
        if self.win.window.is_some() {
            self.win.request_redraw();
            return;
        }
        // The launcher draws text: its few pipelines are built by their
        // first draw, not the game's whole set ahead.
        let mut setup = legaia_engine_render::window::WindowSetup {
            warm_pipelines: false,
            fit_to_monitor: self.screenshot.is_none(),
            // On a 1440p or larger screen the desktop leaves at 100%, the
            // stage opens a step or two up rather than at a quarter of it.
            double_on_large_unscaled: true,
            ..Default::default()
        };
        // Where the window last closed, when that is still on a monitor; a
        // screenshot run opens where the desktop puts it.
        if self.screenshot.is_none() {
            setup.position = window_placement::restore(window_placement::Which::Launcher, evl);
            // The screen the game window opens on, for the *Window size*
            // row's value (its width follows *Aspect*); a screenshot keeps
            // the 4:3 value whatever desktop it runs on.
            let game_at = window_placement::restore(window_placement::Which::Game, evl);
            if let Some(m) = window_placement::screen(game_at, evl) {
                launcher::set_screen(m.width, m.height, m.scale);
                // No options saved yet: the size is nobody's choice, so it
                // fits the screen. Saved now: the game reads the file.
                if !Path::new(launcher::OPTIONS_FILE).exists()
                    && let Some(step) =
                        launcher::first_start_window_scale((m.width, m.height), m.scale)
                {
                    self.options.window_scale = step;
                    self.save_options();
                }
            }
        }
        if let Some((w, h)) = std::env::var(SIZE_ENV)
            .ok()
            .and_then(|v| v.split_once('x').map(|(w, h)| (w.parse(), h.parse())))
            .and_then(|(w, h)| Some((w.ok()?, h.ok()?)))
        {
            // A size asked for by name is the size: never doubled.
            setup.logical_size = (w, h);
            setup.double_on_large_unscaled = false;
        }
        legaia_engine_render::profile::startup("launcher: window opening");
        if !self.win.open_with(evl, TITLE, setup) {
            return;
        }
        legaia_engine_render::profile::startup("launcher: window + renderer");
        if let Some(w) = self.win.window.as_deref() {
            w.set_min_inner_size(Some(winit::dpi::LogicalSize::new(
                STAGE_W as f64,
                (STAGE_H - HEADER_GIVE) as f64,
            )));
        }
        self.resolve_theme();
        self.atlas = None;
        self.upload_font();
        legaia_engine_render::profile::startup("launcher: font atlas");
        self.opened_at = Instant::now();
        self.refresh_saves();
        legaia_engine_render::profile::startup("launcher: saves listed");
        if self.pad.is_none() && self.screenshot.is_none() {
            self.pad = crate::window::GamepadHost::open();
        }
        legaia_engine_render::profile::startup("launcher: controllers");
        if let Some(pad) = &mut self.pad {
            // A button still held from the game (the Start that quit it)
            // re-enters as a fresh press only after it is let go.
            let _ = pad.poll();
        }
        self.win.request_redraw();
    }

    /// Poll the controllers and act on the buttons pressed since the last
    /// poll, while the window is up: the D-pad (or left stick) moves the
    /// focus and steps an option, Cross activates, Triangle is the second
    /// action (a right-click), Circle backs out of the Controls page, Start
    /// plays, L1 / R1 page the option list.
    fn pad_input(&mut self, evl: &ActiveEventLoop) {
        let Some(pad) = &mut self.pad else { return };
        if self.win.window.is_none() || self.starting || self.asking.is_some() {
            return;
        }
        // The table the Controls page edits, and the stick's dead zone.
        pad.set_mapping(&self.rebind.mapping().gamepad);
        pad.set_dead_zone(self.options.stick_dead_zone_fraction());
        let poll = pad.poll();
        let now = Instant::now();
        let pressed = poll.edges.pressed | poll.taps;
        // A held direction steps again, as a held arrow key does.
        let pressed = pressed | self.nav_repeat.step(poll.edges.held, now);
        evl.set_control_flow(ControlFlow::WaitUntil(now + Duration::from_millis(16)));
        let controllers = pad.controllers();
        if let Some(line) = poll.trouble {
            self.status = Some(vec![(line.into(), WARN)]);
            self.win.request_redraw();
        }
        for line in &poll.connected {
            self.status = Some(vec![(line.clone(), GOOD)]);
            self.win.request_redraw();
        }
        for name in &poll.disconnected {
            self.status = Some(vec![(format!("Controller disconnected: {name}"), DIM)]);
            if controllers.is_empty() {
                self.pad_last = None;
            }
            self.win.request_redraw();
        }
        self.controllers_changed(controllers);
        if let Some((_, glyphs)) = poll.capture {
            self.rebind
                .set_pad_style(self.options.button_pictures.resolve(glyphs), poll.labels);
        }
        if self.opened_at.elapsed() < Duration::from_millis(300) {
            return;
        }
        // A row waiting for its key takes a controller button too.
        if self.awaiting_key().is_some() {
            if let Some((name, _)) = poll.capture {
                self.bind_capture(name);
                self.win.request_redraw();
            }
            return;
        }
        // Every button is tried on this page, so none acts by a press there.
        let testing = self.panel == Panel::Device && self.patching.is_none();
        let held = self.pad_hold.step(testing, poll.edges, now);
        if pressed == 0 && held == 0 {
            return;
        }
        if let Some((_, glyphs)) = poll.capture {
            self.pad_last = Some(glyphs);
        } else if poll.touched {
            self.pad_last = Some(legaia_engine_system::gamepad::GlyphSet::Touch);
        } else if self.pad_last.is_none() {
            self.pad_last = Some(legaia_engine_system::gamepad::GlyphSet::default());
        }
        // Only the way out while a patched copy is being made.
        if self.patching.is_some() {
            if pad_nav(pressed).contains(&PadNav::Back) {
                self.stop_patching();
            }
            return;
        }
        let pressed = if testing {
            held | pressed & controllers::STILL_MOVES
        } else {
            pressed
        };
        for nav in pad_nav(pressed) {
            match nav {
                PadNav::Focus(d) => self.step_focus(d),
                PadNav::Horizontal(d) => self.horizontal(d, evl),
                PadNav::Page(d) => self.step_option(d * (self.lines_shown() as i32 - 2)),
                PadNav::Back => {
                    self.step_back();
                }
                // The desktop's file dialog cannot be worked with a
                // controller: Cross opens the launcher's own finder there.
                PadNav::Activate(1)
                    if self.focus == Item::ChooseDisc
                        && !self.uses_found_disc()
                        && crate::platform::get().is_none() =>
                {
                    self.open_finder()
                }
                PadNav::Activate(d) => self.activate(self.focus, d, evl),
                PadNav::Reset => self.reset_focused(),
                PadNav::Reorder(d) => {
                    if self.panel == Panel::Options {
                        self.step_section(d);
                    } else {
                        self.move_pack(d);
                    }
                }
                PadNav::Play => {
                    if self.can_play() {
                        self.activate(Item::Play, 1, evl);
                    }
                }
            }
        }
        self.win.request_redraw();
    }

    /// Left / Right (arrow keys, D-pad): step the focused option, or move
    /// between the columns.
    fn horizontal(&mut self, dir: i8, evl: &ActiveEventLoop) {
        match self.focus {
            Item::Opt(_) => self.activate(self.focus, dir, evl),
            Item::OptFilter if self.find.is_empty() => self.activate(self.focus, dir, evl),
            Item::OptReset | Item::OptFilter if dir < 0 => self.switch_column(),
            Item::OptReset | Item::OptFilter => {}
            Item::Bind(_) | Item::BindReset | Item::Device if dir < 0 => self.focus = Item::Panel,
            Item::Bind(_) | Item::BindReset | Item::Device => {}
            Item::RecentRow(_) if dir < 0 => self.focus = self.list_button(),
            Item::RecentRow(_) => {}
            _ if dir > 0 => self.switch_column(),
            _ => {}
        }
    }

    /// The game writes the options, the launch switches and the key
    /// bindings while it runs (its `F12` panel, its Key Config): take what it
    /// left, so the next change here does not write the values it had at Play
    /// back over them.
    fn read_back_settings(&mut self) {
        self.options = OptionsState::load_or_default(Path::new(launcher::OPTIONS_FILE));
        self.rebind =
            KeyRebindSession::new(Mapping::load_or_default(Path::new(launcher::INPUT_FILE)));
        if let Some(stored) = self
            .settings_file
            .as_deref()
            .and_then(|f| LauncherSettings::load(f).ok())
        {
            self.settings.switches = stored.switches;
        }
    }

    /// Notice the game ending: a clean exit ends the launcher, a player
    /// who asked for the launcher gets its window back, and so does a
    /// failure, with the end of the log.
    fn poll_game(&mut self, evl: &ActiveEventLoop) {
        let Some(game) = &mut self.game else { return };
        match game.child.try_wait() {
            Ok(None) => {
                if self.starting
                    && (game.window_up.load(std::sync::atomic::Ordering::Relaxed)
                        || game.started.elapsed() >= STARTING_HOLD)
                {
                    self.starting = false;
                    self.close_window();
                }
                evl.set_control_flow(ControlFlow::WaitUntil(
                    Instant::now() + Duration::from_millis(250),
                ));
            }
            Ok(Some(status)) => {
                let game = self.game.take().expect("game present");
                for p in game.pumps {
                    let _ = p.join();
                }
                self.starting = false;
                if status.success() {
                    log::info!("launcher: the game closed");
                    evl.exit();
                    return;
                }
                if status.code() == Some(legaia_app_theme::game_exit::BACK_TO_LAUNCHER_EXIT) {
                    log::info!("launcher: back from the game");
                    self.read_back_settings();
                    self.status = None;
                    self.offer_kept_game();
                    self.check_unread_disc();
                    evl.set_control_flow(ControlFlow::Wait);
                    self.open_window(evl);
                    return;
                }
                // The disc going away under a running launcher (unplugged,
                // moved) is the common cause, and the disc card would
                // otherwise still say "ready": check it again.
                let disc_problem = self
                    .disc
                    .as_ref()
                    .and_then(|d| launcher::validate_disc(&d.path).err());
                let log_text = game
                    .log
                    .as_deref()
                    .and_then(|l| std::fs::read_to_string(l).ok());
                let crash = take_crash_file();
                let file = crash.as_ref().map(|(f, _)| f.clone()).or(game.log);
                let mut msg = failure_message(
                    &status,
                    file.as_deref(),
                    log_text.as_deref(),
                    disc_problem.as_ref(),
                );
                // A native crash gives its log no reason; its own file has it.
                if let Some((_, text)) = &crash
                    && disc_problem.is_none()
                    && log_text
                        .as_deref()
                        .and_then(legaia_app_theme::game_exit::failure_detail)
                        .is_none()
                    && let Some(why) = legaia_app_theme::game_exit::crash_detail(text)
                {
                    msg.push((why, DIM));
                }
                let report = failure_report(&status, log_text.as_deref());
                self.failure_report = Some(match &crash {
                    Some((_, text)) => legaia_app_theme::game_exit::with_crash_file(report, text),
                    None => report,
                });
                self.failure_file = file;
                self.read_back_settings();
                if let Some(p) = disc_problem {
                    log::info!("launcher: after the failed start, {p}");
                    self.disc = None;
                    self.problem = Some(p);
                    self.focus = Item::ChooseDisc;
                }
                self.status = Some(msg);
                // A damaged copy stops the game too, and says nothing of it.
                self.check_disc(false);
                self.offer_crash_copy();
                evl.set_control_flow(ControlFlow::Wait);
                self.open_window(evl);
            }
            Err(e) => {
                log::warn!("launcher: lost track of the game ({e}); exiting");
                evl.exit();
            }
        }
    }

    /// After a crash: the copy of the game the game kept
    /// ([`launcher::write_crash_copy`]), if it left one, becomes what *Play*
    /// continues, with a line under the crash's headline saying so.
    fn offer_crash_copy(&mut self) {
        let Some(saved) = launcher::stopped_game().filter(|_| self.disc.is_some()) else {
            // It kept none, or (with a second game running) among the kept
            // games.
            self.refresh_saves();
            return;
        };
        self.pending_session = Some(saved);
        self.focus = Item::Play;
        let line = "Resume game continues from just before it stopped.";
        match &mut self.status {
            // After the headline (*The game crashed.*), ahead of the log
            // and the reason, which a 960x720 window still shows.
            Some(s) => s.insert(1.min(s.len()), (line.into(), GOOD)),
            None => self.status = Some(vec![(line.into(), GOOD)]),
        }
    }

    /// The game to go on with, when the launcher opens or the player comes
    /// back to it: one that stopped without quitting and took the launcher
    /// with it (a power cut), else the one the player quit
    /// ([`launcher::keep_left_off`]). *Play* continues it, and says which.
    fn offer_kept_game(&mut self) {
        if self.pending_session.is_some() || crate::platform::get().is_some() {
            return;
        }
        self.pending_session = launcher::stopped_game().or_else(launcher::left_off_game);
        if self.status.is_none() && launcher::kept_games_full() {
            self.status = Some(vec![(kept_full(), WARN)]);
        }
        if self.resumes() {
            self.focus = Item::Play;
            self.left_at = (Item::Play, None);
        }
    }

    /// Whether `pending` is the game the player quit.
    fn is_left_off(pending: &Path) -> bool {
        pending.file_name() == Some(std::ffi::OsStr::new(launcher::LEFT_OFF_SAVE))
    }

    /// Whether `pending` is the crashed game's own copy, not a file the
    /// player dropped.
    fn is_crash_copy(pending: &Path) -> bool {
        pending.file_name() == Some(std::ffi::OsStr::new(launcher::INTERRUPTED_SAVE))
    }

    fn open_data_folder(&mut self) {
        // The game runs in the launcher's working directory (the data
        // directory, or where the launcher started when that could not be
        // made), so that is where its saves are.
        let dir = match std::env::current_dir() {
            Ok(d) => d,
            Err(e) => {
                self.status = Some(vec![(
                    format!("Could not tell which folder the saves are in: {e}"),
                    WARN,
                )]);
                return;
            }
        };
        // The path either way: a file manager may open behind this window,
        // or not at all on a desktop with none set.
        self.status = Some(vec![match open_folder(&dir) {
            Ok(()) => (format!("Saves and settings are in {}", dir.display()), DIM),
            Err(e) => (
                format!("Could not open a file manager on {}: {e}", dir.display()),
                WARN,
            ),
        }]);
    }

    /// Mount `path` as the game's second memory card when it reads as one.
    fn try_card(&mut self, path: &Path) {
        match launcher::inspect_card(path) {
            Ok(info) => {
                self.typed.clear();
                log::info!("launcher: memory card {}", info.path.display());
                self.settings.remember_card(&info.path);
                self.save_settings();
                self.status = Some(vec![(card_summary(&info), GOOD)]);
                self.card = Some(Ok(info));
            }
            Err(why) => {
                log::warn!("launcher: memory card {}: {why}", path.display());
                self.status = Some(vec![
                    ("Not a memory card the game can use:".into(), WARN),
                    (why, WARN),
                    (CARD_FIX.into(), DIM),
                ]);
            }
        }
        self.focus = Item::DataFolder;
        self.win.request_redraw();
    }

    /// Stop mounting the remembered memory card.
    fn clear_card(&mut self) {
        if self.settings.card.take().is_some() {
            self.card = None;
            self.save_settings();
            self.status = Some(vec![(
                "No memory card: the game uses only its own save card.".into(),
                DIM,
            )]);
        }
        self.win.request_redraw();
    }

    /// *Saves folder*'s second action: mount the next memory card used
    /// here before that still reads ([`launcher::next_recent_card`]), and
    /// past the last one, the file dialog.
    fn step_card(&mut self) {
        let Some(info) = launcher::next_recent_card(&self.settings, launcher::inspect_card) else {
            self.browse_card();
            return;
        };
        log::info!(
            "launcher: memory card {} (used before)",
            info.path.display()
        );
        self.settings.card = Some(info.path.clone());
        self.save_settings();
        self.status = Some(vec![(card_summary(&info), GOOD)]);
        self.card = Some(Ok(info));
        self.focus = Item::DataFolder;
        self.win.request_redraw();
    }

    fn browse_card(&mut self) {
        if let Some(p) = crate::platform::get() {
            p.pick_file(Pick::MemoryCard);
            return;
        }
        // A controller cannot work the file dialog: the finder instead.
        if self.pad_last.is_some() {
            self.open_finder_for(FinderTarget::Card);
            return;
        }
        let dialog = FileQuestion {
            title: "Choose a memory card from your emulator",
            filters: &[
                ("PlayStation memory card", &launcher::CARD_EXTENSIONS),
                ("Any file", &["*"]),
            ],
            folder: self
                .settings
                .card
                .as_deref()
                .and_then(Path::parent)
                .filter(|d| d.is_dir()),
            parent: self.win.window.as_deref(),
        };
        let answer = dialog.ask_in_background();
        self.wait_for_file(answer, Asked::Finder(FinderTarget::Card));
    }

    /// The *UI layout file* row pressed: the file dialog, then
    /// [`Self::use_ui_layout_file`].
    fn choose_ui_layout_file(&mut self) {
        let current = self.options.ui_layout_file.clone();
        let dialog = FileQuestion {
            title: "Choose a UI layout file",
            filters: &[("UI layout", &["toml"]), ("Any file", &["*"])],
            folder: current
                .as_deref()
                .map(Path::new)
                .and_then(Path::parent)
                .filter(|d| d.is_dir()),
            parent: self.win.window.as_deref(),
        };
        let answer = dialog.ask_in_background();
        self.wait_for_file(answer, Asked::UiLayout);
    }

    /// Check the layout file and save it as the row's value
    /// (`OptionsState::ui_layout_file`, which the game installs as it
    /// starts). A file that does not read as a layout says why on the status
    /// line and changes nothing.
    fn use_ui_layout_file(&mut self, path: &Path) {
        match launcher::read_ui_layout_file(path) {
            Ok(_) => {
                self.options.ui_layout_file = Some(path.to_string_lossy().into_owned());
                self.option_changed(OptionRow::UiLayoutFile);
            }
            Err(e) => self.status = Some(vec![(format!("Not a UI layout: {e}"), WARN)]),
        }
        self.win.request_redraw();
    }

    /// Whether the *Update* button shares *Play online*'s row: while there
    /// is an update (on offer, installing, failed or installed). It takes
    /// half a row rather than a row of its own, which the help box under
    /// the buttons would give up: a whole row cut one help text in three
    /// short of its end.
    fn update_shown(&self) -> bool {
        use legaia_updater::State;
        !matches!(self.updater.state(), State::Checking | State::UpToDate)
    }

    /// The *Update* button beside *Play online*: blue while a newer release
    /// is on offer (`hits` gets it), its progress while it installs. Draws
    /// nothing when there is no update.
    fn update_button(&self, c: &mut Canvas, hits: &mut Vec<(Item, Rect)>) {
        use legaia_updater::State;
        let Some((label, button)) = update_label(&self.updater.state()) else {
            return;
        };
        let r = right_half(ONLINE_INDEX, c.stage.extra_w);
        let label = fit_update_label(c, &label, r.w);
        if let State::Installing(f) = self.updater.state() {
            c.rect(r, BUTTON);
            let done = Rect::new(r.x, r.y, (r.w as f32 * f.clamp(0.0, 1.0)) as i32, r.h);
            c.rect(done, FOCUS);
        } else if !button {
            c.rect(r, BUTTON);
        }
        if !button {
            c.outline(r, ACCENT);
            c.text_centered(r, &label, ACCENT);
            return;
        }
        hits.push((Item::Update, r));
        let focused = self.focus == Item::Update;
        let failed = matches!(self.updater.state(), State::Failed(..));
        // Ringed in the accent even unfocused, so it stands out from the plain
        // buttons; an accent fill stays the focus's alone (beside a focused
        // *Play*, two filled buttons left no telling which held it). A
        // failure rings and letters it in the warning colour. Focused, it
        // takes the focus ring every button does.
        let (bg, ink, ring) = match (failed, focused) {
            (false, true) => (PRIMARY_FOCUS, ON_ACCENT, FOCUS_RING),
            (false, false) => (BUTTON, ACCENT, ACCENT),
            (true, true) => (FOCUS, WARN, FOCUS_RING),
            (true, false) => (BUTTON, WARN, WARN),
        };
        c.rect(r, bg);
        c.outline(r, ring);
        c.text_centered(r, &label, ink);
    }

    /// Follow the updater's thread: redraw while it checks or installs, and
    /// once an update is in, start the new launcher and close this one.
    fn poll_update(&mut self, evl: &ActiveEventLoop) {
        let busy = self.updater.busy();
        if busy || busy != self.update_busy {
            self.win.request_redraw();
        }
        if busy {
            evl.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(200),
            ));
        } else if self.update_busy && self.game.is_none() {
            evl.set_control_flow(ControlFlow::Wait);
        }
        // An install that failed says why at once, and leaves the button
        // that tries again under the hand.
        if self.update_busy
            && !busy
            && let legaia_updater::State::Failed(..) = self.updater.state()
            && self.panel == Panel::Options
        {
            self.focus = Item::Update;
            self.status = None;
        }
        // Declined at the system's question: the offer stays, and the
        // download's text does not.
        if self.update_busy
            && !busy
            && let legaia_updater::State::Available(..) = self.updater.state()
        {
            self.status = Some(vec![(UPDATE_DECLINED.into(), DIM)]);
        }
        self.update_busy = busy;
        if let legaia_updater::State::Installed(v) = self.updater.state() {
            self.updater = legaia_updater::Checker::off();
            // The system's installer replaced the app; it restarts by being
            // opened again (Android usually ends the process first).
            if crate::platform::get().is_some() {
                self.status = Some(vec![(
                    format!("Updated to {v}. Close the app and open it again."),
                    GOOD,
                )]);
            } else {
                self.writer.flush();
                match legaia_updater::relaunch() {
                    Ok(()) => {
                        self.remember_placement();
                        evl.exit();
                    }
                    Err(e) => {
                        self.status = Some(vec![(
                            format!("Updated to {v}. Close the launcher and open it again ({e})."),
                            GOOD,
                        )])
                    }
                }
            }
        }
        if self.focus == Item::Title && !self.resumes() {
            self.focus = Item::Play;
        }
        if self.focus == Item::Update && self.updater.available().is_none() {
            self.focus = Item::Play;
        }
    }

    /// Follow the graphics preparation: redraw as its share grows.
    fn poll_preparing(&mut self, evl: &ActiveEventLoop) {
        let Some((run, shown)) = &mut self.preparing else {
            return;
        };
        match run.percent() {
            Some(p) => {
                if p != *shown {
                    *shown = p;
                    self.win.request_redraw();
                }
                evl.set_control_flow(ControlFlow::WaitUntil(
                    Instant::now() + Duration::from_millis(250),
                ));
            }
            None => {
                self.preparing = None;
                self.win.request_redraw();
                if self.game.is_none() && !self.updater.busy() {
                    evl.set_control_flow(ControlFlow::Wait);
                }
            }
        }
    }

    /// Stop the graphics preparation: the game about to start goes on from
    /// what it has built.
    fn stop_preparing(&mut self) {
        if let Some((run, _)) = self.preparing.take() {
            run.stop();
        }
    }

    /// Install the update on offer, unless a game is running from this
    /// folder.
    fn start_update(&mut self) {
        if self.game.is_some() {
            self.status = Some(vec![(
                "Close the game first: the update replaces it.".into(),
                WARN,
            )]);
            return;
        }
        // It runs from the file the update replaces.
        self.stop_preparing();
        let version = self.updater.available().map(|u| u.version);
        self.updater.install();
        self.status = version.map(|v| {
            vec![(
                format!(
                    "Downloading version {v}. The launcher opens again by itself when it is \
                     installed."
                ),
                DIM,
            )]
        });
    }

    /// Activate the focused control (`dir` steps an option backwards).
    fn activate(&mut self, item: Item, dir: i8, evl: &ActiveEventLoop) {
        self.focus = item;
        match item {
            Item::Update => self.start_update(),
            Item::Play => {
                let session = self.pending_session.clone();
                self.play(evl, false, session.as_deref());
            }
            Item::Title => self.play(evl, false, None),
            Item::Online => self.play(evl, true, None),
            Item::ChooseDisc if dir < 0 => self.step_recent_disc(),
            Item::ChooseDisc => match self.found_disc.clone() {
                Some(found) if self.uses_found_disc() => self.try_disc(&found.path),
                _ => self.browse(),
            },
            Item::Expansion if dir < 0 => self.clear_expansion(),
            Item::Expansion => {
                self.toggle_list_page(Panel::Mods);
            }
            Item::Options => self.show_options(),
            Item::OptFilter => {
                if self.find.is_empty() {
                    self.toggle_changed_only();
                } else {
                    self.find.clear();
                    self.status = None;
                    self.opt_scroll = 0;
                }
            }
            Item::Panel => {
                self.status = None;
                self.panel = match self.panel {
                    Panel::Options => {
                        self.rebind = KeyRebindSession::new(Mapping::load_or_default(Path::new(
                            launcher::INPUT_FILE,
                        )));
                        Panel::Controls
                    }
                    Panel::Controls => Panel::Options,
                    Panel::Recent | Panel::Mods | Panel::Device | Panel::Start => {
                        self.finder = None;
                        self.rebind = KeyRebindSession::new(Mapping::load_or_default(Path::new(
                            launcher::INPUT_FILE,
                        )));
                        Panel::Controls
                    }
                };
            }
            Item::Recent => {
                self.toggle_list_page(Panel::Recent);
            }
            Item::RecentRow(row) => self.activate_recent(row, dir, evl),
            Item::Bind(row) => {
                self.rebind.begin_bind(row);
                self.status = None;
            }
            Item::BindReset if !self.reset_armed => {
                self.reset_armed = true;
                self.status = None;
            }
            Item::BindReset => {
                self.reset_armed = false;
                self.rebind = KeyRebindSession::new(Mapping::default());
                self.save_bindings("Every key is back on its default.".into());
            }
            Item::OptReset if !self.reset_armed => {
                self.reset_armed = true;
                self.status = None;
            }
            Item::OptReset => {
                self.reset_armed = false;
                self.reset_all_options();
            }
            Item::Device => self.open_device_page(),
            Item::DataFolder if dir < 0 => self.step_card(),
            Item::DataFolder if crate::platform::get().is_some() => self.export_saves(),
            Item::DataFolder => self.open_data_folder(),
            Item::Quit => match crate::platform::get() {
                Some(p) => p.leave(),
                None => evl.exit(),
            },
            Item::Opt(OptionRow::UiLayoutFile) if dir >= 0 && self.panel == Panel::Options => {
                self.choose_ui_layout_file();
            }
            Item::Opt(row) => {
                if self.panel != Panel::Options {
                    return;
                }
                // Held by *No enhancements*: the row reads *Original*
                // whatever it is set to, so a step would change a setting
                // with nothing on the screen to show for it.
                if self.settings.switches.retail && row.overridden_by_retail() {
                    self.status = Some(vec![
                        (
                            format!("{} stays as in the original game.", row.label()),
                            WARN,
                        ),
                        (HELD_ROW_FIX.into(), DIM),
                    ]);
                    self.win.request_redraw();
                    return;
                }
                row.adjust(&mut self.options, &mut self.settings, dir);
                self.option_changed(row);
            }
        }
        self.win.request_redraw();
    }

    /// The Controls page is waiting for the key of this rebind row.
    fn awaiting_key(&self) -> Option<u8> {
        match self.rebind.phase() {
            KeyRebindPhase::AwaitingKey { cursor } => Some(cursor),
            _ => None,
        }
    }

    /// A key arrived while the Controls page waits for one: Esc cancels, a
    /// key the game can bind takes the row, any other says why it cannot.
    fn capture_key(&mut self, physical: PhysicalKey) {
        let PhysicalKey::Code(code) = physical else {
            return;
        };
        if code == winit::keyboard::KeyCode::Escape {
            let _ = self.rebind.tick(KeyRebindInput {
                circle: true,
                ..Default::default()
            });
            self.status = None;
            return;
        }
        let name = crate::window::keycode_to_name(code);
        if name.is_empty() {
            self.status = Some(vec![(UNBINDABLE_KEY.to_string(), WARN)]);
            return;
        }
        let before = self.rebind.mapping().clone();
        let events = self.rebind.tick(KeyRebindInput {
            key_pressed: Some(name.to_string()),
            ..Default::default()
        });
        for e in events {
            if let KeyRebindEvent::Bound { button, key, .. } = e {
                let done = bound_message(&before, self.rebind.mapping(), button.name(), &key);
                self.save_bindings(done);
            }
        }
    }

    /// A controller button arrived while the Controls page waits: it takes
    /// the row's controller slot (`KeyRebindSession`'s capture), under the
    /// keys' swap rule.
    fn bind_capture(&mut self, name: &str) {
        let events = self.rebind.tick(KeyRebindInput {
            key_pressed: Some(name.to_string()),
            ..Default::default()
        });
        for e in events {
            if let KeyRebindEvent::Bound {
                button,
                key,
                evicted,
            } = e
            {
                let mut done = format!(
                    "{} is on the controller's {key}.",
                    button_label(button.name())
                );
                if let Some(old) = evicted {
                    done.push_str(&format!(" The button that was there moved to {old}."));
                }
                self.save_bindings(done);
                // The button that bound is still down (`swallow_held`).
                if let Some(pad) = self.pad.as_mut() {
                    pad.swallow_held();
                }
            }
        }
    }

    /// Write the table to the file the game reads, and say what happened.
    fn save_bindings(&mut self, done: String) {
        self.status = Some(vec![
            match self.rebind.mapping().save(Path::new(launcher::INPUT_FILE)) {
                Ok(()) => (done, GOOD),
                Err(e) => (format!("The keys could not be saved: {e:#}"), WARN),
            },
        ]);
    }

    /// Back from the Controls or Recent page to the options; a focus on one
    /// of its rows goes to the button that opened it.
    /// `Esc` or Circle: one level back. The finder returns to the page it
    /// was opened from, any other page to the options; `false` on the
    /// options, the root, where `Esc` quits.
    fn go_back(&mut self) -> bool {
        // A second press armed (*All options back to default*, a reset of
        // the keys, a removal on the Mods page) is taken back first, as the
        // `F12` panel takes back its armed reset before it closes: `Esc`
        // never leaves a page with a question still standing.
        let take_back = self.reset_armed || self.asks_removal();
        self.reset_armed = false;
        self.pending_remove = None;
        if take_back {
            self.status = None;
            return true;
        }
        if self.finder.is_some() && self.finder_from != Panel::Options {
            let from = self.finder_from;
            self.finder = None;
            self.panel = from;
            self.build_recent();
            self.focus = self.first_recent_row();
            self.reveal_recent();
            return true;
        }
        // The first start's page is its first screen: `Esc` quits from it.
        if self.panel == Panel::Start {
            return false;
        }
        // The controllers page opens from a row of the Controls page.
        if self.panel == Panel::Device {
            self.panel = Panel::Controls;
            self.focus = Item::Device;
            return true;
        }
        if self.panel != Panel::Options {
            self.leave_page();
            return true;
        }
        self.clear_filter()
    }

    /// `Esc` or Circle: one level back ([`Self::go_back`]), then from a row
    /// of the option list to the buttons beside it. `false` on the buttons,
    /// where `Esc` quits and Circle does nothing: an `Esc` too many after a
    /// search or a changed setting does not close the launcher.
    fn step_back(&mut self) -> bool {
        if self.go_back() {
            return true;
        }
        let in_list = matches!(self.focus, Item::Opt(_) | Item::OptReset | Item::OptFilter);
        if in_list {
            self.switch_column();
        }
        in_list
    }

    /// List every setting again, the focus where it was; `false` when they
    /// all were.
    fn clear_filter(&mut self) -> bool {
        let filtered = !self.find.is_empty() || self.changed_only.is_some();
        if filtered {
            self.find.clear();
            self.changed_only = None;
            self.status = None;
            self.reveal_focus();
        }
        filtered
    }

    /// Show the settings that were changed alone, or every one again.
    fn toggle_changed_only(&mut self) {
        self.changed_only = match self.changed_only.take() {
            Some(_) => None,
            None => Some(self.changed_rows()),
        };
        self.opt_scroll = 0;
        self.status = None;
    }

    /// The listed rows that are off their default.
    fn changed_rows(&self) -> Vec<OptionRow> {
        launcher::option_rows()
            .iter()
            .map(|(_, r)| *r)
            .filter(|r| !r.is_default(&self.options, &self.settings))
            .collect()
    }

    /// The rows the option list shows: those the typed text finds, those
    /// changed, or all of them.
    fn shown_rows(&self) -> Vec<OptionRow> {
        let all = launcher::option_rows().iter().map(|(_, r)| *r);
        if !self.find.trim().is_empty() {
            return launcher::matching_options(&self.find);
        }
        match &self.changed_only {
            Some(rows) => all.filter(|r| rows.contains(r)).collect(),
            None => all.collect(),
        }
    }

    /// The option list's lines as it is filtered.
    fn shown_lines(&self) -> Vec<Line> {
        let rows = self.shown_rows();
        // Nothing changed: there is nothing to put back.
        let whole = self.find.trim().is_empty() && !rows.is_empty();
        option_lines(&rows, whole)
    }

    fn leave_page(&mut self) {
        self.finder = None;
        // Read off the page being left.
        let button = self.list_button();
        self.panel = Panel::Options;
        match self.focus {
            Item::Bind(_) | Item::BindReset | Item::Device => self.focus = Item::Panel,
            Item::RecentRow(_) => self.focus = button,
            _ => {}
        }
    }

    /// The *Mods* or *Recent* button: that page, from any other one, or the
    /// options when it is open already.
    fn toggle_list_page(&mut self, page: Panel) {
        self.finder = None;
        self.status = None;
        if self.panel == page {
            self.panel = Panel::Options;
        } else {
            // The page first: `build_recent` fills the one that is open.
            self.panel = page;
            self.build_recent();
        }
    }

    /// The *Options* button: the options in the right column, from any page.
    fn show_options(&mut self) {
        self.finder = None;
        self.panel = Panel::Options;
        self.status = None;
    }

    /// Whether the right column shows a list of rows (the Recent page or
    /// the Mods page; both are [`Self::recent`]).
    fn list_page(&self) -> bool {
        matches!(
            self.panel,
            Panel::Recent | Panel::Mods | Panel::Device | Panel::Start
        )
    }

    /// The button that opened the list page on show.
    fn list_button(&self) -> Item {
        match self.panel {
            Panel::Mods => Item::Expansion,
            Panel::Device => Item::Panel,
            Panel::Start => Item::ChooseDisc,
            _ => Item::Recent,
        }
    }

    // --- The disc finder -------------------------------------------------

    /// Whether the help box's first line is a success: what
    /// [`Self::try_card`] and [`Self::try_expansion`] put up when they took
    /// the file.
    fn status_is_good(&self) -> bool {
        self.status
            .as_ref()
            .and_then(|m| m.first())
            .is_some_and(|(_, ink)| *ink == GOOD)
    }

    /// Whether Play can start the game: a disc is in use, or one was
    /// found on a first run (Play then takes it, [`Self::play`]).
    fn can_play(&self) -> bool {
        self.disc.is_some() || self.uses_found_disc()
    }

    /// Whether *Choose disc* takes the disc found on a first run rather than
    /// asking for one.
    fn uses_found_disc(&self) -> bool {
        self.disc.is_none() && self.found_disc.is_some()
    }

    /// A file dialog that never appeared ([`DIALOG_NEVER_SHOWN`]): the
    /// finder for `target` instead, saying why it opened.
    fn dialog_fallback(&mut self, target: FinderTarget) {
        log::warn!("launcher: the desktop file dialog did not open; using the disc finder");
        self.open_finder_for(target);
        if self.finder.is_some() {
            self.status = Some(vec![(
                "This desktop has no file window, so the launcher's own finder opened: \
                 Enter opens a folder or takes a file, Backspace goes up."
                    .into(),
                DIM,
            )]);
        }
        self.win.request_redraw();
    }

    /// Open the disc finder on the Recent page, in the folder of the disc
    /// last used, else Downloads, else the home folder.
    fn open_finder(&mut self) {
        self.open_finder_for(FinderTarget::Disc);
    }

    /// Open the finder on the Recent page to pick `target`, in the folder of
    /// the one used last (else Downloads, else the home folder).
    fn open_finder_for(&mut self, target: FinderTarget) {
        let remembered = match target {
            FinderTarget::Disc => self
                .disc
                .as_ref()
                .map(|d| d.path.as_path())
                .or(self.settings.disc.as_deref()),
            FinderTarget::Card => self.settings.card.as_deref(),
            // A pack folder's pack.toml: start beside the folder.
            FinderTarget::Expansion => self.settings.expansion.as_deref().map(|p| {
                if p.ends_with("pack.toml") {
                    p.parent().unwrap_or(p)
                } else {
                    p
                }
            }),
        };
        self.finder_for = target;
        let start = launcher::disc_finder_start(remembered);
        let Some(dir) = start else {
            self.status = Some(vec![(
                "No home folder to start from. Drop the disc image on this window, or type or \
                 paste its path."
                    .into(),
                WARN,
            )]);
            return;
        };
        if self.finder.is_none() {
            self.finder_from = self.panel;
        }
        self.panel = Panel::Recent;
        self.show_folder(dir);
    }

    /// Show `dir` in the disc finder and focus its first entry.
    fn show_folder(&mut self, dir: PathBuf) {
        self.finder = Some(dir);
        self.status = None;
        self.build_recent();
        // The first folder or image, past the way up.
        self.focus = self
            .recent
            .iter()
            .position(|e| {
                matches!(e.kind, RecentKind::Folder(_) | RecentKind::FinderFile(_))
                    && e.label != FINDER_UP
            })
            .map_or_else(|| self.first_recent_row(), Item::RecentRow);
        self.reveal_recent();
    }

    /// Backspace in the disc finder: the folder above.
    fn finder_up(&mut self) {
        if let Some(up) = self.finder.as_deref().and_then(Path::parent) {
            self.show_folder(up.to_path_buf());
        }
    }

    /// A finder file row's tag, ink and help. For the disc the file is
    /// checked as *Choose disc* would check it, so the disc in use reads
    /// "In use" (as on the Recent page) and another release, or a `.bin` that
    /// is no disc at all, says so before it is picked rather than after.
    fn finder_file_tag(&self, target: FinderTarget, path: &Path) -> (&'static str, Role, String) {
        let (tag, help) = target.file_row();
        if target != FinderTarget::Disc {
            return (tag, GOOD, help.to_string());
        }
        if self.disc.as_ref().is_some_and(|d| d.path == path) {
            return ("In use", GOOD, "The disc Play starts.".to_string());
        }
        if launcher::is_disc_patch_file(path) {
            return (
                "Patch",
                ACCENT,
                "Apply this patch or language pack to a copy of your disc, and play that.".into(),
            );
        }
        match launcher::validate_disc(path) {
            Ok(info) if same_disc_as(self.disc.as_ref(), &info) => (
                "In use",
                GOOD,
                "The disc Play starts (a .cue and its .bin are the same disc).".to_string(),
            ),
            Ok(_) => (tag, GOOD, help.to_string()),
            Err(p) => {
                let tag = match p {
                    DiscProblem::WrongDisc { .. } => "Wrong disc",
                    DiscProblem::OtherRelease { .. } => "Not playable",
                    _ => "Not usable",
                };
                // The row names the file already: the reason and the advice,
                // not the path in front of them.
                let help: Vec<_> = problem_message(&p).into_iter().map(|(m, _)| m).collect();
                (tag, WARN, help.join(" "))
            }
        }
    }

    /// The disc finder's rows for `dir`: the way up, its folders and disc
    /// images, then the places a dump usually is.
    fn build_finder(&mut self, dir: &Path) {
        let mut rows = Vec::new();
        let mut lines = Vec::new();
        let mut row = |entry: RecentEntry, lines: &mut Vec<RecentLine>| {
            lines.push(RecentLine::Row(rows.len()));
            rows.push(entry);
        };
        let target = self.finder_for;
        lines.push(RecentLine::Heading(target.heading()));
        row(RecentEntry::note(&dir.display().to_string()), &mut lines);
        if let Some(up) = dir.parent() {
            row(
                RecentEntry {
                    label: FINDER_UP.to_string(),
                    // The key that does the same from any row: the other
                    // rows' tags say what a row is, and `..` said neither.
                    value: "Backspace".to_string(),
                    value_ink: DIM,
                    help: format!("Go up to {}.", up.display()),
                    kind: RecentKind::Folder(up.to_path_buf()),
                },
                &mut lines,
            );
        }
        match launcher::list_finder_folder(dir, target.extensions()) {
            Ok(entries) if entries.is_empty() => {
                row(RecentEntry::note(target.empty_line()), &mut lines);
            }
            Ok(entries) => {
                for e in entries {
                    let (value, ink, help, kind) = match e.kind {
                        launcher::FolderEntryKind::Folder => (
                            "Folder",
                            DIM,
                            format!(
                                "Open the folder {}. {}; Backspace goes up a folder.",
                                e.name,
                                target.folder_hint()
                            ),
                            RecentKind::Folder(e.path),
                        ),
                        launcher::FolderEntryKind::File => {
                            let (value, ink, help) = self.finder_file_tag(target, &e.path);
                            (value, ink, help, RecentKind::FinderFile(e.path))
                        }
                    };
                    row(
                        RecentEntry {
                            label: e.name,
                            value: value.to_string(),
                            value_ink: ink,
                            help,
                            kind,
                        },
                        &mut lines,
                    );
                }
            }
            Err(e) => {
                row(
                    RecentEntry::note(&format!("This folder cannot be read: {e}")),
                    &mut lines,
                );
            }
        }
        lines.push(RecentLine::Heading("Places"));
        let mut places = launcher::disc_finder_places();
        if target == FinderTarget::Card {
            places.splice(0..0, launcher::card_finder_places());
        }
        for (label, path) in places {
            row(
                RecentEntry {
                    help: format!("Open {}.", path.display()),
                    label,
                    value: String::new(),
                    value_ink: DIM,
                    kind: RecentKind::Folder(path),
                },
                &mut lines,
            );
        }
        self.recent = rows;
        self.recent_lines = lines;
        self.recent_scroll = 0;
    }

    /// The key that starts the game: Enter, or the controller's Start.
    fn play_key(&self) -> String {
        match self.pad_last {
            None => "Enter".into(),
            Some(glyphs) => self.pad_label("Start", glyphs),
        }
    }

    /// The printed label of the controller button bound to the game's
    /// `button`, on a pad with `glyphs`.
    fn pad_label(&self, button: &str, glyphs: legaia_engine_system::gamepad::GlyphSet) -> String {
        let style = legaia_engine_system::gamepad::PadStyle {
            glyphs: self.options.button_pictures.resolve(glyphs),
            space: legaia_engine_system::gamepad::ButtonSpace::Standard,
        };
        self.rebind
            .mapping()
            .prompt_label(button, Some(style))
            .unwrap_or_else(|| button.to_string())
    }

    /// The help box's last line: the keys that work the screen, or the
    /// controller's buttons while one was used last.
    fn key_hint(&self) -> String {
        match self.pad_last {
            None if crate::platform::get().is_some() => mobile::TOUCH_HINT.to_string(),
            None => KEY_HINT.to_string(),
            Some(g) => {
                let hint = pad_key_hint(&self.pad_label("Cross", g), &self.pad_label("Circle", g));
                if self.panel == Panel::Device {
                    format!("Hold: {hint}")
                } else {
                    hint
                }
            }
        }
    }

    // --- The Recent page ------------------------------------------------

    /// Look for a save to continue on the game's own card and card 2.
    fn refresh_saves(&mut self) {
        let own = launcher::own_card_path();
        self.has_saves = launcher::quick_save_path().is_file()
            || !launcher::set_aside_games().is_empty()
            || std::iter::once(own.as_path())
                .chain(self.settings.card.as_deref())
                .any(|card| !launcher::list_saves(card).is_empty());
    }

    /// Rebuild the Recent page's rows from the settings, the cards and the
    /// saves on them.
    fn build_recent(&mut self) {
        if let Some(dir) = self.finder.clone() {
            self.build_finder(&dir);
            return;
        }
        if self.panel == Panel::Mods {
            self.build_mods();
            return;
        }
        if self.panel == Panel::Device {
            self.build_device();
            return;
        }
        if self.panel == Panel::Start {
            self.build_start();
            return;
        }
        let mut rows = Vec::new();
        let mut lines = Vec::new();
        let mut row = |entry: RecentEntry, lines: &mut Vec<RecentLine>| {
            lines.push(RecentLine::Row(rows.len()));
            rows.push(entry);
        };
        // Saves: the game's own card, then card 2, each newest first as far
        // as a card can say. A card keeps no dates; the longest-played save
        // is the one a player left off on.
        let own = launcher::own_card_path();
        let mut groups: Vec<(&'static str, String, Vec<launcher::SaveRow>)> = vec![(
            "Continue your game",
            "your own card".to_string(),
            launcher::list_saves(&own),
        )];
        if let Some(card) = &self.settings.card {
            groups.push((
                "Continue from card 2",
                file_name_of(card),
                launcher::list_saves(card),
            ));
        }
        // The quick-save slot heads the saves: `Page Up` in the game wrote
        // it, and the launcher was the one place it could not be reached.
        let quick = launcher::quick_save_path();
        let quick_row = launcher::quick_save_summary(&quick).map(|(place, age)| RecentEntry {
            label: "Quick save".into(),
            value: if age.is_empty() {
                place
            } else {
                format!("{place} {age}")
            },
            value_ink: DIM,
            help: "Enter starts the game where Page Up last saved it, without the title \
                   screen. Page Down in the game loads it too."
                .into(),
            kind: RecentKind::QuickSave(std::path::absolute(&quick).unwrap_or(quick.clone())),
        });
        // Then the game the player quit, and the ones another was started
        // over.
        let left_off = launcher::left_off_game().and_then(|path| {
            launcher::quick_save_summary(&path).map(|(place, age)| RecentEntry {
                label: "Where you quit".into(),
                value: format!("{place} {age}").trim().to_string(),
                value_ink: DIM,
                help: LEFT_OFF_HELP.into(),
                kind: RecentKind::SetAside(path),
            })
        });
        let set_aside: Vec<RecentEntry> = left_off
            .into_iter()
            .chain(
                launcher::set_aside_games()
                    .into_iter()
                    .map(|(path, place, age)| RecentEntry {
                        label: "Kept game".into(),
                        value: format!("{place} {age}").trim().to_string(),
                        value_ink: DIM,
                        help: SET_ASIDE_HELP.into(),
                        kind: RecentKind::SetAside(path),
                    }),
            )
            .collect();
        for (heading, card_name, mut saves) in groups {
            lines.push(RecentLine::Heading(heading));
            let own_card = heading == "Continue your game";
            if own_card && let Some(q) = quick_row.clone() {
                row(q, &mut lines);
            }
            if own_card {
                for entry in &set_aside {
                    row(entry.clone(), &mut lines);
                }
            }
            if saves.is_empty() && !(own_card && (quick_row.is_some() || !set_aside.is_empty())) {
                row(
                    RecentEntry::note(if heading == "Continue your game" {
                        "No saves yet."
                    } else {
                        "No Legend of Legaia saves on this card."
                    }),
                    &mut lines,
                );
            }
            saves.sort_by_key(|s| std::cmp::Reverse(s.play_time_seconds));
            for save in saves {
                let mut value = save.location.clone();
                let time = save.play_time();
                if !time.is_empty() {
                    if !value.is_empty() {
                        value.push(' ');
                    }
                    value.push_str(&time);
                }
                row(
                    RecentEntry {
                        label: format!("{} Lv {}", save.name, save.level),
                        value,
                        value_ink: DIM,
                        help: format!(
                            "Enter starts the game on this save, without the title screen. {} on \
                             {card_name}.",
                            save.number.map_or_else(
                                || format!("Block {}", save.cell + 1),
                                |n| format!("Save {n:02}")
                            ),
                        ),
                        kind: RecentKind::Save(save),
                    },
                    &mut lines,
                );
            }
        }
        // Discs.
        lines.push(RecentLine::Heading("Discs"));
        let mut discs: Vec<PathBuf> = self.settings.recent_discs.clone();
        if let Some(d) = self.settings.disc.as_ref().filter(|d| !discs.contains(d)) {
            discs.insert(0, d.clone());
        }
        // The disc in use leads; the rest keep newest-first.
        if let Some(cur) = self.disc.as_ref().map(|d| d.path.clone())
            && let Some(i) = discs.iter().position(|p| *p == cur)
        {
            let d = discs.remove(i);
            discs.insert(0, d);
        }
        // Nothing chosen yet but a disc found in the usual folders: it is the
        // one the header names and Play takes, so it is listed here too
        // rather than "No disc chosen yet." under that header.
        let found = self
            .found_disc
            .as_ref()
            .filter(|_| discs.is_empty() && self.uses_found_disc())
            .map(|f| f.path.clone());
        if let Some(path) = found {
            row(
                RecentEntry {
                    label: file_name_of(&path),
                    value: "Found".to_string(),
                    value_ink: GOOD,
                    help: format!(
                        "Found in your folders: Enter uses it, as Play does. {}",
                        path.display()
                    ),
                    kind: RecentKind::Disc(path),
                },
                &mut lines,
            );
        } else if discs.is_empty() {
            row(RecentEntry::note("No disc chosen yet."), &mut lines);
        }
        row(
            RecentEntry {
                label: "Find a disc on this computer...".to_string(),
                value: String::new(),
                value_ink: DIM,
                help: "Look through your folders for the disc image, in a list the arrow keys \
                       and a controller can work."
                    .to_string(),
                kind: RecentKind::FindDisc,
            },
            &mut lines,
        );
        let check = self.disc.is_some().then(|| self.check_row());
        for path in discs {
            let in_use = self.disc.as_ref().is_some_and(|d| d.path == path);
            let (value, ink, help) = if in_use {
                (
                    "In use".to_string(),
                    GOOD,
                    "The disc Play starts. Delete forgets it.".to_string(),
                )
            } else {
                match launcher::validate_disc(&path) {
                    Ok(_) => (
                        "Ready".to_string(),
                        INK,
                        "Enter switches to this disc. Delete forgets it.".to_string(),
                    ),
                    Err(p) => (
                        match p {
                            DiscProblem::Missing(_) | DiscProblem::Moved(_) => "Not found",
                            _ => "Not usable",
                        }
                        .to_string(),
                        WARN,
                        format!("{p} Delete forgets it."),
                    ),
                }
            };
            row(
                RecentEntry {
                    label: file_name_of(&path),
                    value,
                    value_ink: ink,
                    help: format!("{help} {}", path.display()),
                    kind: RecentKind::Disc(path),
                },
                &mut lines,
            );
        }
        if let Some(check) = check {
            row(check, &mut lines);
        }
        // Memory cards.
        lines.push(RecentLine::Heading("Memory cards"));
        let mut cards: Vec<PathBuf> = self.settings.recent_cards.clone();
        if let Some(c) = self.settings.card.as_ref().filter(|c| !cards.contains(c)) {
            cards.insert(0, c.clone());
        }
        for path in cards {
            let mounted = self.settings.card.as_ref() == Some(&path);
            let (value, ink, help) = if mounted {
                (
                    "Card 2".to_string(),
                    GOOD,
                    "Mounted as card 2. Enter or Delete takes it out.".to_string(),
                )
            } else {
                match launcher::inspect_card(&path) {
                    Ok(info) => (
                        format!("{} saves", info.saves),
                        INK,
                        "Enter mounts this card as card 2. Delete forgets it.".to_string(),
                    ),
                    Err(why) => (
                        if path.exists() {
                            "Not usable"
                        } else {
                            "Not found"
                        }
                        .to_string(),
                        WARN,
                        format!("{why} Delete forgets it."),
                    ),
                }
            };
            row(
                RecentEntry {
                    label: file_name_of(&path),
                    value,
                    value_ink: ink,
                    help: format!("{help} {}", path.display()),
                    kind: RecentKind::Card(path),
                },
                &mut lines,
            );
        }
        row(
            RecentEntry {
                label: "Mount a memory card...".to_string(),
                value: String::new(),
                value_ink: DIM,
                help: "Choose an emulator memory card (.mcr, .mcd, .gme, .mcs). Its saves load \
                       and save in place, as card 2."
                    .to_string(),
                kind: RecentKind::NewCard,
            },
            &mut lines,
        );
        self.recent = rows;
        self.recent_lines = lines;
        self.recent_scroll = 0;
    }

    /// Enter, a click: use the row. Right-click, Shift+Enter: the row's
    /// Delete.
    fn activate_recent(&mut self, index: usize, dir: i8, evl: &ActiveEventLoop) {
        if dir < 0 {
            self.forget_recent(index);
            return;
        }
        let Some(entry) = self.recent.get(index) else {
            return;
        };
        match entry.kind.clone() {
            RecentKind::Note => {}
            RecentKind::QuickSave(path) | RecentKind::SetAside(path) => {
                self.play(evl, false, Some(&path))
            }
            RecentKind::FindDisc => self.open_finder(),
            RecentKind::CheckDisc => self.press_check(),
            RecentKind::OpenUrl(url) => self.open_url(url),
            RecentKind::ShowOptions => {
                self.show_options();
                self.focus = Item::Panel;
                self.switch_column();
            }
            RecentKind::ShareReport => self.hand_over_device_report(true),
            RecentKind::CopyReport => self.hand_over_device_report(false),
            RecentKind::DownloadPage => {
                if let Some(p) = crate::platform::get() {
                    p.open_url(mobile::DOWNLOAD_PAGE);
                }
            }
            RecentKind::Folder(dir) => self.show_folder(dir),
            RecentKind::FinderFile(path) => {
                // Taken: back to the options, focused where it shows.
                let taken = match self.finder_for {
                    // The copy is made while the options show; it says when
                    // it is ready.
                    FinderTarget::Disc if launcher::is_disc_patch_file(&path) => {
                        self.try_patch(&path);
                        self.patching.is_some().then_some(Item::Play)
                    }
                    FinderTarget::Disc => {
                        self.try_disc(&path);
                        self.disc
                            .as_ref()
                            .is_some_and(|d| d.path == path)
                            .then_some(Item::Play)
                    }
                    // Each says so in a good first status line when it took
                    // the file.
                    FinderTarget::Card => {
                        self.try_card(&path);
                        self.status_is_good().then_some(Item::DataFolder)
                    }
                    FinderTarget::Expansion => {
                        self.try_expansion(&path);
                        self.status_is_good().then_some(Item::Expansion)
                    }
                };
                match taken {
                    Some(focus) => {
                        self.finder = None;
                        self.panel = Panel::Options;
                        self.focus = focus;
                    }
                    // Not taken: the reason is in the help box, and the
                    // finder keeps the row for the next try.
                    None => self.focus = Item::RecentRow(index),
                }
            }
            RecentKind::Disc(path) => {
                if self.disc.as_ref().is_some_and(|d| d.path == path) {
                    self.status = Some(vec![("This disc is already in use.".into(), DIM)]);
                } else {
                    self.try_disc(&path);
                    self.after_recent_change(Item::Play);
                }
            }
            RecentKind::Card(path) => {
                if self.settings.card.as_ref() == Some(&path) {
                    self.clear_card();
                } else {
                    self.try_card(&path);
                }
                self.after_recent_change(Item::RecentRow(index));
            }
            RecentKind::NewCard => {
                self.browse_card();
                self.after_recent_change(Item::RecentRow(index));
            }
            RecentKind::Pack(path) => {
                self.toggle_pack(&path);
                // The pack changed groups: its row moved, and the focus goes
                // with it, so a second Enter takes it back.
                self.after_recent_change(Item::RecentRow(index));
                self.focus_row_of(&RecentKind::Pack(path));
            }
            RecentKind::AddPack => {
                self.browse_expansion();
                if self.panel == Panel::Mods {
                    self.after_recent_change(Item::RecentRow(index));
                }
            }
            RecentKind::OpenPacksFolder => self.open_packs_folder(),
            RecentKind::Randomize => self.open_randomizer(),
            RecentKind::PatchedDisc(copy) => {
                if self.disc.as_ref().is_some_and(|d| d.path == copy.cue) {
                    self.status = Some(vec![("This patched disc is already in use.".into(), DIM)]);
                } else {
                    self.try_disc(&copy.cue);
                    self.after_recent_change(Item::RecentRow(index));
                }
            }
            RecentKind::Language(offer) => {
                self.use_language(&offer);
                if self.patching.is_none() {
                    self.after_recent_change(Item::RecentRow(index));
                }
            }
            RecentKind::OwnDisc(path) => {
                self.try_disc(&path);
                self.after_recent_change(Item::RecentRow(index));
            }
            RecentKind::RemoveUnusedPatched => {
                self.remove_unused_patched();
                self.after_recent_change(Item::RecentRow(index));
            }
            RecentKind::Save(save) => {
                // In the data directory: a file the game is handed, not a save.
                let file =
                    std::path::absolute("continue.lgsf").unwrap_or_else(|_| "continue.lgsf".into());
                match launcher::write_continue_file(&save.card, save.cell, &file) {
                    Ok(()) => self.play(evl, false, Some(&file)),
                    Err(e) => {
                        self.status =
                            Some(vec![(format!("Could not read that save: {e:#}"), WARN)]);
                    }
                }
            }
        }
    }

    /// Delete, right-click: take a disc or a card off the remembered lists.
    fn forget_recent(&mut self, index: usize) {
        let Some(kind) = self.recent.get(index).map(|e| e.kind.clone()) else {
            return;
        };
        match kind {
            RecentKind::Disc(path) => {
                if self.disc.as_ref().is_some_and(|d| d.path == path) {
                    self.status = Some(vec![(
                        "This is the disc in use. Change disc... replaces it.".into(),
                        DIM,
                    )]);
                    return;
                }
                self.settings.recent_discs.retain(|p| *p != path);
                if self.settings.disc.as_ref() == Some(&path) {
                    self.settings.disc = None;
                }
                // On a phone the disc is the app's own copy: forgetting it
                // gives the room back.
                if crate::platform::get().is_some()
                    && launcher::data_dir().is_some_and(|d| path.starts_with(d))
                {
                    let _ = std::fs::remove_file(&path);
                }
                self.save_settings();
                self.refresh_recent_offer();
            }
            RecentKind::Card(path) => {
                if self.settings.card.as_ref() == Some(&path) {
                    self.clear_card();
                }
                self.settings.recent_cards.retain(|p| *p != path);
                self.save_settings();
            }
            RecentKind::Pack(path) => {
                self.remove_pack(&path);
            }
            RecentKind::PatchedDisc(copy) => {
                self.remove_patched(&copy);
            }
            RecentKind::SetAside(path) => {
                if self.delete_armed.as_ref() != Some(&path) || self.status.is_none() {
                    self.status = Some(vec![(
                        "This deletes the kept game for good. Do the same again to \
                         delete it."
                            .into(),
                        WARN,
                    )]);
                    self.delete_armed = Some(path);
                    return;
                }
                self.delete_armed = None;
                let _ = std::fs::remove_file(&path);
                if self.pending_session.as_ref() == Some(&path) {
                    self.pending_session = None;
                }
                self.status = Some(vec![("The kept game is deleted.".into(), DIM)]);
                self.refresh_saves();
            }
            RecentKind::Save(_)
            | RecentKind::QuickSave(_)
            | RecentKind::NewCard
            | RecentKind::Note
            | RecentKind::FindDisc
            | RecentKind::CheckDisc
            | RecentKind::OpenUrl(_)
            | RecentKind::ShowOptions
            | RecentKind::Folder(_)
            | RecentKind::FinderFile(_)
            | RecentKind::AddPack
            | RecentKind::OpenPacksFolder
            | RecentKind::Randomize
            | RecentKind::OwnDisc(_)
            | RecentKind::Language(_)
            | RecentKind::ShareReport
            | RecentKind::CopyReport
            | RecentKind::DownloadPage
            | RecentKind::RemoveUnusedPatched => return,
        }
        // The question is about this row: the focus stays on it for the
        // second press.
        if self.asks_removal() {
            return;
        }
        self.after_recent_change(self.list_button());
    }

    /// Rows changed: rebuild them and keep the focus on `want` when it is
    /// still there, on the nearest row that does something when a note took
    /// its place, else on the page's button.
    fn after_recent_change(&mut self, want: Item) {
        self.build_recent();
        self.focus = match want {
            Item::RecentRow(i) => {
                let acts = |e: &RecentEntry| e.kind != RecentKind::Note;
                let after = (i..self.recent.len()).find(|&r| acts(&self.recent[r]));
                let before = || (0..i.min(self.recent.len())).rfind(|&r| acts(&self.recent[r]));
                after
                    .or_else(before)
                    .map_or(self.list_button(), Item::RecentRow)
            }
            _ => want,
        };
    }

    /// Put the focus on the list row that is `kind`, when there is one.
    fn focus_row_of(&mut self, kind: &RecentKind) {
        if let Some(row) = self.recent.iter().position(|e| e.kind == *kind) {
            self.focus = Item::RecentRow(row);
        }
        self.reveal_focus();
    }

    /// The first row of the Recent page that does something.
    fn first_recent_row(&self) -> Item {
        self.recent
            .iter()
            .position(|e| e.kind != RecentKind::Note)
            .map_or(self.list_button(), Item::RecentRow)
    }

    /// Scroll the Recent page so the focused row is in view, with its
    /// heading when it opens a group.
    fn reveal_recent(&mut self) {
        let Item::RecentRow(row) = self.focus else {
            return;
        };
        let Some(idx) = self
            .recent_lines
            .iter()
            .position(|l| *l == RecentLine::Row(row))
        else {
            return;
        };
        let top = if idx > 0 && matches!(self.recent_lines[idx - 1], RecentLine::Heading(_)) {
            idx - 1
        } else {
            idx
        };
        let shown = self.lines_shown();
        let max = self.recent_lines.len().saturating_sub(shown);
        self.recent_scroll = if top < self.recent_scroll {
            top
        } else if idx >= self.recent_scroll + shown {
            idx + 1 - shown
        } else {
            self.recent_scroll
        }
        .min(max);
    }

    /// `Delete` (or `Backspace` with nothing typed) on an option row: put
    /// that row back on its first-start value.
    fn reset_focused(&mut self) {
        if self.focus == Item::Expansion {
            self.clear_expansion();
            return;
        }
        if self.focus == Item::DataFolder {
            self.clear_card();
            return;
        }
        if self.focus == Item::Play
            && let Some(pending) = self.pending_session.take()
        {
            // The game the player quit, or that stopped, is put away, not
            // deleted: this is one press, and it may be hours of play.
            if Self::is_left_off(&pending)
                || (Self::is_crash_copy(&pending) && crate::platform::get().is_none())
            {
                self.status = Some(vec![match launcher::set_aside_kept(&pending) {
                    Ok(()) => (PUT_AWAY.into(), DIM),
                    Err(e) => (format!("The game could not be put away: {e}"), WARN),
                }]);
                self.refresh_saves();
                self.win.request_redraw();
                return;
            }
            // A dropped file is the player's own and stays.
            self.status = Some(vec![(
                "Session forgotten: Play starts at the title screen.".into(),
                DIM,
            )]);
            self.win.request_redraw();
            return;
        }
        if let Item::RecentRow(i) = self.focus {
            self.forget_recent(i);
            return;
        }
        if let Item::Opt(row) = self.focus
            && self.panel == Panel::Options
            && !row.is_default(&self.options, &self.settings)
        {
            row.reset(&mut self.options, &mut self.settings);
            self.option_changed(row);
        }
    }

    /// Log and store a row the player just changed.
    fn option_changed(&mut self, row: OptionRow) {
        log::info!(
            "launcher: {} -> {}",
            row.label(),
            row.value(&self.options, &self.settings)
        );
        self.status = None;
        if row == OptionRow::Theme {
            self.resolve_theme();
            self.atlas = None;
            self.upload_font();
        }
        // The preset is one switch over both files.
        let options = row == OptionRow::Preset || row.is_game_option();
        let settings = row == OptionRow::Preset || !row.is_game_option();
        let handed_over = self.writer.write(
            options.then_some(&self.options),
            self.settings_file
                .as_deref()
                .filter(|_| settings)
                .map(|f| (&self.settings, f)),
        );
        if !handed_over {
            if options {
                self.save_options();
            }
            if settings {
                self.save_settings();
            }
        }
    }

    /// Whether *Play* continues a game rather than opening the title, so
    /// *Title screen* stands beside it.
    fn resumes(&self) -> bool {
        self.disc.is_some() && self.pending_session.is_some()
    }

    /// Every focusable control in Up / Down order.
    fn order(&self) -> Vec<Item> {
        // The *Update* button after *Play online*, the row they share.
        let update = self.updater.available().is_some();
        let mut v = Vec::new();
        for b in BUTTONS {
            v.push(b);
            if b == Item::Play && self.resumes() {
                v.push(Item::Title);
            }
            if update && b == Item::Online {
                v.push(Item::Update);
            }
        }
        match self.panel {
            Panel::Options => {
                v.push(Item::OptFilter);
                v.extend(self.shown_rows().into_iter().map(Item::Opt));
                if self.shown_lines().contains(&Line::ResetAll) {
                    v.push(Item::OptReset);
                }
            }
            Panel::Controls => {
                v.extend((0..BIND_ROWS).map(Item::Bind));
                v.push(Item::BindReset);
                v.push(Item::Device);
            }
            Panel::Recent | Panel::Mods | Panel::Device | Panel::Start => v.extend(
                self.recent
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.kind != RecentKind::Note)
                    .map(|(i, _)| Item::RecentRow(i)),
            ),
        }
        v
    }

    fn step_focus(&mut self, delta: i32) {
        let order = self.order();
        let n = order.len() as i32;
        let cur = order.iter().position(|i| *i == self.focus).unwrap_or(0) as i32;
        self.focus = order[((cur + delta).rem_euclid(n)) as usize];
        self.status = None;
        self.reveal_focus();
    }

    /// Move the focus `delta` rows of the option list or of a list page
    /// (the saves, the packs, a folder), stopping at the list's ends (Page
    /// Up / Page Down / Home / End).
    fn step_option(&mut self, delta: i32) {
        let rows: Vec<Item> = if self.list_page() {
            let mut rows = self.order();
            rows.retain(|i| matches!(i, Item::RecentRow(_)));
            rows
        } else if self.panel == Panel::Options {
            self.shown_rows().into_iter().map(Item::Opt).collect()
        } else {
            return;
        };
        let n = rows.len() as i32;
        if n == 0 {
            return;
        }
        let cur = match rows.iter().position(|i| *i == self.focus) {
            Some(i) => i as i32,
            None if matches!(self.focus, Item::Opt(_)) => 0,
            None if delta < 0 => n,
            None => -1,
        };
        self.focus = rows[(cur + delta).clamp(0, n - 1) as usize];
        self.status = None;
        self.reveal_focus();
    }

    /// Scroll the option list so the focused row is in view.
    fn reveal_focus(&mut self) {
        if self.list_page() {
            self.reveal_recent();
        }
        let want = match self.focus {
            Item::Opt(row) => Line::Row(row),
            Item::OptReset => Line::ResetAll,
            _ => return,
        };
        let lines = self.shown_lines();
        if let Some(idx) = lines.iter().position(|l| *l == want) {
            self.opt_scroll = scroll_to_reveal(&lines, self.opt_scroll, idx, self.lines_shown());
        }
    }

    /// Scroll the option list by `lines` (negative is up), clamped.
    fn scroll_options(&mut self, lines: i32) {
        if self.list_page() {
            let max = self.recent_lines.len().saturating_sub(self.lines_shown()) as i32;
            self.recent_scroll = (self.recent_scroll as i32 + lines).clamp(0, max) as usize;
            return;
        }
        let max = self.shown_lines().len().saturating_sub(self.lines_shown()) as i32;
        self.opt_scroll = (self.opt_scroll as i32 + lines).clamp(0, max) as usize;
    }

    /// Tab: jump between the button column and the option rows, back to
    /// where the focus was in that column when it last left it (the first
    /// option or key row, and *Play*, before then).
    fn switch_column(&mut self) {
        let order = self.order();
        let usable = |i: &Item| order.contains(i);
        self.focus = match self.focus {
            right @ (Item::Opt(_)
            | Item::OptReset
            | Item::OptFilter
            | Item::Bind(_)
            | Item::BindReset
            | Item::RecentRow(_)) => {
                self.left_at.1 = Some(right);
                Some(self.left_at.0)
                    .filter(usable)
                    .or_else(|| order.iter().copied().find(|i| BUTTONS.contains(i)))
                    .unwrap_or(Item::Play)
            }
            button => {
                self.left_at.0 = button;
                let first = match self.panel {
                    Panel::Options => self
                        .shown_rows()
                        .first()
                        .map_or(Item::OptFilter, |r| Item::Opt(*r)),
                    Panel::Controls => Item::Bind(0),
                    Panel::Recent | Panel::Mods | Panel::Device | Panel::Start => {
                        self.first_recent_row()
                    }
                };
                // A row of the other page (the panel switched since) or one
                // that is gone does not count.
                self.left_at.1.filter(usable).unwrap_or(first)
            }
        };
        self.reveal_focus();
    }

    // --- Drawing --------------------------------------------------------

    fn stage(&self) -> Stage {
        let size = self.win.surface_size();
        match self.touch_stage(size) {
            Some(st) => st,
            None => stage_for(size),
        }
    }

    /// How many list lines the right panel shows in the window as it is.
    fn lines_shown(&self) -> usize {
        let extra = self.stage().extra;
        if self.panel == Panel::Options {
            option_lines_shown(extra)
        } else {
            visible_lines(extra)
        }
    }

    /// Lay the screen out; `hits` gets each control's stage rectangle.
    fn layout(&self, c: &mut Canvas, hits: &mut Vec<(Item, Rect)>) {
        // Header band.
        c.fill_surface(BODY);
        // The header band runs edge to edge and up to the window's top: the
        // stage scales by whole steps, so a large window centres it with
        // margins, and a band drawn only across the stage stopped short of
        // them (and floated under a dark strip above). A squeezed stage
        // starts `sq` rows above the surface, so the title moves down half
        // as far as the band shrinks.
        let sq = c.stage.squeeze;
        c.band_to_top(HEADER_H, BAND);
        c.full_width(HEADER_H, 1, RULE);
        c.text_scaled(PAD, 7 + sq / 2, TITLE, ACCENT, 2);
        let key_hint = self.key_hint();
        let head = header_right(
            c,
            &key_hint,
            self.updater.is_latest(),
            self.preparing.as_ref().map(|(_, p)| *p),
        );
        c.text(head.version.0, head.version.1, &head.version_text, FAINT);
        c.text(head.hint.0, head.hint.1, &key_hint, DIM);

        self.disc_card(c);

        // Left column: the buttons, with the *Update* button beside *Play
        // online* while there is an update.
        let split = Split {
            play: self.resumes(),
            online: self.update_shown(),
        };
        self.update_button(c, hits);
        let more = self.settings.expansion_stack.len();
        let set_bad = self.set_report.as_ref().is_some_and(|r| !r.ok());
        let expansion_label = match &self.expansion {
            None => "Mods".to_string(),
            Some(Ok(info)) if info.playable() && !set_bad => format!("Mods: {} on", more + 1),
            Some(_) => "Mods: error".to_string(),
        };
        // The button of the page on show.
        let page = match self.panel {
            Panel::Options => Item::Options,
            Panel::Mods => Item::Expansion,
            Panel::Controls | Panel::Device => Item::Panel,
            Panel::Start => Item::ChooseDisc,
            Panel::Recent => Item::Recent,
        };
        let extra_w = c.stage.extra_w;
        let title = split
            .play
            .then(|| (&Item::Title, right_half(PLAY_INDEX, extra_w)));
        let buttons = BUTTONS
            .iter()
            .enumerate()
            .map(|(i, item)| (item, button_rect(i, extra_w, split)));
        for (item, r) in buttons.chain(title) {
            hits.push((*item, r));
            let focused = self.focus == *item;
            let enabled = self.patching.is_none()
                && (!matches!(item, Item::Play | Item::Online) || self.can_play());
            let (bg, ink) = match (*item == Item::Play, enabled, focused) {
                // Unfocused, Play keeps its accent in the label only: an accent
                // fill a shade off the focused one read as the focus itself
                // while the hand was on another button.
                (true, true, false) => (BUTTON, ACCENT),
                (true, true, true) => (PRIMARY_FOCUS, ON_ACCENT),
                (_, false, f) => (if f { FOCUS } else { BUTTON }, FAINT),
                (false, true, true) => (FOCUS, INK),
                (false, true, false) => (BUTTON, INK),
            };
            c.rect(r, bg);
            if *item == page {
                // Marked as the focused row of a list is: the page's button.
                c.rect(Rect::new(r.x, r.y, 3, r.h), ACCENT);
            }
            if focused {
                c.outline(r, FOCUS_RING);
            }
            let label = match item {
                Item::Play if split.play => "Resume game",
                Item::Play => "Play",
                Item::Title => "Title screen",
                Item::Online => "Play online",
                Item::ChooseDisc => {
                    if self.disc.is_some() {
                        "Change disc..."
                    } else if self.found_disc.is_some() {
                        "Use this disc"
                    } else {
                        "Choose disc..."
                    }
                }
                Item::Options => "Options",
                Item::Panel => "Controls",
                Item::Recent if self.has_saves => "Continue",
                Item::Recent => "Recent",
                Item::Expansion => &expansion_label,
                Item::DataFolder if crate::platform::get().is_some() => "Back up",
                Item::DataFolder => "Saves folder",
                Item::Quit => "Quit",
                Item::Opt(_)
                | Item::OptReset
                | Item::OptFilter
                | Item::Bind(_)
                | Item::BindReset
                | Item::Device
                | Item::RecentRow(_)
                | Item::Update => "",
            };
            let label = fit_button_label(c, label, r.w);
            c.text_centered(r, &label, ink);
        }

        // Left column, below the buttons: help for the focused control.
        let help = help_rect(&c.stage);
        c.rect(help, CARD);
        let lines = self.help_lines();
        let hl = help_layout(c, &lines, self.failure_report.is_some());
        let index = self.section_index(c);
        // The *UI layout* row pictures its presets under its help.
        let text_bottom = if self.shows_ui_layouts() {
            let room = index.as_ref().map_or(help.h, |x| x.top - help.y);
            let above = Rect::new(help.x, help.y, help.w, room);
            ui_layout_previews(c, above, self.options.ui_layout)
        } else {
            hl.bottom
        };
        if let Some(index) = &index {
            self.draw_section_index(c, help, index);
        }
        let mut y = help.y + 6;
        'outer: for (wrapped, ink) in &hl.lines {
            for l in wrapped {
                if y + 12 > hl.bottom.min(text_bottom) {
                    break 'outer;
                }
                c.text(help.x + 6, y, l, *ink);
                y += 12;
            }
            y += 3;
        }
        // The key reminder sits in the header ([`header_right`]); the box's
        // last line is kept only for the failure report's copy hint.
        if hl.footer {
            let hint = if crate::platform::get().is_some() {
                mobile::SHARE_REPORT_HINT
            } else {
                COPY_REPORT_HINT
            };
            c.text(help.x + 6, help.y + help.h - 14, hint, FAINT);
        }

        // Right column.
        let panel = panel_rect(&c.stage);
        c.rect(panel, CARD);
        match self.panel {
            Panel::Options => self.options_panel(c, panel, hits),
            Panel::Controls => self.controls_panel(c, panel, hits),
            Panel::Recent | Panel::Mods | Panel::Device | Panel::Start => {
                self.recent_panel(c, panel, hits)
            }
        }
    }

    /// Whether the help box pictures the *UI layout* presets.
    fn shows_ui_layouts(&self) -> bool {
        self.status.is_none()
            && self.panel == Panel::Options
            && self.focus == Item::Opt(OptionRow::UiLayout)
    }

    /// The index of the option list's sections, at the foot of a help box
    /// with room for it under the help text: a window larger than the base
    /// one, whose box would otherwise stand mostly empty beside a list that
    /// still scrolls. A click on a section goes to it.
    fn section_index(&self, c: &Canvas) -> Option<SectionIndex> {
        if self.panel != Panel::Options || self.failure_report.is_some() {
            return None;
        }
        let help = help_rect(&c.stage);
        let hints = c.wrap(&self.index_hint(), help.w - 12);
        let names: Vec<&'static str> = launcher::sections().collect();
        // Two columns where the names fit side by side, so the index stays
        // low and leaves the text its room.
        let cols = if help.w >= 2 * INDEX_COLUMN_W { 2 } else { 1 };
        let per_col = names.len().div_ceil(cols) as i32;
        let h = (per_col + 1) * ROW_PITCH + 4 + hints.len() as i32 * 12 + 4;
        let top = help.y + help.h - h;
        // The same room above the index whatever the help says, so it does
        // not come and go as the focus walks the list.
        let mut above = INDEX_TEXT_ROOM;
        if self.shows_ui_layouts() {
            above += UI_PREVIEW_ROOM;
        }
        if top - help.y < above {
            return None;
        }
        let msg = help_layout(c, &self.help_lines(), false);
        let lines: i32 = msg.lines.iter().map(|(l, _)| l.len() as i32).sum();
        if help.y + 6 + lines * 12 + 3 * msg.lines.len() as i32 > top {
            return None;
        }
        let rows = names
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                let w = (help.w - 8) / cols as i32;
                let (col, row) = (i as i32 / per_col, i as i32 % per_col);
                let (x, y) = (help.x + 4 + col * w, top + (row + 1) * ROW_PITCH);
                (Rect::new(x, y, w, ROW_PITCH), name)
            })
            .collect();
        Some(SectionIndex { top, rows, hints })
    }

    /// The keys that move round the list, under the index.
    fn index_hint(&self) -> String {
        match self.pad_last {
            None => "Shift+Up/Down: next section. Shift+Delete: reset it.".into(),
            Some(g) => format!(
                "{} / {}: the section before or after.",
                self.pad_label("L2", g),
                self.pad_label("R2", g)
            ),
        }
    }

    fn draw_section_index(&self, c: &mut Canvas, help: Rect, index: &SectionIndex) {
        c.rect(
            Rect::new(help.x + 4, index.top, help.w - 8, ROW_PITCH - 1),
            BAND,
        );
        c.text(help.x + 8, index.top, "Sections", ACCENT);
        let here = match self.focus {
            Item::Opt(row) => launcher::group_of(row),
            _ => "",
        };
        for (r, name) in &index.rows {
            let changed = launcher::OPTION_ROWS
                .iter()
                .filter(|(_, row)| {
                    launcher::group_of(*row) == *name
                        && !row.is_default(&self.options, &self.settings)
                })
                .count();
            let hovered = self.hover_section == Some(*name);
            if hovered {
                c.rect(*r, BUTTON);
            }
            let ink = if hovered || here == *name { INK } else { DIM };
            if here == *name {
                c.rect(Rect::new(r.x, r.y, 2, r.h), ACCENT);
            }
            // How many of its rows are off their default, with the list's
            // own mark for one.
            let mut room = r.w - 12;
            if changed > 0 {
                let note = changed.to_string();
                let x = r.x + r.w - 8 - c.width(&note);
                c.text(x, r.y, &note, ACCENT);
                c.rect(Rect::new(x - 7, r.y + 4, 3, 3), ACCENT);
                room = x - 9 - (r.x + 6);
            }
            c.text(r.x + 6, r.y, &c.ellipsize_right(name, room), ink);
        }
        let foot = index.rows.iter().map(|(r, _)| r.y + r.h).max();
        let mut y = foot.unwrap_or(index.top) + 4;
        for l in &index.hints {
            c.text(help.x + 6, y, l, FAINT);
            y += 12;
        }
    }

    /// The index section under the cursor.
    fn section_under_cursor(&self) -> Option<&'static str> {
        let (cx, cy) = self.cursor?;
        let st = self.stage();
        let (x, y) = st.stage_point((cx as i32, cy as i32));
        let index = self.section_index(&self.canvas(st))?;
        index
            .rows
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
            .map(|(_, name)| name)
    }

    /// Put the focus on the first row of section `name`, at the top of the
    /// list.
    fn go_to_section(&mut self, name: &str) {
        let Some(i) = launcher::option_rows()
            .iter()
            .position(|(h, _)| *h == Some(name))
        else {
            return;
        };
        self.clear_filter();
        self.status = None;
        self.focus = Item::Opt(launcher::option_rows()[i].1);
        self.scroll_to_focused_section();
    }

    /// Scroll the focused row's heading to the top of the list, so its
    /// section's rows are the ones on show.
    fn scroll_to_focused_section(&mut self) {
        let Item::Opt(row) = self.focus else { return };
        let lines = self.shown_lines();
        if let Some(i) = lines.iter().position(|l| *l == Line::Row(row)) {
            let max = lines.len().saturating_sub(self.lines_shown());
            self.opt_scroll = i.saturating_sub(1).min(max);
        }
    }

    /// Shift+Up / Shift+Down, L2 / R2: the section before or after.
    fn step_section(&mut self, dir: i32) {
        if self.panel != Panel::Options {
            return;
        }
        let rows = self.shown_rows();
        if rows.is_empty() {
            return;
        }
        let cur = match self.focus {
            Item::Opt(r) => rows.iter().position(|o| *o == r),
            _ => None,
        };
        self.status = None;
        self.focus = Item::Opt(rows[launcher::section_step(&rows, cur, dir)]);
        self.scroll_to_focused_section();
    }

    /// Shift+Delete: every row of the focused section back on its default.
    fn reset_section(&mut self) {
        let Item::Opt(focused) = self.focus else {
            return;
        };
        let name = launcher::group_of(focused);
        let changed = launcher::reset_section(name, &mut self.options, &mut self.settings);
        self.status = None;
        for row in &changed {
            self.option_changed(*row);
            // A file that would not save says so; its message stays.
            if self.status.is_some() {
                return;
            }
        }
        let n = changed.len();
        self.status = Some(vec![match n {
            0 => (format!("{name}: already on its defaults."), DIM),
            1 => (format!("{name}: 1 setting back on its default."), GOOD),
            n => (
                format!("{name}: {n} settings back on their defaults."),
                GOOD,
            ),
        }]);
    }

    /// The *All options back to default* row, pressed twice: every option
    /// row on its first-start value, each stored as a change of its own.
    fn reset_all_options(&mut self) {
        let changed = launcher::reset_all(&mut self.options, &mut self.settings);
        self.status = None;
        for row in &changed {
            self.option_changed(*row);
            // A file that would not save says so; its message stays.
            if self.status.is_some() {
                return;
            }
        }
        self.status = Some(vec![match changed.len() {
            0 => ("Every option is already on its default.".into(), DIM),
            1 => ("1 option is back on its default.".into(), GOOD),
            n => (format!("{n} options are back on their defaults."), GOOD),
        }]);
    }

    /// Whether letters look for a setting: the options are on show, and the
    /// focus is on them or a disc is already in use. Before that they start a
    /// disc path, the way in with no file dialog.
    fn letters_find(&self) -> bool {
        self.panel == Panel::Options && (self.disc.is_some() || matches!(self.focus, Item::Opt(_)))
    }

    /// Letters typed at the option list: it shows the settings they name
    /// ([`launcher::matching_options`]) with the focus on the best of them
    /// ([`launcher::find_option`]). `old` is what was typed just before.
    /// A path's first characters (`/`, `C:`) go to the disc path instead:
    /// `false` then, with those characters in [`Self::typed`].
    fn find_typed(&mut self, old: String, text: &str) -> bool {
        let path_like = |s: &str| s.starts_with(['/', '\\', '~', '"', '\'', '.']);
        if old.is_empty() && path_like(text) {
            return false;
        }
        if old.len() == 1 && text.starts_with(':') {
            self.typed = old;
            return false;
        }
        self.find = old + text;
        self.find_at = Instant::now();
        self.find_done = false;
        self.look_for_setting();
        true
    }

    fn look_for_setting(&mut self) {
        self.status = None;
        self.opt_scroll = 0;
        if self.find.trim().is_empty() {
            self.reveal_focus();
            return;
        }
        let rows = self.shown_rows();
        let best = launcher::find_option(&self.find, 0)
            .map(|i| launcher::option_rows()[i].1)
            .filter(|r| rows.contains(r))
            .or(rows.first().copied());
        match best {
            Some(row) => {
                self.focus = Item::Opt(row);
                self.reveal_focus();
            }
            None => {
                self.focus = Item::OptFilter;
                let none = format!("No setting matches \"{}\".", self.find.trim());
                self.status = Some(vec![
                    (none, WARN),
                    (
                        launcher::page_for(&self.find)
                            .unwrap_or("Try a word such as slow, dark, bars or volume.")
                            .into(),
                        DIM,
                    ),
                    ("Esc shows every setting.".into(), DIM),
                ]);
            }
        }
    }

    /// The canvas the screen lays out on at stage `st`.
    fn canvas(&self, stage: Stage) -> Canvas<'_> {
        Canvas {
            palette: legaia_app_theme::palette(self.dark),
            font: &self.font,
            solid: self.solid,
            condense: !self.disc_font,
            plain_dy: self.plain_dy,
            row_lift: self.row_lift,
            stage,
            draws: Vec::new(),
            list_mark: 0,
        }
    }

    fn disc_card(&self, c: &mut Canvas) {
        let card = Rect::new(PAD, 54, c.stage.width() - 2 * PAD, 46);
        c.rect(card, CARD);
        let (accent, head) = match (&self.disc, &self.problem) {
            (Some(d), _) => (
                if self.disc_is_damaged() { WARN } else { GOOD },
                format!(
                    "Legend of Legaia ({}{}) - {}{}",
                    d.version().name(),
                    match d.text {
                        launcher::DiscText::Release
                            if launcher::patched_dir().is_some_and(|p| d.path.starts_with(p)) =>
                        {
                            ", patched".into()
                        }
                        launcher::DiscText::Release => String::new(),
                        launcher::DiscText::Patched => ", patched".into(),
                        launcher::DiscText::Translated(l) => format!(", {}", l.english),
                    },
                    if self.disc_is_damaged() {
                        "damaged copy"
                    } else {
                        "ready"
                    },
                    if d.path != d.bin && d.text == launcher::DiscText::Release {
                        " (from the .cue)"
                    } else {
                        ""
                    }
                ),
            ),
            (None, Some(DiscProblem::NotSet)) | (None, None) => {
                (ACCENT, "Choose your Legend of Legaia disc image".into())
            }
            // The remembered disc broke: say so, not "that file".
            (None, Some(p)) => (
                WARN,
                remembered_headline(p)
                    .filter(|_| {
                        self.settings.disc.is_some()
                            && self.settings.disc.as_deref() == problem_path(p)
                    })
                    .unwrap_or_else(|| problem_headline(p)),
            ),
        };
        let (accent, head) = match (&self.disc, &self.found_disc) {
            // The disc used last time moved, and turned up elsewhere.
            (None, Some(_))
                if matches!(
                    self.problem,
                    Some(DiscProblem::Missing(_) | DiscProblem::Moved(_))
                ) =>
            {
                (ACCENT, "Found your disc in another folder".to_string())
            }
            // The release it is, as the ready headline names it.
            (None, Some(found)) => (
                ACCENT,
                format!(
                    "Found your disc: Legend of Legaia ({})",
                    found.version().name()
                ),
            ),
            _ => (accent, head),
        };
        // A path being typed after one that failed is not the one refused.
        let (accent, head) = if self.disc.is_none() && !self.typed.is_empty() && !self.typed_tried {
            (ACCENT, TYPED_PATH_HEAD.to_string())
        } else {
            (accent, head)
        };
        c.rect(Rect::new(card.x, card.y, 3, card.h), accent);
        c.text(card.x + 10, card.y + 6, "Disc", FAINT);
        let tx = card.x + 10 + c.width("Disc") + 10;
        c.text(tx, card.y + 6, &head, accent);
        let inner = card.x + card.w - 8 - tx;
        // The mounted memory card, at the end of the headline: the main
        // screen said nothing of it, so whether the next game would see the
        // emulator's saves took a trip to *Saves folder* or *Recent*.
        if let Some((badge, ink)) = card_badge(self.card.as_ref()) {
            let room = inner - c.width(&head) - 16;
            if room >= c.width(CARD_BADGE_MIN) {
                let shown = c.ellipsize_middle(&badge, room);
                c.text(
                    card.x + card.w - 8 - c.width(&shown),
                    card.y + 6,
                    &shown,
                    ink,
                );
            }
        }
        let (line, ink) = if !self.typed.is_empty() {
            (format!("Path: {}_", self.typed), ACCENT)
        } else if let Some(d) = self.disc.as_ref().or(self.found_disc.as_ref()) {
            (d.path.display().to_string(), DIM)
        } else {
            match &self.problem {
                Some(DiscProblem::NotSet) | None if crate::platform::get().is_some() => {
                    (mobile::FIRST_RUN_CARD.into(), DIM)
                }
                Some(DiscProblem::NotSet) | None => (FIRST_RUN_CARD.into(), DIM),
                Some(p) => match problem_path(p) {
                    Some(path) => (path.display().to_string(), DIM),
                    None => (p.to_string(), WARN),
                },
            }
        };
        // A path keeps its end (the file name); a sentence wraps.
        let is_path = !self.typed.is_empty()
            || self.disc.is_some()
            || self.found_disc.is_some()
            || self
                .problem
                .as_ref()
                .is_some_and(|p| problem_path(p).is_some());
        // A chosen file reads as its name, then the folder it is in.
        if is_path && self.typed.is_empty() {
            let p = Path::new(&line);
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| line.clone());
            c.text(tx, card.y + 18, &c.ellipsize_middle(&name, inner), INK);
            if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                let folder = short_folder(dir);
                let shown = format!("in {}", c.ellipsize_left(&folder, inner - c.width("in ")));
                c.text(tx, card.y + 30, &shown, FAINT);
            }
            return;
        }
        let lines = if is_path {
            vec![c.ellipsize_left(&line, inner)]
        } else {
            c.wrap(&line, inner)
        };
        for (i, l) in lines.iter().take(2).enumerate() {
            c.text(tx, card.y + 18 + i as i32 * 12, l, ink);
        }
    }

    /// The line over the option list ([`Item::OptFilter`]): the text being
    /// looked for and how many settings it finds, or how to look and
    /// whether every setting is listed.
    fn filter_row(&self, c: &mut Canvas, panel: Rect, y: i32, hits: &mut Vec<(Item, Rect)>) {
        let r = Rect::new(panel.x + 4, y - 1, panel.w - 14, ROW_PITCH);
        hits.push((Item::OptFilter, r));
        let focused = self.focus == Item::OptFilter;
        if focused {
            c.focus_row(r);
        }
        let right = panel.x + panel.w - 16;
        let (value, ink) = if !self.find.is_empty() {
            (format!("{} found", self.shown_rows().len()), DIM)
        } else if self.changed_only.is_some() {
            ("Changed only".to_string(), ACCENT)
        } else {
            match self.changed_rows().len() {
                0 => ("All".to_string(), DIM),
                n => (format!("All ({n} changed)"), DIM),
            }
        };
        let value = if focused && self.find.is_empty() {
            format!("< {value} >")
        } else {
            value
        };
        let vx = right - c.width(&value);
        c.text(vx, y, &value, ink);
        let room = vx - 8 - (panel.x + 10);
        if !self.find.is_empty() {
            // The end of a long text is what is being typed.
            let text = c.ellipsize_left(&format!("Find: {}_", self.find), room);
            c.text(panel.x + 10, y, &text, ACCENT);
            return;
        }
        let label = if self.pad_last.is_some() || crate::platform::get().is_some() {
            "Settings shown"
        } else {
            "Type to find a setting"
        };
        let label = if c.width(label) <= room {
            label
        } else {
            "Type to find"
        };
        c.text(panel.x + 10, y, label, FAINT);
    }

    fn options_panel(&self, c: &mut Canvas, panel: Rect, hits: &mut Vec<(Item, Rect)>) {
        c.list_mark = c.draws.len();
        self.back_arrow.set(None);
        let retail = self.settings.switches.retail;
        let lines = self.shown_lines();
        let shown = option_lines_shown(c.stage.extra);
        let scroll = self.opt_scroll.min(lines.len().saturating_sub(shown));
        let mut y = panel.y + LIST_INSET;
        self.filter_row(c, panel, y, hits);
        y += ROW_PITCH;
        if !lines.iter().any(|l| matches!(l, Line::Row(_))) {
            let none = if self.find.trim().is_empty() {
                "Every setting is on its default."
            } else {
                "No setting matches."
            };
            c.text(panel.x + 10, y + ROW_PITCH, none, DIM);
            y += 3 * ROW_PITCH;
        }
        for line in lines.iter().skip(scroll).take(shown) {
            let row = match *line {
                Line::Heading(h) => {
                    // A heading sits on a band of the header's colour, so a
                    // group reads as one block without a rule crowding the
                    // row above it.
                    c.rect(Rect::new(panel.x + 4, y, panel.w - 14, ROW_PITCH - 1), BAND);
                    c.text(panel.x + 8, y, h, ACCENT);
                    y += ROW_PITCH;
                    continue;
                }
                Line::Row(r) => r,
                Line::ResetAll => {
                    let r = Rect::new(panel.x + 4, y - 1, panel.w - 14, ROW_PITCH);
                    hits.push((Item::OptReset, r));
                    if self.focus == Item::OptReset {
                        c.focus_row(r);
                    }
                    let (label, ink) = if self.reset_armed {
                        (OPT_RESET_ARMED, WARN)
                    } else {
                        (OPT_RESET_LABEL, INK)
                    };
                    c.text(panel.x + 10, y, label, ink);
                    y += ROW_PITCH;
                    continue;
                }
            };
            let r = Rect::new(panel.x + 4, y - 1, panel.w - 14, ROW_PITCH);
            hits.push((Item::Opt(row), r));
            let focused = self.focus == Item::Opt(row);
            if focused {
                c.focus_row(r);
            }
            let muted = retail && row.overridden_by_retail();
            // A row another row switches off (the upscale quality with
            // temporal AA off, ...) keeps its value but reads faint.
            let idle = !muted && row.inactive_reason(&self.options, &self.settings).is_some();
            let ink = if muted || idle { FAINT } else { INK };
            c.text(panel.x + 10, y, row.label(), ink);
            // The row's in-game key after its label, in the key ink the
            // `F12` page and the Controls list letter keys in, so a toggle's
            // key is learned before the game starts.
            if let Some(key) = row.hotkey_label() {
                let kx = panel.x + 10 + c.width(row.label()) + c.width(" ");
                c.text(kx, y, key, if muted { FAINT } else { KEY });
            }
            let value = if muted {
                "Original".to_string()
            } else {
                row.value(&self.options, &self.settings)
            };
            // The one value-ink rule the play window's settings page uses
            // too (`chrome::option_value`).
            let vink = if muted || idle {
                FAINT
            } else {
                legaia_app_theme::chrome::option_value(&value, row.original_value().as_deref())
            };
            let shown = if focused {
                format!("< {value} >")
            } else {
                value
            };
            let w = c.width(&shown);
            let vx = panel.x + panel.w - 16 - w;
            c.text(vx, y, &shown, vink);
            if focused {
                // Some slack round the letter for a hand.
                let w = c.width("<") + 8;
                self.back_arrow
                    .set(Some(Rect::new(vx - 5, y - 1, w, ROW_PITCH)));
            }
            // A row moved off its first-start value carries a blue dot
            // before its value, so a player can see at a glance what they
            // changed (`Delete` puts it back).
            if !muted && !row.is_default(&self.options, &self.settings) {
                c.rect(Rect::new(vx - 8, y + 4, 3, 3), ACCENT);
            }
            y += ROW_PITCH;
        }
        // The scroll bar: the whole list is the track, the view the thumb.
        if lines.len() > shown {
            let track = Rect::new(
                panel.x + panel.w - 6,
                panel.y + LIST_INSET + ROW_PITCH,
                2,
                shown as i32 * ROW_PITCH,
            );
            c.rect(track, RULE);
            let n = lines.len() as i32;
            let thumb_h = (track.h * shown as i32 / n).max(8);
            let max = n - shown as i32;
            let thumb_y = track.y + (track.h - thumb_h) * scroll as i32 / max.max(1);
            c.rect(Rect::new(track.x, thumb_y, track.w, thumb_h), DIM);
        }
    }

    fn controls_panel(&self, c: &mut Canvas, panel: Rect, hits: &mut Vec<(Item, Rect)>) {
        c.list_mark = c.draws.len();
        let mapping = self.rebind.mapping();
        let waiting = self.awaiting_key();
        let mut y = panel.y + LIST_INSET;
        // One column of keys and one of controller buttons, as wide as the
        // widest button name in the labels of the controller pressed last.
        let right = panel.x + panel.w - 10;
        let pad_w = self
            .rebind
            .rows()
            .iter()
            .take(usize::from(BIND_ROWS))
            .map(|r| c.width(pad_label(&r.pad)))
            .chain([c.width(PAD_HEADING)])
            .max()
            .unwrap_or(0);
        let keys_right = right - pad_w - 14;
        c.rect(
            Rect::new(panel.x + 4, y - 1, panel.w - 8, ROW_PITCH - 1),
            BAND,
        );
        c.text(panel.x + 10, y - 1, "Button", ACCENT);
        c.text(keys_right - c.width("Keyboard"), y - 1, "Keyboard", ACCENT);
        c.text(right - c.width(PAD_HEADING), y - 1, PAD_HEADING, ACCENT);
        y += ROW_PITCH;
        for (i, row) in self
            .rebind
            .rows()
            .iter()
            .take(usize::from(BIND_ROWS))
            .enumerate()
        {
            let item = Item::Bind(i as u8);
            let r = Rect::new(panel.x + 4, y - 1, panel.w - 8, ROW_PITCH);
            hits.push((item, r));
            let focused = self.focus == item;
            if focused {
                c.focus_row(r);
            }
            c.text(panel.x + 10, y, button_label(row.button.name()), INK);
            // Key names take the key ink the play window's F12 panel and
            // Explorer's shortcut list use (`chrome::KEY`); the accent is for
            // headings and values here.
            if waiting == Some(i as u8) {
                let shown = "Press a key or button...";
                c.text(right - c.width(shown), y, shown, ACCENT);
            } else {
                let (keys, ink) = match keys_for_button(mapping, row.button.name()) {
                    k if k.is_empty() => ("No key".to_string(), WARN),
                    k => (k, KEY),
                };
                c.text(keys_right - c.width(&keys), y, &keys, ink);
                let pad = pad_label(&row.pad);
                let ink = if row.pad.is_empty() { FAINT } else { KEY };
                c.text(right - c.width(pad), y, pad, ink);
            }
            y += ROW_PITCH;
        }
        let r = Rect::new(panel.x + 4, y - 1, panel.w - 8, ROW_PITCH);
        hits.push((Item::BindReset, r));
        if self.focus == Item::BindReset {
            c.focus_row(r);
        }
        let (label, ink) = if self.reset_armed {
            ("Press again: every key and button to default", WARN)
        } else {
            ("All keys and buttons back to default", INK)
        };
        c.text(panel.x + 10, y, label, ink);
        y += ROW_PITCH;
        let r = Rect::new(panel.x + 4, y - 1, panel.w - 8, ROW_PITCH);
        hits.push((Item::Device, r));
        if self.focus == Item::Device {
            c.focus_row(r);
        }
        // Which controller the last column is for and what it holds, so a pad
        // that is not seen, or whose buttons are guessed, says so here rather
        // than by silence in the game.
        if crate::platform::get().is_some() {
            c.text(panel.x + 10, y, "Test controllers, device report", INK);
            return;
        }
        let (line, ink) = controllers::line(&self.controllers, self.options.button_pictures);
        let more = c.width(controllers::MORE);
        let line = c.ellipsize_right(&line, panel.w - 28 - more);
        c.text(panel.x + 10, y, &line, ink);
        c.text(right - more, y, controllers::MORE, ACCENT);
    }

    fn recent_panel(&self, c: &mut Canvas, panel: Rect, hits: &mut Vec<(Item, Rect)>) {
        c.list_mark = c.draws.len();
        let shown = visible_lines(c.stage.extra);
        let scroll = self
            .recent_scroll
            .min(self.recent_lines.len().saturating_sub(shown));
        let mut y = panel.y + LIST_INSET;
        for line in self.recent_lines.iter().skip(scroll).take(shown) {
            let index = match *line {
                RecentLine::Heading(h) => {
                    c.rect(Rect::new(panel.x + 4, y, panel.w - 14, ROW_PITCH - 1), BAND);
                    c.text(panel.x + 8, y, h, ACCENT);
                    y += ROW_PITCH;
                    continue;
                }
                RecentLine::Row(i) => i,
            };
            let entry = &self.recent[index];
            let item = Item::RecentRow(index);
            let r = Rect::new(panel.x + 4, y - 1, panel.w - 14, ROW_PITCH);
            let focused = self.focus == item;
            if entry.kind != RecentKind::Note {
                hits.push((item, r));
                if focused {
                    c.focus_row(r);
                }
            }
            let ink = if entry.kind == RecentKind::Note {
                FAINT
            } else {
                INK
            };
            // The shorter side keeps its whole width; the longer one is cut
            // in the middle, so a file name keeps its end and a save row
            // its play time.
            let room = panel.w - 24;
            let gap = 8;
            let (lw, vw) = (c.width(&entry.label), c.width(&entry.value));
            let (label_room, value_room) = if lw + vw + gap <= room {
                (lw, vw)
            } else if vw <= room / 2 {
                (room - vw - gap, vw)
            } else if lw <= room / 2 {
                (lw, room - lw - gap)
            } else {
                (room / 2 - gap / 2, room / 2 - gap / 2)
            };
            let label = c.ellipsize_middle(&entry.label, label_room);
            let value = c.ellipsize_middle(&entry.value, value_room);
            c.text(panel.x + 10, y, &label, ink);
            let vw = c.width(&value);
            c.text(panel.x + panel.w - 14 - vw, y, &value, entry.value_ink);
            y += ROW_PITCH;
        }
        if self.recent_lines.len() > shown {
            let track = Rect::new(
                panel.x + panel.w - 6,
                panel.y + LIST_INSET,
                2,
                shown as i32 * ROW_PITCH,
            );
            c.rect(track, RULE);
            let n = self.recent_lines.len() as i32;
            let thumb_h = (track.h * shown as i32 / n).max(8);
            let max = n - shown as i32;
            let thumb_y = track.y + (track.h - thumb_h) * scroll as i32 / max.max(1);
            c.rect(Rect::new(track.x, thumb_y, track.w, thumb_h), DIM);
        }
    }

    fn help_text(&self) -> String {
        if let Some(help) = self.mobile_help() {
            return help;
        }
        match self.focus {
            Item::Play => {
                if let (Some(_), Some(session)) = (&self.disc, &self.pending_session)
                    && Self::is_crash_copy(session)
                {
                    "Continue the game that stopped, from a copy taken shortly before. A fight \
                     or a scene in progress starts again from before it. Delete puts it away."
                        .into()
                } else if let (Some(_), Some(session)) = (&self.disc, &self.pending_session)
                    && Self::is_left_off(session)
                {
                    let at = launcher::quick_save_summary(session)
                        .map(|(place, age)| format!(" ({place}, {age})").replace(", )", ")"))
                        .unwrap_or_default();
                    format!(
                        "Go on from where you quit{at}, without the title screen. Title screen \
                         has New Game and your saves."
                    )
                } else if let (Some(_), Some(session)) = (&self.disc, &self.pending_session) {
                    format!(
                        "Continue the session saved in {}, past the title screen. \
                         Delete forgets it.",
                        name_in_text(session)
                    )
                } else if self.disc.is_some() && self.panel == Panel::Options {
                    "Start the game at the title screen. In game, F12 or Select+Start \
                     opens these options. Values in green differ from the original game; \
                     blue ones are the port's own settings."
                        .into()
                } else if self.disc.is_some() {
                    // Beside the Controls, Recent or Mods page there are no
                    // option values on the screen to explain.
                    "Start the game at the title screen. In game, F12 or Select+Start \
                     opens the options."
                        .into()
                } else if let Some(found) = self.found_disc.as_ref() {
                    format!(
                        "Start the game on {}, found in your folders. In game, F12 or \
                         Select+Start opens {} options.",
                        name_in_text(&found.path),
                        if self.panel == Panel::Options {
                            "these"
                        } else {
                            "the"
                        }
                    )
                } else {
                    "Choose your disc image first.".into()
                }
            }
            Item::ChooseDisc if self.disc.is_none() && self.found_disc.is_some() => {
                let found = self.found_disc.as_ref().expect("just checked");
                format!(
                    "Enter uses {}, found in your folders. Ctrl+O or Shift+Enter picks another.",
                    name_in_text(&found.path)
                )
            }
            Item::ChooseDisc if self.pad_last.is_some() => {
                let g = self.pad_last.unwrap_or_default();
                format!(
                    "{} lists your folders: open them until you reach the disc image (.bin or \
                     .cue), then press {} on it. {} goes back.",
                    self.pad_label("Cross", g),
                    self.pad_label("Cross", g),
                    self.pad_label("Circle", g),
                )
            }
            Item::ChooseDisc => match (&self.disc, &self.recent_offer) {
                (Some(_), Some(offer)) => change_disc_help(offer),
                (Some(d), None) => {
                    format!("Pick another disc image. Now: {}", d.path.display())
                }
                (None, Some(offer)) => choose_disc_help(offer),
                (None, None) => FIRST_RUN_HELP.into(),
            },
            Item::Title
                if self
                    .pending_session
                    .as_deref()
                    .is_some_and(Self::is_crash_copy) =>
            {
                TITLE_HELP.into()
            }
            Item::Title
                if self
                    .pending_session
                    .as_deref()
                    .is_some_and(Self::is_left_off) =>
            {
                TITLE_HELP_LEFT_OFF.into()
            }
            Item::Title => "Start the game at the title screen, for a new game or a save on \
                            your card."
                .into(),
            Item::Online => "Start or continue a game, then host a room or join one by its \
                             address and code. In a game already running, Tab opens the same \
                             screen."
                .into(),
            Item::Options if self.panel == Panel::Options => {
                "The settings, on the right. Right or Tab goes to them.".into()
            }
            Item::Options => "Show the settings on the right.".into(),
            Item::OptFilter if !self.find.is_empty() => {
                "The settings whose name, section or help has what you typed. Esc shows every \
                 setting again."
                    .into()
            }
            Item::OptFilter if self.changed_only.is_some() => {
                "Only the settings you changed. Delete on one puts it back. Enter shows every \
                 setting again."
                    .into()
            }
            Item::OptFilter if self.pad_last.is_some() => {
                "Enter lists only the settings you changed, and every setting again.".into()
            }
            Item::OptFilter => {
                "Type a word, such as volume, to list only the settings it names. Enter lists \
                 only the ones you changed."
                    .into()
            }
            Item::Expansion if self.panel == Panel::Mods => {
                "Right or Tab goes to the list. Enter there turns a pack on or off.".into()
            }
            Item::Expansion => match (&self.expansion, &self.set_report) {
                (_, Some(r)) if !r.ok() => format!(
                    "These packs cannot play together: {} Enter opens Mods to change the set.",
                    r.errors.first().cloned().unwrap_or_default()
                ),
                (None, _) => "Expansion packs, translations and disc patches. Dropping one here \
                              adds it: .lxpack, .ppf, .xdelta or .yaml."
                    .into(),
                (Some(Ok(info)), None) if info.playable() => format!(
                    "{}. New Game and Continue play with it. Enter: Mods. Delete: none.",
                    info.summary(),
                ),
                (Some(Ok(info)), Some(r)) if info.playable() => format!(
                    "{} packs on, loading {}. Enter: Mods. Delete: none.",
                    r.order.len(),
                    r.order.join(", ")
                ),
                (Some(_), _) => self.expansion_problem().unwrap_or_default(),
            },
            Item::Panel => match self.panel {
                Panel::Controls => "Right or Tab goes to the keys. In the game, F12 lists the \
                                    toggle keys too; Page Up / Page Down quick save and quick \
                                    load."
                    .into(),
                _ => "See and change the keyboard keys. In the game, F12 or Select+Start opens \
                      settings, cheats, scenes, tools and the key list."
                    .into(),
            },
            Item::Recent => "Your saves: pick one to go straight into the game, without the \
                             title screen. Also the discs and memory cards used before."
                .into(),
            Item::RecentRow(i) => self
                .recent
                .get(i)
                .map(|e| e.help.clone())
                .unwrap_or_default(),
            Item::Bind(row) => match self.awaiting_key() {
                Some(_) => waiting_message(self.rebind_button_label(row)),
                None => format!(
                    "Enter, Cross or click, then press the key or controller button for {}. \
                     If another button had that key, the two swap.",
                    self.rebind_button_label(row)
                ),
            },
            Item::Device => controllers::HELP.into(),
            Item::BindReset => {
                "Put every button back on the key and controller button it starts on. Asks once \
                 more first."
                    .into()
            }
            Item::OptReset => OPT_RESET_HELP.into(),
            Item::DataFolder => data_folder_help(
                launcher::data_dir().as_deref(),
                legaia_app_theme::portable::root().is_some(),
                self.card.as_ref(),
                self.settings.other_recent_cards(),
            ),
            Item::Quit => "Close the launcher. Esc.".into(),
            Item::Update => match self.updater.state() {
                legaia_updater::State::Failed(u, why) => format!(
                    "The update to {} failed: {} Nothing was changed. Enter or click \
                     tries again.",
                    u.version,
                    sentence(&why)
                ),
                _ => match self.updater.available() {
                    Some(u) if crate::platform::get().is_some() => format!(
                        "Version {} is out (this is {}). Tap to install it: Android asks first, \
                         then replaces the app. Saves and the disc are kept.",
                        u.version,
                        legaia_release_version::VERSION
                    ),
                    Some(u) => format!(
                        "Version {} is out (this is {}). Enter or click installs it and reopens \
                         the launcher. Settings, keys and saves are kept.",
                        u.version,
                        legaia_release_version::VERSION
                    ),
                    None => String::new(),
                },
            },
            Item::Opt(row) => {
                let mut s = row.help().to_string();
                if let Some(why) = row.faint_reason(&self.options, &self.settings) {
                    s.push(' ');
                    s.push_str(why);
                }
                s
            }
        }
    }

    /// The name of rebind row `row`'s button.
    fn rebind_button_label(&self, row: u8) -> &'static str {
        self.rebind
            .rows()
            .get(usize::from(row))
            .map_or("", |r| button_label(r.button.name()))
    }

    /// The help box's lines: a status when one outranks the focus, else the
    /// focused control's help, and under a changed option row the value it
    /// started on and the key that restores it.
    fn help_lines(&self) -> Vec<Message> {
        if let Some(s) = &self.status {
            // Whatever the system said is put in plain words here, where
            // every message passes.
            return s
                .iter()
                .map(|(line, ink)| (legaia_app_theme::io_text::plain(line), *ink))
                .collect();
        }
        // A path being typed: the card shows it, the box says what the keys
        // do with it (the focused button's help would not).
        if !self.typed.is_empty() {
            return vec![(TYPED_PATH_HELP.into(), DIM)];
        }
        let mut lines = vec![(self.help_text(), DIM)];
        if self.focus == Item::ChooseDisc
            && self.pad_last.is_none()
            && self.panel == Panel::Options
            && self.disc.is_none()
            && self.recent_offer.is_none()
        {
            lines.push((FIRST_RUN_LEGEND.into(), GOOD));
        }
        if let Item::Opt(row) = self.focus
            && self.panel == Panel::Options
        {
            if !row.is_default(&self.options, &self.settings) {
                // The default note names the original's value too.
                lines.push((default_note(row), ACCENT));
            } else if !(self.settings.switches.retail && row.overridden_by_retail())
                && let Some(note) = original_note(row, &self.options, &self.settings)
            {
                lines.push(note);
            }
        }
        // The help is written in the keyboard's words; while a controller
        // was pressed last it names that controller's buttons instead, as the
        // header's key reminder does.
        if let Some(g) = self.pad_last {
            let table = [
                ("Shift+Up", self.pad_label("L2", g)),
                ("Shift+Down", self.pad_label("R2", g)),
                ("Shift+Enter", self.pad_label("Triangle", g)),
                ("Enter", self.pad_label("Cross", g)),
                ("Delete", self.pad_label("Square", g)),
                ("Esc", self.pad_label("Circle", g)),
            ];
            for (text, _) in &mut lines {
                *text = legaia_engine_ui::prompt_words::device_words(text, &table);
            }
        }
        lines
    }

    fn redraw(&mut self, evl: &ActiveEventLoop) {
        self.note_pal_disc();
        self.reset_armed &= (self.focus == Item::BindReset && self.panel == Panel::Controls)
            || (self.focus == Item::OptReset && self.panel == Panel::Options);
        let Some(atlas) = self.atlas.as_ref() else {
            log::debug!("launcher: no font atlas yet");
            return;
        };
        let stage = self.stage();
        let mut canvas = self.canvas(stage);
        let mut hits = Vec::new();
        if self.starting {
            canvas.fill_surface(BODY);
            let k = 2;
            let x = (STAGE_W - canvas.width(STARTING) * k) / 2;
            canvas.text_scaled(x, STAGE_H / 2 - 12, STARTING, ACCENT, k);
        } else {
            self.layout(&mut canvas, &mut hits);
        }
        let draws = canvas.draws;
        let Some(r) = self.win.renderer() else {
            return;
        };
        let overlay = TextOverlay {
            atlas,
            draws: &draws,
            blend: &[],
        };
        // A capture that looks for an update waits for the answer.
        if !self.updater.busy()
            && let Some(path) = self.screenshot.take()
        {
            match r
                .capture_rgba(RenderTarget::TextOnly(&overlay))
                .and_then(|img| crate::window::write_capture_png(&path, &img))
            {
                Ok(()) => println!("[ok] launcher screenshot {}", path.display()),
                Err(e) => eprintln!("launcher screenshot failed: {e:#}"),
            }
            evl.exit();
            return;
        }
        if let Err(e) = r.render(RenderTarget::TextOnly(&overlay)) {
            log::error!("launcher render: {e:#}");
        } else {
            if !self.drawn {
                self.drawn = true;
                legaia_engine_render::profile::startup("launcher: first frame");
                log::info!("launcher: first frame drawn");
            }
            if std::mem::take(&mut self.prepare_due) {
                self.start_preparing();
            }
        }
    }

    /// The window is up and answers: what the game will need from the
    /// graphics driver can be made now ([`prepare`]).
    fn start_preparing(&mut self) {
        if self.starting || self.preparing.is_some() {
            return;
        }
        if let Some(needs) = self.win.renderer().and_then(|r| r.pipeline_needs()) {
            match prepare::Preparing::start(&needs) {
                Ok(p) => self.preparing = Some((p, 0)),
                Err(e) => log::warn!("launcher: {e:#}"),
            }
        }
    }

    /// Whether the cursor is on the help box: after a failed game a click
    /// there copies the report, for a player with no hand on the keyboard.
    fn cursor_on_help(&self) -> bool {
        let Some((cx, cy)) = self.cursor else {
            return false;
        };
        let st = self.stage();
        let (x, y) = st.stage_point((cx as i32, cy as i32));
        help_rect(&st).contains(x, y)
    }

    /// Whether the cursor is on the `<` beside the focused option's value.
    fn on_back_arrow(&self) -> bool {
        let (Some((cx, cy)), Some(Item::Opt(row))) = (self.cursor, self.hit()) else {
            return false;
        };
        let (x, y) = self.stage().stage_point((cx as i32, cy as i32));
        self.focus == Item::Opt(row) && self.back_arrow.get().is_some_and(|r| r.contains(x, y))
    }

    /// The control under the cursor, if any.
    fn hit(&self) -> Option<Item> {
        let (cx, cy) = self.cursor?;
        let st = self.stage();
        let (x, y) = st.stage_point((cx as i32, cy as i32));
        // Re-run the layout to get the rectangles (cheap: a few hundred quads).
        let mut canvas = self.canvas(st);
        let mut hits = Vec::new();
        self.layout(&mut canvas, &mut hits);
        hits.into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(i, _)| i)
    }

    /// The surface point at the centre of `item`'s button, `None` while it
    /// is not on the screen: what a test taps to press it, whatever the
    /// screen's shape puts it ([`mobile`]'s state line).
    fn item_centre(&self, item: Item) -> Option<(i32, i32)> {
        let st = self.stage();
        let mut canvas = self.canvas(st);
        let mut hits = Vec::new();
        self.layout(&mut canvas, &mut hits);
        let (_, r) = hits.into_iter().find(|(i, _)| *i == item)?;
        Some(st.surface_point((r.x + r.w / 2, r.y + r.h / 2)))
    }
}

impl ApplicationHandler for LauncherApp {
    fn resumed(&mut self, evl: &ActiveEventLoop) {
        if self.game.is_none() && self.win.window.is_none() {
            self.open_window(evl);
        } else {
            // Back on a mobile screen: the same window, a new surface.
            self.win.open(evl, TITLE);
        }
        if self.win.window.is_some()
            && let Some(path) = self.opened.take()
        {
            self.open_path(&path);
        }
    }

    fn suspended(&mut self, _evl: &ActiveEventLoop) {
        self.stop_preparing();
        self.prepare_due = true;
        self.win.suspend();
    }

    fn about_to_wait(&mut self, evl: &ActiveEventLoop) {
        if crate::platform::get().is_some() && !self.platform_frame(evl) {
            return;
        }
        if let Some(why) = self.writer.problem() {
            self.status = Some(vec![(why, WARN)]);
            self.win.request_redraw();
        }
        self.poll_checking(evl);
        self.poll_moved_disc();
        self.poll_asking(evl);
        self.poll_patching(evl);
        self.poll_game(evl);
        self.poll_update(evl);
        self.poll_preparing(evl);
        self.pad_input(evl);
        self.wake_for_checks(evl);
    }

    fn exiting(&mut self, _evl: &ActiveEventLoop) {
        self.writer.flush();
        self.remember_placement();
    }

    fn window_event(&mut self, evl: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let WindowEvent::Focused(focused) = event
            && let Some(pad) = &mut self.pad
        {
            pad.note_focus(focused);
        }
        // While the game starts, the window only says so: no input reaches
        // the screen behind the frame, and closing it hides it (the game
        // keeps starting, the launcher keeps waiting for it).
        if self.starting && self.game.is_some() {
            match event {
                WindowEvent::CloseRequested => {
                    self.starting = false;
                    self.close_window();
                }
                WindowEvent::Resized(s) => {
                    self.win.handle_resize(s.width, s.height);
                    self.win.request_redraw();
                }
                WindowEvent::ScaleFactorChanged { .. } => self.win.request_redraw(),
                WindowEvent::RedrawRequested => self.redraw(evl),
                _ => {}
            }
            return;
        }
        // A patched copy is being made: the screen says how far it is, and
        // nothing else may start on the disc meanwhile.
        if self.patching.is_some() {
            match &event {
                WindowEvent::KeyboardInput { event: key, .. }
                    if key.state == ElementState::Pressed
                        && key.logical_key == Key::Named(NamedKey::Escape) =>
                {
                    self.stop_patching();
                    return;
                }
                WindowEvent::KeyboardInput { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::HoveredFile(_)
                | WindowEvent::DroppedFile(_) => return,
                _ => {}
            }
        }
        // The desktop's file dialog has the player's attention: only Esc and a
        // dropped file reach the screen behind it.
        if self.asking.is_some() {
            match &event {
                WindowEvent::KeyboardInput { event: key, .. } => {
                    if key.state == ElementState::Pressed
                        && key.logical_key == Key::Named(NamedKey::Escape)
                    {
                        self.stop_asking();
                    }
                    return;
                }
                WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::CursorMoved { .. } => return,
                WindowEvent::DroppedFile(_) => {
                    self.asking = None;
                    self.status = None;
                }
                _ => {}
            }
        }
        match event {
            WindowEvent::CloseRequested => evl.exit(),
            WindowEvent::Resized(s) => {
                self.win.handle_resize(s.width, s.height);
                self.win.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { .. } => self.win.request_redraw(),
            WindowEvent::RedrawRequested => self.redraw(evl),
            // While a file is dragged over the window, the help box says
            // what a drop will do with it; leaving puts the old text back.
            WindowEvent::HoveredFile(p) => {
                if self.hover_saved.is_none() {
                    self.hover_saved = Some(self.status.take());
                }
                self.status = Some(vec![(drop_hint(&p), GOOD)]);
                self.win.request_redraw();
            }
            WindowEvent::HoveredFileCancelled => {
                if let Some(old) = self.hover_saved.take() {
                    self.status = old;
                }
                self.win.request_redraw();
            }
            WindowEvent::DroppedFile(p) => {
                self.hover_saved = None;
                self.open_path(&p);
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            // A scripted capture shows the scripted focus, not whatever row
            // the display's resting pointer happens to sit over.
            WindowEvent::CursorMoved { .. } if self.screenshot.is_some() => {}
            WindowEvent::CursorMoved { position, .. } => {
                let at = (position.x, position.y);
                // The first report is where the pointer already was. A window
                // opening under a resting pointer must keep *Play* focused, or
                // the Enter that follows flips whichever option it landed on.
                let moved = self.cursor.is_some_and(|c| c != at);
                self.cursor = Some(at);
                if moved
                    && self.awaiting_key().is_none()
                    && let Some(item) = self.hit()
                    && item != self.focus
                {
                    self.focus = item;
                    self.win.request_redraw();
                }
                let section = self.section_under_cursor();
                if section != self.hover_section {
                    self.hover_section = section;
                    self.win.request_redraw();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                if self.hover_section.take().is_some() {
                    self.win.request_redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } if self.panel != Panel::Controls => {
                let lines = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => -y.round() as i32,
                    winit::event::MouseScrollDelta::PixelDelta(p) => {
                        -(p.y / f64::from(self.stage().px(ROW_PITCH).max(1))).round() as i32
                    }
                };
                if lines != 0 {
                    self.scroll_options(lines);
                    // The row under a resting cursor has changed.
                    if let Some(item) = self.hit() {
                        self.focus = item;
                    }
                    self.win.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => {
                self.pad_last = None;
                self.find_done = true;
                // A click while the Controls page waits for a key calls it off.
                if self.awaiting_key().is_some() {
                    self.capture_key(PhysicalKey::Code(winit::keyboard::KeyCode::Escape));
                    self.win.request_redraw();
                    return;
                }
                let dir = match button {
                    MouseButton::Left => 1,
                    MouseButton::Right => -1,
                    // A middle click on an option is its `Delete`.
                    MouseButton::Middle => {
                        if let Some(item @ Item::Opt(_)) = self.hit() {
                            self.focus = item;
                            self.reset_focused();
                            self.win.request_redraw();
                        }
                        return;
                    }
                    _ => return,
                };
                log::debug!("launcher: {button:?} click at {:?}", self.cursor);
                if dir > 0 && self.failure_report.is_some() && self.cursor_on_help() {
                    self.copy_failure_report();
                    self.win.request_redraw();
                    return;
                }
                if dir > 0
                    && let Some(section) = self.section_under_cursor()
                {
                    self.go_to_section(section);
                    self.win.request_redraw();
                    return;
                }
                let dir = if dir > 0 && self.on_back_arrow() {
                    -1
                } else {
                    dir
                };
                if let Some(item) = self.hit()
                    && (dir > 0
                        || matches!(
                            item,
                            Item::Opt(_)
                                | Item::Expansion
                                | Item::ChooseDisc
                                | Item::DataFolder
                                | Item::RecentRow(_)
                        ))
                {
                    self.activate(item, dir, evl);
                }
            }
            // A synthetic press is winit replaying a key already held when
            // the window gained focus (the game's last key, when the window
            // comes back) - not a press made here.
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed => {
                self.pad_last = None;
                log::debug!(
                    "launcher: key {:?} repeat {}",
                    event.logical_key,
                    event.repeat
                );
                // Keys still auto-repeating from before the window opened
                // (the Enter that started the game, when the window comes
                // back) must not act; neither does a held activation key.
                let settling = self.opened_at.elapsed() < Duration::from_millis(300);
                let activation = matches!(
                    event.logical_key,
                    Key::Named(NamedKey::Enter | NamedKey::Space)
                );
                // Nor does a held Delete answer the question it just raised.
                let held_delete = event.repeat
                    && self.list_page()
                    && matches!(
                        event.logical_key,
                        Key::Named(NamedKey::Delete | NamedKey::Backspace)
                    );
                if settling || held_delete || (event.repeat && activation) {
                    return;
                }
                if self.awaiting_key().is_some() {
                    if !event.repeat {
                        self.capture_key(event.physical_key);
                        self.win.request_redraw();
                    }
                    return;
                }
                let typing = !self.typed.is_empty();
                // The search's text stays, and with it the short list, while
                // the arrows and Enter work the list; the next letter after
                // one of those starts a new search.
                let finding =
                    !self.find.is_empty() && !self.find_done && self.panel == Panel::Options;
                // Space right after a letter is a space; later it presses.
                let spelling = finding && self.find_at.elapsed() < FIND_IDLE;
                if !matches!(
                    event.logical_key,
                    Key::Named(NamedKey::Shift | NamedKey::Backspace | NamedKey::Space)
                        | Key::Character(_)
                ) {
                    self.find_done = true;
                }
                match &event.logical_key {
                    // Shift alone: a capital letter, or a Shift+arrow, follows.
                    Key::Named(NamedKey::Shift) => {}
                    Key::Named(NamedKey::Backspace) if finding => {
                        self.find.pop();
                        self.find_at = Instant::now();
                        self.look_for_setting();
                    }
                    Key::Named(NamedKey::Space) if spelling => {
                        self.find_typed(self.find.clone(), " ");
                    }
                    Key::Named(NamedKey::Escape) => {
                        if typing {
                            self.typed.clear();
                            self.typed_tried = false;
                        } else if !self.step_back()
                            && self
                                .patch_ended
                                .is_none_or(|t| t.elapsed() > Duration::from_millis(1500))
                        {
                            evl.exit();
                        }
                    }
                    Key::Named(NamedKey::Enter) => {
                        if typing {
                            let p = PathBuf::from(clean_typed_path(&self.typed));
                            self.open_path(&p);
                            self.typed_tried = !self.typed.is_empty();
                        } else {
                            // Shift+Enter is the right-click: the second
                            // action (the previous disc, a value back).
                            let dir = if self.modifiers.shift_key() { -1 } else { 1 };
                            self.activate(self.focus, dir, evl);
                        }
                    }
                    Key::Named(NamedKey::Space) if !typing => self.activate(self.focus, 1, evl),
                    Key::Named(NamedKey::Backspace) if typing => {
                        self.typed_tried = false;
                        self.typed.pop();
                    }
                    Key::Named(NamedKey::Backspace) if self.finder.is_some() => self.finder_up(),
                    Key::Named(NamedKey::Delete)
                        if self.modifiers.shift_key() && matches!(self.focus, Item::Opt(_)) =>
                    {
                        self.reset_section()
                    }
                    Key::Named(NamedKey::Delete | NamedKey::Backspace) => self.reset_focused(),
                    Key::Named(NamedKey::ArrowUp)
                        if !typing
                            && self.modifiers.shift_key()
                            && self.panel == Panel::Options =>
                    {
                        self.step_section(-1)
                    }
                    Key::Named(NamedKey::ArrowDown)
                        if !typing
                            && self.modifiers.shift_key()
                            && self.panel == Panel::Options =>
                    {
                        self.step_section(1)
                    }
                    Key::Named(NamedKey::ArrowUp)
                        if !typing
                            && self.modifiers.shift_key()
                            && self.panel == Panel::Mods
                            && self.move_pack(-1) => {}
                    Key::Named(NamedKey::ArrowDown)
                        if !typing
                            && self.modifiers.shift_key()
                            && self.panel == Panel::Mods
                            && self.move_pack(1) => {}
                    Key::Named(NamedKey::ArrowUp) if !typing => self.step_focus(-1),
                    Key::Named(NamedKey::ArrowDown) if !typing => self.step_focus(1),
                    Key::Named(NamedKey::Tab) if !typing => self.switch_column(),
                    Key::Named(NamedKey::PageUp) if !typing => {
                        self.step_option(-(self.lines_shown() as i32 - 2));
                    }
                    Key::Named(NamedKey::PageDown) if !typing => {
                        self.step_option(self.lines_shown() as i32 - 2);
                    }
                    Key::Named(NamedKey::Home) if !typing => {
                        self.step_option(-WHOLE_LIST);
                    }
                    Key::Named(NamedKey::End) if !typing => {
                        self.step_option(WHOLE_LIST);
                    }
                    Key::Named(NamedKey::ArrowLeft) | Key::Named(NamedKey::ArrowRight)
                        if !typing =>
                    {
                        let dir = if event.logical_key == Key::Named(NamedKey::ArrowLeft) {
                            -1
                        } else {
                            1
                        };
                        self.horizontal(dir, evl);
                    }
                    Key::Character(c)
                        if !typing
                            && (self.modifiers.control_key() || self.modifiers.super_key())
                            && c.eq_ignore_ascii_case("o") =>
                    {
                        self.browse();
                    }
                    Key::Character(c)
                        if (self.modifiers.control_key() || self.modifiers.super_key())
                            && c.eq_ignore_ascii_case("v") =>
                    {
                        self.paste_path();
                    }
                    Key::Character(c)
                        if (self.modifiers.control_key() || self.modifiers.super_key())
                            && c.eq_ignore_ascii_case("c") =>
                    {
                        self.copy_failure_report();
                    }
                    Key::Character(c)
                        if (self.modifiers.control_key() || self.modifiers.super_key())
                            && c.eq_ignore_ascii_case("l") =>
                    {
                        self.open_failure_file();
                    }
                    // On the key table a stray letter is a player looking for
                    // a rebind, not the start of a disc path.
                    _ if matches!(self.focus, Item::Bind(_) | Item::BindReset) => {}
                    _ => {
                        if !(self.modifiers.control_key() || self.modifiers.super_key())
                            && let Some(t) = &event.text
                        {
                            let old = if finding {
                                self.find.clone()
                            } else {
                                String::new()
                            };
                            if !typing
                                && self.letters_find()
                                && !t.chars().any(char::is_control)
                                && self.find_typed(old, t)
                            {
                                self.win.request_redraw();
                                return;
                            }
                            if std::mem::take(&mut self.typed_tried) {
                                self.typed.clear();
                            }
                            self.typed.extend(t.chars().filter(|c| !c.is_control()));
                            if typing || !self.typed.trim().is_empty() {
                                self.status = None;
                            } else {
                                self.typed.clear();
                            }
                        }
                    }
                }
                self.win.request_redraw();
            }
            _ => {}
        }
    }
}

// --- Drawing helpers ---------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Rect {
    const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

#[derive(Debug, Clone, Copy)]
struct Stage {
    /// The step's numerator over [`Self::den`]: a stage pixel is
    /// `scale / den` surface pixels.
    scale: i32,
    /// `1` on a whole step; a window under two whole steps may take a
    /// fractional one ([`FRACTIONAL_STEPS`]).
    den: i32,
    origin: (i32, i32),
    surface: (u32, u32),
    /// Stage rows the header band gives up ([`HEADER_GIVE`] at most): the
    /// stage's top `squeeze` rows sit above the surface.
    squeeze: i32,
    /// Stage rows a window taller than the base stage adds under it
    /// ([`MAX_EXTRA_H`] at most): the help box and the right panel grow by
    /// that much, so the option list shows more of itself rather than the
    /// window framing a short list in empty margins.
    extra: i32,
    /// Stage columns a window wider than the base stage adds
    /// ([`MAX_EXTRA_W`] at most), split between the two columns
    /// ([`left_extra`]) instead of framing the stage in side margins.
    extra_w: i32,
}

impl Stage {
    /// Stage length `v` in surface pixels (from the stage origin).
    fn px(&self, v: i32) -> i32 {
        (v * self.scale).div_euclid(self.den)
    }

    /// The stage point under surface point `(x, y)`.
    fn stage_point(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (
            ((x - self.origin.0) * self.den).div_euclid(self.scale),
            ((y - self.origin.1) * self.den).div_euclid(self.scale),
        )
    }

    /// The surface point over stage point `(x, y)`: [`Self::stage_point`]
    /// the other way.
    fn surface_point(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (
            self.origin.0 + (x * self.scale).div_euclid(self.den),
            self.origin.1 + (y * self.scale).div_euclid(self.den),
        )
    }

    /// The stage's width: the base stage and [`Self::extra_w`].
    fn width(&self) -> i32 {
        STAGE_W + self.extra_w
    }
}

/// The largest whole-step stage that fits a `(w, h)` surface, centred. A
/// surface up to [`HEADER_GIVE`] stage rows short of a step still takes it,
/// with the header band that much shorter ([`Stage::squeeze`]); everything
/// under the header keeps its size, so every fit the layout tests measure
/// holds at any squeeze.
fn stage_for((w, h): (u32, u32)) -> Stage {
    let (w, h) = (w as i32, h as i32);
    let min_h = STAGE_H - HEADER_GIVE;
    let whole = (w / STAGE_W).min(h / min_h).max(1);
    let (scale, den) = if whole == 1 {
        FRACTIONAL_STEPS
            .iter()
            .copied()
            .find(|&(n, d)| w * d >= STAGE_W * n && h * d >= min_h * n)
            .unwrap_or((1, 1))
    } else {
        (whole, 1)
    };
    // The window in stage pixels.
    let (sw, sh) = (w * den / scale, h * den / scale);
    let squeeze = (STAGE_H - sh).clamp(0, HEADER_GIVE);
    let extra = (sh - STAGE_H).clamp(0, MAX_EXTRA_H);
    let extra_w = (sw - STAGE_W).clamp(0, MAX_EXTRA_W);
    let shown = STAGE_H - squeeze + extra;
    let origin = (
        (w - (STAGE_W + extra_w) * scale / den) / 2,
        (h - shown * scale / den) / 2 - squeeze * scale / den,
    );
    Stage {
        scale,
        den,
        origin,
        surface: (w as u32, h as u32),
        squeeze,
        extra,
        extra_w,
    }
}

/// Quads in stage coordinates, emitted in surface pixels.
struct Canvas<'a> {
    /// The palette every role resolves in.
    palette: &'static legaia_app_theme::Palette,
    font: &'a legaia_font::Font,
    solid: (u32, u32, u32, u32),
    /// Set the built-in font 6 px a character instead of its 8 (its glyphs
    /// are 5 px wide; the wider pitch is for the game HUD's fallback).
    condense: bool,
    /// Atlas rows from a glyph to its shadowless copy, which text on an
    /// accent fill ([`Role::OnAccent`]) is drawn from.
    plain_dy: u32,
    /// Rows a line is lifted for the font ([`launcher::capital_drop`]).
    row_lift: i32,
    stage: Stage,
    draws: Vec<TextDraw>,
    /// Where the list being drawn starts in [`Self::draws`]: a focused
    /// row's band goes in there ([`Self::focus_row`]).
    list_mark: usize,
}

impl Canvas<'_> {
    fn fill_surface(&mut self, color: Role) {
        self.draws.push(TextDraw {
            dst: (0, 0, self.stage.surface.0, self.stage.surface.1),
            src: self.solid,
            color: self.palette.get(color).to_f32(),
        });
    }

    /// A band `h` stage rows tall at stage row `y`, across the whole
    /// surface (the margins beside the stage included).
    fn full_width(&mut self, y: i32, h: i32, color: Role) {
        let top = self.stage.origin.1 + self.stage.px(y);
        let bottom = self.stage.origin.1 + self.stage.px(y + h.max(0));
        self.draws.push(TextDraw {
            dst: (
                0,
                top.max(0),
                self.stage.surface.0,
                (bottom - top.max(0)).max(0) as u32,
            ),
            src: self.solid,
            color: self.palette.get(color).to_f32(),
        });
    }

    /// A band from the surface's top edge down to stage row `bottom`,
    /// across the whole surface: the header in a window taller than the
    /// stage reaches the top instead of floating under a dark margin.
    fn band_to_top(&mut self, bottom: i32, color: Role) {
        let h = self.stage.origin.1 + self.stage.px(bottom);
        self.draws.push(TextDraw {
            dst: (0, 0, self.stage.surface.0, h.max(0) as u32),
            src: self.solid,
            color: self.palette.get(color).to_f32(),
        });
    }

    /// The focused row's mark: a lighter band with a blue bar down its left
    /// edge, drawn *under* the list's rows. Rows sit closer than the font's
    /// descenders reach, so a band drawn in row order cut the bottom off the
    /// row above it.
    fn focus_row(&mut self, r: Rect) {
        let above = self.draws.split_off(self.list_mark.min(self.draws.len()));
        self.rect(r, ROW_FOCUS);
        self.rect(Rect::new(r.x, r.y, 2, r.h), ACCENT);
        self.draws.extend(above);
    }

    fn rect(&mut self, r: Rect, color: Role) {
        let st = self.stage;
        // Both edges through the step, so a fractional one leaves no seam
        // between two rects that share an edge.
        let (x0, y0) = (st.px(r.x), st.px(r.y));
        let (x1, y1) = (st.px(r.x + r.w.max(0)), st.px(r.y + r.h.max(0)));
        self.draws.push(TextDraw {
            dst: (
                st.origin.0 + x0,
                st.origin.1 + y0,
                (x1 - x0) as u32,
                (y1 - y0) as u32,
            ),
            src: self.solid,
            color: self.palette.get(color).to_f32(),
        });
    }

    fn outline(&mut self, r: Rect, color: Role) {
        self.rect(Rect::new(r.x, r.y, r.w, 1), color);
        self.rect(Rect::new(r.x, r.y + r.h - 1, r.w, 1), color);
        self.rect(Rect::new(r.x, r.y, 1, r.h), color);
        self.rect(Rect::new(r.x + r.w - 1, r.y, 1, r.h), color);
    }

    /// `|` is the dialog font's line break: replaced, so a path draws on one
    /// line.
    fn clean(text: &str) -> String {
        legaia_font::builtin::encode(&text.replace('|', "/"))
    }

    fn width(&self, text: &str) -> i32 {
        self.pitch(self.font.layout_ascii(&Self::clean(text)).advance_x as i32)
    }

    fn pitch(&self, x: i32) -> i32 {
        if self.condense { x * 3 / 4 } else { x }
    }

    fn text(&mut self, x: i32, y: i32, text: &str, color: Role) {
        self.text_scaled(x, y, text, color, 1);
    }

    fn text_scaled(&mut self, x: i32, y: i32, text: &str, color: Role, k: i32) {
        let st = self.stage;
        let layout = self.font.layout_ascii(&Self::clean(text));
        for d in legaia_engine_ui::text_draws_for(&layout, (0, 0), self.palette.get(color).to_f32())
        {
            let (gx, gy) = (
                x + self.pitch(d.dst.0) * k,
                y + (d.dst.1 - self.row_lift) * k,
            );
            let (gw, gh) = (d.dst.2 as i32 * k, d.dst.3 as i32 * k);
            let src_dy = if color == Role::OnAccent {
                self.plain_dy
            } else {
                0
            };
            self.draws.push(TextDraw {
                src: (d.src.0, d.src.1 + src_dy, d.src.2, d.src.3),
                dst: (
                    st.origin.0 + st.px(gx),
                    st.origin.1 + st.px(gy),
                    (st.px(gx + gw) - st.px(gx)) as u32,
                    (st.px(gy + gh) - st.px(gy)) as u32,
                ),
                ..d
            });
        }
    }

    fn text_centered(&mut self, r: Rect, text: &str, color: Role) {
        let w = self.width(text);
        self.text(r.x + (r.w - w) / 2, r.y + (r.h - 12) / 2, text, color);
    }

    /// Word-wrap `text` to `max_w` stage pixels, hard-breaking a word wider
    /// than a line (a path).
    fn wrap(&self, text: &str, max_w: i32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut cur = String::new();
        for word in text.split(' ') {
            let candidate = if cur.is_empty() {
                word.to_string()
            } else {
                format!("{cur} {word}")
            };
            if self.width(&candidate) <= max_w {
                cur = candidate;
                continue;
            }
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            let mut piece = String::new();
            for ch in word.chars() {
                piece.push(ch);
                if self.width(&piece) > max_w {
                    piece.pop();
                    lines.push(std::mem::take(&mut piece));
                    piece.push(ch);
                }
            }
            cur = piece;
        }
        if !cur.is_empty() || lines.is_empty() {
            lines.push(cur);
        }
        lines
    }

    /// `text`, cut from the left with "..." until it fits `max_w`.
    fn ellipsize_left(&self, text: &str, max_w: i32) -> String {
        if self.width(text) <= max_w {
            return text.to_string();
        }
        let chars: Vec<char> = text.chars().collect();
        for start in 1..chars.len() {
            let s = format!("...{}", chars[start..].iter().collect::<String>());
            if self.width(&s) <= max_w {
                return s;
            }
        }
        "...".into()
    }

    /// `text` cut to `max_w` pixels by dropping characters from its end
    /// behind `...` - for a name, whose start says what it is.
    /// `text` cut in the middle to `max_w`: the end of a file name (a seed,
    /// `(Track 2)`, a translation's tag) is usually what tells two apart.
    fn ellipsize_middle(&self, text: &str, max_w: i32) -> String {
        if self.width(text) <= max_w {
            return text.to_string();
        }
        let chars: Vec<char> = text.chars().collect();
        for keep in (2..chars.len()).rev() {
            let head = keep.div_ceil(2);
            let tail = keep - head;
            let shown: String = chars[..head]
                .iter()
                .chain(std::iter::once(&'.'))
                .chain(std::iter::once(&'.'))
                .chain(std::iter::once(&'.'))
                .chain(chars[chars.len() - tail..].iter())
                .collect();
            if self.width(&shown) <= max_w {
                return shown;
            }
        }
        String::from("...")
    }

    fn ellipsize_right(&self, text: &str, max_w: i32) -> String {
        if self.width(text) <= max_w {
            return text.to_string();
        }
        let chars: Vec<char> = text.chars().collect();
        for end in (1..chars.len()).rev() {
            let s = format!("{}...", chars[..end].iter().collect::<String>().trim_end());
            if self.width(&s) <= max_w {
                return s;
            }
        }
        "...".into()
    }
}

// --- The game process --------------------------------------------------

/// Start the game in a child process, its output copied into
/// [`launcher::GAME_LOG`] (in the data directory) as well as to this
/// process's own stdout / stderr, so a terminal still shows it.
fn spawn_game(
    info: &DiscInfo,
    settings: &LauncherSettings,
    online: bool,
    resume: Option<&Path>,
) -> Result<Running> {
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().context("locate the legaia-engine executable")?;
    let mut cmd = Command::new(&exe);
    match resume {
        Some(save) => cmd.args(launcher::play_args_continuing(info, settings, save)),
        None => cmd.args(launcher::play_args_with(info, settings)),
    };
    if online {
        cmd.arg("--multiplayer");
    }
    cmd.env(launcher::FROM_LAUNCHER_ENV, "1");
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    console::no_window_if_detached(&mut cmd);
    let log_path = std::env::current_dir()
        .ok()
        .map(|d| d.join(launcher::GAME_LOG));
    let log = log_path
        .as_ref()
        .and_then(|p| std::fs::File::create(p).ok())
        .map(|f| Arc::new(Mutex::new(f)));
    let mut child = cmd
        .spawn()
        .with_context(|| format!("start {}", exe.display()))?;
    let mut pumps = Vec::new();
    let window_up = Arc::new(std::sync::atomic::AtomicBool::new(false));
    if let Some(out) = child.stdout.take() {
        pumps.push(pump(out, log.clone(), false, Some(window_up.clone())));
    }
    if let Some(err) = child.stderr.take() {
        pumps.push(pump(err, log.clone(), true, None));
    }
    Ok(Running {
        child,
        log: log.and(log_path),
        pumps,
        window_up,
        started: Instant::now(),
    })
}

/// Copy one of the game's output streams to the log and to the launcher's
/// own; with `window_up`, also watch it for [`launcher::WINDOW_UP_LINE`].
fn pump<R: Read + Send + 'static>(
    mut src: R,
    log: Option<Arc<Mutex<std::fs::File>>>,
    to_stderr: bool,
    window_up: Option<Arc<std::sync::atomic::AtomicBool>>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        let mut watch = window_up.map(|flag| (flag, launcher::WindowUpWatch::default()));
        loop {
            let n = match src.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            if let Some((flag, w)) = &mut watch
                && w.feed(&buf[..n])
            {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
                watch = None;
            }
            if let Some(l) = &log
                && let Ok(mut f) = l.lock()
            {
                let _ = f.write_all(&buf[..n]);
            }
            let _ = if to_stderr {
                std::io::stderr().write_all(&buf[..n])
            } else {
                std::io::stdout().write_all(&buf[..n])
            };
        }
    })
}

/// The help-box account of a failed game: how it ended, then either what is
/// wrong with the disc (the disc card names the problem too) or where the
/// log is - second, so the reason after it can never push it out of the
/// box - and the reason the log gives.
fn failure_message(
    status: &std::process::ExitStatus,
    log: Option<&Path>,
    log_text: Option<&str>,
    disc_problem: Option<&DiscProblem>,
) -> Vec<Message> {
    let mut msg = vec![(legaia_app_theme::game_exit::exit_headline(status), WARN)];
    if let Some(p) = disc_problem {
        msg.extend(problem_message(p));
        return msg;
    }
    if let Some(log) = log {
        msg.push((
            format!(
                "{} in the saves folder.",
                log.file_name().unwrap_or_default().to_string_lossy()
            ),
            FAINT,
        ));
    }
    if let Some(why) = log_text.and_then(legaia_app_theme::game_exit::failure_detail) {
        msg.push((why, DIM));
    }
    msg
}

/// The text Ctrl+C copies after a failed game.
fn failure_report(status: &std::process::ExitStatus, log_text: Option<&str>) -> String {
    use legaia_app_theme::game_exit;
    game_exit::report_text(
        "legaia-engine",
        legaia_release_version::VERSION,
        &game_exit::exit_headline(status),
        log_text.and_then(game_exit::failure_detail).as_deref(),
        log_text,
        game_exit::home_folder().as_deref(),
    )
}

/// What the last crash left in the data directory, and where, once.
fn take_crash_file() -> Option<(PathBuf, String)> {
    let dir = launcher::data_dir()?;
    let file = legaia_app_theme::crash_report::take(launcher::CRASH_PROGRAM, &dir)?;
    let text = std::fs::read_to_string(&file).ok()?;
    Some((file, text))
}

/// Open `dir` in the platform's file manager, or a file in its own program.
fn open_folder(dir: &Path) -> std::io::Result<()> {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
}

/// The disc card's one-line summary of `p`; the full reason goes in the
/// help box ([`problem_message`]).
/// One line naming a mounted memory card and what the game will find on it.
fn card_summary(info: &launcher::CardInfo) -> String {
    let name = name_in_text(&info.path);
    match info.saves {
        0 => format!("Card 2 is {name}, no Legaia saves yet."),
        1 => format!("Card 2 is {name}, 1 save."),
        n => format!("Card 2 is {name}, {n} saves."),
    }
}

/// The advice under a memory card that would not mount.
const CARD_FIX: &str = "Choose a .mcr, .mcd, .gme or .mcs card (Shift+Enter), or Delete.";

/// The narrowest the disc card's memory-card note is worth drawing.
const CARD_BADGE_MIN: &str = "Card 2: a...b.mcr";

/// The disc card's note of the mounted memory card and its ink: the file's
/// name and how many saves the game will list, or that it cannot be read.
/// `None` with no card mounted.
fn card_badge(card: Option<&Result<launcher::CardInfo, String>>) -> Option<(String, Role)> {
    match card? {
        Ok(info) => {
            let name = info
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let saves = match info.saves {
                1 => "1 save".to_string(),
                n => format!("{n} saves"),
            };
            Some((format!("Card 2: {name}, {saves}"), DIM))
        }
        Err(_) => Some(("Card 2 cannot be read".to_string(), WARN)),
    }
}

/// Why the game could not be saved, in the help box's lines: a card's worth
/// is written to the saves folder and taken away again. `None`: it can be.
fn saves_problem() -> Option<Vec<(String, Role)>> {
    use legaia_app_theme::settings_file::{can_write, write_problem};
    let card = launcher::own_card_path();
    let dir = card.parent()?;
    let error = can_write(dir, CARD_BYTES).err()?;
    log::warn!("launcher: {} cannot be written: {error}", dir.display());
    // The folder is relative to the data directory the launcher runs in.
    let full = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let (why, what_to_do) = write_problem(Path::new(&short_folder(&full)), &error);
    Some(vec![
        ("The game would not be able to save.".into(), WARN),
        (why, WARN),
        (what_to_do.into(), INK),
        ("Play again starts the game anyway.".into(), DIM),
    ])
}

/// A PlayStation memory card's size, what a save writes.
const CARD_BYTES: usize = 128 * 1024;

/// *Saves folder*'s help: the game's own card is in that folder; an
/// emulator card can ride beside it as card 2 (`--card`).
///
/// `others` is how many cards used before the second action can step to
/// ([`LauncherSettings::other_recent_cards`]).
///
/// `folder` is the data directory, named so the player sees where the files
/// are without opening it; `portable` says the program folder holds it.
fn data_folder_help(
    folder: Option<&Path>,
    portable: bool,
    card: Option<&Result<launcher::CardInfo, String>>,
    others: usize,
) -> String {
    let mut s = match folder {
        Some(dir) if portable => {
            format!("Open {} (portable): saves, settings. ", short_folder(dir))
        }
        Some(dir) => format!("Open {}: your saves and settings. ", short_folder(dir)),
        None => String::from("Open the folder your saves and settings live in. "),
    };
    match (card, others) {
        (None, 0) => {
            s.push_str("Right-click or Shift+Enter: use an emulator memory card as card 2.")
        }
        (None, _) => s.push_str("Right-click or Shift+Enter: card 2 from a card used before."),
        (Some(Ok(info)), others) => {
            s.push_str(&card_summary(info));
            s.push_str(if others > 0 {
                " Shift+Enter: the next. Delete removes it."
            } else {
                " Delete removes it."
            });
        }
        (Some(Err(_)), _) => s.push_str("Card 2 cannot be read. Delete removes it."),
    }
    s
}

/// What a controller button does on the launcher screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PadNav {
    /// Up / Down: the focus.
    Focus(i32),
    /// Left / Right: step an option, or change column.
    Horizontal(i8),
    /// L1 / R1: a page of the option list.
    Page(i32),
    /// Circle: out of the Controls page.
    Back,
    /// Cross (`1`) or Triangle, the right-click (`-1`).
    Activate(i8),
    /// Start: play the ready disc.
    Play,
    /// Square: the keyboard's `Delete` - the option back on its default,
    /// a remembered disc or card forgotten, the pack or card cleared.
    Reset,
    /// L2 (`-1`) / R2 (`1`): the keyboard's Shift+Up / Shift+Down - the
    /// section before or after in the option list, an enabled pack moved in
    /// the order on the Mods page.
    Reorder(i32),
}

/// A held controller move steps again, as a held arrow key does
/// (`gamepad::NavRepeat`, the `F12` panel's too). Only the moves repeat
/// (D-pad, stick, L1 / R1); a held Cross does not press twice.
#[derive(Debug)]
struct NavRepeat {
    repeat: legaia_engine_system::gamepad::NavRepeat,
    epoch: Instant,
}

impl Default for NavRepeat {
    fn default() -> Self {
        Self {
            repeat: Default::default(),
            epoch: Instant::now(),
        }
    }
}

impl NavRepeat {
    /// The moves to repeat this poll, given what the controller holds.
    fn step(&mut self, held: u16, now: Instant) -> u16 {
        use legaia_engine_system::pad::PadButton as B;
        let moves = B::Up.mask()
            | B::Down.mask()
            | B::Left.mask()
            | B::Right.mask()
            | B::L1.mask()
            | B::R1.mask();
        let ms = now.saturating_duration_since(self.epoch).as_millis() as u64;
        self.repeat.step(held, moves, ms)
    }
}

/// The launcher actions for one poll's newly pressed PSX buttons, in order:
/// the moves first, then at most one activation (Triangle before Cross
/// before Start), so a chord cannot both play and change an option.
fn pad_nav(pressed: u16) -> Vec<PadNav> {
    use legaia_engine_system::pad::PadButton as B;
    let on = |b: B| pressed & b.mask() != 0;
    let mut out = Vec::new();
    for (b, nav) in [
        (B::Up, PadNav::Focus(-1)),
        (B::Down, PadNav::Focus(1)),
        (B::Left, PadNav::Horizontal(-1)),
        (B::Right, PadNav::Horizontal(1)),
        (B::L1, PadNav::Page(-1)),
        (B::R1, PadNav::Page(1)),
        (B::Circle, PadNav::Back),
        (B::Square, PadNav::Reset),
        (B::L2, PadNav::Reorder(-1)),
        (B::R2, PadNav::Reorder(1)),
    ] {
        if on(b) {
            out.push(nav);
        }
    }
    if on(B::Triangle) {
        out.push(PadNav::Activate(-1));
    } else if on(B::Cross) {
        out.push(PadNav::Activate(1));
    } else if on(B::Start) {
        out.push(PadNav::Play);
    }
    out
}

/// A path's file name, for a line that names a disc.
fn file_name_of(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string())
}

/// The most letters of a file name a sentence carries ([`name_in_text`]).
const NAME_IN_TEXT: usize = 36;

/// `p`'s file name for use in a sentence: a long one loses its middle, so
/// the sentence still fits the help box and the name keeps its start and its
/// extension.
fn name_in_text(p: &Path) -> String {
    let name = file_name_of(p);
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= NAME_IN_TEXT {
        return name;
    }
    let keep = NAME_IN_TEXT - 3;
    let tail = keep / 3;
    let head: String = chars[..keep - tail].iter().collect();
    let tail: String = chars[chars.len() - tail..].iter().collect();
    format!("{}...{tail}", head.trim_end())
}

/// What a pack's own errors are for: its author, not the player.
const PACK_ERRORS_FIX: &str = "Its author has to fix that; get a newer copy.";

/// A pack file that did not open, the name alone (a whole path pushed the
/// reason out of the box), the reason and the way on.
fn pack_unread_status(path: &Path, why: &str) -> Vec<Message> {
    vec![
        (format!("{} was not added:", name_in_text(path)), WARN),
        (sentence(why), WARN),
        ("Choose an .lxpack, or a pack's folder.".into(), DIM),
    ]
}

/// A portable start with no saves of its own yet: where the earlier ones are
/// and how to bring them.
fn saves_left_status(old: &Path) -> Vec<Message> {
    vec![
        (
            "Portable: your earlier saves are not here yet.".into(),
            ACCENT,
        ),
        (
            format!(
                "Copy {} into the Saves folder to keep them.",
                launcher::short_user_path(old)
            ),
            DIM,
        ),
    ]
}

/// The line that offers a remembered disc back.
fn recent_offer_line(offer: &DiscInfo) -> String {
    format!(
        "Right-click or Shift+Enter: {}, used before.",
        name_in_text(&offer.path)
    )
}

/// The disc card's folder line: the last two folders, which are what a
/// person recognises (the full path is in the help for *Change disc*), with
/// `...` only when folders were left out. A root or drive prefix is not a
/// folder: `/media/usb` shows whole.
fn short_folder(dir: &Path) -> String {
    use std::path::Component;
    let names: Vec<String> = dir
        .components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    if names.len() > 2 {
        format!(".../{}", names[names.len() - 2..].join("/"))
    } else {
        dir.display().to_string()
    }
}

/// What dropping `path` on the window will do, shown while it is dragged
/// over: the routing [`LauncherApp::open_path`] applies to the drop.
fn drop_hint(path: &Path) -> String {
    let name = name_in_text(path);
    if launcher::expansion_pack_path(path).is_some() {
        format!("Drop to play with the expansion pack {name}.")
    } else if launcher::is_disc_patch_file(path) {
        format!("Drop to apply {name} to a copy of your disc.")
    } else if launcher::is_card_file(path) {
        format!("Drop to load the saves on the memory card {name}.")
    } else if launcher::is_session_file(path) {
        format!("Drop to continue the session saved in {name}.")
    } else {
        format!("Drop to use {name} as the disc.")
    }
}

/// *Change disc*'s help while another remembered disc is on offer: the disc
/// card already shows the current one.
fn change_disc_help(offer: &DiscInfo) -> String {
    format!(
        "Pick another disc image (Ctrl+O). Right-click or Shift+Enter: {}, chosen before.",
        name_in_text(&offer.path)
    )
}

/// *Choose disc*'s help with no usable disc but a remembered one on offer.
fn choose_disc_help(offer: &DiscInfo) -> String {
    format!(
        "Pick your disc image (.bin or .cue). {}",
        recent_offer_line(offer)
    )
}

/// The help box's lines for a disc problem; with a remembered disc on offer,
/// the problem's reason and the offer in place of its advice.
fn problem_status(p: &DiscProblem, offer: Option<&DiscInfo>) -> Vec<Message> {
    let mut msg = problem_message(p);
    if let Some(o) = offer {
        msg.truncate(1);
        msg.push((recent_offer_line(o), GOOD));
    }
    msg
}

/// The help box's lines for a disc that was offered and refused. With a
/// good disc kept (`kept`), the disc card still shows that one, so the box
/// leads with [`KEPT_DISC_HEADLINE`]: the refusal's own headline took two
/// lines of a box the reason and its advice already fill.
fn refused_status(p: &DiscProblem, kept: bool) -> Vec<Message> {
    let mut msg = problem_message(p);
    if kept {
        msg.insert(0, (KEPT_DISC_HEADLINE.into(), WARN));
    }
    if msg.is_empty() {
        msg.push((p.to_string(), WARN));
    }
    msg
}

/// The help box on opening when the remembered disc broke (`p`) and the
/// search found a good one: what was wrong, then that Play takes the
/// found disc. The disc card already shows the found one.
fn found_instead_status(p: &DiscProblem, found: &DiscInfo) -> Vec<Message> {
    let head = match p {
        DiscProblem::BadSettings {
            kept: Some(kept), ..
        } => format!("{} (kept as {}).", problem_headline(p), file_name_of(kept)),
        _ => match problem_path(p) {
            Some(path) => format!(
                "{}: {}.",
                remembered_headline(p).unwrap_or_else(|| problem_headline(p)),
                name_in_text(path)
            ),
            None => sentence(&problem_headline(p)),
        },
    };
    vec![
        (head, WARN),
        (
            format!(
                "Play uses {}, found in your folders, instead.",
                name_in_text(&found.path)
            ),
            GOOD,
        ),
    ]
}

/// [`problem_headline`] for the disc the settings remember, when the
/// problem is one with the file itself: it reads as the disc used last
/// time, not as a file the player has just chosen. `None` for the rest.
fn remembered_headline(p: &DiscProblem) -> Option<String> {
    Some(
        match p {
            DiscProblem::Unreadable { .. } => "The disc used last time is not a usable disc image",
            DiscProblem::WrongDisc { .. } => "The disc used last time is not Legend of Legaia",
            _ => return None,
        }
        .into(),
    )
}

fn problem_headline(p: &DiscProblem) -> String {
    match p {
        DiscProblem::NotSet => "Choose your Legend of Legaia disc image",
        DiscProblem::BadSettings { .. } => "The saved settings could not be read",
        DiscProblem::Missing(_) => "There is no file there",
        DiscProblem::Moved(_) => "The disc used last time is no longer there",
        DiscProblem::Unreadable { .. } => "That file is not a usable disc image",
        DiscProblem::WrongDisc { .. } => "That disc is not Legend of Legaia",
        // The game, in a release that does not start: not "another disc".
        DiscProblem::OtherRelease { version, .. } => {
            return format!("Legend of Legaia ({}) does not play here", version.name());
        }
    }
    .into()
}

/// The file a problem is about, when it names one.
fn problem_path(p: &DiscProblem) -> Option<&Path> {
    match p {
        DiscProblem::Missing(p) | DiscProblem::Moved(p) => Some(p),
        DiscProblem::Unreadable { path, .. }
        | DiscProblem::WrongDisc { path, .. }
        | DiscProblem::OtherRelease { path, .. } => Some(path),
        // The card shows where the unreadable file now is.
        DiscProblem::BadSettings { path, kept, .. } => Some(kept.as_deref().unwrap_or(path)),
        DiscProblem::NotSet => None,
    }
}

/// The help-box explanation of `p`, with what to do about it.
fn problem_message(p: &DiscProblem) -> Vec<Message> {
    let (why, hint): (String, String) = match p {
        DiscProblem::NotSet => return Vec::new(),
        // The box is small: the file's name, not its folder (the log and
        // the terminal line carry the whole path).
        DiscProblem::BadSettings { why, kept, .. } => (
            sentence(why),
            match kept {
                Some(k) => format!(
                    "The old file was kept as {}. Choose the disc again.",
                    file_name_of(k)
                ),
                None => "That file is left as it is. Choose the disc again.".into(),
            },
        ),
        DiscProblem::Missing(_) | DiscProblem::Moved(_) => (
            "The file is not there: moved, renamed, or on a drive that is not connected.".into(),
            "Connect the drive or choose the file again.".into(),
        ),
        DiscProblem::Unreadable { reason, fix, .. } => (
            sentence(reason),
            fix.clone().unwrap_or_else(|| {
                "Choose the .bin of your disc copy, or the .cue beside it.".into()
            }),
        ),
        DiscProblem::WrongDisc { reason, fix, .. } => (
            sentence(reason),
            fix.clone()
                .unwrap_or_else(|| "Choose the image of your Legend of Legaia game disc.".into()),
        ),
        DiscProblem::OtherRelease { version, .. } => (
            sentence(&DiscProblem::other_release_why(*version)),
            DiscProblem::other_release_fix(*version),
        ),
    };
    vec![(why, WARN), (hint, DIM)]
}

/// `s` as a sentence: capitalised, ending in one full stop.
fn sentence(s: &str) -> String {
    let s = capitalise_first(s.trim());
    if s.ends_with(['.', '!', '?']) {
        s
    } else {
        format!("{s}.")
    }
}

/// The rows the buttons take: those after the first [`FULL_BUTTONS`] share
/// one by twos, so the help box under them keeps room for a whole message.
const BUTTON_ROWS: i32 = FULL_BUTTONS + (BUTTONS.len() as i32 - FULL_BUTTONS) / 2;

/// A button label that fits a button `w` stage pixels wide, with a margin
/// on each side: the label itself, else its short form, else the label
/// ellipsized. The placeholder font the screen letters in before a disc is
/// chosen is wider than the disc's, and "Saves folder" ran past the edges
/// of its half-width button on a first run.
fn fit_button_label(c: &Canvas, label: &str, w: i32) -> String {
    let room = w - 2 * BUTTON_LABEL_MARGIN;
    if c.width(label) <= room {
        return label.to_string();
    }
    let short = match label {
        "Saves folder" => Some("Saves"),
        "Play online" => Some("Online"),
        "Resume game" => Some("Resume"),
        "Title screen" => Some("Title"),
        _ => None,
    };
    match short {
        Some(s) if c.width(s) <= room => s.to_string(),
        _ => c.ellipsize_right(label, room),
    }
}

/// The *Update* button's labels in `state`, longest first, and whether it
/// is a button to press (`false` while it installs or once it has); `None`
/// when there is no update. The shorter forms are for a half-row button
/// too narrow for the version: the help box names it.
fn update_label(state: &legaia_updater::State) -> Option<(Vec<String>, bool)> {
    use legaia_updater::State;
    Some(match state {
        State::Checking | State::UpToDate => return None,
        State::Available(u) => (
            vec![
                format!("Update to {}", u.version),
                format!("Update {}", u.version),
                "Update".into(),
            ],
            true,
        ),
        State::Failed(..) => (vec!["Retry update".into(), "Retry".into()], true),
        State::Installing(f) => {
            let pc = format!("{:.0}%", f * 100.0);
            (vec![format!("Updating {pc}"), pc], false)
        }
        State::Installed(v) => (vec![format!("Updated to {v}"), "Updated".into()], false),
    })
}

/// The first of `labels` that fits a button `w` stage pixels wide, else the
/// last ellipsized.
fn fit_update_label(c: &Canvas, labels: &[String], w: i32) -> String {
    let room = w - 2 * BUTTON_LABEL_MARGIN;
    labels
        .iter()
        .find(|l| c.width(l) <= room)
        .cloned()
        .unwrap_or_else(|| c.ellipsize_right(labels.last().map_or("", |l| l), room))
}

/// Stage pixels kept clear between a button's edge and its label.
const BUTTON_LABEL_MARGIN: i32 = 3;

/// Which of the full-width rows another button shares ([`right_half`]).
#[derive(Debug, Clone, Copy, Default)]
struct Split {
    /// *Title screen* beside *Play* ([`LauncherApp::resumes`]).
    play: bool,
    /// *Update* beside *Play online* ([`LauncherApp::update_shown`]).
    online: bool,
}

/// Button `i`'s rect: the first [`FULL_BUTTONS`] take a full-width row
/// each, the rest pair up two to a row.
/// `extra_w` is the stage's added width ([`Stage::extra_w`]); a row in
/// `split` keeps its left half.
fn button_rect(i: usize, extra_w: i32, split: Split) -> Rect {
    let r = button_rect_at(i, extra_w);
    if (split.play && i == PLAY_INDEX) || (split.online && i == ONLINE_INDEX) {
        let u = right_half(i, extra_w);
        return Rect::new(r.x, r.y, u.x - BUTTON_GAP - r.x, r.h);
    }
    r
}

/// The right half of full-width button `i`'s row, the width of a paired
/// button: *Title screen*'s beside *Play*, *Update*'s beside *Play online*.
fn right_half(i: usize, extra_w: i32) -> Rect {
    let row = button_rect_at(i, extra_w);
    let half = (row.w - BUTTON_GAP) / 2;
    Rect::new(row.x + row.w - half, row.y, half, row.h)
}

/// *Play*'s and *Play online*'s indices in [`BUTTONS`].
const PLAY_INDEX: usize = 0;
const ONLINE_INDEX: usize = 1;
/// Stage pixels between two buttons that share a row.
const BUTTON_GAP: i32 = 4;

fn button_rect_at(i: usize, extra_w: i32) -> Rect {
    // The first three buttons take a row each; the rest pair up, two to a
    // row: the four pages of the right column (Options / Mods, Controls /
    // Recent), then Saves folder / Quit.
    let i = i as i32;
    let left_w = LEFT_W + left_extra(extra_w);
    if i < FULL_BUTTONS {
        return Rect::new(LEFT_X, COLUMNS_Y + i * BUTTON_PITCH, left_w, BUTTON_H);
    }
    let paired = i - FULL_BUTTONS;
    let y = COLUMNS_Y + (FULL_BUTTONS + paired / 2) * BUTTON_PITCH;
    let half = (left_w - BUTTON_GAP) / 2;
    let x = if paired % 2 == 0 {
        LEFT_X
    } else {
        LEFT_X + left_w - half
    };
    Rect::new(x, y, half, BUTTON_H)
}

/// How many of [`BUTTONS`] take a whole row.
const FULL_BUTTONS: i32 = 3;

/// The help box under the buttons, on a stage [`Stage::extra`] rows taller
/// and [`Stage::extra_w`] columns wider than the base one.
/// The *UI layout* row's preset previews along the bottom of the help box
/// `help`, each a schematic 16:9 frame (`ui_layout::preset_thumbnail`) over
/// its name, the chosen one ringed in the accent. Returns the stage row the help
/// text must stop above.
fn ui_layout_previews(
    c: &mut Canvas,
    help: Rect,
    chosen: legaia_engine_camera::widescreen::UiLayoutPreset,
) -> i32 {
    use legaia_engine_camera::widescreen::UiLayoutPreset;
    use legaia_engine_ui::ui_layout::{PREVIEW_GROUND, preset_thumbnail};
    let presets = [
        UiLayoutPreset::Original,
        UiLayoutPreset::Wide,
        UiLayoutPreset::WideLarge,
    ];
    let gap = 6;
    // Each preview takes a cell as wide as its name, so the names never run
    // into each other.
    let names: Vec<i32> = presets.iter().map(|p| c.width(p.title())).collect();
    let room = help.w - 12 - 2 * gap;
    let mut w = 96;
    while w > 32 && names.iter().map(|&n| n.max(w)).sum::<i32>() > room {
        w -= 4;
    }
    let h = w * 9 / 16;
    let caption = 12;
    let top = help.y + help.h - 6 - caption - h;
    let cells: Vec<i32> = names.iter().map(|&n| n.max(w)).collect();
    let total = cells.iter().sum::<i32>() + 2 * gap;
    let mut cell_x = help.x + (help.w - total) / 2;
    for (i, p) in presets.into_iter().enumerate() {
        let x = cell_x + (cells[i] - w) / 2;
        let frame = Rect::new(x, top, w, h);
        c.outline(
            Rect::new(x - 1, top - 1, w + 2, h + 2),
            if p == chosen { ACCENT } else { FAINT },
        );
        let st = c.stage;
        let mut quad = |r: [f32; 4], color: [f32; 4]| {
            let (x0, y0) = (st.px(frame.x), st.px(frame.y));
            let (fw, fh) = (st.px(frame.x + frame.w) - x0, st.px(frame.y + frame.h) - y0);
            let qx0 = x0 + (r[0] * fw as f32).round() as i32;
            let qy0 = y0 + (r[1] * fh as f32).round() as i32;
            let qx1 = x0 + ((r[0] + r[2]) * fw as f32).round() as i32;
            let qy1 = y0 + ((r[1] + r[3]) * fh as f32).round() as i32;
            c.draws.push(TextDraw {
                dst: (
                    st.origin.0 + qx0,
                    st.origin.1 + qy0,
                    (qx1 - qx0).max(1) as u32,
                    (qy1 - qy0).max(1) as u32,
                ),
                src: c.solid,
                color,
            });
        };
        quad([0.0, 0.0, 1.0, 1.0], PREVIEW_GROUND);
        for r in preset_thumbnail(p) {
            let color = r.part.ink();
            quad(r.rect, color);
        }
        let name = p.title();
        let ink = if p == chosen { ACCENT } else { DIM };
        c.text(
            cell_x + (cells[i] - c.width(name)) / 2,
            top + h + 2,
            name,
            ink,
        );
        cell_x += cells[i] + gap;
    }
    top - 4
}

fn help_rect(st: &Stage) -> Rect {
    let y = COLUMNS_Y + BUTTON_ROWS * BUTTON_PITCH + 4;
    Rect::new(
        LEFT_X,
        y,
        LEFT_W + left_extra(st.extra_w),
        STAGE_H + st.extra - PAD - y,
    )
}

/// The right-hand panel (options or controls), as [`help_rect`].
fn panel_rect(st: &Stage) -> Rect {
    let left = left_extra(st.extra_w);
    Rect::new(
        RIGHT_X + left,
        COLUMNS_Y,
        RIGHT_W + st.extra_w - left,
        STAGE_H + st.extra - PAD - COLUMNS_Y,
    )
}

/// How many of the rebind session's rows the Controls page lists: its order
/// ends on L3 and R3, which no default binds and the game never reads.
const BIND_ROWS: u8 = 14;

/// The controls panel's lines: the headings, the rows, the reset row and
/// the controllers' row.
#[cfg(test)]
const CONTROLS_ROWS: i32 = BIND_ROWS as i32 + 3;

/// The last column's heading.
const PAD_HEADING: &str = "Controller";

/// A controller button's name in its column.
fn pad_label(pad: &str) -> &str {
    if pad.is_empty() { "none" } else { pad }
}

/// Why a pressed key was refused, and which ones work: the names
/// `keycode_to_name` knows. The rest are the game window's own shortcuts.
const UNBINDABLE_KEY: &str = "That key is a game-window shortcut: I R T Y, F1-F12, Tab, \
                              Backspace, Ctrl, Alt, Home, End, Insert, Delete, PgUp, PgDn, \
                              / \\ `. Other keys work; Esc cancels.";

/// The help line while a row waits for its key.
fn waiting_message(button: &str) -> String {
    format!(
        "Press the key or controller button for {button}. Esc cancels; the button it has \
         keeps it."
    )
}

/// A pad button's name on the Controls page.
fn button_label(name: &str) -> &'static str {
    match name {
        "Up" => "D-pad up",
        "Down" => "D-pad down",
        "Left" => "D-pad left",
        "Right" => "D-pad right",
        "Cross" => "Cross",
        "Circle" => "Circle",
        "Triangle" => "Triangle",
        "Square" => "Square",
        "L1" => "L1",
        "R1" => "R1",
        "L2" => "L2",
        "R2" => "R2",
        "Start" => "Start",
        "Select" => "Select",
        _ => "",
    }
}

/// A key's name as the Controls page shows it.
fn key_label(key: &str) -> &str {
    match key {
        "RShift" => "Right Shift",
        "LShift" => "Left Shift",
        "Up" => "Up arrow",
        "Down" => "Down arrow",
        "Left" => "Left arrow",
        "Right" => "Right arrow",
        k => legaia_engine_system::input::key_label(k),
    }
}

/// Every key on `button`, sorted so the row does not flicker between frames.
fn keys_for_button(m: &Mapping, button: &str) -> String {
    let mut k: Vec<&str> = m
        .bindings
        .iter()
        .filter(|(_, b)| b.as_str() == button)
        .map(|(k, _)| key_label(k))
        .collect();
    k.sort_unstable();
    k.join(", ")
}

/// What a finished rebind did, naming a button the key was taken from.
fn bound_message(before: &Mapping, after: &Mapping, button: &str, key: &str) -> String {
    let done = format!("{} is on {}.", button_label(button), key_label(key));
    match before.bindings.get(key).filter(|b| b.as_str() != button) {
        Some(other) => match keys_for_button(after, other) {
            k if k.is_empty() => format!("{done} {} has no key now.", button_label(other)),
            k => format!("{done} {} moved to {k}.", button_label(other)),
        },
        None => done,
    }
}

/// The stage row just past the controls panel's last line (the fit test's
/// measure of [`LauncherApp::controls_panel`]).
#[cfg(test)]
fn controls_bottom(panel: Rect) -> i32 {
    panel.y + LIST_INSET + CONTROLS_ROWS * ROW_PITCH
}

/// Where the header's right side puts its two lines: the version, and
/// under it the key reminder (`Arrows, Enter, Tab, Esc`, or a controller's
/// `Cross OK, Circle back`), both right-aligned and inside the band's
/// visible rows on a squeezed stage too. The reminder lives here, not at
/// the foot of the help box, so no help text, however long, can push it out.
struct HeaderRight {
    version_text: String,
    version: (i32, i32),
    hint: (i32, i32),
}

///
/// `latest`: the update check found this the newest release, which the
/// version line says when the header has the room beside the title.
///
/// `preparing`: how far the graphics preparation is ([`prepare`]), said in
/// the version's place while it runs.
fn header_right(c: &Canvas, hint: &str, latest: bool, preparing: Option<u8>) -> HeaderRight {
    let sq = c.stage.squeeze;
    // The band shows stage rows `sq .. HEADER_H`: two 12-row lines 3 apart,
    // centred in them.
    let top = sq + (HEADER_H - sq - 27) / 2;
    let right = c.stage.width() - PAD;
    let plain = format!("version {}", legaia_release_version::VERSION);
    let title_end = PAD + c.width(TITLE) * 2;
    let version_text = [", up to date", ", latest"]
        .iter()
        .map(|tail| format!("{plain}{tail}"))
        .filter(|_| latest)
        .find(|t| right - c.width(t) >= title_end + 8)
        .unwrap_or(plain);
    let version_text = match preparing {
        Some(p) => format!("Preparing graphics {p}%"),
        None => version_text,
    };
    HeaderRight {
        version: (right - c.width(&version_text), top),
        hint: (right - c.width(hint), top + 15),
        version_text,
    }
}

/// How a help-box message lays out: its wrapped lines, whether the failure
/// report's copy hint keeps the last line, the last row text may reach,
/// and whether every line fits.
struct HelpLayout {
    lines: Vec<(Vec<String>, Role)>,
    footer: bool,
    bottom: i32,
    /// Read by the fit test; the window draws what fits either way.
    #[cfg_attr(not(test), allow(dead_code))]
    fits: bool,
}

/// `report`: a failed game's report is up, whose copy hint asks for the
/// box's last line. Every other message has the whole box.
fn help_layout(c: &Canvas, msg: &[Message], report: bool) -> HelpLayout {
    let help = help_rect(&c.stage);
    let lines: Vec<(Vec<String>, Role)> = msg
        .iter()
        .map(|(text, ink)| (c.wrap(text, help.w - 12), *ink))
        .collect();
    // The copy hint gives its line up to a report that needs it: cutting
    // the reason off mid-sentence would leave it unread, and Ctrl+C still
    // copies.
    let rows: i32 = lines.iter().map(|(l, _)| l.len() as i32).sum();
    let needed = rows * 12 + 3 * (lines.len() as i32 - 1).max(0);
    let footer = report && needed <= help.h - 6 - 14;
    let bottom = help.y + help.h - if footer { 14 } else { 4 };
    HelpLayout {
        fits: help.y + 6 + needed <= bottom,
        lines,
        footer,
        bottom,
    }
}

/// The help box's note under a changed option row: the first-start value,
/// the key that restores it, and the original game's value when it has one.
fn default_note(row: OptionRow) -> String {
    match row.original_value() {
        Some(orig) if orig == row.default_value() => {
            format!("Default and original: {orig} (Delete).")
        }
        Some(orig) => format!(
            "Default: {} (Delete). Original: {orig}.",
            row.default_value()
        ),
        None => format!("Default: {} (Delete)", row.default_value()),
    }
}

/// The help box's note on how the focused row (at its default) compares
/// with the original game: green when the value is not the original's
/// (naming the original's), dim when it is. `None` for a row the original
/// has no counterpart for.
fn original_note(row: OptionRow, opts: &OptionsState, s: &LauncherSettings) -> Option<Message> {
    let orig = row.original_value()?;
    Some(if row.departs_from_original(opts, s) {
        (format!("Not as in the original game ({orig})."), GOOD)
    } else {
        ("As in the original game.".into(), FAINT)
    })
}

fn capitalise_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Strip the quotes a pasted or shell-copied path often carries.
fn clean_typed_path(s: &str) -> String {
    let t = s.trim();
    let t = t
        .strip_prefix('"')
        .and_then(|x| x.strip_suffix('"'))
        .or_else(|| t.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')))
        .unwrap_or(t);
    t.to_string()
}

/// Whether a checked disc image is the disc in use under another name: a
/// `.cue` beside the `.bin` in use (or the other way round) reads the same
/// `.bin`, so the finder tags it "In use" too, not "Disc image".
fn same_disc_as(in_use: Option<&DiscInfo>, checked: &DiscInfo) -> bool {
    in_use.is_some_and(|d| same_file(&d.bin, &checked.bin))
}

/// Whether two paths name one file (a remembered pack path written before a
/// folder moved under a symlink, say).
fn same_file(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `.cue` that resolves to the `.bin` in use is that disc; another
    /// image is not, and with no disc in use nothing is.
    #[test]
    fn a_cue_beside_the_disc_in_use_is_in_use() {
        let dir = std::env::temp_dir().join(format!("legaia-same-disc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (bin, other) = (dir.join("game.bin"), dir.join("other.bin"));
        std::fs::write(&bin, b"x").unwrap();
        std::fs::write(&other, b"y").unwrap();
        let info = |path: &Path, bin: &Path| DiscInfo {
            path: path.to_path_buf(),
            bin: bin.to_path_buf(),
            executable: launcher::USA_EXECUTABLE.into(),
            text: Default::default(),
        };
        let in_use = info(&bin, &bin);
        assert!(same_disc_as(
            Some(&in_use),
            &info(&dir.join("game.cue"), &bin)
        ));
        assert!(!same_disc_as(Some(&in_use), &info(&other, &other)));
        assert!(!same_disc_as(None, &info(&bin, &bin)));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn folder_line_elides_only_when_folders_were_left_out() {
        assert_eq!(short_folder(Path::new("/media/usb")), "/media/usb");
        assert_eq!(
            short_folder(Path::new("/home/me/Downloads/Legaia")),
            ".../Downloads/Legaia"
        );
        assert_eq!(short_folder(Path::new("discs")), "discs");
    }

    /// The base stage at 2x, as a 960x720 window lays it out.
    const BASE_STAGE: Stage = Stage {
        scale: 2,
        den: 1,
        origin: (0, 0),
        surface: (960, 720),
        squeeze: 0,
        extra: 0,
        extra_w: 0,
    };

    /// [`BASE_STAGE`] with `extra` rows and `extra_w` columns added.
    fn grown(extra: i32, extra_w: i32) -> Stage {
        Stage {
            extra,
            extra_w,
            ..BASE_STAGE
        }
    }

    fn canvas(font: &legaia_font::Font) -> Canvas<'_> {
        Canvas {
            palette: legaia_app_theme::palette(true),
            font,
            solid: (0, 0, 1, 1),
            condense: true,
            plain_dy: 0,
            row_lift: 0,
            stage: BASE_STAGE,
            draws: Vec::new(),
            list_mark: 0,
        }
    }

    /// A window a few rows short of a whole step keeps the step: the header
    /// band gives up the rows and the stage under it is unchanged and on
    /// the surface.
    #[test]
    fn a_window_a_little_short_keeps_its_scale() {
        let full = stage_for((960, 720));
        assert_eq!((full.scale, full.squeeze, full.origin), (2, 0, (0, 0)));
        // A 960x720 window clamped by a 768-pixel screen's panels.
        let short = stage_for((960, 699));
        assert_eq!((short.scale, short.squeeze), (2, 11));
        assert_eq!(short.origin.1 + short.squeeze * short.scale, 0);
        assert!(short.origin.1 + STAGE_H * short.scale <= 699);
        assert_eq!(stage_for((1920, 1080)).scale, 3);
        assert_eq!(stage_for((1366, 705)).scale, 2);
        // Too short for the give: the fractional step below.
        let small = stage_for((960, 690));
        assert_eq!((small.scale, small.den, small.squeeze), (3, 2, 0));
        // The minimum window.
        let min = stage_for((STAGE_W as u32, (STAGE_H - HEADER_GIVE) as u32));
        assert_eq!(
            (min.scale, min.squeeze, min.origin),
            (1, HEADER_GIVE, (0, -HEADER_GIVE))
        );
        // The squeezed header still holds the title: 24 rows of it.
        let title_y = 7 + HEADER_GIVE / 2;
        assert!(title_y >= HEADER_GIVE && title_y + 24 <= HEADER_H);
    }

    /// A window taller than a whole step lengthens the columns instead of
    /// framing the base stage in empty margins: the option list shows more
    /// lines, up to the whole list, and the stage stays on the surface.
    #[test]
    fn a_tall_window_shows_more_of_the_list() {
        assert_eq!(stage_for((960, 720)).extra, 0);
        assert_eq!(
            stage_for((960, 699)).extra,
            0,
            "a squeezed stage adds nothing"
        );
        let tall = stage_for((1600, 1000));
        assert_eq!((tall.scale, tall.extra), (2, 140));
        assert_eq!(tall.origin.1, 0);
        assert!(visible_lines(tall.extra) > VISIBLE_LINES + 9);
        // A very tall window stops at the whole list.
        let huge = stage_for((960, 3000));
        assert_eq!(huge.extra, MAX_EXTRA_H);
        assert!(option_lines_shown(huge.extra) >= all_lines().len());
        assert!(option_lines_shown(huge.extra - ROW_PITCH) < all_lines().len());
        assert!(huge.origin.1 > 0, "past the list the stage centres again");
        // The columns end on the same row on any stage.
        for extra in [0, 70, MAX_EXTRA_H] {
            let st = grown(extra, 0);
            let (help, panel) = (help_rect(&st), panel_rect(&st));
            assert_eq!(help.y + help.h, panel.y + panel.h);
            assert_eq!(panel.y + panel.h, STAGE_H + extra - PAD);
            let lines = visible_lines(extra) as i32;
            assert!(lines * ROW_PITCH + 2 * LIST_INSET <= panel.h);
        }
    }

    #[test]
    fn controller_buttons_drive_the_screen_like_its_keys() {
        use legaia_engine_system::pad::PadButton as B;
        assert!(pad_nav(0).is_empty());
        assert_eq!(pad_nav(B::Down.mask()), [PadNav::Focus(1)]);
        assert_eq!(pad_nav(B::Left.mask()), [PadNav::Horizontal(-1)]);
        assert_eq!(pad_nav(B::R1.mask()), [PadNav::Page(1)]);
        assert_eq!(pad_nav(B::Cross.mask()), [PadNav::Activate(1)]);
        assert_eq!(pad_nav(B::Triangle.mask()), [PadNav::Activate(-1)]);
        assert_eq!(pad_nav(B::Circle.mask()), [PadNav::Back]);
        assert_eq!(pad_nav(B::Square.mask()), [PadNav::Reset]);
        assert_eq!(pad_nav(B::L2.mask()), [PadNav::Reorder(-1)]);
        assert_eq!(pad_nav(B::R2.mask()), [PadNav::Reorder(1)]);
        assert_eq!(pad_nav(B::Start.mask()), [PadNav::Play]);
        // One activation per poll: a chord does not both play and step.
        assert_eq!(
            pad_nav(B::Cross.mask() | B::Start.mask() | B::Up.mask()),
            [PadNav::Focus(-1), PadNav::Activate(1)]
        );
    }

    #[test]
    fn wrap_breaks_words_and_long_paths() {
        let font = legaia_font::Font::placeholder();
        let c = canvas(&font);
        let five = c.width("aa bb");
        assert_eq!(c.wrap("aa bb cc", five), vec!["aa bb", "cc"]);
        let four = c.width("abcd");
        assert_eq!(c.wrap("abcdefghij", four), vec!["abcd", "efgh", "ij"]);
        assert_eq!(c.wrap("", 32), vec![""]);
        assert!(
            c.wrap("x /very/long/path/name.bin", 64)
                .iter()
                .all(|l| c.width(l) <= 64)
        );
    }

    #[test]
    fn ellipsize_keeps_the_end_of_a_path() {
        let font = legaia_font::Font::placeholder();
        let c = canvas(&font);
        let s = c.ellipsize_left("/games/legaia/Legend of Legaia (USA).bin", 120);
        assert!(s.starts_with("..."));
        assert!(s.ends_with(".bin"));
        assert!(c.width(&s) <= 120);
        assert_eq!(c.ellipsize_left("short", 120), "short");
        let s = c.ellipsize_right("Pack: Legend of Legaia: A Long Subtitle", 120);
        assert!(s.starts_with("Pack: "), "{s}");
        assert!(s.ends_with("..."));
        assert!(c.width(&s) <= 120);
        assert_eq!(c.ellipsize_right("short", 120), "short");
    }

    /// The focused row's band is drawn under every row of its list: no
    /// quad drawn after it is a row glyph that started above the band, which
    /// is how the band used to cut the bottom off the row above.
    #[test]
    fn a_focus_band_never_covers_the_row_above_it() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        let font = legaia_font::Font::placeholder();
        let focus_ink = legaia_app_theme::palette(true).get(ROW_FOCUS).to_f32();
        for row in [OptionRow::WholeStepScale, OptionRow::Theme] {
            app.focus = Item::Opt(row);
            app.reveal_focus();
            let mut c = canvas(&font);
            let mut hits = Vec::new();
            app.layout(&mut c, &mut hits);
            let band = c
                .draws
                .iter()
                .position(|d| d.src == c.solid && d.color == focus_ink)
                .expect("the focused row draws its band");
            let top = c.draws[band].dst.1;
            let (x0, x1) = (
                c.draws[band].dst.0,
                c.draws[band].dst.0 + c.draws[band].dst.2 as i32,
            );
            let glyphs_above =
                |d: &TextDraw| d.src != c.solid && d.dst.1 < top && d.dst.0 >= x0 && d.dst.0 < x1;
            assert!(
                c.draws[band..].iter().any(glyphs_above),
                "{row:?}: the rows above are drawn after the band"
            );
            assert!(
                !c.draws[..band]
                    .iter()
                    .any(|d| glyphs_above(d) && d.dst.1 + d.dst.3 as i32 > top),
                "{row:?}: a glyph of the row above lies under the band"
            );
        }
    }

    #[test]
    fn the_disc_card_names_the_mounted_memory_card() {
        assert_eq!(card_badge(None), None);
        let info = |saves| launcher::CardInfo {
            path: PathBuf::from("/cards/epsxe000.mcr"),
            format: "mcr",
            saves,
        };
        assert_eq!(
            card_badge(Some(&Ok(info(1)))),
            Some(("Card 2: epsxe000.mcr, 1 save".to_string(), DIM))
        );
        assert_eq!(
            card_badge(Some(&Ok(info(3)))).unwrap().0,
            "Card 2: epsxe000.mcr, 3 saves"
        );
        assert_eq!(
            card_badge(Some(&Err("no".into()))),
            Some(("Card 2 cannot be read".to_string(), WARN))
        );
        // The note is drawn on the disc card's headline, right of it.
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        app.card = Some(Ok(info(2)));
        let font = legaia_font::Font::placeholder();
        let count = |app: &LauncherApp| {
            let mut c = canvas(&font);
            app.layout(&mut c, &mut Vec::new());
            c.draws.len()
        };
        let with = count(&app);
        app.card = None;
        assert!(with > count(&app), "the note adds its glyphs");
    }

    /// Text on the accent fill takes its glyphs from the shadowless copy of the
    /// atlas; every other ink keeps the shadowed one.
    #[test]
    fn text_on_the_accent_fill_draws_without_letter_shadows() {
        let font = legaia_font::Font::placeholder();
        let mut c = canvas(&font);
        c.plain_dy = 64;
        c.text(0, 0, "Play", INK);
        let shadowed: Vec<_> = c.draws.drain(..).map(|d| d.src).collect();
        c.text(0, 0, "Play", ON_ACCENT);
        let plain: Vec<_> = c.draws.iter().map(|d| d.src).collect();
        assert_eq!(shadowed.len(), plain.len());
        for (a, b) in shadowed.iter().zip(&plain) {
            assert_eq!((a.0, a.1 + 64, a.2, a.3), *b);
        }
    }

    #[test]
    fn layout_hits_every_control_inside_the_stage() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        let font = legaia_font::Font::placeholder();
        let mut hits = Vec::new();
        // The base stage and the widest one.
        for st in [BASE_STAGE, grown(0, MAX_EXTRA_W)] {
            for item in app.order() {
                // Focusing a control scrolls it into view.
                app.focus = item;
                app.reveal_focus();
                let mut c = canvas(&font);
                c.stage = st;
                hits.clear();
                app.layout(&mut c, &mut hits);
                let (_, r) = hits
                    .iter()
                    .find(|(i, _)| *i == item)
                    .unwrap_or_else(|| panic!("{item:?} has no hit rectangle"));
                assert!(
                    r.x >= 0 && r.y >= 0 && r.x + r.w <= st.width() && r.y + r.h <= STAGE_H,
                    "{item:?} {r:?} leaves the stage"
                );
            }
            // No two controls overlap.
            for (i, (a, ra)) in hits.iter().enumerate() {
                for (b, rb) in &hits[i + 1..] {
                    let overlap = ra.x < rb.x + rb.w
                        && rb.x < ra.x + ra.w
                        && ra.y < rb.y + rb.h
                        && rb.y < ra.y + ra.h;
                    assert!(!overlap, "{a:?} {ra:?} overlaps {b:?} {rb:?}");
                }
            }
        }
    }

    /// A window under two whole steps but well over one takes a fractional
    /// step: 640x480 draws at 4/3, not at 1x in its middle, and the stage
    /// fills it.
    #[test]
    fn a_640x480_window_takes_a_fractional_step() {
        let st = stage_for((640, 480));
        assert_eq!((st.scale, st.den), (4, 3));
        assert_eq!((st.squeeze, st.extra, st.extra_w), (0, 0, 0));
        assert_eq!(st.origin, (0, 0));
        assert_eq!(st.px(STAGE_W), 640);
        assert_eq!(st.px(STAGE_H), 480);
        assert_eq!(st.stage_point((639, 479)), (STAGE_W - 1, STAGE_H - 1));
        // Just past the minimum keeps 1x; 720x540 takes 3/2.
        assert_eq!(stage_for((500, 360)).scale, 1);
        assert_eq!(
            (stage_for((720, 540)).scale, stage_for((720, 540)).den),
            (3, 2)
        );
        // Whole steps are unchanged.
        assert_eq!(
            (stage_for((960, 720)).scale, stage_for((960, 720)).den),
            (2, 1)
        );
    }

    /// A wide window widens both columns instead of framing the stage in side
    /// margins, up to a 16:9 stage, and the two columns keep their gap.
    #[test]
    fn a_wide_window_widens_the_columns() {
        assert_eq!(stage_for((960, 720)).extra_w, 0);
        let wide = stage_for((1600, 720));
        assert_eq!((wide.scale, wide.extra_w), (2, MAX_EXTRA_W));
        assert_eq!(wide.origin.0, (1600 - 2 * wide.width()) / 2);
        let (help, panel) = (help_rect(&wide), panel_rect(&wide));
        let (help0, panel0) = (help_rect(&BASE_STAGE), panel_rect(&BASE_STAGE));
        assert!(help.w > help0.w && panel.w > panel0.w);
        assert_eq!(panel.x - (help.x + help.w), panel0.x - (help0.x + help0.w));
        assert_eq!(panel.x + panel.w, wide.width() - PAD);
        assert_eq!(button_rect(0, wide.extra_w, Split::default()).w, help.w);
    }

    /// While *Play* would continue a game, *Title screen* stands beside it:
    /// drawn and hit in its own half, next in the walk, in every font, its
    /// help whole; without such a game it is not there.
    #[test]
    fn a_game_to_resume_brings_the_title_screen_button() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        app.problem = None;
        app.disc = Some(DiscInfo {
            path: "/d/Legaia.bin".into(),
            bin: "/d/Legaia.bin".into(),
            executable: launcher::USA_EXECUTABLE.into(),
            text: Default::default(),
        });
        app.status = None;
        app.pending_session = None;
        assert!(!app.order().contains(&Item::Title));
        for session in [launcher::INTERRUPTED_SAVE, "dropped.lgsf"] {
            app.pending_session = Some(session.into());
            assert_eq!(app.order()[..3], [Item::Play, Item::Title, Item::Online]);
            app.focus = Item::Play;
            app.step_focus(1);
            assert_eq!(app.focus, Item::Title);
            for (font, condense, name) in fonts() {
                let mut c = canvas_for(&font, condense);
                let mut hits = Vec::new();
                app.layout(&mut c, &mut hits);
                let at = |item| hits.iter().find(|(i, _)| *i == item).unwrap().1;
                let (play, title) = (at(Item::Play), at(Item::Title));
                assert_eq!(play.y, title.y, "{name}: one row");
                assert!(play.x + play.w < title.x, "{name}: side by side");
                for (label, r) in [("Resume game", play), ("Title screen", title)] {
                    let shown = fit_button_label(&c, label, r.w);
                    assert!(!shown.contains('.'), "{name}: {label} as {shown}");
                }
                for item in [Item::Play, Item::Title] {
                    app.focus = item;
                    assert!(
                        help_layout(&c, &app.help_lines(), false).fits,
                        "{name}: {item:?}"
                    );
                }
                app.focus = Item::Title;
            }
        }
    }

    #[test]
    fn focus_walks_every_control_and_wraps() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        // The constructor looks in the real folders: a dump found there
        // takes the focus to Play, which starts on it.
        let want = if app.found_disc.is_some() {
            Item::Play
        } else {
            Item::ChooseDisc
        };
        assert_eq!(
            app.focus, want,
            "no disc: focus the picker, or Play on a found one"
        );
        let n = app.order().len() as i32;
        let start = app.focus;
        for _ in 0..n {
            app.step_focus(1);
        }
        assert_eq!(app.focus, start);
        app.switch_column();
        assert_eq!(app.focus, Item::Opt(OPTION_ROWS[0].1));
        app.switch_column();
        assert_eq!(app.focus, start, "Tab back returns to the button it left");
    }

    /// A file dragged over the window is named with what a drop does, by
    /// the same routing the drop takes.
    #[test]
    fn drop_hint_follows_the_drop_routing() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            drop_hint(Path::new("/g/Legend of Legaia (USA).cue")),
            "Drop to use Legend of Legaia (USA).cue as the disc."
        );
        assert!(drop_hint(Path::new("/g/story.lxpack")).contains("expansion pack story.lxpack"));
        assert!(drop_hint(Path::new("/g/epsxe.mcr")).contains("memory card epsxe.mcr"));
        assert!(drop_hint(Path::new("/g/run.LGSF")).contains("session saved in run.LGSF"));
        let ppf = dir.path().join("seed 12345.ppf");
        std::fs::write(&ppf, b"PPF30\x02").unwrap();
        assert!(drop_hint(&ppf).contains("apply seed 12345.ppf"));
        std::fs::write(dir.path().join("pack.toml"), "").unwrap();
        assert!(drop_hint(dir.path()).contains("expansion pack"));
    }

    /// Tab keeps the player's place in each column: an option row walked to
    /// and a button walked to both come back on the next Tab.
    #[test]
    fn tab_returns_to_where_each_column_was_left() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        app.focus = Item::Expansion;
        app.switch_column();
        assert_eq!(app.focus, Item::Opt(OPTION_ROWS[0].1));
        let row = Item::Opt(OPTION_ROWS[5].1);
        app.focus = row;
        app.switch_column();
        assert_eq!(app.focus, Item::Expansion);
        app.focus = Item::Panel;
        app.switch_column();
        assert_eq!(app.focus, row);
        app.switch_column();
        assert_eq!(app.focus, Item::Panel);
        // On the Controls page an option row is not a place to return to.
        app.panel = Panel::Controls;
        app.switch_column();
        assert_eq!(app.focus, Item::Bind(0));
    }

    #[test]
    fn no_subcommand_parses_and_play_args_reach_play_window() {
        use crate::app::cli::{Cli, Cmd};
        use clap::Parser;
        assert!(
            Cli::try_parse_from(["legaia-engine"])
                .unwrap()
                .cmd
                .is_none()
        );
        // `--open` (the game program's "Open with") is the launcher's alone.
        let opened = Cli::try_parse_from(["legaia-engine", "--open", "/g/l.bin"]).unwrap();
        assert!(opened.cmd.is_none());
        assert_eq!(opened.open.as_deref(), Some(Path::new("/g/l.bin")));
        assert!(Cli::try_parse_from(["legaia-engine", "--open", "/g/l.bin", "config"]).is_err());
        let info = DiscInfo {
            path: "/g/l.cue".into(),
            bin: "/g/l.bin".into(),
            executable: launcher::USA_EXECUTABLE.into(),
            text: Default::default(),
        };
        let settings = LauncherSettings {
            switches: legaia_engine_session::session_switches::PersistedSwitches {
                psx_render: true,
                retail: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut argv = vec![OsString::from("legaia-engine")];
        argv.extend(launcher::play_args_with(&info, &settings));
        match Cli::try_parse_from(argv).unwrap().cmd {
            Some(Cmd::PlayWindow {
                disc,
                boot_ui,
                psx_render,
                retail,
                ..
            }) => {
                assert_eq!(disc.as_deref(), Some(Path::new("/g/l.bin")));
                assert!(boot_ui && psx_render && retail);
            }
            other => panic!("expected play-window, got {other:?}"),
        }
        // The gameplay switches parse too (without `--retail`, which clap
        // refuses them beside).
        let settings = LauncherSettings {
            switches: legaia_engine_session::session_switches::PersistedSwitches {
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
        let mut argv = vec![OsString::from("legaia-engine")];
        argv.extend(launcher::play_args_with(&info, &settings));
        match Cli::try_parse_from(argv).unwrap().cmd {
            Some(Cmd::PlayWindow {
                no_entry_pulse,
                smart_monsters,
                arts_saved_list,
                no_smooth_motion,
                load_pauses,
                no_instant_controls,
                retail,
                ..
            }) => {
                assert!(no_entry_pulse && smart_monsters && arts_saved_list && !retail);
                assert!(no_smooth_motion && load_pauses && no_instant_controls);
            }
            other => panic!("expected play-window, got {other:?}"),
        }
        // So do the gameplay-tweak rows.
        let settings = LauncherSettings {
            switches: legaia_engine_session::session_switches::PersistedSwitches {
                no_shiny_seru: true,
                flee_exp: true,
                exp_rate_permille: Some(2000),
                gold_rate_permille: Some(3000),
                no_fortress_encounter_fix: true,
                no_tetsu_spar_fix: true,
                no_enemy_item_cursor_fix: true,
                jewel_fix: true,
                no_hp_readout_guard: true,
                no_stone_scale_fix: true,
                no_bio_castle_approach: true,
                spirit_ap: Some(-16),
                damage_ap: Some(200),
                seru_catch_pct: Some(75),
                enemy_attack_permille: Some(2000),
                enemy_stat_permille: Some(1500),
                equipment_drops: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut argv = vec![OsString::from("legaia-engine")];
        argv.extend(launcher::play_args_with(&info, &settings));
        match Cli::try_parse_from(argv).unwrap().cmd {
            Some(Cmd::PlayWindow {
                no_shiny_seru,
                flee_exp,
                exp_rate,
                gold_rate,
                no_fortress_encounter_fix,
                no_tetsu_spar_fix,
                no_enemy_item_cursor_fix,
                jewel_fix,
                no_hp_readout_guard,
                no_stone_scale_fix,
                no_bio_castle_approach,
                spirit_ap,
                damage_ap,
                seru_catch_rate,
                enemy_attack_count,
                enemy_stat_scale,
                equipment_drops,
                ..
            }) => {
                assert_eq!((spirit_ap, damage_ap), (Some(-16), Some(200)));
                assert_eq!(seru_catch_rate, Some(75));
                assert_eq!(
                    (enemy_attack_count, enemy_stat_scale),
                    (Some(2000), Some(1500))
                );
                assert!(equipment_drops);
                assert!(no_shiny_seru && flee_exp && no_fortress_encounter_fix && jewel_fix);
                assert!(no_tetsu_spar_fix);
                assert!(no_enemy_item_cursor_fix);
                assert!(no_hp_readout_guard);
                assert!(no_stone_scale_fix);
                assert!(no_bio_castle_approach);
                assert_eq!(exp_rate, Some(2000));
                assert_eq!(gold_rate, Some(3000));
            }
            other => panic!("expected play-window, got {other:?}"),
        }
    }

    /// The unfiltered option list.
    fn all_lines() -> Vec<Line> {
        let rows: Vec<OptionRow> = launcher::option_rows().iter().map(|(_, r)| *r).collect();
        option_lines(&rows, true)
    }

    #[test]
    fn option_scroll_reveals_rows_and_their_headings() {
        let lines = all_lines();
        assert!(
            lines.len() > VISIBLE_LINES,
            "the list is longer than the panel"
        );
        let last = lines.len() - 1;
        let max = lines.len() - VISIBLE_LINES;
        // The last row scrolls the view to the end; back at the first row
        // the first heading shows again.
        let s = scroll_to_reveal(&lines, 0, last, VISIBLE_LINES);
        assert_eq!(s, max);
        assert_eq!(scroll_to_reveal(&lines, s, 1, VISIBLE_LINES), 0);
        // A row already in view leaves the scroll alone.
        assert_eq!(scroll_to_reveal(&lines, 2, 5, VISIBLE_LINES), 2);
        // A group's first row brings its heading with it.
        let sound = lines
            .iter()
            .position(|l| *l == Line::Row(OptionRow::MasterVolume))
            .unwrap();
        assert_eq!(lines[sound - 1], Line::Heading("Sound"));
        assert_eq!(
            scroll_to_reveal(&lines, max, sound, VISIBLE_LINES),
            (sound - 2).min(max)
        );
        // A row walked to at either edge brings the line beyond it.
        let s = scroll_to_reveal(&lines, 0, VISIBLE_LINES - 1, VISIBLE_LINES);
        assert_eq!(s, 1, "the row under the bottom row shows");
        assert_eq!(
            scroll_to_reveal(&lines, 5, 5, VISIBLE_LINES),
            4,
            "the line above shows"
        );
        // Every row is reachable and visible within the panel height.
        assert!(VISIBLE_LINES as i32 * ROW_PITCH + 2 * LIST_INSET <= STAGE_H - PAD - COLUMNS_Y);
    }

    #[test]
    fn another_release_is_named_as_the_game_it_is() {
        let europe = DiscProblem::OtherRelease {
            path: "/games/Legend of Legaia (Europe).bin".into(),
            version: legaia_prot::DiscVersion::EuropeEnglish,
        };
        assert_eq!(
            problem_headline(&europe),
            "Legend of Legaia (Europe) does not play here"
        );
        let msg = problem_message(&europe);
        assert_eq!(msg[0].0, "It is the release for Europe (SCES-01752).");
        assert!(
            msg[1].0.starts_with("Legaia Explorer can still browse it"),
            "{msg:?}"
        );
        assert!(
            msg[1].0.ends_with(legaia_prot::PLAYABLE_RELEASES),
            "{msg:?}"
        );
        assert!(
            europe.to_string().contains("is Legend of Legaia, but"),
            "{europe}"
        );
        // Japan's text and layout differ: Explorer does not read its archive.
        let japan = DiscProblem::OtherRelease {
            path: "/games/legaia-jp.bin".into(),
            version: legaia_prot::DiscVersion::Japan,
        };
        assert_eq!(problem_message(&japan)[1].0, legaia_prot::PLAYABLE_RELEASES);
    }

    #[test]
    fn typed_path_quotes_are_stripped() {
        assert_eq!(clean_typed_path("  \"/a b/c.bin\" "), "/a b/c.bin");
        assert_eq!(clean_typed_path("'/a/c.cue'"), "/a/c.cue");
        assert_eq!(clean_typed_path("/plain.bin"), "/plain.bin");
    }

    /// The fonts the launcher letters itself in: the built-in one (first
    /// run, condensed) and, when a disc is known, the disc's dialog font.
    fn fonts() -> Vec<(legaia_font::Font, bool, &'static str)> {
        let mut v = vec![(legaia_font::Font::placeholder(), true, "built-in font")];
        if let Some(bin) = std::env::var_os("LEGAIA_DISC_BIN")
            && let Some(f) = launcher::disc_font(Path::new(&bin))
        {
            v.push((f, false, "disc font"));
        } else {
            eprintln!("skip: disc-font half (LEGAIA_DISC_BIN unset)");
        }
        v
    }

    /// A language's name and a folder's draw every letter, accents
    /// included, in the built-in font and in the disc's.
    #[test]
    fn accented_letters_take_their_own_room() {
        for (font, condense, which) in fonts() {
            let c = canvas_for(&font, condense);
            for l in legaia_translate::language::LANGUAGES {
                for ch in l.own.chars().filter(|ch| !ch.is_ascii()) {
                    let w = c.width(&ch.to_string());
                    assert!(w >= c.width("i"), "{which}: {ch} in {} is {w} px", l.own);
                }
            }
            assert_eq!(c.width("João"), c.width("Joao"), "{which}");
        }
    }

    fn canvas_for(font: &legaia_font::Font, condense: bool) -> Canvas<'_> {
        Canvas {
            condense,
            plain_dy: 0,
            ..canvas(font)
        }
    }

    /// Every message the help box shows, in its widest form.
    fn help_messages() -> Vec<(String, Vec<Message>)> {
        let mut out: Vec<(String, Vec<Message>)> = Vec::new();
        let one = |s: &str| vec![(s.to_string(), DIM)];
        for (_, row) in OPTION_ROWS {
            out.push((row.label().into(), one(row.help())));
            out.push((
                format!("{} (changed)", row.label()),
                vec![(row.help().to_string(), DIM), (default_note(row), ACCENT)],
            ));
            if let Some(orig) = row.original_value() {
                out.push((
                    format!("{} (not original)", row.label()),
                    vec![
                        (row.help().to_string(), DIM),
                        (format!("Not as in the original game ({orig})."), GOOD),
                    ],
                ));
            }
            if row.overridden_by_retail() {
                let s = format!("{} Off while No enhancements is on.", row.help());
                out.push((format!("{} (retail)", row.label()), one(&s)));
            }
        }
        out.push(("All options back to default".into(), one(OPT_RESET_HELP)));
        for what in [Asked::Finder(FinderTarget::Disc), Asked::UiLayout] {
            out.push((
                format!("file dialog open ({what:?})"),
                vec![(ASKING.into(), ACCENT), (asking_hint(what).into(), DIM)],
            ));
        }
        out.push((
            "Choose disc (first run)".into(),
            vec![
                (FIRST_RUN_HELP.into(), DIM),
                (FIRST_RUN_LEGEND.into(), GOOD),
            ],
        ));
        out.extend(checking::messages());
        let path = PathBuf::from("/home/player/Games/Legend of Legaia (USA).bin");
        let problems = [
            DiscProblem::NotSet,
            DiscProblem::BadSettings {
                path: "/home/player/.config/legaia-engine/launcher.toml".into(),
                why: "the file has a mistake on line 100".into(),
                kept: Some("/home/player/.config/legaia-engine/launcher.toml.broken".into()),
            },
            DiscProblem::Missing(path.clone()),
            DiscProblem::Moved(path.clone()),
            DiscProblem::WrongDisc {
                path: path.clone(),
                reason: "it is the North America release (SLUS_000.01), not a Legend of \
                         Legaia disc the engine knows"
                    .into(),
                fix: Some(legaia_prot::PLAYABLE_RELEASES.into()),
            },
            DiscProblem::OtherRelease {
                path: path.clone(),
                version: legaia_prot::DiscVersion::EuropeEnglish,
            },
            DiscProblem::OtherRelease {
                path: path.clone(),
                version: legaia_prot::DiscVersion::Japan,
            },
            DiscProblem::WrongDisc {
                path: path.clone(),
                reason: "it is not a PlayStation game disc (it has no SYSTEM.CNF boot file)".into(),
                fix: Some("Choose the image of your Legend of Legaia game disc.".into()),
            },
            DiscProblem::Unreadable {
                path: path.clone(),
                reason: "PROT.DAT, the file that holds the game's data, is missing from it".into(),
                fix: Some(legaia_app_theme::disc_text::DAMAGED_FIX.into()),
            },
            DiscProblem::Unreadable {
                path: path.clone(),
                reason: "its game program SCUS_942.54 is damaged (it is not a PlayStation \
                         program)"
                    .into(),
                fix: Some(legaia_app_theme::disc_text::DAMAGED_FIX.into()),
            },
            DiscProblem::Unreadable {
                path: path.clone(),
                reason: legaia_app_theme::disc_text::CUT_SHORT.into(),
                fix: Some(legaia_app_theme::disc_text::INCOMPLETE_FIX.into()),
            },
            DiscProblem::Unreadable {
                path: path.clone(),
                reason: legaia_app_theme::disc_text::incomplete_image(1, 100).unwrap(),
                fix: Some(legaia_app_theme::disc_text::INCOMPLETE_FIX.into()),
            },
        ];
        // A remembered disc offered back, under each problem and in the
        // Choose disc help with a disc in use (the longest file name the
        // test path has).
        let offer = DiscInfo {
            path: path.clone(),
            bin: path.clone(),
            executable: launcher::USA_EXECUTABLE.into(),
            text: Default::default(),
        };
        for p in problems {
            out.push((format!("{p:?}"), problem_message(&p)));
            out.push((
                format!("{p:?} refused, a disc kept"),
                refused_status(&p, true),
            ));
            out.push((
                format!("{p:?} + recent offer"),
                problem_status(&p, Some(&offer)),
            ));
            out.push((
                format!("{p:?} + a disc found instead"),
                found_instead_status(&p, &offer),
            ));
        }
        // A mapped PAL disc is taken with its note under the ready line.
        out.push((
            "mapped disc ready".into(),
            vec![
                ("Disc ready. Press Enter to play.".into(), GOOD),
                (MAPPED_DISC_NOTE.into(), ACCENT),
            ],
        ));
        out.push((
            "change disc + recent offer".into(),
            one(&change_disc_help(&offer)),
        ));
        out.push((
            "choose disc + recent offer".into(),
            one(&choose_disc_help(&offer)),
        ));
        // A pack or a patch that is none.
        let pack = Path::new("/home/player/Downloads/Legaia Genesis Tower expansion.lxpack");
        out.push((
            "not a pack".into(),
            pack_unread_status(pack, "this file is not an expansion pack (.lxpack)"),
        ));
        out.push((
            "pack with errors".into(),
            vec![
                (
                    format!("{} was not added: it has 12 errors.", name_in_text(pack)),
                    WARN,
                ),
                (PACK_ERRORS_FIX.into(), DIM),
            ],
        ));
        out.extend(patching_messages());
        // The memory card's lines: the Saves folder help with each card
        // state, and the refusals.
        let card = |saves| launcher::CardInfo {
            path: "/home/player/Emulators/DuckStation/memcards/SCUS-94254_1.mcd".into(),
            format: "mcr",
            saves,
        };
        let portable_dir = Path::new("D:/Games/Legaia/portable-data/legaia-engine");
        let user_dir = Path::new("/home/player/.local/share/legaia-engine");
        let folders = [
            (None, false),
            (Some(user_dir), false),
            (Some(portable_dir), true),
        ];
        out.push((
            "portable, earlier saves elsewhere".into(),
            saves_left_status(Path::new(
                "C:/Users/Player Name/AppData/Roaming/legaia-engine/saves",
            )),
        ));
        for (others, (folder, portable)) in [0, 5].into_iter().flat_map(|o| folders.map(|f| (o, f)))
        {
            out.push((
                format!("saves, no card, {others} used before"),
                one(&data_folder_help(folder, portable, None, others)),
            ));
            for n in [0, 1, 15] {
                out.push((
                    format!("saves, card with {n}, {others} used before"),
                    one(&data_folder_help(
                        folder,
                        portable,
                        Some(&Ok(card(n))),
                        others,
                    )),
                ));
            }
            out.push((
                format!("saves, bad card, {others} used before"),
                one(&data_folder_help(
                    folder,
                    portable,
                    Some(&Err(String::new())),
                    others,
                )),
            ));
        }
        let why = "Unrecognised save container (4096 bytes).".to_string();
        for head in [
            "Not a memory card the game can use:",
            "Card 2 cannot be used:",
        ] {
            out.push((
                format!("card refused: {head}"),
                vec![
                    (head.into(), WARN),
                    (why.clone(), WARN),
                    (CARD_FIX.into(), DIM),
                ],
            ));
        }
        // Every reason the disc sniffer gives.
        let mut iso = vec![0u8; psx_iso::sniff::SNIFF_LEN];
        iso[16 * 2048 + 1..16 * 2048 + 6].copy_from_slice(b"CD001");
        for (ext, head) in [
            ("chd", &b"MComprHD"[..]),
            ("pbp", b"\0PBP"),
            ("ecm", b"ECM\0"),
            ("zip", b"PK\x03\x04"),
            ("ppf", b"PPF"),
            ("ccd", b"[CloneCD]"),
            ("m3u", b"x.cue"),
            ("iso", &iso),
            ("bin", &[1u8; 8]),
            ("bin", &[1u8; 4096]),
        ] {
            let d = psx_iso::sniff::diagnose_bytes(ext, head, head.len() as u64).unwrap();
            let p = DiscProblem::Unreadable {
                path: path.clone(),
                reason: d.what,
                fix: Some(d.fix),
            };
            out.push((format!("sniff {ext}"), problem_message(&p)));
        }
        let renamed = DiscProblem::Unreadable {
            path: path.clone(),
            reason: "This .cue names \"Legend of Legaia (USA) (Track 1).bin\", which is not in \
                     its folder."
                .into(),
            fix: Some(
                "If the .bin was renamed, choose \"Legend of Legaia (USA).bin\" itself.".into(),
            ),
        };
        out.push(("renamed cue".into(), problem_message(&renamed)));
        out.push(("typed path".into(), vec![(TYPED_PATH_HELP.into(), DIM)]));
        // The Controls page's lines.
        out.push(("unbindable key".into(), vec![(UNBINDABLE_KEY.into(), WARN)]));
        for b in ["Cross", "Up"] {
            out.push((
                format!("waiting {b}"),
                one(&waiting_message(button_label(b))),
            ));
        }
        let mut swapped = Mapping::default();
        swapped.bindings.remove("X");
        swapped.bindings.insert("X".into(), "Cross".into());
        swapped.bindings.insert("Z".into(), "Square".into());
        out.push((
            "bound with a swap".into(),
            one(&bound_message(&Mapping::default(), &swapped, "Cross", "X")),
        ));
        // A failed game: the longest headline, the log line and a reason at
        // its cap; and a failure the disc explains.
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            let status = std::process::ExitStatus::from_raw(255 << 8);
            let log = format!("Error: {}\n", "word ".repeat(40));
            out.push((
                "failed game".into(),
                failure_message(
                    &status,
                    Some(Path::new("/d/legaia-engine-game.log")),
                    Some(&log),
                    None,
                ),
            ));
            out.push((
                "failed game, disc gone".into(),
                failure_message(&status, None, None, Some(&DiscProblem::Moved(path.clone()))),
            ));
        }
        out
    }

    /// What the help box says of patches and languages: refusals at their
    /// longest, the finished copy, and each language's help.
    fn patching_messages() -> Vec<(String, Vec<Message>)> {
        use launcher::{DiscText, PatchProblem};
        let mut out = Vec::new();
        for (why, fix) in [
            (
                "it was made for \"Legend of Legaia (Spain).bin\", not for your USA disc",
                "Choose that disc first, then the patch again.",
            ),
            (
                "the patch uses a rare kind of compression that is not supported",
                "Apply it with the xdelta program, then choose the patched .bin here.",
            ),
            (
                "it is not a Legend of Legaia language pack",
                "A pack is a .yaml file from the project's site.",
            ),
            (
                "language packs are for the USA disc, not your Germany disc",
                "Choose a USA disc first.",
            ),
        ] {
            let e = PatchProblem {
                why: why.into(),
                fix: Some(fix.into()),
            };
            out.push((
                format!("patch refused: {why}"),
                patching::patch_refused_status(&e),
            ));
        }
        let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/lang");
        for o in launcher::language_offers(&site) {
            let info = DiscInfo {
                path: o.copy_in(Path::new("/x")),
                bin: o.copy_in(Path::new("/x")),
                executable: launcher::USA_EXECUTABLE.into(),
                text: DiscText::Translated(o.language),
            };
            let mut done =
                patching::patched_status(&info, Some("130 lines stay English.".into()), "Enter");
            out.push((format!("{} ready", o.language.code), done.clone()));
            done.pop();
            done.push(("12 older copies (5.2 GB): see Mods.".into(), DIM));
            out.push((format!("{} ready, copies left", o.language.code), done));
            out.push((
                format!("{} on the Mods page", o.language.code),
                vec![(patching::language_help(&o), DIM)],
            ));
        }
        out
    }

    /// Every help-box message fits whole, in both fonts: nothing the box
    /// shows is cut off mid-sentence.
    #[test]
    fn every_help_message_fits_the_help_box() {
        let mut cut = Vec::new();
        for (font, condense, name) in fonts() {
            let c = canvas_for(&font, condense);
            for (what, msg) in help_messages() {
                let l = help_layout(&c, &msg, false);
                if !l.fits {
                    let rows: Vec<_> = l.lines.iter().map(|(w, _)| w).collect();
                    cut.push(format!("{name}: {what}: {rows:?}"));
                }
            }
        }
        assert!(cut.is_empty(), "the help box cuts off:\n{}", cut.join("\n"));
    }

    /// The *Update* button shares *Play online*'s row, each label (or its
    /// short form) fits it in both fonts, and the help box keeps its full
    /// height, with room for the update's own messages (a failure's reason
    /// included), on the base and the squeezed stage.
    #[test]
    fn the_update_button_shares_the_play_online_row() {
        use legaia_updater::State;
        let version = legaia_updater::Version(10, 100, 10);
        let u = legaia_updater::Update {
            version,
            archive_url: String::new(),
            archive_size: 0,
            sums_url: String::new(),
        };
        let states = [
            State::Available(u.clone()),
            State::Failed(u, "x".into()),
            State::Installing(1.0),
            State::Installed(version),
        ];
        let messages = [
            "Version 10.100.10 is out (this is 10.100.9). Enter or click installs it and \
             reopens the launcher. Settings, keys and saves are kept.",
            "The update to 10.100.10 failed: could not run curl: The request is not \
             supported. (os error 50) Nothing was changed. Enter or click tries again.",
            "Version 10.100.10 is out (this is 10.100.9). Tap to install it: Android asks \
             first, then replaces the app. Saves and the disc are kept.",
        ];
        let stages = [
            BASE_STAGE,
            stage_for((STAGE_W as u32, (STAGE_H - HEADER_GIVE) as u32)),
        ];
        let mut bad = Vec::new();
        for (font, condense, name) in fonts() {
            let mut c = canvas_for(&font, condense);
            for st in stages {
                c.stage = st;
                let split = Split {
                    play: true,
                    online: true,
                };
                let r = right_half(ONLINE_INDEX, st.extra_w);
                let online = button_rect(ONLINE_INDEX, st.extra_w, split);
                assert_eq!(r.y, online.y, "one row");
                assert!(online.x + online.w < r.x, "side by side");
                assert_eq!(
                    online.x + online.w + BUTTON_GAP,
                    r.x,
                    "the gap of a paired row"
                );
                for i in 0..BUTTONS.len() {
                    if i != ONLINE_INDEX && i != PLAY_INDEX {
                        assert_eq!(
                            button_rect(i, st.extra_w, split),
                            button_rect(i, st.extra_w, Split::default())
                        );
                    }
                }
                let shown = fit_button_label(&c, "Play online", online.w);
                if c.width(&shown) > online.w - 2 * BUTTON_LABEL_MARGIN || shown.contains('.') {
                    bad.push(format!("{name}: Play online as {shown:?}"));
                }
                for st in &states {
                    let (labels, _) = update_label(st).unwrap();
                    let shown = fit_update_label(&c, &labels, r.w);
                    if !labels.contains(&shown) {
                        bad.push(format!("{name}: {labels:?} ellipsized to {shown:?}"));
                    }
                }
                for msg in messages {
                    let msg = vec![(msg.to_string(), DIM)];
                    if !help_layout(&c, &msg, false).fits {
                        bad.push(format!("{name} {st:?}: {:?} cut off", &msg[0].0[..30]));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// The key reminder has a header line of its own, under the version and
    /// clear of the title, for the keyboard and every maker's controller
    /// labels, on the base, the squeezed (minimum) and a wide stage: no help
    /// text can push it out, the first run included.
    #[test]
    fn the_key_reminder_has_its_own_header_line() {
        use legaia_engine_system::gamepad::GlyphSet;
        let stages = [
            BASE_STAGE,
            stage_for((STAGE_W as u32, (STAGE_H - HEADER_GIVE) as u32)),
            stage_for((1920, 1080)),
        ];
        let mut bad = Vec::new();
        for (font, condense, name) in fonts() {
            let mut c = canvas_for(&font, condense);
            let title_end = PAD + c.width(TITLE) * 2;
            let mut app =
                LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
            let mut hints = vec![app.key_hint()];
            for glyphs in [GlyphSet::Xbox, GlyphSet::PlayStation, GlyphSet::Nintendo] {
                app.pad_last = Some(glyphs);
                hints.push(app.key_hint());
                assert_eq!(app.play_key(), app.pad_label("Start", glyphs));
            }
            for st in stages {
                c.stage = st;
                for (hint, latest) in hints.iter().flat_map(|h| [(h, false), (h, true)]) {
                    let h = header_right(&c, hint, latest, None);
                    let ok = h.hint.0 >= title_end + 8
                        && h.version.0 >= title_end + 8
                        && h.version.1 >= st.squeeze
                        && h.version.1 + 12 < h.hint.1
                        && h.hint.1 + 12 <= HEADER_H;
                    if !ok {
                        bad.push(format!("{name}: squeeze {} {hint:?}", st.squeeze));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        assert_eq!(pad_key_hint("Cross", "Circle"), "Cross OK, Circle back");
    }

    /// Every option row's help, with each note it can carry (the default it
    /// differs from, *Not as in the original game*, held by *No
    /// enhancements*), and every button's help, with and without a disc, fits the
    /// help box whole: the regression gate for the help box giving way to
    /// the key reminder, which it used to share a line with.
    #[test]
    fn option_and_button_help_fit_whole() {
        let disc = DiscInfo {
            path: "/home/player/Games/Legend of Legaia (USA).bin".into(),
            bin: "/home/player/Games/Legend of Legaia (USA).bin".into(),
            executable: launcher::USA_EXECUTABLE.into(),
            text: Default::default(),
        };
        let mut cut = Vec::new();
        for (font, condense, name) in fonts() {
            let c = canvas_for(&font, condense);
            for (what, msg) in help_messages()
                .into_iter()
                .filter(|(w, _)| OPTION_ROWS.iter().any(|(_, r)| w.starts_with(r.label())))
            {
                if !help_layout(&c, &msg, false).fits {
                    cut.push(format!("{name}: {what}"));
                }
            }
            for with_disc in [false, true] {
                let mut app =
                    LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
                app.status = None;
                if with_disc {
                    app.problem = None;
                    app.disc = Some(disc.clone());
                }
                for item in BUTTONS {
                    app.focus = item;
                    if !help_layout(&c, &app.help_lines(), false).fits {
                        cut.push(format!("{name}: {item:?} (disc: {with_disc})"));
                    }
                }
            }
        }
        assert!(cut.is_empty(), "the help box cuts off:\n{}", cut.join("\n"));
    }

    /// A window larger than the base one lists the option sections at the
    /// foot of the help box, clear of the help over it and inside the box;
    /// the base window's box has no room and keeps its text.
    #[test]
    fn a_large_help_box_indexes_the_sections() {
        let mut app = LauncherApp::new(None, None, Default::default(), None);
        app.status = None;
        for (font, condense, name) in fonts() {
            let mut c = canvas_for(&font, condense);
            assert!(app.section_index(&c).is_none(), "{name}: the base window");
            for size in [(1280, 690), (1920, 1000), (2560, 1370), (3840, 2080)] {
                c.stage = stage_for(size);
                let help = help_rect(&c.stage);
                let mut shown = 0;
                for (_, row) in OPTION_ROWS {
                    app.focus = Item::Opt(row);
                    let Some(index) = app.section_index(&c) else {
                        continue;
                    };
                    shown += 1;
                    assert_eq!(index.rows.len(), launcher::sections().count());
                    let text = help_layout(&c, &app.help_lines(), false);
                    let lines: i32 = text.lines.iter().map(|(l, _)| l.len() as i32).sum();
                    assert!(help.y + 6 + lines * 12 <= index.top, "{name} {row:?}");
                    let foot = index.rows.iter().map(|(r, _)| r.y + r.h).max().unwrap()
                        + 4
                        + index.hints.len() as i32 * 12;
                    for (r, name) in &index.rows {
                        let rows = OPTION_ROWS
                            .iter()
                            .filter(|(_, r)| launcher::group_of(*r) == *name)
                            .count();
                        let count = c.width(&rows.to_string()) + 8 + 7;
                        // The wider built-in font cuts a name beside a count.
                        let fits = 6 + c.width(name) + count <= r.w;
                        assert!(condense || fits, "{name} {size:?}");
                    }
                    assert!(foot <= help.y + help.h, "{name} {size:?}");
                }
                // The disc's own font is the one the options are read in.
                if !condense {
                    assert!(
                        shown + 3 >= OPTION_ROWS.len(),
                        "{name} {size:?}: the index shows on {shown} rows"
                    );
                }
            }
        }
    }

    /// Letters at the option list find a setting; a path's first characters
    /// still start a disc path, and so does any letter before a disc is
    /// chosen with the focus on a button.
    #[test]
    fn letters_find_a_setting_and_paths_stay_paths() {
        let mut app = LauncherApp::new(None, None, Default::default(), None);
        app.focus = Item::ChooseDisc;
        assert!(!app.letters_find(), "no disc yet: a path");
        app.focus = Item::Opt(OptionRow::Preset);
        assert!(app.letters_find());
        assert!(app.find_typed(String::new(), "m"));
        assert!(app.find_typed("m".into(), "u"));
        assert!(app.find_typed("mu".into(), "s"));
        assert_eq!(app.focus, Item::Opt(OptionRow::MusicVolume));
        assert!(!app.find_typed(String::new(), "/"));
        assert!(app.find_typed(String::new(), "C"));
        assert!(!app.find_typed("C".into(), ":"), "a drive letter");
        assert_eq!(app.typed, "C");
    }

    /// The list shows what the letters find under its own headings, keeps it
    /// while the arrows work it, and `Esc` lists every setting again.
    #[test]
    fn letters_shorten_the_list_until_esc() {
        let mut app = LauncherApp::new(None, None, Default::default(), None);
        let all = app.shown_lines().len();
        app.focus = Item::Opt(OptionRow::Preset);
        assert!(app.find_typed(String::new(), "volume"));
        let rows = app.shown_rows();
        assert!(rows.contains(&OptionRow::MusicVolume) && rows.len() < 6);
        assert!(app.shown_lines().contains(&Line::Heading("Sound")));
        assert!(!app.shown_lines().contains(&Line::ResetAll));
        app.step_option(100);
        assert_eq!(app.focus, Item::Opt(*rows.last().unwrap()));
        assert!(app.go_back(), "Esc ends the search, not the launcher");
        assert_eq!(app.shown_lines().len(), all);
        assert_eq!(app.focus, Item::Opt(*rows.last().unwrap()));
        assert!(!app.go_back());
        // With nothing changed there is nothing to put back.
        app.changed_only = Some(Vec::new());
        app.find.clear();
        assert!(app.shown_lines().is_empty());
        assert!(!app.order().contains(&Item::OptReset));
        app.changed_only = None;
        // Nothing found leaves the focus on the search itself.
        assert!(app.find_typed(String::new(), "qqq"));
        assert_eq!(app.focus, Item::OptFilter);
        assert!(app.shown_rows().is_empty());
        app.step_option(1);
        app.step_section(1);
        assert_eq!(app.focus, Item::OptFilter);
    }

    /// The changed settings alone: a row put back keeps its place until the
    /// whole list is shown again.
    #[test]
    fn the_changed_settings_can_be_listed_alone() {
        let mut app = LauncherApp::new(None, None, Default::default(), None);
        app.options = Default::default();
        app.settings = Default::default();
        assert!(app.changed_rows().is_empty());
        let row = OptionRow::MusicVolume;
        row.adjust(&mut app.options, &mut app.settings, -1);
        app.toggle_changed_only();
        assert_eq!(app.shown_rows(), [row]);
        row.adjust(&mut app.options, &mut app.settings, 1);
        assert_eq!(app.shown_rows(), [row], "still under the hand");
        app.toggle_changed_only();
        assert_eq!(app.shown_rows().len(), launcher::option_rows().len());
    }

    /// `Esc` (and Circle) takes back an armed second press before it leaves
    /// a page or quits, as the `F12` panel takes back its armed reset.
    #[test]
    fn back_takes_an_armed_press_back_first() {
        let mut app = LauncherApp::new(None, None, Default::default(), None);
        app.panel = Panel::Controls;
        app.focus = Item::BindReset;
        app.reset_armed = true;
        assert!(app.go_back(), "the armed reset is taken back");
        assert!(!app.reset_armed);
        assert_eq!(app.panel, Panel::Controls, "the page stays");
        app.open_device_page();
        assert!(app.go_back(), "the controllers page returns to its row");
        assert_eq!((app.panel, app.focus), (Panel::Controls, Item::Device));
        assert!(app.go_back(), "then the page is left");
        assert_eq!(app.panel, Panel::Options);
        app.focus = Item::OptReset;
        app.reset_armed = true;
        assert!(
            app.go_back(),
            "on the root the armed reset goes, not the window"
        );
        assert!(!app.go_back(), "the root quits after that");
        // A removal asked on the Mods page goes the same way; one asked
        // earlier whose question is no longer up does not hold Esc.
        app.panel = Panel::Mods;
        assert!(!app.confirm_remove(Path::new("pack.lxpack"), "the pack".into()));
        assert!(app.go_back());
        assert!(app.pending_remove.is_none() && app.status.is_none());
        assert_eq!(app.panel, Panel::Mods);
        assert!(!app.confirm_remove(Path::new("pack.lxpack"), "the pack".into()));
        app.status = None;
        assert!(app.go_back());
        assert_eq!(app.panel, Panel::Options);
        assert!(app.pending_remove.is_none());
    }

    /// The disc finder lists a folder's subfolders and disc images under
    /// the way up, focuses the first of them, and Backspace goes up.
    #[test]
    fn disc_finder_walks_folders_to_a_disc_image() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("Games")).unwrap();
        std::fs::write(root.join("Legaia.cue"), b"x").unwrap();
        std::fs::write(root.join("notes.txt"), b"x").unwrap();
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        app.panel = Panel::Recent;
        app.show_folder(root.to_path_buf());
        let kinds: Vec<_> = app.recent.iter().map(|e| e.kind.clone()).collect();
        assert_eq!(kinds[0], RecentKind::Note, "the folder's own path");
        assert_eq!(kinds[1], RecentKind::Folder(root.parent().unwrap().into()));
        assert_eq!(kinds[2], RecentKind::Folder(root.join("Games")));
        assert_eq!(kinds[3], RecentKind::FinderFile(root.join("Legaia.cue")));
        assert!(!app.recent.iter().any(|e| e.label == "notes.txt"));
        assert_eq!(
            app.focus,
            Item::RecentRow(2),
            "the first entry, past the way up"
        );
        app.finder_up();
        assert_eq!(app.finder.as_deref(), root.parent());
        app.leave_page();
        assert_eq!(app.finder, None);
        assert_eq!(app.panel, Panel::Options);
    }

    /// Circle on an option goes to the buttons, where a second one stays; a
    /// search is cleared first.
    #[test]
    fn circle_leaves_the_option_list_for_the_buttons() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        app.panel = Panel::Options;
        app.focus = Item::Opt(app.shown_rows()[0]);
        app.step_back();
        let button = app.focus;
        assert!(BUTTONS.contains(&button), "{button:?}");
        assert!(!app.step_back(), "Esc quits from the buttons only");
        assert_eq!(app.focus, button);
        app.focus = Item::Opt(app.shown_rows()[0]);
        app.find = "fog".into();
        app.step_back();
        assert!(app.find.is_empty());
        assert!(matches!(app.focus, Item::Opt(_)));
    }

    /// The first Delete on an installed pack asks and deletes nothing; the
    /// second one removes it. A question that left the help box is asked
    /// again.
    #[test]
    fn delete_removes_a_pack_on_the_second_press_only() {
        let packs = tempfile::tempdir().unwrap();
        let pack = packs.path().join("mine");
        std::fs::create_dir(&pack).unwrap();
        std::fs::write(pack.join("pack.toml"), "id = \"mine\"").unwrap();
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        app.panel = Panel::Mods;
        app.remove_pack_in(&pack, packs.path());
        assert!(app.asks_removal());
        assert!(
            pack.join("pack.toml").is_file(),
            "one press deletes nothing"
        );
        app.status = None;
        app.remove_pack_in(&pack, packs.path());
        assert!(pack.join("pack.toml").is_file(), "the question was gone");
        app.remove_pack_in(&pack, packs.path());
        assert!(!pack.exists());
        assert!(!app.asks_removal());
    }

    /// Delete on a row keeps the focus on it while the question stands.
    #[test]
    fn a_removal_question_keeps_the_focus_on_its_row() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        app.toggle_list_page(Panel::Mods);
        let copy = launcher::PatchedCopy {
            cue: PathBuf::from("copy.cue"),
            bin: PathBuf::from("copy.bin"),
            bytes: 1,
        };
        app.recent[0].kind = RecentKind::PatchedDisc(copy);
        app.focus = Item::RecentRow(0);
        app.forget_recent(0);
        assert!(app.asks_removal());
        assert_eq!(app.focus, Item::RecentRow(0));
    }

    /// A list page opened from the other one shows its own rows.
    #[test]
    fn a_list_page_opened_from_another_shows_its_own_rows() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        let has = |app: &LauncherApp, k: RecentKind| app.recent.iter().any(|e| e.kind == k);
        app.panel = Panel::Options;
        for _ in 0..2 {
            app.toggle_list_page(Panel::Mods);
            assert!(has(&app, RecentKind::AddPack) && !has(&app, RecentKind::FindDisc));
            app.toggle_list_page(Panel::Recent);
            assert!(has(&app, RecentKind::FindDisc) && !has(&app, RecentKind::AddPack));
        }
        app.toggle_list_page(Panel::Recent);
        assert_eq!(app.panel, Panel::Options);
    }

    /// Home, End and the page keys work a list page as they do the options,
    /// and pass over its notes.
    #[test]
    fn the_page_keys_work_a_list_page() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        app.panel = Panel::Recent;
        let row = |i: usize| RecentEntry {
            kind: RecentKind::Folder(PathBuf::from(format!("{i}"))),
            ..RecentEntry::note("row")
        };
        app.recent = std::iter::once(RecentEntry::note("note"))
            .chain((1..60).map(row))
            .collect();
        app.recent_lines = (0..60).map(RecentLine::Row).collect();
        app.focus = Item::Recent;
        app.step_option(WHOLE_LIST);
        assert_eq!(app.focus, Item::RecentRow(59));
        assert!(app.recent_scroll > 0, "the last row is in view");
        app.step_option(-10);
        assert_eq!(app.focus, Item::RecentRow(49));
        app.step_option(-WHOLE_LIST);
        assert_eq!(app.focus, Item::RecentRow(1));
        assert_eq!(app.recent_scroll, 1);
    }

    /// With a controller in hand, the memory card chooser opens the finder
    /// on memory cards instead of the file dialog.
    #[test]
    fn card_finder_lists_memory_cards_for_a_controller() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("Legaia.cue"), b"x").unwrap();
        std::fs::write(root.join("slot1.mcr"), b"not a card").unwrap();
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        app.pad_last = Some(legaia_engine_system::gamepad::GlyphSet::default());
        app.settings.card = Some(root.join("gone.mcr"));
        app.browse_card();
        assert_eq!(app.panel, Panel::Recent);
        assert_eq!(app.finder_for, FinderTarget::Card);
        assert_eq!(app.finder.as_deref(), Some(root));
        let files: Vec<_> = app
            .recent
            .iter()
            .filter_map(|e| match &e.kind {
                RecentKind::FinderFile(p) => Some(p.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(files, [root.join("slot1.mcr")], "cards only, no disc image");
        assert_eq!(
            app.recent_lines[0],
            RecentLine::Heading("Find a memory card")
        );
    }

    /// A change that leaves a note where the focused row was (the last pack
    /// turned off, or the only one turned on) never leaves the focus on it:
    /// nothing was highlighted, and the next press acted from the top of the
    /// screen.
    #[test]
    fn a_changed_list_never_focuses_a_note() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        app.panel = Panel::Mods;
        app.build_recent();
        assert_eq!(app.recent[0].kind, RecentKind::Note, "no pack is on");
        for row in 0..app.recent.len() + 2 {
            app.after_recent_change(Item::RecentRow(row));
            assert!(app.order().contains(&app.focus), "row {row}");
            assert_ne!(app.focus, Item::Expansion, "row {row}: a row is near");
        }
        app.focus_row_of(&RecentKind::AddPack);
        let Item::RecentRow(r) = app.focus else {
            panic!("{:?}", app.focus);
        };
        assert_eq!(app.recent[r].kind, RecentKind::AddPack);
        // Esc on a row goes back to the button that opened the page.
        app.leave_page();
        assert_eq!((app.panel, app.focus), (Panel::Options, Item::Expansion));
    }

    #[test]
    fn a_long_file_name_is_shortened_in_a_sentence() {
        let plain = Path::new("/games/Legend of Legaia (USA).bin");
        assert_eq!(name_in_text(plain), "Legend of Legaia (USA).bin");
        let long = Path::new("/d/Legend of Legaia (USA) [SCUS-94254] (Track 1) - copy.bin");
        let shown = name_in_text(long);
        assert!(shown.chars().count() <= NAME_IN_TEXT, "{shown}");
        assert!(
            shown.starts_with("Legend of Legaia (USA)") && shown.ends_with(".bin"),
            "{shown}"
        );
    }

    /// Every button label fits its button, in both fonts, in each of its
    /// states (no disc / disc, options / controls panel, a pack loaded).
    #[test]
    fn every_button_label_fits_its_button() {
        let labels = [
            "Play",
            "Play online",
            "Choose disc...",
            "Change disc...",
            "Controls",
            "Options",
            "Mods",
            "Mods: 12 on",
            "Mods: error",
            "Recent",
            "Continue",
            "Saves folder",
            "Quit",
        ];
        for (font, condense, name) in fonts() {
            let c = canvas_for(&font, condense);
            for (i, _) in BUTTONS.iter().enumerate() {
                let r = button_rect(i, 0, Split::default());
                for label in labels {
                    let shown = fit_button_label(&c, label, r.w);
                    assert!(
                        c.width(&shown) <= r.w - 2 * BUTTON_LABEL_MARGIN,
                        "{name}: {label:?} as {shown:?} is wider than button {i} ({} px)",
                        r.w
                    );
                }
            }
        }
    }

    /// The controls table and its notes stay inside the panel, in both fonts.
    /// The first-run line fits the disc card's two lines in both fonts: the
    /// sentence was once cut off in the middle on the very first screen.
    #[test]
    fn first_run_card_fits_its_two_lines() {
        for (font, condense, name) in fonts() {
            let c = canvas_for(&font, condense);
            let inner = STAGE_W - 2 * PAD - 8 - 10 - c.width("Disc") - 10;
            let lines = c.wrap(FIRST_RUN_CARD, inner);
            assert!(lines.len() <= 2, "{name}: {lines:?}");
        }
    }

    /// The Controls page's table is the rebind kernel's: each listed row is a
    /// button the page has a name for, a bound key is written where the game
    /// reads it, and every key the refusal names is one the kernel can take.
    #[test]
    fn controls_page_rows_and_named_keys_are_real() {
        use winit::keyboard::KeyCode as K;
        let s = KeyRebindSession::new(Mapping::default());
        for row in s.rows().iter().take(usize::from(BIND_ROWS)) {
            assert!(!button_label(row.button.name()).is_empty(), "{row:?}");
            assert!(!row.key.is_empty(), "{row:?} has no default key");
        }
        for r in &s.rows()[usize::from(BIND_ROWS)..] {
            assert!(r.key.is_empty(), "{r:?} is left off the page but has a key");
        }
        for k in [
            K::ArrowUp,
            K::ArrowDown,
            K::ArrowLeft,
            K::ArrowRight,
            K::KeyZ,
            K::KeyX,
            K::KeyC,
            K::KeyV,
            K::KeyA,
            K::KeyS,
            K::KeyD,
            K::KeyQ,
            K::KeyW,
            K::KeyE,
            K::Digit1,
            K::Digit2,
            K::Enter,
            K::Space,
            K::ShiftRight,
            // The letters the window's dev and minigame chords spell.
            K::KeyB,
            K::KeyF,
            K::KeyK,
            K::KeyL,
            K::KeyM,
            K::KeyN,
            K::KeyO,
            K::KeyP,
            K::KeyU,
            K::Digit5,
            K::Comma,
            K::Numpad4,
            K::ShiftLeft,
        ] {
            assert!(!crate::window::keycode_to_name(k).is_empty(), "{k:?}");
        }
        // And every key the refusal names as the window's is refused.
        for k in [
            K::KeyI,
            K::KeyR,
            K::KeyT,
            K::KeyY,
            K::F1,
            K::Tab,
            K::Backspace,
            K::ControlLeft,
            K::AltLeft,
            K::Home,
            K::End,
            K::Insert,
            K::Delete,
            K::PageUp,
            K::PageDown,
            K::Slash,
            K::Backslash,
            K::Backquote,
        ] {
            assert!(crate::window::keycode_to_name(k).is_empty(), "{k:?}");
        }
        // The refusal names the same keys the playing guide lists, so the
        // line a player reads and the page they look it up on agree.
        for name in [
            "Tab",
            "Backspace",
            "Ctrl",
            "Alt",
            "Home",
            "End",
            "Insert",
            "Delete",
            "PgUp",
            "PgDn",
            "F1-F12",
            " / ",
            "\\",
            "`",
        ] {
            assert!(UNBINDABLE_KEY.contains(name), "refusal omits {name:?}");
        }
    }

    /// A held controller direction steps again, a held Cross does not.
    #[test]
    fn a_held_direction_repeats_and_a_held_cross_does_not() {
        use legaia_engine_system::pad::PadButton as B;
        let mut r = NavRepeat::default();
        let t0 = r.epoch;
        let at = |ms| t0 + Duration::from_millis(ms);
        let down = B::Down.mask() | B::Cross.mask();
        assert_eq!(
            r.step(down, at(0)),
            0,
            "the press itself is the poll's edge"
        );
        assert_eq!(r.step(down, at(300)), 0);
        assert_eq!(r.step(down, at(400)), B::Down.mask());
        assert_eq!(r.step(down, at(440)), 0);
        assert_eq!(r.step(down, at(480)), B::Down.mask());
        assert_eq!(r.step(B::Cross.mask(), at(500)), 0, "let go");
        assert_eq!(r.step(B::Cross.mask(), at(2000)), 0, "Cross never repeats");
    }

    /// A controller press while a row waits binds the row's controller
    /// button and writes nothing to the key table.
    #[test]
    fn a_waiting_row_takes_a_controller_button() {
        let before = Mapping::default();
        let mut s = KeyRebindSession::new(before.clone());
        s.begin_bind(0);
        let _ = s.tick(KeyRebindInput {
            key_pressed: Some("Pad3".into()),
            ..Default::default()
        });
        use legaia_engine_system::gamepad::ButtonSpace;
        assert_eq!(
            s.mapping().gamepad.button_for(ButtonSpace::Standard, 3),
            Some(legaia_engine_system::pad::PadButton::Cross)
        );
        assert_eq!(s.mapping().bindings, before.bindings);
    }

    /// A rebind says what moved, and a key nothing else was on moves nothing.
    #[test]
    fn bound_message_names_what_moved() {
        let before = Mapping::default();
        let mut s = KeyRebindSession::new(before.clone());
        s.begin_bind(0);
        let _ = s.tick(KeyRebindInput {
            key_pressed: Some("X".into()),
            ..Default::default()
        });
        assert_eq!(
            bound_message(&before, s.mapping(), "Cross", "X"),
            "Cross is on X. Square moved to Z."
        );
        assert_eq!(
            bound_message(&before, &before, "Cross", "E"),
            "Cross is on E."
        );
    }

    /// Leaving the Controls page moves a focus that sat on one of its rows,
    /// and Tab reaches the table and comes back.
    #[test]
    fn controls_page_focus_stays_on_a_real_control() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        app.panel = Panel::Controls;
        app.focus = Item::Panel;
        app.switch_column();
        assert_eq!(app.focus, Item::Bind(0));
        assert!(app.order().contains(&Item::BindReset));
        app.leave_page();
        assert_eq!(app.focus, Item::Panel);
        assert!(!app.order().contains(&Item::Bind(0)));
    }

    #[test]
    fn the_controls_page_fits_the_panel() {
        let panel = panel_rect(&BASE_STAGE);
        let bottom = controls_bottom(panel);
        assert!(
            bottom <= panel.y + panel.h - 2,
            "the controls page ends at {bottom}, past the panel's {}",
            panel.y + panel.h
        );
    }

    /// The controllers' row is drawn ellipsized, so a line wider than the
    /// panel loses its end.
    #[test]
    fn the_controllers_row_fits_the_panel() {
        let panel = panel_rect(&BASE_STAGE);
        for (font, condense, name) in fonts() {
            let c = canvas_for(&font, condense);
            for line in [controllers::NONE, controllers::GUESSED] {
                assert!(
                    c.width(line) <= panel.w - 28 - c.width(controllers::MORE),
                    "{name}: {line:?} is too wide"
                );
            }
        }
    }
}

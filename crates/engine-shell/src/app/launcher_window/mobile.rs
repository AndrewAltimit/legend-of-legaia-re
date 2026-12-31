//! The launcher where a [`platform`](crate::platform) is installed: a phone
//! or a handheld.
//!
//! The screen is the desktop's. What differs: files come from the system's
//! picker and are copied in, the game runs in this process, a finger works
//! the screen (tap, drag to scroll, hold for the second action) beside the
//! on-screen controls, and the Controls page leads to a device page that a
//! tester can read out or share.

use super::*;
use crate::platform::PickState;
use crate::touch_host::Ui;
use legaia_engine_system::gamepad::GlyphSet;

pub(super) const DOWNLOAD_PAGE: &str =
    "https://github.com/AndrewAltimit/legend-of-legaia-re/releases/latest";

/// The help box's last line after a failed game.
pub(super) const SHARE_REPORT_HINT: &str = "Tap here: share report";

/// The header's reminder before anything was pressed.
pub(super) const TOUCH_HINT: &str = "Tap, or press a button";

pub(super) const FIRST_RUN_CARD: &str =
    "Use your own .bin dump of the game. Choose disc copies it into the app, once.";

/// The Mods page's *Add a pack* help.
pub(super) const ADD_PACK_HELP: &str =
    "Choose an .lxpack file. It is copied into the app and listed here.";

/// The Mods page's line with no patched disc: the disc picker takes a patch
/// too ([`LauncherApp::open_path`]).
pub(super) const NO_PATCHES: &str = "None: Change disc takes patches too.";

/// How often the device page reads the controllers again.
const DEVICE_REFRESH: Duration = Duration::from_millis(80);

#[derive(Default)]
pub(super) struct MobileState {
    /// The game's argument list, once Play was pressed.
    pub(super) launch: Option<Vec<OsString>>,
    /// The last thing the pick said, so a line is written once.
    pick: Option<PickState>,
    device_read: Option<Instant>,
    /// Rows a finger's drag has not yet added up to.
    drag_rest: f32,
    diag_at: Option<Instant>,
}

impl LauncherApp {
    /// One turn of the event loop: the platform's input, the picked file, the
    /// device page. `false` while there is no screen to show it on.
    pub(super) fn platform_frame(&mut self, evl: &ActiveEventLoop) -> bool {
        // Read while away too: leaving the screen is one of the events.
        let events = self
            .touch
            .take_input(self.win.renderer(), self.pad.as_mut(), &self.options);
        // Every event is acted on, the window shown or not: a Back that comes
        // in while the screen is still coming back counts.
        for e in events {
            self.mobile_event(e, evl);
            if self.mobile.launch.is_some() {
                return false;
            }
        }
        self.poll_pick();
        #[cfg(feature = "test-control")]
        if self.control_frame(evl) {
            return false;
        }
        if !self.win.renderer().is_some_and(|r| r.has_surface()) {
            // Nothing to draw on: look again shortly (the copy of a picked
            // file reports while the picker's screen is still up).
            evl.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(100),
            ));
            return false;
        }
        let mut diag_at = self.mobile.diag_at.take();
        // Where a tap presses a button or row: the places move with the
        // screen's shape (a tall phone centres a 4:3 stage), so a test reads
        // them here instead of guessing a share of the screen.
        let at = |item: Item| {
            self.item_centre(item)
                .map_or("-".to_string(), |(x, y)| format!("{x},{y}"))
        };
        crate::platform::diag_line(&mut diag_at, || {
            format!(
                "launcher focus={:?} panel={:?} disc={:?} touch={} pad_last={:?} status={:?} \
                 touch_controls={:?} update={:?} update_at={} vibrate_at={}",
                self.focus,
                self.panel,
                self.disc
                    .as_ref()
                    .map_or("-".to_string(), |d| file_name_of(&d.path)),
                self.touch.shown(),
                self.pad_last,
                self.status
                    .as_ref()
                    .and_then(|m| m.first())
                    .map_or("", |(t, _)| t.as_str()),
                self.options.touch_controls,
                update_word(&self.updater.state()),
                at(Item::Update),
                at(Item::Opt(OptionRow::TouchVibration)),
            )
        });
        self.mobile.diag_at = diag_at;
        if self.panel == Panel::Device
            && self
                .mobile
                .device_read
                .is_none_or(|t| t.elapsed() >= DEVICE_REFRESH)
        {
            self.build_device();
        }
        // The overlay's picture may have changed under a still screen.
        self.win.request_redraw();
        true
    }

    /// The test control server's requests that act on the launcher
    /// ([`crate::control`]). `true` once the game was started.
    #[cfg(feature = "test-control")]
    fn control_frame(&mut self, evl: &ActiveEventLoop) -> bool {
        use serde_json::json;
        while let Some(mut req) = crate::control::poll() {
            let mut args = std::mem::take(&mut req.args);
            let status = |l: &Self| -> Vec<String> {
                (l.status.iter().flatten())
                    .map(|(t, _)| t.clone())
                    .collect()
            };
            let r = match req.cmd.as_str() {
                "disc" => args.str("path").and_then(|p| {
                    args.finish()?;
                    self.open_path(Path::new(&p));
                    match &self.disc {
                        Some(d) if d.path.ends_with(&p) || Path::new(&p) == d.path => {
                            Ok(json!({"disc": file_name_of(&d.path)}))
                        }
                        _ => Err(format!("not taken: {}", status(self).join(" "))),
                    }
                }),
                "state" => args.finish().map(|()| {
                    json!({
                        "screen": "launcher",
                        "disc": self.disc.as_ref().map(|d| file_name_of(&d.path)),
                        "status": status(self),
                        "version": legaia_release_version::VERSION,
                        "platform": std::env::consts::OS,
                    })
                }),
                "play" => args.opt_bool("frozen").and_then(|frozen| {
                    args.finish()?;
                    crate::control::set_start_frozen(frozen.unwrap_or(false));
                    self.play(evl, false, None);
                    if self.mobile.launch.is_some() {
                        Ok(json!({"starting": true}))
                    } else {
                        Err(format!("not started: {}", status(self).join(" ")))
                    }
                }),
                c => Err(format!("`{c}` needs a running game: `play` first")),
            };
            req.answer(r.map(Into::into));
            if self.mobile.launch.is_some() {
                return true;
            }
        }
        false
    }

    fn mobile_event(&mut self, e: Ui, evl: &ActiveEventLoop) {
        match e {
            Ui::Tap(x, y) => self.tap((x, y), 1, evl),
            Ui::LongPress(x, y) => self.tap((x, y), -1, evl),
            Ui::Drag { dy, .. } => {
                let pitch = self.stage().px(ROW_PITCH).max(1) as f32;
                self.mobile.drag_rest -= dy / pitch;
                let rows = self.mobile.drag_rest.trunc();
                self.mobile.drag_rest -= rows;
                if rows != 0.0 && self.panel != Panel::Controls {
                    self.scroll_options(rows as i32);
                }
            }
            // The options are the settings here, and they are on the screen.
            Ui::Settings => {
                self.leave_page();
                if !matches!(self.focus, Item::Opt(_)) {
                    self.switch_column();
                }
            }
            Ui::Back => {
                if self.awaiting_key().is_some() {
                    self.capture_key(PhysicalKey::Code(winit::keyboard::KeyCode::Escape));
                } else if matches!(
                    self.mobile.pick,
                    Some(PickState::Copying { .. } | PickState::Choosing)
                ) {
                    if let Some(p) = crate::platform::get() {
                        p.cancel_pick();
                    }
                } else if !self.go_back()
                    && let Some(p) = crate::platform::get()
                {
                    p.leave();
                }
            }
            Ui::Key(code, true) => self.mobile_key(code, evl),
            Ui::Key(_, false) | Ui::Foreground(_) | Ui::AudioFocus(_) => {}
        }
    }

    /// A keyboard's keys that work the screen. Its letters name nothing here:
    /// there is no path to type.
    fn mobile_key(&mut self, code: winit::keyboard::KeyCode, evl: &ActiveEventLoop) {
        use winit::keyboard::KeyCode as K;
        self.pad_last = None;
        if self.awaiting_key().is_some() {
            self.capture_key(PhysicalKey::Code(code));
            return;
        }
        match code {
            K::ArrowUp => self.step_focus(-1),
            K::ArrowDown => self.step_focus(1),
            K::ArrowLeft => self.horizontal(-1, evl),
            K::ArrowRight => self.horizontal(1, evl),
            K::Tab => self.switch_column(),
            K::Enter | K::NumpadEnter | K::Space => self.activate(self.focus, 1, evl),
            K::Delete | K::Backspace => self.reset_focused(),
            K::Escape => self.mobile_event(Ui::Back, evl),
            _ => {}
        }
    }

    /// A finger on the screen. A button acts at once; a row of a list is a
    /// few millimetres tall, so the first tap picks it and the second presses
    /// it. `dir` negative is the second action (a held finger).
    fn tap(&mut self, at: (f32, f32), dir: i8, evl: &ActiveEventLoop) {
        self.pad_last = Some(GlyphSet::Touch);
        self.cursor = Some((f64::from(at.0), f64::from(at.1)));
        if self.awaiting_key().is_some() {
            self.capture_key(PhysicalKey::Code(winit::keyboard::KeyCode::Escape));
        } else if self.failure_report.is_some() && self.cursor_on_help() {
            if let (Some(p), Some(report)) = (crate::platform::get(), &self.failure_report) {
                p.share_text("Legend of Legaia report", report);
            }
        } else if let Some(section) = self.section_under_cursor() {
            self.go_to_section(section);
        } else if let Some(item) = self.hit() {
            let back = self.on_back_arrow();
            let row = matches!(
                item,
                Item::Opt(_) | Item::RecentRow(_) | Item::Bind(_) | Item::BindReset | Item::Device
            );
            if row && self.focus != item {
                self.focus = item;
                self.status = None;
            } else {
                self.activate(item, if back { -1 } else { dir }, evl);
            }
        }
        self.cursor = None;
    }

    /// Say where a picked file stands, and take it when it is in.
    fn poll_pick(&mut self) {
        let Some(p) = crate::platform::get() else {
            return;
        };
        let state = p.pick_state();
        if self.mobile.pick.as_ref() == Some(&state) {
            return;
        }
        match &state {
            PickState::Idle => {}
            PickState::Choosing => self.status = None,
            PickState::Copying { name, done, total } => {
                let mb = |b: u64| b / 1_000_000;
                self.status = Some(vec![
                    (format!("Copying {name} into the app..."), GOOD),
                    (
                        if *total > 0 {
                            format!(
                                "{}%  ({} of {} MB)",
                                done * 100 / total,
                                mb(*done),
                                mb(*total)
                            )
                        } else {
                            format!("{} MB", mb(*done))
                        },
                        INK,
                    ),
                ]);
            }
            PickState::Done(what, path) => match what {
                Pick::Disc => {
                    self.open_path(path);
                    let taken = self
                        .settings
                        .recent_discs
                        .iter()
                        .chain(&self.settings.disc)
                        .any(|d| d == path);
                    if !taken {
                        // Not the game's disc, or a patch already applied:
                        // the copy is the app's, not the player's file.
                        let _ = std::fs::remove_file(path);
                    }
                }
                Pick::MemoryCard => self.try_card(path),
                Pick::Expansion => self.try_expansion(path),
            },
            PickState::Failed(why) => {
                self.status = Some(vec![
                    ("Could not copy that file:".into(), WARN),
                    (why.clone(), WARN),
                ]);
            }
            PickState::Cancelled => {
                self.status = Some(vec![("No file chosen.".into(), DIM)]);
            }
        }
        self.mobile.pick = Some(state);
    }

    /// Play: hand the game's arguments to whoever runs both windows.
    pub(super) fn play_in_process(
        &mut self,
        info: &DiscInfo,
        online: bool,
        resume: Option<&Path>,
        evl: &ActiveEventLoop,
    ) {
        let mut args = vec![OsString::from("legaia-engine")];
        args.extend(match resume {
            Some(save) => launcher::play_args_continuing(info, &self.settings, save),
            None => launcher::play_args_with(info, &self.settings),
        });
        if online {
            args.push("--multiplayer".into());
        }
        self.mobile.launch = Some(args);
        // The surface keeps this frame until the game draws its loading
        // screen: the press answers at once.
        self.starting = true;
        self.redraw(evl);
        legaia_engine_render::profile::startup("launcher: play pressed");
        self.close_window();
        evl.exit();
    }

    /// What the last game in this app left: how it failed, or the place an
    /// interruption stopped it at.
    pub(super) fn adopt_last_run(&mut self, failure: Option<String>) {
        let crashed = launcher::take_unfinished_run();
        let log_text = || std::fs::read_to_string(launcher::GAME_LOG).ok();
        if let Some(what) = failure.or_else(|| {
            crashed.then(|| {
                "The game stopped without closing (a crash, or the system ended it).".into()
            })
        }) {
            self.failure_report = Some(legaia_app_theme::game_exit::report_text(
                "legaia-engine on Android",
                legaia_release_version::VERSION,
                &what,
                crate::platform::get()
                    .map(|p| p.device_report().join("\n"))
                    .as_deref(),
                log_text().as_deref(),
                None,
            ));
            self.status = Some(vec![(what, WARN)]);
        }
        let saved = Path::new(launcher::INTERRUPTED_SAVE);
        if self.disc.is_some() && saved.is_file() {
            self.pending_session = Some(saved.to_path_buf());
            self.focus = Item::Play;
            let line = "Your game was interrupted. Resume game continues where you were; \
                        Title screen starts another and keeps this one.";
            match &mut self.status {
                Some(s) => s.insert(0, (line.into(), GOOD)),
                None => self.status = Some(vec![(line.into(), GOOD)]),
            }
        }
    }

    /// *Back up saves*: the game's own memory card, to a folder the player
    /// picks.
    pub(super) fn export_saves(&mut self) {
        let card = launcher::own_card_path();
        if !card.is_file() {
            self.status = Some(vec![("There are no saves to back up yet.".into(), DIM)]);
            return;
        }
        if let Some(p) = crate::platform::get() {
            p.export_file(&card);
        }
    }

    pub(super) fn open_device_page(&mut self) {
        self.panel = Panel::Device;
        self.recent_scroll = 0;
        self.status = None;
        self.build_device();
        self.focus = Item::RecentRow(0);
    }

    fn device_lines(&self) -> Vec<String> {
        if crate::platform::get().is_none() {
            return self.controller_report();
        }
        let mut lines = crate::platform::get().map_or_else(Vec::new, |p| p.device_report());
        let (w, h) = self.win.surface_size();
        lines.insert(
            0,
            format!("Legend of Legaia {}", legaia_release_version::VERSION),
        );
        if let Some(r) = self.win.renderer() {
            lines.insert(1, format!("Graphics: {}", r.adapter_line()));
        }
        lines.insert(2, format!("Window: {w}x{h}"));
        lines
    }

    /// The device page: its actions, then what the app sees.
    pub(super) fn build_device(&mut self) {
        if crate::platform::get().is_none() {
            self.build_controllers();
            return;
        }
        self.mobile.device_read = Some(Instant::now());
        let action = |label: &str, help: &str, kind| RecentEntry {
            label: label.into(),
            value: String::new(),
            value_ink: DIM,
            help: help.into(),
            kind,
        };
        let mut rows = vec![
            action(
                "Share this report",
                "Hand these lines to an app you choose. Nothing is sent by itself, and there \
                 is nothing personal in them.",
                RecentKind::ShareReport,
            ),
            action(
                "Copy this report",
                "Put these lines on the clipboard.",
                RecentKind::CopyReport,
            ),
            action(
                "Open the download page",
                "New versions of the app, in your browser. Install one over this one: saves and \
                 settings stay.",
                RecentKind::DownloadPage,
            ),
        ];
        let mut lines = vec![
            RecentLine::Heading("Device report"),
            RecentLine::Row(0),
            RecentLine::Row(1),
            RecentLine::Row(2),
            RecentLine::Heading("Press buttons and move sticks to test"),
        ];
        let st = self.stage();
        let c = self.canvas(st);
        let room = panel_rect(&st).w - 26;
        let hold = (!self.controllers.is_empty()).then(|| {
            let g = self.controllers[0].glyphs;
            format!(
                "A press is only shown here. Hold {} to choose, or {} to go back.",
                self.pad_label("Cross", g),
                self.pad_label("Circle", g)
            )
        });
        for text in hold.into_iter().chain(self.device_lines()) {
            for l in c.wrap(&text, room) {
                lines.push(RecentLine::Row(rows.len()));
                rows.push(RecentEntry::note(&l));
            }
        }
        self.recent = rows;
        self.recent_lines = lines;
    }

    pub(super) fn hand_over_device_report(&mut self, share: bool) {
        let text = self.device_lines().join("\n");
        let Some(p) = crate::platform::get() else {
            self.status = Some(vec![if self.clipboard.set_text(&text).is_ok() {
                ("Report copied.".into(), GOOD)
            } else {
                ("The clipboard did not take the report.".into(), WARN)
            }]);
            return;
        };
        if share {
            p.share_text("Legend of Legaia device report", &text);
        } else {
            p.copy_text(&text);
            self.status = Some(vec![("Report copied.".into(), GOOD)]);
        }
    }

    /// The stage between the on-screen controls, or `None` when they are not
    /// up. It scales in quarter steps: a phone's pixels are small enough that
    /// the uneven ones do not show, and a whole step would waste a third of
    /// the room.
    pub(super) fn touch_stage(&self, (w, h): (u32, u32)) -> Option<Stage> {
        let (l, r) = self.touch.side_columns();
        if l + r <= 0.0 {
            return None;
        }
        Some(stage_between((w, h), (l as i32, r as i32)))
    }

    /// The help a control needs here instead of the desktop's, which talks
    /// about keys, a mouse and folders.
    pub(super) fn mobile_help(&self) -> Option<String> {
        crate::platform::get()?;
        Some(
            match self.focus {
                Item::Play if self.disc.is_some() && self.pending_session.is_some() => {
                    "Continue the game that was interrupted, where you were. Your memory card \
                     saves are on the title screen, which the button beside this one opens."
                }
                Item::Title => TITLE_HELP,
                Item::RecentRow(i)
                    if matches!(
                        self.recent.get(i).map(|e| &e.kind),
                        Some(RecentKind::SetAside(_))
                    ) =>
                {
                    "A game that was interrupted before you started another. Tap to continue it \
                     where it was. Hold, twice, to delete it."
                }
                Item::Play if self.disc.is_some() => {
                    "Start the game at the title screen. In the game, Back, the menu button or \
                     Select + Start opens these options."
                }
                Item::ChooseDisc if self.disc.is_some() => {
                    "Pick another disc image. It is copied into the app; hold this button to \
                     go back to one used before."
                }
                Item::ChooseDisc => {
                    "Pick your own dump of Legend of Legaia: the USA .bin, about 470 MB, or the \
                     French, German, Italian or Spanish one. It is copied into the app once. No \
                     game data comes with this app."
                }
                Item::Expansion if self.expansion.is_none() && self.panel != Panel::Mods => {
                    "Expansion packs and patched discs: add them, turn them on and off, order \
                     and remove them."
                }
                Item::Panel if self.panel == Panel::Controls => "Back to the options.",
                Item::Expansion if self.panel == Panel::Mods => {
                    "Back to the options. Tap a pack to pick it, and again to turn it on or off."
                }
                Item::Panel => "See and change what each button does, and test your controller.",
                Item::Device => {
                    "What the app sees: your controllers and their live buttons, the screen, \
                     the graphics chip. For when something does not work."
                }
                Item::DataFolder => {
                    "Copy your memory card to a folder you choose, to keep or to use in an \
                     emulator. Hold this button to bring a card in as card 2."
                }
                Item::Quit => "Leave the app.",
                Item::Bind(row) if self.awaiting_key().is_none() => {
                    return Some(format!(
                        "Choose this, then press the controller button for {}. If another \
                         button had it, the two swap.",
                        self.rebind_button_label(row)
                    ));
                }
                _ => return None,
            }
            .to_string(),
        )
    }
}

/// [`stage_for`] in the columns the on-screen controls leave free.
fn stage_between((w, h): (u32, u32), (left, right): (i32, i32)) -> Stage {
    let (wi, hi) = (w as i32, h as i32);
    let room = (wi - left - right).max(STAGE_W / 2);
    let scale = (room * 4 / STAGE_W).min(hi * 4 / STAGE_H).max(2);
    Stage {
        scale,
        den: 4,
        origin: (
            left + (room - STAGE_W * scale / 4) / 2,
            ((hi - STAGE_H * scale / 4) / 2).max(0),
        ),
        surface: (w, h),
        squeeze: 0,
        extra: 0,
        extra_w: 0,
    }
}

/// The update's state as the `state:` line names it: `-` (none),
/// `checking`, `available:x.y.z`, `installing:0.42`, `installed:x.y.z` or
/// `failed:<why>`.
fn update_word(state: &legaia_updater::State) -> String {
    use legaia_updater::State;
    match state {
        State::UpToDate => "-".into(),
        State::Checking => "checking".into(),
        State::Available(u) => format!("available:{}", u.version),
        State::Installing(f) => format!("installing:{f:.2}"),
        State::Installed(v) => format!("installed:{v}"),
        State::Failed(_, why) => format!("failed:{why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_touch::{Insets, layout::Layout};

    #[test]
    fn the_stage_stands_between_the_controls() {
        for (w, h, density) in [
            (2400u32, 1080u32, 2.625f32),
            (1920, 1080, 2.5),
            (1280, 720, 2.0),
            (2560, 1600, 2.0),
            (2048, 1536, 2.0),
        ] {
            let l = Layout::new(w as f32, h as f32, Insets::default(), density, 100);
            let (a, b) = l.side_columns(w as f32);
            let st = stage_between((w, h), (a as i32, b as i32));
            assert!(st.origin.0 >= a as i32, "{w}x{h}");
            assert!(
                st.origin.0 + st.px(STAGE_W) <= (w as f32 - b) as i32 + 1,
                "{w}x{h}"
            );
            assert!(st.px(STAGE_H) <= h as i32, "{w}x{h}");
        }
    }
}

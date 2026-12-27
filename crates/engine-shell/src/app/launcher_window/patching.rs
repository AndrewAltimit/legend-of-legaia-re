//! Patches and language packs on the launcher's screen: a file dropped or
//! picked, or a language chosen on the Mods page, becomes a patched copy of
//! the player's disc ([`launcher::Patch`]). The copy is made on a thread of
//! its own, since it writes a whole disc image, and the screen says how far
//! it is.

use super::*;
use launcher::{DiscText, LanguageOffer, Patch, PatchProblem, Patched};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// A patched copy being made.
pub(super) struct PatchJob {
    answer: Receiver<Result<Patched, PatchProblem>>,
    percent: Arc<AtomicU8>,
    /// The percentage on the screen.
    shown: u8,
    name: String,
    /// Set to end the run early ([`LauncherApp::stop_patching`]).
    stop: Arc<AtomicBool>,
}

/// The Mods page's heading over the languages.
pub(super) const LANGUAGE_HEADING: &str = "Language";

impl LauncherApp {
    /// Take a disc patch or a language pack: onto a copy of the player's own
    /// disc, which becomes the disc *Play* starts. The original stays the
    /// newest other remembered disc, so *Choose disc*'s right-click puts it
    /// back.
    pub(super) fn try_patch(&mut self, path: &Path) {
        if self.patching.is_some() {
            return;
        }
        let name = name_in_text(path);
        let patch = match Patch::read(path) {
            Ok(p) => p,
            Err(e) => {
                self.patch_refused(&name, &e);
                return;
            }
        };
        let out_dir = launcher::patched_dir();
        let bases = launcher::bases(
            self.disc.as_ref().or(self.found_disc.as_ref()),
            &self.settings,
            out_dir.as_deref(),
            launcher::validate_disc,
        );
        let Some(out_dir) = out_dir.filter(|_| !bases.is_empty()) else {
            self.status = Some(vec![
                (format!("{name} is a {}.", patch.kind.name()), WARN),
                (
                    "Choose your own disc first, then this file again. It goes onto a copy, \
                     never onto your disc."
                        .into(),
                    DIM,
                ),
            ]);
            self.win.request_redraw();
            return;
        };
        log::info!("launcher: applying {}", path.display());
        let percent = Arc::new(AtomicU8::new(0));
        let (done, answer) = std::sync::mpsc::channel();
        let at = percent.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::spawn(move || {
            let made = patch.apply(
                &bases,
                &out_dir,
                |p| at.store(p, Ordering::Relaxed),
                &stopped,
            );
            let _ = done.send(made);
        });
        self.patching = Some(PatchJob {
            answer,
            percent,
            shown: 0,
            name,
            stop,
        });
        self.show_patching();
    }

    fn show_patching(&mut self) {
        if let Some(job) = &self.patching {
            // The copy is written, but putting the patch on it and checking
            // that it plays take as long again on a slow drive: a full bar
            // that stood there read as stuck.
            if job.stop.load(Ordering::Relaxed) {
                self.status = Some(vec![("Stopping...".into(), DIM)]);
                return;
            }
            let how_far = if job.shown >= 100 {
                format!("Applying {}... almost done", job.name)
            } else {
                format!("Applying {}... {}%", job.name, job.shown)
            };
            let esc = self
                .pad_last
                .map_or_else(|| "Esc".to_string(), |g| self.pad_label("Circle", g));
            self.status = Some(vec![
                (how_far, ACCENT),
                (
                    format!(
                        "Making a copy of your disc with it. Your own disc is not changed. {esc} \
                         stops."
                    ),
                    DIM,
                ),
            ]);
            self.win.request_redraw();
        }
    }

    /// End the run early. Its thread removes the unfinished copy and answers;
    /// [`Self::poll_patching`] says so.
    pub(super) fn stop_patching(&mut self) {
        if let Some(job) = &self.patching {
            job.stop.store(true, Ordering::Relaxed);
            self.show_patching();
        }
    }

    /// The launcher is closing: end the run and wait for its unfinished
    /// copy, a whole disc's size, to be removed.
    pub(super) fn drop_patching(&mut self) {
        if let Some(job) = self.patching.take() {
            job.stop.store(true, Ordering::Relaxed);
            let _ = job.answer.recv_timeout(Duration::from_secs(5));
        }
    }

    /// Take the patched copy once it is made.
    pub(super) fn poll_patching(&mut self, evl: &ActiveEventLoop) {
        let Some(job) = &mut self.patching else {
            return;
        };
        let made = match job.answer.try_recv() {
            Ok(made) => made,
            Err(TryRecvError::Empty) => {
                evl.set_control_flow(ControlFlow::WaitUntil(
                    Instant::now() + Duration::from_millis(50),
                ));
                let now = job.percent.load(Ordering::Relaxed);
                if now != job.shown {
                    job.shown = now;
                    self.show_patching();
                }
                return;
            }
            Err(TryRecvError::Disconnected) => Err(PatchProblem {
                why: "the launcher ran into an error while applying it".into(),
                fix: None,
            }),
        };
        evl.set_control_flow(ControlFlow::Wait);
        let name = job.name.clone();
        let stopped = job.stop.load(Ordering::Relaxed);
        self.patching = None;
        self.patch_ended = Some(Instant::now());
        match made {
            Err(_) if stopped => {
                self.status = Some(vec![(
                    format!("Stopped. {name} was not applied, and your disc is as it was."),
                    DIM,
                )]);
                self.win.request_redraw();
            }
            Ok(made) => self.use_patched(made),
            Err(e) => self.patch_refused(&name, &e),
        }
    }

    fn patch_refused(&mut self, name: &str, e: &PatchProblem) {
        log::warn!("launcher: patch {name}: {}", e.why);
        self.status = Some(patch_refused_status(e));
        self.win.request_redraw();
    }

    fn use_patched(&mut self, made: Patched) {
        let Patched { info, base, note } = made;
        // The player's own disc first, then the copy on top: the copy plays,
        // and *Choose disc* offers the other back. That is the disc they had
        // chosen, also when the patch went onto another one beside it.
        let own = launcher::own_disc(
            &self.settings,
            launcher::patched_dir().as_deref(),
            launcher::validate_disc,
        )
        .unwrap_or(base);
        self.settings.remember_disc(&own.path);
        self.settings.remember_disc(&info.path);
        self.save_settings();
        self.problem = None;
        self.typed.clear();
        let mut status = patched_status(&info, note, &self.play_key());
        self.set_disc(Some(info));
        self.refresh_recent_offer();
        if self.panel == Panel::Mods {
            self.build_mods();
        }
        self.focus = Item::Play;
        // Older copies stay until the player removes them: say what they
        // hold and where that is done, never delete them here.
        let older = launcher::patched_dir().map_or(Vec::new(), |d| self.unused_patched(&d));
        if !older.is_empty() {
            // In the place of the way back, which the Mods page has too.
            status.pop();
            status.push((
                format!(
                    "{} older cop{} ({}): see Mods.",
                    older.len(),
                    if older.len() == 1 { "y" } else { "ies" },
                    launcher::size_label(older.iter().map(|c| c.bytes).sum())
                ),
                DIM,
            ));
        }
        self.status = Some(status);
        self.win.request_redraw();
    }

    /// The Mods page's rows for the game's language: the player's own disc,
    /// then each pack that came with the game.
    pub(super) fn language_rows(&self) -> Vec<RecentEntry> {
        let offers = launcher::bundled_languages()
            .map(|d| launcher::language_offers(&d))
            .unwrap_or_default();
        if offers.is_empty() {
            return Vec::new();
        }
        let current = self.disc.as_ref().map(|d| d.text);
        let patched_dir = launcher::patched_dir();
        let in_use = |on: bool| {
            if on { ("In use", GOOD) } else { ("", DIM) }
        };
        let own = launcher::own_disc(
            &self.settings,
            patched_dir.as_deref(),
            launcher::validate_disc,
        );
        let mut rows = Vec::new();
        let translated = matches!(current, Some(DiscText::Translated(_)));
        if let Some(own) = &own {
            let (value, value_ink) = in_use(!translated);
            rows.push(RecentEntry {
                label: own.language_name().to_string(),
                value: value.into(),
                value_ink,
                help: "Your own disc's text. Enter plays your disc without a translation.".into(),
                kind: if translated {
                    RecentKind::OwnDisc(own.path.clone())
                } else {
                    RecentKind::Note
                },
            });
        }
        for o in offers {
            let on = current == Some(DiscText::Translated(o.language));
            let (value, value_ink) = in_use(on);
            rows.push(RecentEntry {
                label: o.language.own.to_string(),
                value: value.into(),
                value_ink,
                help: language_help(&o),
                kind: RecentKind::Language(o),
            });
        }
        rows
    }

    /// Enter on a language: its copy when it is already there, else a new
    /// one. A copy older than its pack is made again.
    pub(super) fn use_language(&mut self, offer: &LanguageOffer) {
        if self.disc.as_ref().map(|d| d.text) == Some(DiscText::Translated(offer.language)) {
            self.status = Some(vec![("The game is already in this language.".into(), DIM)]);
            return;
        }
        let changed = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let copy = launcher::patched_dir().map(|d| offer.copy_in(&d));
        if let Some(copy) = copy.filter(|c| changed(c) >= changed(&offer.path))
            && launcher::validate_disc(&copy)
                .is_ok_and(|d| d.text == DiscText::Translated(offer.language))
        {
            self.try_disc(&copy);
            return;
        }
        self.try_patch(&offer.path);
    }
}

/// The help box once a patched copy is in use.
pub(super) fn patched_status(info: &DiscInfo, note: Option<String>, play: &str) -> Vec<Message> {
    let what = match info.text {
        DiscText::Translated(l) => format!("Disc ready, in {}.", l.english),
        _ => format!("Patched disc ready: {}.", name_in_text(&info.path)),
    };
    let mut out = vec![(format!("{what} Press {play} to play."), GOOD)];
    out.extend(note.map(|n| (n, DIM)));
    out.push(("Right-click Change disc: back to your own.".into(), DIM));
    out
}

pub(super) fn patch_refused_status(e: &PatchProblem) -> Vec<Message> {
    let mut out = vec![
        ("Patch not applied.".into(), WARN),
        (sentence(&e.why), WARN),
    ];
    out.extend(e.fix.iter().map(|f| (f.clone(), DIM)));
    out
}

/// This project among a pack's makers: it moved the text onto the USA disc.
const PROJECT: &str = "legend-of-legaia-re";

/// A language's help: what Enter does, and whose work the text is.
pub(super) fn language_help(o: &LanguageOffer) -> String {
    let mut s = "A community translation, put on a copy of your USA disc (450 MB).".to_string();
    // The names alone: what each did is in the pack.
    let by: Vec<&str> =
        o.by.iter()
            .map(|b| b.split(" (").next().unwrap_or(b))
            .filter(|b| *b != PROJECT)
            .collect();
    if !by.is_empty() {
        s.push_str(&format!(" By {}.", by.join(", ")));
    }
    s
}

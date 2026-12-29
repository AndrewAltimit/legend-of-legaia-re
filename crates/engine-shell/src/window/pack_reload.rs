//! The native window's expansion-pack hot reload: `End`
//! ([`legaia_engine_session::hotkeys::HostHotkey::ReloadPack`]) and the
//! `--expansion-watch` file watcher.
//!
//! The reload is the play page's (`LegaiaRuntime::reload_expansion`, the
//! workbench's 3D preview and Play here) on this host: read the pack again
//! from where `--expansion` named it, check it, activate it through the one
//! activation path, and - when the player stands on one of its maps - re-enter
//! that map with them seated where they stood
//! (`SceneHost::enter_expansion_map_seated`), the follow camera's framing kept,
//! no place-name banner and no entry fade
//! (`SceneHost::settle_expansion_reload`). Both hosts read the seat through
//! `SceneHost::expansion_reload_seat` and word the outcome through
//! `hotkeys::pack_reload_notice`.
//!
//! The watcher polls modification times (no file-system notification
//! dependency) every [`POLL`], and a change is reloaded once the tree has held
//! still for [`SETTLE`], so an editor's save-as-rename lands as one reload.
//!
//! The pack is read, checked and its map prepared on a worker thread, the
//! running pack playing on ([`Staging`], over the scene host's
//! `stage_expansion_reload`, which the page steps in slices). The window's own
//! thread only swaps it in.

use super::*;
use legaia_engine_scene_host::expansion_preload::StagedReload;
use legaia_engine_scene_host::scene_host::ExpansionReloadSeat;
use legaia_engine_session::hotkeys::{PackReloadOutcome, pack_reload_notice};
use legaia_expansion_format::ExpansionPack;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

/// How often the watcher looks at the pack.
const POLL: Duration = Duration::from_millis(200);
/// How long a change must hold still before it reloads, so an editor's
/// save-and-rename lands as one reload.
const SETTLE: Duration = Duration::from_millis(120);
/// How long a reload the game was too busy for waits before it is tried
/// again.
const BUSY_RETRY: Duration = Duration::from_millis(750);
/// The reason a busy reload's retry passes to `reload_expansion_pack`.
const RETRY: &str = "retry";

/// The pack the window reloads, and the watcher over it.
#[derive(Debug)]
pub(in crate::window) struct PackReload {
    /// The `--expansion` operands, re-read on every reload.
    launch: ExpansionLaunch,
    /// `Some` under `--expansion-watch`.
    watch: Option<PackWatch>,
    /// A reload the game was busy for (`End` or a watched change), tried
    /// again at this time: the notice says it waits, so it does.
    retry: Option<Instant>,
    /// The version being made ready beside the running one. A newer request
    /// replaces it, and its worker finishes into a closed channel.
    staging: Option<Staging>,
}

/// A reload under way on a worker thread, the running pack playing on.
#[derive(Debug)]
struct Staging {
    why: &'static str,
    started: Instant,
    stage: Stage,
}

/// What the worker of a [`Staging`] does.
enum Stage {
    /// Reads and checks the pack's files.
    Reading(Receiver<Result<Box<ExpansionPack>, String>>),
    /// Prepares the map the player is on.
    Preparing(Receiver<Box<StagedReload>>),
}

impl std::fmt::Debug for Stage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Reading(_) => "Reading",
            Self::Preparing(_) => "Preparing",
        })
    }
}

/// Run `work` on a worker thread and hand back where its answer arrives. A
/// thread that does not start leaves the channel closed.
fn on_worker<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    let started = std::thread::Builder::new()
        .name("pack-reload".into())
        .spawn(move || {
            let _ = tx.send(work());
        });
    if let Err(e) = started {
        log::warn!("expansion: no reload thread: {e}");
    }
    rx
}

/// The `--expansion-watch` state.
#[derive(Debug)]
struct PackWatch {
    /// The resolved pack folder or `.lxpack` file.
    path: PathBuf,
    /// The tree signature last reloaded (or seen at start).
    applied: u64,
    /// A signature that differs from `applied`, waiting for the tree to
    /// hold still for [`SETTLE`].
    pending: Option<u64>,
    /// The next poll.
    next: Instant,
}

impl PackReload {
    /// The reload source for `launch`, watching it when `launch.watch`.
    pub(in crate::window) fn new(launch: ExpansionLaunch) -> Self {
        let watch = launch
            .watch
            .then(|| launch.resolve_path().ok())
            .flatten()
            .map(|path| PackWatch {
                applied: tree_signature(&path),
                path,
                pending: None,
                next: Instant::now() + POLL,
            });
        if let Some(w) = watch.as_ref() {
            log::info!(
                "expansion: watching {} - an edit reloads the pack in place",
                w.path.display()
            );
        }
        Self {
            launch,
            watch,
            retry: None,
            staging: None,
        }
    }

    /// The pack folder or file this reload reads, when it resolves.
    pub(in crate::window) fn pack_path(&self) -> Option<PathBuf> {
        self.launch.resolve_path().ok()
    }

    /// Why a reload is due now, if one is: a busy reload's retry, or a
    /// watched change that held still for [`SETTLE`].
    fn due(&mut self, now: Instant) -> Option<&'static str> {
        if self.retry.is_some_and(|t| now >= t) {
            self.retry = None;
            return Some(RETRY);
        }
        self.watch_due(now).then_some("file change")
    }

    /// Whether the watched tree changed and has held still for [`SETTLE`].
    fn watch_due(&mut self, now: Instant) -> bool {
        let Some(w) = self.watch.as_mut() else {
            return false;
        };
        if now < w.next {
            return false;
        }
        w.next = now + POLL;
        let sig = tree_signature(&w.path);
        if sig == w.applied {
            w.pending = None;
            return false;
        }
        if w.pending == Some(sig) {
            w.pending = None;
            w.applied = sig;
            return true;
        }
        w.pending = Some(sig);
        w.next = now + SETTLE;
        false
    }
}

impl PlayWindowApp {
    /// The per-frame watcher step: start a reload when the watched pack
    /// changed, and carry on the one under way.
    pub(in crate::window) fn poll_pack_watch(&mut self) {
        let now = Instant::now();
        if let Some(why) = self.pack_reload.as_mut().and_then(|r| r.due(now)) {
            self.reload_expansion_pack(why);
        }
        self.step_pack_reload();
    }

    /// `End`, or a watched change: reload the active pack in place. The pack
    /// is read, checked and its map prepared on a worker thread while the
    /// game plays on ([`Self::step_pack_reload`]); the notice line says how it
    /// went once it is in.
    pub(in crate::window) fn reload_expansion_pack(&mut self, why: &'static str) {
        let busy = self.pack_reload_busy();
        let Some(r) = self.pack_reload.as_mut() else {
            self.report_pack_reload(why, &PackReloadOutcome::NoPack);
            return;
        };
        if busy {
            self.report_pack_reload(why, &PackReloadOutcome::Busy);
            return;
        }
        let launch = r.launch.clone();
        r.retry = None;
        r.staging = Some(Staging {
            why,
            started: Instant::now(),
            stage: Stage::Reading(on_worker(move || {
                (launch.load_checked().map(Box::new)).map_err(|e| format!("{e:#}"))
            })),
        });
    }

    /// Whether a reload has to wait: a fight, a screen or a cutscene.
    fn pack_reload_busy(&self) -> bool {
        matches!(
            self.session.host.expansion_reload_seat(),
            ExpansionReloadSeat::Busy { .. }
        ) || self.boot_ui.is_active()
    }

    /// Say how a reload went, on the notice line and in the log, and try a
    /// busy one again later.
    fn report_pack_reload(&mut self, why: &str, outcome: &PackReloadOutcome) {
        if let Some(r) = self.pack_reload.as_mut() {
            r.retry = (*outcome == PackReloadOutcome::Busy).then(|| Instant::now() + BUSY_RETRY);
        }
        // A retry that is still waiting says nothing new.
        if why == RETRY && *outcome == PackReloadOutcome::Busy {
            return;
        }
        let notice = pack_reload_notice(outcome);
        match outcome {
            PackReloadOutcome::Refused(e) => log::warn!("expansion: reload ({why}): {e}"),
            _ => log::info!("expansion: reload ({why}): {notice}"),
        }
        self.show_notice(notice);
    }

    /// Take the reload under way a step on when its worker has answered: the
    /// pack read, then its map prepared, then the swap.
    fn step_pack_reload(&mut self) {
        let Some(s) = self.pack_reload.as_mut().and_then(|r| r.staging.take()) else {
            return;
        };
        let Staging {
            why,
            started,
            stage,
        } = s;
        let gone = || PackReloadOutcome::Refused("the reload stopped. Press End again".into());
        let outcome = match stage {
            Stage::Reading(rx) => match rx.try_recv() {
                Ok(Ok(pack)) => match party_change(self.boot_party.as_ref(), &pack.party) {
                    Some(why) => PackReloadOutcome::Refused(why),
                    None => {
                        let host = &self.session.host;
                        let map = host.active_expansion_map().map(str::to_string);
                        let mut staged =
                            host.stage_expansion_reload(std::sync::Arc::new(*pack), map.as_deref());
                        let index = host.index.clone();
                        let rx = on_worker(move || {
                            while staged.step(&index) {}
                            Box::new(staged)
                        });
                        self.keep_staging(why, started, Stage::Preparing(rx));
                        return;
                    }
                },
                Ok(Err(e)) => PackReloadOutcome::Refused(e),
                Err(TryRecvError::Empty) => {
                    self.keep_staging(why, started, Stage::Reading(rx));
                    return;
                }
                Err(TryRecvError::Disconnected) => gone(),
            },
            Stage::Preparing(rx) => match rx.try_recv() {
                // The player played on meanwhile, perhaps into a fight.
                Ok(_) if self.pack_reload_busy() => PackReloadOutcome::Busy,
                Ok(staged) => self.swap_pack(PackIn::Staged(staged), started),
                Err(TryRecvError::Empty) => {
                    self.keep_staging(why, started, Stage::Preparing(rx));
                    return;
                }
                Err(TryRecvError::Disconnected) => gone(),
            },
        };
        self.report_pack_reload(why, &outcome);
    }

    fn keep_staging(&mut self, why: &'static str, started: Instant, stage: Stage) {
        if let Some(r) = self.pack_reload.as_mut() {
            r.staging = Some(Staging {
                why,
                started,
                stage,
            });
        }
    }

    /// Load the pack at `path` (a pack folder, an `.lxpack` bundle or its
    /// `pack.toml`) over the running game, in place of the pack it plays
    /// with, if any: a file dropped on the window, the `F12` Tools page's
    /// *Expansion pack* row. The pack goes in through the reload's path
    /// (checked, then the one activation), and from then on `End` reloads
    /// it. Refused where a dropped save is (a fight, a movie, an open menu,
    /// a room), and while the player stands on a map of the running pack
    /// that the new one does not carry, which would leave them nowhere.
    /// Returns the notice line's text.
    pub(in crate::window) fn switch_expansion_pack(&mut self, path: &Path) -> String {
        let Some(pack_path) = crate::launcher::expansion_pack_path(path) else {
            return format!("{} is not an expansion pack", file_label(path));
        };
        let situation = self.quick_save_situation();
        if let Some(why) = legaia_engine_session::quick_save::dropped_save_refusal(&situation) {
            return format!("Pack not loaded: {why}");
        }
        if self.boot_ui.is_active() {
            return "Pack not loaded: start or continue a game first".to_string();
        }
        let launch = ExpansionLaunch {
            pack: pack_path,
            stack: Vec::new(),
            map: None,
            spawn: String::new(),
            watch: false,
        };
        let seat = self.session.host.expansion_reload_seat();
        if matches!(seat, ExpansionReloadSeat::Busy { .. }) {
            return "Pack not loaded: try again in a moment".to_string();
        }
        if let ExpansionReloadSeat::Field { map, .. } = seat {
            let carries = launch.load().is_ok_and(|p| p.maps.contains_key(&map));
            if !carries {
                return "Pack not loaded: leave this pack's map first".to_string();
            }
        }
        let outcome = self.activate_launch(&launch);
        if let PackReloadOutcome::Reloaded { pack, .. } = &outcome {
            log::info!("expansion: switched to {pack} ({})", launch.pack.display());
            self.pack_reload = Some(PackReload::new(launch));
            self.scenes_page.pack_maps_changed();
            self.tools_page.forget_packs();
            return format!("Pack loaded: {pack}. Its maps are on the Scenes page");
        }
        pack_reload_notice(&outcome)
    }

    /// Turn the playing pack off over the running game: the `F12` Tools
    /// page's *Expansion pack* row stepped to `None`, the page's *Disable*
    /// (`LegaiaRuntime::unload_expansion`). Both drop it through
    /// `World::deactivate_expansion`, which parks the pack's progress for the
    /// next save. Refused where a pack switch is, on one of the pack's maps
    /// (which would leave the player nowhere), and when the pack seated a
    /// party of its own, which only a new start takes out again. Returns the
    /// notice line's text.
    pub(in crate::window) fn disable_expansion_pack(&mut self) -> String {
        if self.session.host.world.expansion.pack.is_none() {
            return "No expansion pack is on.".to_string();
        }
        let situation = self.quick_save_situation();
        if let Some(why) = legaia_engine_session::quick_save::dropped_save_refusal(&situation) {
            return format!("Pack not turned off: {why}");
        }
        if self.boot_ui.is_active() {
            return "Pack not turned off: start or continue a game first".to_string();
        }
        match self.session.host.expansion_reload_seat() {
            ExpansionReloadSeat::OffPack => {}
            ExpansionReloadSeat::Busy { .. } => {
                return "Pack not turned off: try again in a moment".to_string();
            }
            ExpansionReloadSeat::Field { .. } => {
                return "Pack not turned off: leave this pack's map first".to_string();
            }
        }
        if let Some(why) = party_change(self.boot_party.as_ref(), &Default::default()) {
            return format!("Pack not turned off: {why}");
        }
        self.session.host.world.deactivate_expansion();
        log::info!("expansion: turned off");
        self.pack_reload = None;
        self.scenes_page.pack_maps_changed();
        self.tools_page.forget_packs();
        "Pack off. Your progress in it stays in your saves.".to_string()
    }

    /// Switch to `launch` at once: read and check it, then
    /// [`Self::swap_pack`].
    fn activate_launch(&mut self, launch: &ExpansionLaunch) -> PackReloadOutcome {
        let t0 = Instant::now();
        if self.pack_reload_busy() {
            return PackReloadOutcome::Busy;
        }
        let pack = match launch.load_checked() {
            Ok(p) => std::sync::Arc::new(p),
            Err(e) => return PackReloadOutcome::Refused(format!("{e:#}")),
        };
        if let Some(why) = party_change(self.boot_party.as_ref(), &pack.party) {
            return PackReloadOutcome::Refused(why);
        }
        self.swap_pack(PackIn::Read(pack), t0)
    }

    /// The one way a pack goes in while the game runs (`End`, a watched
    /// change, a switch): activate it, put the running pack back on failure,
    /// and re-seat the player on the map they stand on when the pack carries
    /// it. `t0` is when the reload started.
    fn swap_pack(&mut self, next: PackIn, t0: Instant) -> PackReloadOutcome {
        let seat = self.session.host.expansion_reload_seat();
        let previous = self.session.host.world.expansion.pack.clone();
        let (pack, activated) = match next {
            PackIn::Read(pack) => (
                pack.clone(),
                self.session.host.activate_expansion_pack(pack),
            ),
            PackIn::Staged(staged) => (
                staged.pack().clone(),
                self.session.host.adopt_expansion_reload(*staged),
            ),
        };
        if let Err(e) = activated {
            // Activation leaves no pack on failure: put the running one back.
            if let Some(prev) = previous {
                let _ = self.session.host.activate_expansion_pack(prev);
            }
            return PackReloadOutcome::Refused(format!("{e:#}"));
        }
        let mut map = None;
        if let ExpansionReloadSeat::Field { map: id, seat } = seat
            && pack.maps.contains_key(&id)
        {
            // The map entry resets the follow camera; a reload keeps the
            // framing the player had.
            let camera = self.session.camera.clone();
            let opts = self.field_live_opts.clone();
            if let Err(e) = self
                .session
                .enter_expansion_map_live_seated(&id, "", Some(seat), &opts)
            {
                return PackReloadOutcome::Refused(format!("{e:#}"));
            }
            self.session.camera = camera;
            // A reload is not an arrival: no banner, no fade.
            self.session.host.settle_expansion_reload();
            self.rebuild_scene_render_state();
            map = Some(id);
        }
        PackReloadOutcome::Reloaded {
            pack: format!("{} {}", pack.manifest.id, pack.manifest.version),
            map,
            ms: t0.elapsed().as_millis().min(u128::from(u32::MAX)) as u32,
        }
    }
}

/// A pack about to go in ([`PlayWindowApp::swap_pack`]).
enum PackIn {
    /// Read and checked; its map is built as it is entered.
    Read(std::sync::Arc<ExpansionPack>),
    /// Made ready on a worker, its map with it.
    Staged(Box<StagedReload>),
}

/// Why a pack with party `next` cannot go in over a game that booted with
/// `booted` (`None`: the retail party), if it cannot. The party is in the
/// boot files (`party_override`), so a game keeps the party it started
/// with: a pack that adds, drops or changes one is played from a new start,
/// where the launcher boots the disc with that pack's party or the retail
/// one.
fn party_change(
    booted: Option<&legaia_expansion_format::party::PartySection>,
    next: &legaia_expansion_format::party::PartySection,
) -> Option<String> {
    let next = next.is_active().then_some(next);
    if booted == next {
        return None;
    }
    let line = |p: Option<&legaia_expansion_format::party::PartySection>| {
        p.and_then(|p| p.summary())
            .map(|s| s.line)
            .unwrap_or_else(|| "the original party".into())
    };
    Some(format!(
        "the party changes from {} to {}. Quit and start the game again",
        line(booted),
        line(next)
    ))
}

/// The file or folder name of `path`, for a notice.
fn file_label(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// A signature of every file under `path` (or of the file itself): its
/// relative path, length and modification time. Dot-files and editor
/// backups (`~`, `.swp`) are left out, so an editor's scratch files do not
/// reload the pack.
fn tree_signature(path: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut rows: Vec<(PathBuf, u64, Option<SystemTime>)> = Vec::new();
    collect(path, path, &mut rows, 0);
    rows.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    rows.hash(&mut h);
    h.finish()
}

fn collect(root: &Path, at: &Path, out: &mut Vec<(PathBuf, u64, Option<SystemTime>)>, depth: u32) {
    let Ok(meta) = std::fs::metadata(at) else {
        return;
    };
    if meta.is_file() {
        let rel = at.strip_prefix(root).unwrap_or(at).to_path_buf();
        out.push((rel, meta.len(), meta.modified().ok()));
        return;
    }
    if !meta.is_dir() || depth > 8 {
        return;
    }
    let Ok(dir) = std::fs::read_dir(at) else {
        return;
    };
    for e in dir.flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name.ends_with('~') || name.ends_with(".swp") {
            continue;
        }
        collect(root, &e.path(), out, depth + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pack goes in over a running game only with the party it booted
    /// with: the same party, or none over a retail boot.
    #[test]
    fn a_party_change_waits_for_a_new_start() {
        use legaia_expansion_format::party::PartySection;
        let retail = PartySection::default();
        assert_eq!(party_change(None, &retail), None);
        let gi: PartySection = toml::from_str(
            "[[slots]]\nhero = \"vahn\"\nwears = { kind = \"monster\", id = 162 }\n",
        )
        .expect("a party");
        assert!(gi.is_active());
        assert_eq!(party_change(Some(&gi), &gi), None);
        let why = party_change(Some(&gi), &retail).expect("dropping the party");
        assert!(why.contains("the original party"), "{why}");
        assert!(party_change(None, &gi).is_some(), "adding one");
    }

    /// A worker's answer arrives once, and one that dies says so instead of
    /// leaving the reload waiting for ever.
    #[test]
    fn a_reload_worker_answers_or_closes() {
        let rx = on_worker(|| 7);
        assert_eq!(rx.recv(), Ok(7));
        let rx = on_worker(|| -> u8 { panic!("a reload worker's test panic") });
        assert!(rx.recv().is_err());
        assert_eq!(rx.try_recv(), Err(TryRecvError::Disconnected));
    }

    /// The signature moves with an edit, ignores an editor's scratch file,
    /// and the watcher reloads once the tree held still for the settle time.
    #[test]
    fn the_watcher_reloads_a_settled_edit_once() {
        let dir = std::env::temp_dir().join(format!("legaia-pack-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("maps")).unwrap();
        std::fs::write(dir.join("pack.toml"), "id = \"t\"\n").unwrap();
        std::fs::write(dir.join("maps/a.toml"), "x = 1\n").unwrap();
        let before = tree_signature(&dir);
        std::fs::write(dir.join(".a.toml.swp"), "scratch").unwrap();
        assert_eq!(tree_signature(&dir), before, "a swap file is not an edit");
        let mut r = PackReload {
            launch: ExpansionLaunch {
                pack: dir.clone(),
                stack: Vec::new(),
                map: None,
                spawn: String::new(),
                watch: true,
            },
            watch: Some(PackWatch {
                path: dir.clone(),
                applied: before,
                pending: None,
                next: Instant::now(),
            }),
            retry: None,
            staging: None,
        };
        let t = Instant::now();
        assert_eq!(r.due(t), None, "nothing changed");
        std::fs::write(dir.join("maps/a.toml"), "x = 22\n").unwrap();
        assert_ne!(tree_signature(&dir), before);
        assert_eq!(r.due(t + POLL), None, "the first poll sees the change");
        assert_eq!(
            r.due(t + POLL + SETTLE / 2),
            None,
            "it may still be writing"
        );
        assert_eq!(
            r.due(t + POLL + SETTLE),
            Some("file change"),
            "held still, it reloads"
        );
        assert_eq!(r.due(t + POLL * 3), None, "and only once");
        // A busy retry fires without a change, watched or not.
        r.retry = Some(t + POLL * 3);
        assert_eq!(r.due(t + POLL * 3), Some(RETRY));
        r.watch = None;
        r.retry = Some(t + POLL * 4);
        assert_eq!(r.due(t + POLL * 4), Some(RETRY), "a busy End retries too");
        assert_eq!(r.due(t + POLL * 5), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

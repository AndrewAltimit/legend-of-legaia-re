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
//! dependency): a pack folder is a few dozen small files, so a walk every
//! half second costs nothing, and a change is reloaded once the tree has
//! held still for one more poll, so an editor's save-as-rename lands as one
//! reload.

use super::*;
use legaia_engine_scene_host::scene_host::ExpansionReloadSeat;
use legaia_engine_session::hotkeys::{PackReloadOutcome, pack_reload_notice};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// How often the watcher looks at the pack.
const POLL: Duration = Duration::from_millis(500);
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
}

/// The `--expansion-watch` state.
#[derive(Debug)]
struct PackWatch {
    /// The resolved pack folder or `.lxpack` file.
    path: PathBuf,
    /// The tree signature last reloaded (or seen at start).
    applied: u64,
    /// A signature that differs from `applied`, waiting for the tree to
    /// hold still one poll.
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
        }
    }

    /// The pack folder or file this reload reads, when it resolves.
    pub(in crate::window) fn pack_path(&self) -> Option<PathBuf> {
        self.launch.resolve_path().ok()
    }

    /// Why a reload is due now, if one is: a busy reload's retry, or a
    /// watched change that held still for one poll.
    fn due(&mut self, now: Instant) -> Option<&'static str> {
        if self.retry.is_some_and(|t| now >= t) {
            self.retry = None;
            return Some(RETRY);
        }
        self.watch_due(now).then_some("file change")
    }

    /// Whether the watched tree changed and has held still for one poll.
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
        false
    }
}

impl PlayWindowApp {
    /// The per-frame watcher step: reload when the watched pack changed.
    pub(in crate::window) fn poll_pack_watch(&mut self) {
        let now = Instant::now();
        if let Some(why) = self.pack_reload.as_mut().and_then(|r| r.due(now)) {
            self.reload_expansion_pack(why);
        }
    }

    /// `End`, or a watched change: reload the active pack in place and say
    /// how it went on the notice line.
    pub(in crate::window) fn reload_expansion_pack(&mut self, why: &str) {
        let outcome = self.reload_expansion_outcome();
        if let Some(r) = self.pack_reload.as_mut() {
            r.retry = (outcome == PackReloadOutcome::Busy).then(|| Instant::now() + BUSY_RETRY);
        }
        // A retry that is still waiting says nothing new.
        if why == RETRY && outcome == PackReloadOutcome::Busy {
            return;
        }
        let notice = pack_reload_notice(&outcome);
        match &outcome {
            PackReloadOutcome::Refused(e) => log::warn!("expansion: reload ({why}): {e}"),
            _ => log::info!("expansion: reload ({why}): {notice}"),
        }
        self.show_notice(notice);
    }

    fn reload_expansion_outcome(&mut self) -> PackReloadOutcome {
        let Some(launch) = self.pack_reload.as_ref().map(|r| r.launch.clone()) else {
            return PackReloadOutcome::NoPack;
        };
        self.activate_launch(&launch)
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
            return format!("Not an expansion pack: {}", file_label(path));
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
            return "Pack not loaded: wait for the scene to settle".to_string();
        }
        if let ExpansionReloadSeat::Field { map, .. } = seat {
            let carries = launch.load().is_ok_and(|p| p.maps.contains_key(&map));
            if !carries {
                return "Pack not loaded: walk off this pack's map first".to_string();
            }
        }
        let outcome = self.activate_launch(&launch);
        if let PackReloadOutcome::Reloaded { pack, .. } = &outcome {
            log::info!("expansion: switched to {pack} ({})", launch.pack.display());
            self.pack_reload = Some(PackReload::new(launch));
            self.scenes_page.pack_maps_changed();
            self.tools_page.forget_packs();
            return format!("Pack loaded: {pack} (its maps: Scenes page)");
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
            return "No pack is playing: the game as it shipped.".to_string();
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
                return "Pack not turned off: wait for the scene to settle".to_string();
            }
            ExpansionReloadSeat::Field { .. } => {
                return "Pack not turned off: walk off this pack's map first".to_string();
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
        "Pack off: the game as it shipped. The pack's progress stays in your saves.".to_string()
    }

    /// The one path a pack goes in by while the game runs (`End`, a watched
    /// change, a switch): read and check `launch`, activate it, put the
    /// running pack back on failure, and re-seat the player on the map they
    /// stand on when the pack carries it.
    fn activate_launch(&mut self, launch: &ExpansionLaunch) -> PackReloadOutcome {
        let t0 = Instant::now();
        let seat = self.session.host.expansion_reload_seat();
        if matches!(seat, ExpansionReloadSeat::Busy { .. }) || self.boot_ui.is_active() {
            return PackReloadOutcome::Busy;
        }
        let pack = match launch.load_checked() {
            Ok(p) => std::sync::Arc::new(p),
            Err(e) => return PackReloadOutcome::Refused(format!("{e:#}")),
        };
        if let Some(why) = party_change(self.boot_party.as_ref(), &pack.party) {
            return PackReloadOutcome::Refused(why);
        }
        let previous = self.session.host.world.expansion.pack.clone();
        if let Err(e) = self.session.host.activate_expansion_pack(pack.clone()) {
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
        "the party changes ({} -> {}); quit and start again to play it",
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

    /// The signature moves with an edit, ignores an editor's scratch file,
    /// and the watcher reloads once the tree held still for one poll.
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
        };
        let t = Instant::now();
        assert_eq!(r.due(t), None, "nothing changed");
        std::fs::write(dir.join("maps/a.toml"), "x = 22\n").unwrap();
        assert_ne!(tree_signature(&dir), before);
        assert_eq!(r.due(t + POLL), None, "the first poll sees the change");
        assert_eq!(
            r.due(t + POLL * 2),
            Some("file change"),
            "the second, unchanged, reloads"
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

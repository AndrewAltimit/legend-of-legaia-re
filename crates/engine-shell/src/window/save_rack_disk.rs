//! The save rack behind the save-select / load screens: the two card ports,
//! each a mounted memory-card image - port 1 the window's own card in the
//! save directory, port 2 whatever `--card` names - plus the reader for the
//! LGSF slot files an older build wrote into that directory, which the
//! port-1 card imports the first time it is created.

use super::*;
use legaia_engine_save_state::WorldSaveState;

/// The mounted-card type, shared with the browser rack.
///
/// Both hosts hold the same struct: it caches the detected
/// [`legaia_save::emu::CardView`], carries the dirty bit a host that writes
/// needs, and answers `save_at` / `block_is_save_start` / `dir_frame` off its
/// own bytes.
pub(crate) use legaia_save::emu::MountedCard;

/// The port-1 card's file inside the save directory: a raw 128 KiB `.mcr`,
/// the same container the browser play page keeps in its storage for port 1
/// and the one any PSX emulator or memory-card tool reads.
pub(crate) use crate::launcher::PORT_ONE_CARD_FILE;

/// Mount the window's own card for **port 1**.
///
/// Port 1 used to be the save directory itself, read as fifteen LGSF files
/// (`slot_NN`), while the browser page mounted a card image there - so the
/// two hosts kept the same save in two formats, and a save made in one could
/// not be put in the other's port. Both mount a memory-card image now, and
/// every Save / Load goes through the one card kernel
/// ([`legaia_engine_menu_runtime::card_write::write_save_into_card`], `save_at`).
///
/// When `save_dir` holds no card yet, a freshly formatted one is mounted and
/// every LGSF slot an older build left there is written into it, slot `N`
/// into grid cell `N` (block `N + 1`), and the card is written to disk at
/// once so the import happens one time. The LGSF files are left in place:
/// `--resume-save` still loads any of them directly.
pub(crate) fn open_port_one_card(
    save_dir: &Path,
    index: Option<&legaia_engine_scene::scene::ProtIndex>,
) -> MountedCard {
    let path = save_dir.join(PORT_ONE_CARD_FILE);
    if path.is_file() {
        match MountedCard::open(&path) {
            Ok(card) => return named_for(card, index),
            Err(e) => log::warn!(
                "save rack: port-1 card {} does not mount ({e:#}); using a blank card",
                path.display()
            ),
        }
        // A file that does not mount is kept, not overwritten: it is moved
        // aside and a fresh card takes its name, so the player can save again
        // and the unreadable image is still there to recover. Only when it
        // cannot be moved does the blank card stay pathless - nothing this
        // session saves can clobber it, and a Save into it reports the write
        // failure (`write_save_commit`) instead of a save that vanishes.
        let blank = match set_aside_unmountable_card(&path) {
            Some(kept) => {
                log::warn!(
                    "save rack: the unreadable card is kept as {}; saving to a fresh {}",
                    kept.display(),
                    PORT_ONE_CARD_FILE
                );
                blank_card(Some(path))
            }
            None => blank_card(None),
        };
        return named_for(blank, index);
    }
    let mut card = named_for(blank_card(Some(path)), index);
    let imported = import_legacy_slots(save_dir, &mut card, index);
    if imported > 0 {
        match std::fs::create_dir_all(save_dir)
            .map_err(anyhow::Error::from)
            .and_then(|_| card.persist())
        {
            Ok(_) => log::info!(
                "save rack: imported {imported} LGSF save(s) from {} into {}",
                save_dir.display(),
                PORT_ONE_CARD_FILE
            ),
            Err(e) => log::warn!("save rack: port-1 card not written: {e:#}"),
        }
    }
    card
}

/// Rename a port-1 card that does not mount to the first free
/// `memcard1.unreadable[-N].mcr` beside it; the new path, or `None` when the
/// rename failed.
fn set_aside_unmountable_card(path: &Path) -> Option<std::path::PathBuf> {
    let dir = path.parent()?;
    let kept = (0..100u32)
        .map(|n| {
            dir.join(if n == 0 {
                "memcard1.unreadable.mcr".to_string()
            } else {
                format!("memcard1.unreadable-{n}.mcr")
            })
        })
        .find(|p| !p.exists())?;
    match std::fs::rename(path, &kept) {
        Ok(()) => Some(kept),
        Err(e) => {
            log::warn!(
                "save rack: could not move the unreadable card {} aside ({e}); saves this session are not kept",
                path.display()
            );
            None
        }
    }
}

/// A freshly formatted card, to be written to `path` on its first save.
fn blank_card(path: Option<std::path::PathBuf>) -> MountedCard {
    let mut card = MountedCard::from_bytes(
        legaia_save::card::formatted_card_image(),
        PORT_ONE_CARD_FILE,
    )
    .expect("a formatted card image mounts");
    card.path = path;
    card
}

/// Write every readable LGSF slot under `save_dir` into `card`, slot `N` into
/// grid cell `N`. Returns how many were written.
pub(crate) fn import_legacy_slots(
    save_dir: &Path,
    card: &mut MountedCard,
    index: Option<&legaia_engine_scene::scene::ProtIndex>,
) -> usize {
    let mut imported = 0;
    for (slot, snap) in scan_save_dir(save_dir).iter().enumerate() {
        if !snap.present {
            continue;
        }
        let Ok((sf, resume)) = read_slot_save(save_dir, slot as u8) else {
            continue;
        };
        match legaia_engine_menu_runtime::card_write::write_save_into_card(
            card,
            slot as u8 + 1,
            &sf,
            &resume,
            index,
        ) {
            Ok(_) => imported += 1,
            Err(e) => log::warn!("save rack: LGSF slot {slot} not imported: {e}"),
        }
    }
    imported
}

/// A memory-card image dropped on the play window, for **port 2**: the
/// window's twin of the browser page's mid-session insert
/// (`LegaiaRuntime::insert_card`). The container is validated before it
/// takes the port - a file that does not mount never replaces the card
/// there - and the card keeps the dropped file as its path, so a Save into
/// port 2 writes back into it, as a `--card` mount does.
pub(crate) fn mount_dropped_card(
    path: &Path,
    index: Option<&legaia_engine_scene::scene::ProtIndex>,
) -> Result<MountedCard, String> {
    let card = MountedCard::open(path).map_err(|e| format!("{e:#}"))?;
    Ok(named_for(card, index))
}

/// `card` with the file names of the disc `index` reads.
pub(crate) fn named_for(
    mut card: MountedCard,
    index: Option<&legaia_engine_scene::scene::ProtIndex>,
) -> MountedCard {
    if let Some(index) = index {
        legaia_engine_menu_runtime::card_write::name_card_for_disc(&mut card, index);
    }
    card
}

impl PlayWindowApp {
    /// Put a dropped card image into port 2 and say so on the notice line.
    /// Port 1 stays the window's own `memcard1.mcr`. The save screen reads
    /// its rack from the ports each time it opens, and the title rescans
    /// both on its next open, as the page does after its insert.
    ///
    /// A dropped LGSF save file (the `.lgsf` the `F12` Tools page and the
    /// browser page export) is not a card: it loads in place, as the
    /// page's *Import save* does ([`Self::load_dropped_save`]).
    ///
    /// A dropped expansion pack (an `.lxpack`, a pack folder or its
    /// `pack.toml`) is not a card either: it replaces the pack the game
    /// plays with ([`Self::switch_expansion_pack`]).
    pub(super) fn insert_dropped_card(&mut self, path: &Path) {
        if dropped_is_lgsf(path) {
            self.load_dropped_save(path);
            return;
        }
        if crate::launcher::expansion_pack_path(path).is_some() {
            let notice = self.switch_expansion_pack(path);
            self.show_notice(notice);
            return;
        }
        // A disc patch changes the disc the game was started on: the
        // launcher makes the patched copy and starts the game on it.
        if crate::launcher::is_disc_patch_file(path) {
            self.show_notice("Disc patch: drop it on the launcher to play it".to_string());
            return;
        }
        match self.mount_port_two(path) {
            Ok(name) => self.show_notice(format!("Memory card 2: {name}")),
            Err(name) => self.show_notice(format!("Not a memory card or save: {name}")),
        }
    }

    /// What the quick keys and a dropped save read off the window
    /// ([`legaia_engine_session::quick_save::QuickSaveSituation`]): the
    /// screen owning the frame, a room, a movie, the run's mode.
    pub(in crate::window) fn quick_save_situation(
        &self,
    ) -> legaia_engine_session::quick_save::QuickSaveSituation {
        use legaia_engine_session::quick_save::{HostScreen, QuickSaveSituation};
        let world = &self.session.host.world;
        QuickSaveSituation {
            multiplayer: self.netplay.is_some(),
            movie: self.cutscene.is_some(),
            screen: match &self.boot_ui {
                _ if self.load.window.visible() => HostScreen::Other,
                BootUiState::Inactive => HostScreen::Playing,
                BootUiState::FrontEnd(_) | BootUiState::Continue(_) => HostScreen::Title,
                BootUiState::FieldMenu { .. } => HostScreen::PauseMenu,
                _ => HostScreen::Other,
            },
            mode: world.mode,
            save_allowed: world.host_save_allowed(),
            mid_script: world.host_save_mid_script(),
            ironman: world.run_rules.rules.ironman.is_some(),
            retail: self.retail_session(),
        }
    }

    /// Load a dropped LGSF save, unless the shared rule refuses it now
    /// ([`legaia_engine_session::quick_save::dropped_save_refusal`]: a
    /// fight, a movie, an open menu or a room; the title and its Continue
    /// screen are the natural place to pick a save).
    pub(super) fn load_dropped_save(&mut self, path: &Path) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let situation = self.quick_save_situation();
        if let Some(why) = legaia_engine_session::quick_save::dropped_save_refusal(&situation) {
            self.show_notice(format!("{}: {name} not loaded", capitalised(why)));
            return;
        }
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                log::warn!(
                    "play-window: dropped save {} not read: {e:#}",
                    path.display()
                );
                self.show_notice(format!("Save file not readable: {name}"));
                return;
            }
        };
        match self.land_save_bytes(&bytes, &name) {
            Ok(place) => self.show_notice(format!("Save loaded: {place}")),
            Err(notice) => self.show_notice(notice),
        }
    }

    /// Land an LGSF save's bytes: the save's own scene, entered the way the
    /// title's Continue lands a card save (`NativeSession::resume_save`,
    /// then the title's score handed to the scene's). The place it landed
    /// (the save's banner name, else `name`), or the notice saying why not.
    pub(super) fn land_save_bytes(&mut self, bytes: &[u8], name: &str) -> Result<String, String> {
        let (sf, resume) = match legaia_save::SaveFile::parse_with_resume(bytes) {
            Ok(p) => p,
            Err(e) => {
                log::warn!("play-window: save {name} not read: {e:#}");
                return Err(format!("Save file not readable: {name}"));
            }
        };
        // A file with no resume point lands where the player is; under the
        // title (whose backdrop scene is nobody's position), in Rim Elm.
        let here = (!self.boot_ui.is_active())
            .then(|| self.session.host.scene.as_ref().map(|s| s.name.clone()))
            .flatten();
        let scene = if resume.scene.is_empty() {
            here.unwrap_or_else(|| "town01".to_string())
        } else {
            resume.scene.clone()
        };
        let mark = crate::launcher::SaveMark::of(&sf, &resume.scene);
        let cold = self.session.host.world.title_is_cold();
        let landing = self.session.resume_save(sf, &scene, &self.field_live_opts);
        log::info!(
            "play-window: save {name} landed {} ({:?})",
            landing.kind(),
            landing.scene()
        );
        if !landing.entered_scene() {
            return Err(format!("{name} did not load"));
        }
        self.begin_play(Some(&mark));
        self.leave_title_vram(cold);
        self.rebuild_scene_render_state();
        self.hand_score_to_landing();
        self.boot_ui = BootUiState::Inactive;
        self.hotkey_help = false;
        Ok(if resume.location.is_empty() {
            name.to_string()
        } else {
            resume.location
        })
    }

    /// The quick-save slot's file: [`legaia_engine_session::quick_save::QUICK_SAVE_FILE`]
    /// in the saves folder.
    pub(in crate::window) fn quick_save_path(&self) -> std::path::PathBuf {
        self.menu_runtime
            .save_dir
            .join(legaia_engine_session::quick_save::QUICK_SAVE_FILE)
    }

    /// `Page Up`: write the running game to the quick-save slot, with the
    /// resume trailer the Tools page's export carries. Refused with a
    /// notice where the shared rule says so. The slot's path, or the notice.
    pub(in crate::window) fn quick_save(&mut self) -> Result<std::path::PathBuf, String> {
        use legaia_engine_session::quick_save::{
            QuickOp, quick_refusal, refused_notice, saved_notice,
        };
        if let Some(why) = quick_refusal(QuickOp::Save, &self.quick_save_situation()) {
            return Err(refused_notice(QuickOp::Save, why));
        }
        let resume = self.session.current_resume();
        let sf = self.session.host.world.save_full();
        let bytes = sf.write_with_resume(&resume);
        let path = self.quick_save_path();
        // Written beside the slot, then renamed over it: a crash mid-write
        // keeps the last good quick save.
        let tmp = path.with_extension("lgsf.tmp");
        let wrote = std::fs::create_dir_all(&self.menu_runtime.save_dir)
            .and_then(|_| std::fs::write(&tmp, &bytes))
            .and_then(|_| std::fs::rename(&tmp, &path));
        if let Err(e) = wrote {
            log::warn!("play-window: quick save to {} failed: {e}", path.display());
            // What a full disk took of it would only hold the room.
            let _ = std::fs::remove_file(&tmp);
            return Err(refused_notice(QuickOp::Save, "the saves folder refused it"));
        }
        self.note_save_written(&sf, &resume.scene);
        let place = if resume.location.is_empty() {
            resume.scene.clone()
        } else {
            resume.location.clone()
        };
        log::info!("play-window: quick save {} ({place})", path.display());
        self.show_notice(saved_notice(&place));
        Ok(path)
    }

    /// `Page Down`: land the quick-save slot's save. Refused with a notice
    /// where the shared rule says so, or when the slot is empty.
    pub(in crate::window) fn quick_load(&mut self) -> Result<(), String> {
        use legaia_engine_session::quick_save::{
            QuickOp, empty_slot_notice, loaded_notice, quick_refusal, refused_notice,
        };
        if let Some(why) = quick_refusal(QuickOp::Load, &self.quick_save_situation()) {
            return Err(refused_notice(QuickOp::Load, why));
        }
        let path = self.quick_save_path();
        let Ok(bytes) = std::fs::read(&path) else {
            return Err(empty_slot_notice());
        };
        let age = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map(|d| d.as_secs());
        let place =
            self.land_save_bytes(&bytes, legaia_engine_session::quick_save::QUICK_SAVE_FILE)?;
        self.show_notice(loaded_notice(&place, age));
        Ok(())
    }

    /// A quick key's press: the action, its notice either way.
    pub(in crate::window) fn quick_key(&mut self, op: legaia_engine_session::quick_save::QuickOp) {
        use legaia_engine_session::quick_save::QuickOp;
        let r = match op {
            QuickOp::Save => self.quick_save().map(|_| ()),
            QuickOp::Load => self.quick_load(),
        };
        if let Err(notice) = r {
            self.show_notice(notice);
        }
    }

    /// Put the card image at `path` in port 1, in place of what is there, or
    /// with `None` the window's own card back (`memcard1.mcr` in the saves
    /// folder, `own`): the `F12` Tools page's *Memory card 1* row, the page's
    /// port-1 swap. A card already in port 2 is refused, so one file never
    /// stands in both ports. Answers the notice.
    pub(super) fn mount_port_one_card(
        &mut self,
        path: Option<&Path>,
        own: Option<&Path>,
    ) -> String {
        let Some(path) = path else {
            let Some(dir) = own.and_then(Path::parent) else {
                return "No saves folder to find the window's own card in.".to_string();
            };
            self.port1_card = Some(open_port_one_card(dir, Some(&self.session.host.index)));
            log::info!("play-window: the window's own card back in port 1");
            return "Memory card 1: the window's own card.".to_string();
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if self.card.as_ref().and_then(|c| c.path.as_deref()) == Some(path) {
            return format!("{name} is in port 2 already.");
        }
        match mount_dropped_card(path, Some(&self.session.host.index)) {
            Ok(card) => {
                log::info!("play-window: {} mounted in card port 1", path.display());
                self.port1_card = Some(card);
                format!("Memory card 1: {name}. The save screen shows it.")
            }
            Err(e) => {
                log::warn!("play-window: {} not mounted: {e}", path.display());
                format!("Not a memory card: {name}.")
            }
        }
    }

    /// Mount the card image at `path` in port 2, in place of what is there:
    /// the drop's work, shared with the `F12` Tools page's *Memory card 2*
    /// row. Either way the answer is the file's name; an `Err` leaves the
    /// port as it was.
    pub(super) fn mount_port_two(&mut self, path: &Path) -> Result<String, String> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match mount_dropped_card(path, Some(&self.session.host.index)) {
            Ok(card) => {
                log::info!("play-window: {} mounted in card port 2", path.display());
                self.card = Some(card);
                Ok(name)
            }
            Err(e) => {
                log::warn!("play-window: {} not mounted: {e}", path.display());
                Err(name)
            }
        }
    }
}

/// `why` with its first letter upper-cased, for a notice that leads with it.
fn capitalised(why: &str) -> String {
    let mut c = why.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Whether `path` holds an LGSF save file (its magic, whatever its name).
pub(crate) fn dropped_is_lgsf(path: &Path) -> bool {
    use std::io::Read;
    let mut magic = [0u8; 4];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .is_ok()
        && &magic == b"LGSF"
}

/// The window's save rack, the block read behind a port and the
/// Continue screen's rack are the session's
/// ([`legaia_engine_session::title_continue`]), decided once for both play
/// hosts: each port is a [`MountedCard`] on either.
pub(crate) use legaia_engine_session::title_continue::{card_port_blocks, card_port_rack};

/// Path of `slot`'s LGSF file under `save_dir` - the shape
/// `MenuRuntime::slot_path` writes (`slot_NN.<SAVE_EXT>`, zero-padded).
pub(crate) fn slot_file_path(save_dir: &Path, slot: u8) -> std::path::PathBuf {
    use legaia_engine_menu_runtime::menu_runtime::SAVE_EXT;
    save_dir.join(format!("slot_{slot:02}.{SAVE_EXT}"))
}

/// Read and parse `slot`'s LGSF file together with its resume point (empty
/// for a file written before the `LGX5` trailer existed).
pub(crate) fn read_slot_save(
    save_dir: &Path,
    slot: u8,
) -> anyhow::Result<(legaia_save::SaveFile, legaia_save::SaveResume)> {
    use anyhow::Context;
    let path = slot_file_path(save_dir, slot);
    let bytes = std::fs::read(&path)
        .with_context(|| format!("read save slot {slot} from {}", path.display()))?;
    legaia_save::SaveFile::parse_with_resume(&bytes)
        .with_context(|| format!("parse save slot {slot} ({} bytes)", bytes.len()))
}

/// Write `sf` + its resume point to `slot`'s LGSF file, creating `save_dir` -
/// the files an older build wrote, which the tests seed.
#[cfg(test)]
/// The counterpart of [`read_slot_save`]; the same file shape
/// `MenuRuntime::save_to_slot` writes, plus the trailer that runtime has no
/// scene to fill.
pub(crate) fn write_slot_save(
    save_dir: &Path,
    slot: u8,
    sf: &legaia_save::SaveFile,
    resume: &legaia_save::SaveResume,
) -> anyhow::Result<std::path::PathBuf> {
    use anyhow::Context;
    std::fs::create_dir_all(save_dir)
        .with_context(|| format!("create save dir {}", save_dir.display()))?;
    let path = slot_file_path(save_dir, slot);
    std::fs::write(&path, sf.write_with_resume(resume))
        .with_context(|| format!("write save slot {slot} to {}", path.display()))?;
    Ok(path)
}

/// The [`SlotSnapshot`](legaia_engine_menus::save_select::SlotSnapshot) a
/// parsed save presents on the load screen: the lead record's own name /
/// level / HP / MP through [`legaia_save::SaveFile::leader_summary`] - the
/// one derivation the browser's card rack uses too - and the resume point's
/// location row. A save with no party records is not loadable and reads as
/// foreign.
pub(crate) fn snapshot_for_save(
    slot: u8,
    sf: &legaia_save::SaveFile,
    resume: &legaia_save::SaveResume,
) -> legaia_engine_menus::save_select::SlotSnapshot {
    use legaia_engine_menus::save_select::{SlotContent, SlotSnapshot};
    let Some(leader) = sf.leader_summary() else {
        return SlotSnapshot::foreign(slot);
    };
    // The location row is the banner name retail prints; a save written
    // before the resume trailer existed (or in a scene whose MAN has no
    // printable banner) falls back to the scene label, then to nothing -
    // never to an invented kingdom.
    let location = if !resume.location.is_empty() {
        resume.location.clone()
    } else {
        resume.scene.clone()
    };
    SlotSnapshot {
        slot,
        present: true,
        damaged: false,
        content: SlotContent::LegaiaSave,
        label: if leader.name.is_empty() {
            format!("Slot {}", slot + 1)
        } else {
            leader.name.clone()
        },
        play_time_seconds: sf.ext_v2.play_time_seconds,
        party_lv: leader.level,
        location,
        money: sf.ext.money.max(0) as u32,
        leader_char_id: leader.char_id,
        leader_name: leader.name,
        leader_hp: leader.hp,
        leader_mp: leader.mp,
        ..SlotSnapshot::empty(slot)
    }
}

pub(crate) fn scan_save_dir(
    save_dir: &Path,
) -> Vec<legaia_engine_menus::save_select::SlotSnapshot> {
    use legaia_engine_menus::save_select::SlotSnapshot;
    // Scan up to 15 slots (one per retail PSX memory-card block) so
    // the load-screen 5×3 grid can render every potential slot.
    const MAX_SLOTS: u8 = 15;
    let mut out = Vec::with_capacity(MAX_SLOTS as usize);
    for slot in 0..MAX_SLOTS {
        // Saves are written by the field menu via `MenuRuntime` as
        // `<dir>/slot_NN.<SAVE_EXT>` (zero-padded slot, see
        // `menu_runtime::slot_path`). The title-screen and
        // save-select scanners must use the same shape; an earlier
        // mismatch (`slot_N.lgsf`) made every save invisible at boot,
        // greying out Continue even with valid saves on disk.
        let path = slot_file_path(save_dir, slot);
        // Only a missing file proves the slot is free. Every other
        // outcome - an unreadable file, or one whose bytes don't parse -
        // means the slot is occupied by something we can't load, which
        // the info panel captions differently ("Not a Legend of Legaia
        // save." vs "Able to save."). Folding the two into one `None`
        // invites the Save screen to offer a slot whose write would then
        // clobber or fail.
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                out.push(SlotSnapshot::empty(slot));
                continue;
            }
            Err(_) => {
                out.push(SlotSnapshot::foreign(slot));
                continue;
            }
        };
        let snap = match legaia_save::SaveFile::parse_with_resume(&bytes) {
            Ok((sf, resume)) => snapshot_for_save(slot, &sf, &resume),
            Err(_) => SlotSnapshot::foreign(slot),
        };
        out.push(snap);
    }
    out
}

#[cfg(test)]
mod save_scan_tests {
    use super::scan_save_dir;
    use legaia_engine_menu_runtime::menu_runtime::SAVE_EXT;
    use legaia_engine_menus::save_select::{SaveSelectMode, SlotContent, SlotInfoMode};
    use legaia_save::{CharacterRecord, Party, SaveExt, SaveFile};

    fn slot_path(dir: &std::path::Path, slot: u8) -> std::path::PathBuf {
        dir.join(format!("slot_{slot:02}.{SAVE_EXT}"))
    }

    fn a_save() -> Vec<u8> {
        SaveFile {
            party: Party {
                members: vec![CharacterRecord::zeroed()],
            },
            ext: SaveExt {
                money: 100,
                ..SaveExt::default()
            },
            ..SaveFile::default()
        }
        .write()
    }

    /// The whole point of the split: an absent file and an unparseable one
    /// must not land in the same class. A corrupt save is not a free block,
    /// and offering it as one is how a Save overwrites what it never read.
    #[test]
    fn corrupt_save_is_foreign_missing_save_is_free() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(slot_path(dir.path(), 0), a_save()).unwrap();
        // Right extension, wrong bytes - fails the LGSF magic check.
        std::fs::write(slot_path(dir.path(), 1), b"not a save at all").unwrap();
        // A real save truncated mid-body: passes the magic, fails the parse.
        let mut torn = a_save();
        torn.truncate(6);
        std::fs::write(slot_path(dir.path(), 2), torn).unwrap();
        // Slot 3 is left absent.

        let slots = scan_save_dir(dir.path());

        assert_eq!(slots[0].content, SlotContent::LegaiaSave);
        assert!(slots[0].present);
        for slot in [1, 2] {
            assert_eq!(
                slots[slot].content,
                SlotContent::Foreign,
                "slot {slot}: an unparseable file occupies the block"
            );
            assert!(!slots[slot].present, "slot {slot} must not be loadable");
        }
        assert_eq!(slots[3].content, SlotContent::Free);
        assert!(!slots[3].present);
    }

    /// A path that exists but cannot be read is occupied, not free -
    /// the `Err(_)` arm that is not `NotFound`.
    #[test]
    fn unreadable_path_is_foreign() {
        let dir = tempfile::tempdir().unwrap();
        // A directory where a save file belongs: `read` fails with
        // IsADirectory, not NotFound.
        std::fs::create_dir(slot_path(dir.path(), 0)).unwrap();

        let slots = scan_save_dir(dir.path());

        assert_eq!(slots[0].content, SlotContent::Foreign);
        assert!(!slots[0].present);
    }

    /// The classification only matters because it picks the caption -
    /// pin the end-to-end mapping the player actually sees.
    #[test]
    fn corrupt_and_missing_caption_differently() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(slot_path(dir.path(), 0), b"junk").unwrap();

        let slots = scan_save_dir(dir.path());
        let corrupt = SlotInfoMode::for_slot(&slots[0]);
        let missing = SlotInfoMode::for_slot(&slots[1]);

        assert_eq!(corrupt, SlotInfoMode::NotLegaiaSave);
        assert_eq!(missing, SlotInfoMode::FreeBlock);
        for mode in [SaveSelectMode::Save, SaveSelectMode::Load] {
            assert_eq!(corrupt.caption(mode), Some("Not a Legend of Legaia save."));
            assert_ne!(missing.caption(mode), corrupt.caption(mode));
        }
        assert_eq!(missing.caption(SaveSelectMode::Save), Some("Able to save."));
        assert_eq!(missing.caption(SaveSelectMode::Load), Some("No data"));
    }
}

#[cfg(test)]
mod save_rack_tests {
    use super::{
        MountedCard, PORT_ONE_CARD_FILE, card_port_blocks, card_port_rack, open_port_one_card,
        scan_save_dir,
    };
    use legaia_engine_menu_runtime::menu_runtime::SAVE_EXT;
    use legaia_engine_menus::save_screen::{
        SLOT_GRID_CELLS, SaveCommit, SaveCommitKind, SaveScreenFlow,
    };
    use legaia_engine_menus::save_select::{
        SaveRack, SaveSelectMode, SaveSelectSession, SelectInput, SelectPhase,
    };
    use legaia_engine_session::title_continue::CARD_PORTS;
    use legaia_save::{CharacterRecord, Party, SaveFile};

    fn seeded_dir(slots: &[u8]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        // A lead with a name and HP: a zeroed record reads as a save in an
        // LGSF file but as no party at all in a card block, which is the
        // carrier the import writes.
        let mut lead = CharacterRecord::zeroed();
        lead.set_name("Vahn");
        lead.set_hp_mp_sp(legaia_save::HpMpSp {
            hp_cur: 40,
            hp_max: 40,
            mp_cur: 2,
            mp_max: 2,
            sp_cur: 0,
            sp_max: 0,
        });
        let bytes = SaveFile {
            party: Party {
                members: vec![lead],
            },
            ..SaveFile::default()
        }
        .write();
        for &slot in slots {
            std::fs::write(
                dir.path().join(format!("slot_{slot:02}.{SAVE_EXT}")),
                &bytes,
            )
            .unwrap();
        }
        dir
    }

    /// Retail's save screen is two pills. Feeding the pill row fifteen disk
    /// slots drew fifteen text rows under two pill sprites - the sprite
    /// chrome has always clamped to `min(2)`, so the mismatch was invisible
    /// in the sprite pass and glaring in the text pass.
    /// Port 1 of a save directory an older build wrote LGSF slots into.
    fn port_one(dir: &tempfile::TempDir) -> MountedCard {
        open_port_one_card(dir.path(), None)
    }

    #[test]
    fn the_rack_is_two_ports_with_the_window_card_in_port_one() {
        let dir = seeded_dir(&[0]);
        let card = port_one(&dir);
        let rack = card_port_rack([Some(&card), None]);
        assert!(
            rack.is_card_ports(),
            "the shell runs retail's two-stage flow"
        );
        assert_eq!(rack.slots().len(), CARD_PORTS);
        assert!(rack.slots()[0].present, "port 1 is the window's card");
        assert_eq!(rack.slots()[0].label, PORT_ONE_CARD_FILE);
        assert!(!rack.slots()[1].present, "port 2 holds no card");
    }

    /// The LGSF slots an older build wrote land in the port-1 card on the
    /// cell they had (slot `N` -> cell `N`); every other port is unmounted
    /// and previews as fifteen free cells rather than as port 1's.
    #[test]
    fn port_one_imports_the_legacy_slots_cell_for_cell() {
        let dir = seeded_dir(&[2]);
        let card = port_one(&dir);
        let blocks = card_port_blocks([Some(&card), None], 0);
        let legacy = scan_save_dir(dir.path());
        for (i, (b, l)) in blocks.iter().zip(&legacy).enumerate() {
            assert_eq!(b.present, l.present, "cell {i}");
        }
        assert!(blocks[2].present);
        let empty = card_port_blocks([Some(&card), None], 1);
        assert_eq!(empty.len(), SLOT_GRID_CELLS as usize);
        assert!(empty.iter().all(|b| !b.present));
    }

    /// The import happens once: the card is written to the directory the
    /// first time, and from then on the card file is port 1 - a slot file
    /// left beside it is not imported again, and is not deleted either
    /// (`--resume-save` still loads it).
    #[test]
    fn the_import_writes_the_card_once_and_keeps_the_slot_files() {
        let dir = seeded_dir(&[0]);
        let _ = port_one(&dir);
        let card_path = dir.path().join(PORT_ONE_CARD_FILE);
        assert!(card_path.is_file(), "the imported card is on disk");
        assert!(scan_save_dir(dir.path())[0].present, "the slot file stays");
        let before = std::fs::read(&card_path).unwrap();
        // A slot file written after the import is not pulled in.
        let later = seeded_dir(&[4]);
        std::fs::copy(
            later.path().join(format!("slot_04.{SAVE_EXT}")),
            dir.path().join(format!("slot_04.{SAVE_EXT}")),
        )
        .unwrap();
        let again = port_one(&dir);
        assert_eq!(again.bytes, before);
        assert!(!card_port_blocks([Some(&again), None], 0)[4].present);
    }

    /// A directory with no slot files mounts a blank card and writes nothing
    /// until the first Save.
    #[test]
    fn an_empty_directory_mounts_a_blank_card_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let card = open_port_one_card(dir.path(), None);
        assert!(!dir.path().join(PORT_ONE_CARD_FILE).exists());
        assert!(
            card_port_blocks([Some(&card), None], 0)
                .iter()
                .all(|b| !b.present)
        );
        assert_eq!(
            card.path.as_deref(),
            Some(dir.path().join(PORT_ONE_CARD_FILE).as_path())
        );
    }

    /// A party with a named, living lead - what a card block needs to read
    /// back as a save.
    fn a_save_file() -> SaveFile {
        let mut lead = CharacterRecord::zeroed();
        lead.set_name("Vahn");
        lead.set_hp_mp_sp(legaia_save::HpMpSp {
            hp_cur: 40,
            hp_max: 40,
            mp_cur: 2,
            mp_max: 2,
            sp_cur: 0,
            sp_max: 0,
        });
        SaveFile {
            party: Party {
                members: vec![lead],
            },
            ..SaveFile::default()
        }
    }

    /// A first save on a fresh install, the way the window commits it: the
    /// default save directory (`saves/`, resolved against the working
    /// directory) does not exist yet. The Save has to create it and land
    /// the card file there, and the next launch has to read the save back -
    /// a card write that refused the missing directory failed every save.
    #[test]
    fn a_first_save_creates_the_save_directory_and_survives_a_relaunch() {
        let root = tempfile::tempdir().unwrap();
        let save_dir = root.path().join("saves");
        let mut card = open_port_one_card(&save_dir, None);
        assert!(!save_dir.exists(), "mounting writes nothing");
        let resume = legaia_save::SaveResume {
            scene: "town01".into(),
            location: "Rim Elm".into(),
        };
        legaia_engine_menu_runtime::card_write::write_save_into_card(
            &mut card,
            1,
            &a_save_file(),
            &resume,
            None,
        )
        .unwrap();
        assert!(card.persist().expect("the save directory is created"));
        let relaunch = open_port_one_card(&save_dir, None);
        let (sf, back) = relaunch.save_at(0).expect("the save is on disk");
        assert_eq!(sf.party.members[0].name(), "Vahn");
        assert_eq!(back.scene, "town01");
    }

    /// A port-1 card file that does not mount is moved aside, not
    /// overwritten and not left in the way: the fresh card takes its name,
    /// so saving works again and the unreadable image is kept for recovery.
    #[test]
    fn an_unmountable_port_one_card_is_kept_aside_and_saving_still_persists() {
        let dir = tempfile::tempdir().unwrap();
        let card_path = dir.path().join(PORT_ONE_CARD_FILE);
        std::fs::write(&card_path, b"not a memory card").unwrap();
        let mut card = open_port_one_card(dir.path(), None);
        let kept = dir.path().join("memcard1.unreadable.mcr");
        assert_eq!(std::fs::read(&kept).unwrap(), b"not a memory card");
        assert_eq!(card.path.as_deref(), Some(card_path.as_path()));
        legaia_engine_menu_runtime::card_write::write_save_into_card(
            &mut card,
            1,
            &a_save_file(),
            &legaia_save::SaveResume::default(),
            None,
        )
        .unwrap();
        assert!(card.persist().unwrap());
        assert!(open_port_one_card(dir.path(), None).save_at(0).is_some());
    }

    /// The whole two-stage walk, end to end: pick the port off the pills,
    /// cross the card-read beat, walk the block grid, confirm. What comes
    /// out must name the block the player was pointing at - the pre-rack
    /// code committed the *pill* slot, which in a two-port rack is only
    /// ever 0 or 1.
    #[test]
    fn picking_a_grid_cell_commits_that_slot_not_the_port() {
        let dir = seeded_dir(&[0, 3]);
        let card = port_one(&dir);
        let cards = [Some(&card), None];
        let mut session = SaveSelectSession::for_rack(SaveSelectMode::Load, &card_port_rack(cards));
        let mut flow = SaveScreenFlow::new();
        let step = |session: &mut SaveSelectSession, flow: &mut SaveScreenFlow, edge: u16| {
            if let Some(port) = flow.pending_read(session) {
                flow.install_blocks(port, card_port_blocks(cards, port));
            }
            let edge = flow.before_tick(session, edge);
            session.tick(SelectInput::from_pad_edge(edge));
        };
        // Confirm port 1, then run the "Now checking" beat out.
        step(
            &mut session,
            &mut flow,
            legaia_engine_system::input::PadButton::Cross.mask(),
        );
        for _ in 0..session.now_checking_frames()
            + 1
            + legaia_engine_menus::save_select::card_scan_frames(15)
        {
            step(&mut session, &mut flow, 0);
        }
        assert!(matches!(session.phase(), SelectPhase::SlotPreview { .. }));
        // Cell 0 holds a save, cell 1 does not: a Load confirm there is
        // refused, so the walk to cell 3 has to be uninterrupted.
        step(
            &mut session,
            &mut flow,
            legaia_engine_system::input::PadButton::Right.mask()
                | legaia_engine_system::input::PadButton::Cross.mask(),
        );
        assert!(
            matches!(session.phase(), SelectPhase::SlotPreview { .. }),
            "cell 1 is empty - retail refuses the load rather than failing it"
        );
        for _ in 0..2 {
            step(
                &mut session,
                &mut flow,
                legaia_engine_system::input::PadButton::Right.mask(),
            );
        }
        // Cross raises "Do you wish to load?" (defaulting to No); Yes runs
        // "Now Loading" / "Load successful." before the outcome lands.
        step(
            &mut session,
            &mut flow,
            legaia_engine_system::input::PadButton::Cross.mask(),
        );
        assert_eq!(flow.commit(&session), None, "the load asks first");
        while session.confirm_sliding() {
            step(&mut session, &mut flow, 0);
        }
        step(
            &mut session,
            &mut flow,
            legaia_engine_system::input::PadButton::Left.mask(),
        );
        step(
            &mut session,
            &mut flow,
            legaia_engine_system::input::PadButton::Cross.mask(),
        );
        while !session.is_done() {
            step(&mut session, &mut flow, 0);
        }
        assert_eq!(
            flow.commit(&session),
            Some(SaveCommit {
                port: 0,
                cell: 3,
                kind: SaveCommitKind::Load,
            })
        );
    }

    /// Two windows on one card file: the other one fills a cell after this
    /// one's grid listed it as free. The Save into it is refused and the
    /// other save stays; the grid then lists it, and a Save over it goes
    /// ahead as the player's own choice. A free cell still takes a save.
    #[test]
    fn a_save_into_a_cell_another_window_filled_is_refused() {
        use super::super::boot_cutscene::refresh_for_save;
        let dir = tempfile::tempdir().unwrap();
        let mut here = open_port_one_card(dir.path(), None);
        let mut there = open_port_one_card(dir.path(), None);
        let mut flow = SaveScreenFlow::new();
        flow.install_blocks(0, card_port_blocks([Some(&here), None], 0));
        legaia_engine_menu_runtime::card_write::write_save_into_cell(
            &mut there,
            2,
            &a_save_file(),
            &legaia_save::SaveResume::default(),
            None,
        )
        .unwrap();
        there.persist().unwrap();
        let save = |cell| SaveCommit {
            port: 0,
            cell,
            kind: SaveCommitKind::Save,
        };
        assert!(
            !refresh_for_save([Some(&mut here), None], &mut flow, save(2)),
            "the cell holds a save this player was not shown"
        );
        assert!(flow.read_port().is_none(), "the grid reads the card again");
        flow.install_blocks(0, card_port_blocks([Some(&here), None], 0));
        assert!(flow.blocks()[2].present, "and lists the other save");
        assert!(refresh_for_save(
            [Some(&mut here), None],
            &mut flow,
            save(2)
        ));
        // This window's own save that did not reach the file is no other
        // window's: trying it again is not refused.
        legaia_engine_menu_runtime::card_write::write_save_into_cell(
            &mut here,
            3,
            &a_save_file(),
            &legaia_save::SaveResume::default(),
            None,
        )
        .unwrap();
        assert!(!flow.blocks()[3].present);
        assert!(refresh_for_save(
            [Some(&mut here), None],
            &mut flow,
            save(3)
        ));
    }

    /// A flat rack is what the shell used to build, and it is what the drift
    /// gate now refuses: pin the difference so a revert is a red test and not
    /// just a red gate.
    #[test]
    fn the_flat_rack_is_no_longer_what_the_shell_declares() {
        let dir = seeded_dir(&[0]);
        let flat = SaveRack::Blocks(scan_save_dir(dir.path()));
        assert!(!flat.is_card_ports());
        assert_eq!(flat.slots().len(), SLOT_GRID_CELLS as usize);
        let card = port_one(&dir);
        assert_ne!(
            card_port_rack([Some(&card), None]).slots().len(),
            flat.slots().len()
        );
    }
}

#[cfg(test)]
mod slot_model_tests {
    use super::{read_slot_save, scan_save_dir, write_slot_save};
    use legaia_engine_menus::save_select::SlotContent;
    use legaia_save::{CharacterRecord, HpMpSp, Party, SaveFile, SaveResume};

    fn a_save() -> SaveFile {
        let mut r = CharacterRecord::zeroed();
        r.set_name("Vahn");
        r.set_magic_rank(7);
        r.set_hp_mp_sp(HpMpSp {
            hp_cur: 90,
            hp_max: 120,
            mp_cur: 3,
            mp_max: 9,
            sp_cur: 0,
            sp_max: 0,
        });
        SaveFile {
            party: Party { members: vec![r] },
            ..SaveFile::default()
        }
    }

    /// The panel used to print `"Vahn"` / `"Drake Kingdom"` / `"Slot N"`
    /// whatever the file held. It reads the record and the resume point now.
    #[test]
    fn the_load_screen_prints_the_record_and_the_saved_scene() {
        let dir = tempfile::tempdir().unwrap();
        let resume = SaveResume {
            scene: "town01".into(),
            location: "Rim Elm".into(),
        };
        write_slot_save(dir.path(), 2, &a_save(), &resume).unwrap();
        let slots = scan_save_dir(dir.path());
        let snap = &slots[2];
        assert_eq!(snap.content, SlotContent::LegaiaSave);
        assert_eq!(snap.leader_name, "Vahn");
        assert_eq!(snap.label, "Vahn");
        assert_eq!(snap.party_lv, 7);
        assert_eq!(snap.leader_hp, (90, 120));
        assert_eq!(snap.leader_mp, (3, 9));
        assert_eq!(snap.location, "Rim Elm");
        let (_, back) = read_slot_save(dir.path(), 2).unwrap();
        assert_eq!(back, resume);
    }

    /// A file written before the trailer existed: the location row is the
    /// scene label if any, else empty - not an invented kingdom.
    #[test]
    fn a_save_without_a_resume_point_prints_no_location() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(super::slot_file_path(dir.path(), 0), a_save().write()).unwrap();
        let slots = scan_save_dir(dir.path());
        assert!(slots[0].present);
        assert_eq!(slots[0].location, "");
        let scene_only = SaveResume {
            scene: "town01".into(),
            location: String::new(),
        };
        write_slot_save(dir.path(), 1, &a_save(), &scene_only).unwrap();
        assert_eq!(scan_save_dir(dir.path())[1].location, "town01");
    }

    /// A zeroed record has no displayed level and no XP: it prints as level
    /// 1 under the shared law, and a save with no records is not loadable.
    #[test]
    fn zeroed_record_prints_level_one_and_no_records_is_foreign() {
        let dir = tempfile::tempdir().unwrap();
        let sf = SaveFile {
            party: Party {
                members: vec![CharacterRecord::zeroed()],
            },
            ..SaveFile::default()
        };
        write_slot_save(dir.path(), 0, &sf, &SaveResume::default()).unwrap();
        write_slot_save(dir.path(), 1, &SaveFile::default(), &SaveResume::default()).unwrap();
        let slots = scan_save_dir(dir.path());
        assert_eq!(slots[0].party_lv, 1);
        assert_eq!(slots[1].content, SlotContent::Foreign);
    }
}

#[cfg(test)]
mod mounted_card_tests {
    use super::{MountedCard, card_port_blocks, card_port_rack};
    use legaia_engine_menus::save_screen::SLOT_GRID_CELLS;
    use legaia_engine_menus::save_select::SlotContent;
    use legaia_engine_session::title_continue::CARD_PORTS;
    use legaia_save::{CharacterRecord, HpMpSp, Party, SaveFile, SaveResume};

    /// A card image built in memory: the `MC` header, one block claimed for a
    /// Legaia save, and that block composed by the writer the engine's own
    /// card Save uses. Every other frame is left zero, so no other block
    /// reads as a chain start. Nothing here is disc- or card-sourced.
    fn synthetic_card_for_tests(block: u8, sf: &SaveFile, resume: &SaveResume) -> Vec<u8> {
        let mut card = vec![0u8; legaia_save::card::CARD_SIZE];
        card[..2].copy_from_slice(&legaia_save::card::CARD_MAGIC);
        let view = legaia_save::emu::detect(&card).expect("MC header makes it a raw card");
        // Filed under save number `block - 1`: the grid places a save by its
        // filename's number, so this one shows in cell `block - 1`.
        let name = legaia_save::card::legaia_save_filename(u32::from(block) - 1);
        view.claim_block(&mut card, block, &name)
            .expect("block is addressable");
        let sc = view
            .sc_block_mut(&mut card, block)
            .expect("block is addressable");
        sf.write_into_retail_sc_block(sc)
            .expect("compose the block");
        resume
            .write_into_retail_sc_block(sc)
            .expect("stamp the resume point");
        card
    }

    /// The save a synthetic card's block carries. Nothing here comes off a
    /// disc or a real card - the block is composed by the same writer the
    /// engine's own card Save uses.
    fn a_save() -> SaveFile {
        let mut r = CharacterRecord::zeroed();
        r.set_name("Noa");
        r.set_magic_rank(23);
        r.set_hp_mp_sp(HpMpSp {
            hp_cur: 210,
            hp_max: 240,
            mp_cur: 11,
            mp_max: 30,
            sp_cur: 0,
            sp_max: 0,
        });
        SaveFile {
            party: Party { members: vec![r] },
            ..SaveFile::default()
        }
    }

    fn a_resume() -> SaveResume {
        SaveResume {
            scene: "town01".into(),
            location: "Rim Elm".into(),
        }
    }

    fn mount(name: &str, block: u8) -> (tempfile::TempDir, MountedCard) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        std::fs::write(
            &path,
            synthetic_card_for_tests(block, &a_save(), &a_resume()),
        )
        .unwrap();
        let card = MountedCard::open(&path).unwrap();
        (dir, card)
    }

    /// Port 2 is the mounted card, and its pill carries the image's own name:
    /// the row has to say *which* card is in the port, the same way the
    /// browser's does.
    #[test]
    fn a_mounted_card_fills_port_two_with_its_own_name() {
        let (_dir, card) = mount("player.mcr", 3);
        let rack = card_port_rack([None, Some(&card)]);
        assert!(rack.is_card_ports());
        assert_eq!(rack.slots().len(), CARD_PORTS);
        assert!(rack.slots()[1].present, "port 2 holds the mounted card");
        assert_eq!(rack.slots()[1].label, "player.mcr");
    }

    /// Down on the pill row reaches port 2 through the flow and the session
    /// together, the way the window ticks them.
    #[test]
    fn down_on_the_pill_row_picks_the_mounted_card() {
        use legaia_engine_menus::save_screen::SaveScreenFlow;
        use legaia_engine_menus::save_select::{SaveSelectMode, SaveSelectSession, SelectInput};
        let (_dir, card) = mount("player.mcr", 3);
        let rack = card_port_rack([None, Some(&card)]);
        let mut session = SaveSelectSession::for_rack(SaveSelectMode::Load, &rack);
        let mut flow = SaveScreenFlow::new();
        for edge in [0x0040u16, 0] {
            let edge = flow.before_tick(&mut session, edge);
            session.tick(SelectInput::from_pad_edge(edge));
        }
        assert_eq!(session.current_slot(), 1);
    }

    /// The grid behind port 2 is the card's own fifteen save numbers: the
    /// block filed `-02` shows in cell 2, and only it reads as a save.
    #[test]
    fn the_card_grid_reads_the_claimed_block_and_nothing_else() {
        let (_dir, card) = mount("player.mcr", 3);
        let blocks = card_port_blocks([None, Some(&card)], 1);
        assert_eq!(blocks.len(), SLOT_GRID_CELLS as usize);
        // Filed `-02` (in block 3), so grid cell 2.
        let cell = &blocks[2];
        assert!(cell.present);
        assert_eq!(cell.content, SlotContent::LegaiaSave);
        assert_eq!(cell.leader_name, "Noa");
        assert_eq!(cell.party_lv, 23);
        assert_eq!(cell.leader_hp, (210, 240));
        assert_eq!(cell.leader_mp, (11, 30));
        assert_eq!(cell.location, "Rim Elm");
        for (i, b) in blocks.iter().enumerate() {
            if i != 2 {
                assert!(!b.present, "cell {i} claims a save the card does not hold");
                assert_eq!(b.content, SlotContent::Free);
            }
        }
    }

    /// A file that is not a container `legaia_save::emu` recognises must
    /// **fail to mount** rather than mount as a blank card: an empty port and
    /// a wrong file are different mistakes and only one of them is silent.
    #[test]
    fn an_unrecognised_container_refuses_to_mount() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("not-a-card.bin");
        std::fs::write(&path, b"this is not a memory card").unwrap();
        // Not `unwrap_err`: a mounted card owns the container bytes, so the
        // `Debug` that would print would be the whole card image.
        let Err(err) = MountedCard::open(&path) else {
            panic!("a non-container file must not mount");
        };
        assert!(
            format!("{err:#}").contains("unrecognised save container"),
            "the mount failure must name the container problem: {err:#}"
        );
        assert!(MountedCard::open(&dir.path().join("absent.mcr")).is_err());
    }

    /// With nothing mounted, port 2 is exactly what it was before the port
    /// existed - an empty port previewing fifteen free cells, never port 1's.
    /// A card dropped on the window mounts with the dropped file as its
    /// path, so port 2's saves write back into it; a file that is not a
    /// card is refused and leaves the port as it was.
    #[test]
    fn a_dropped_card_mounts_and_a_stranger_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let card = dir.path().join("dropped.mcr");
        std::fs::write(&card, legaia_save::card::formatted_card_image()).unwrap();
        let mounted = super::mount_dropped_card(&card, None).expect("a formatted card mounts");
        assert_eq!(mounted.path.as_deref(), Some(card.as_path()));
        let junk = dir.path().join("notes.txt");
        std::fs::write(&junk, b"not a memory card").unwrap();
        assert!(super::mount_dropped_card(&junk, None).is_err());
    }

    #[test]
    fn port_two_reads_empty_with_no_card_mounted() {
        let rack = card_port_rack([None, None]);
        assert!(!rack.slots()[1].present);
        let blocks = card_port_blocks([None, None], 1);
        assert_eq!(blocks.len(), SLOT_GRID_CELLS as usize);
        assert!(blocks.iter().all(|b| !b.present));
    }

    /// The container kinds `legaia_save::emu` normalises all address through
    /// the same view, so a DexDrive wrapper must read the same blocks as the
    /// raw card inside it - the wrapper offset is the thing a re-derived
    /// layout would miss.
    #[test]
    fn a_dexdrive_wrapper_reads_the_same_blocks_as_the_raw_card() {
        let raw = synthetic_card_for_tests(3, &a_save(), &a_resume());
        let mut gme = vec![0u8; legaia_save::emu::DEXDRIVE_HEADER_SIZE];
        gme[..legaia_save::emu::DEXDRIVE_MAGIC.len()]
            .copy_from_slice(legaia_save::emu::DEXDRIVE_MAGIC);
        gme.extend_from_slice(&raw);

        let dir = tempfile::tempdir().unwrap();
        let raw_path = dir.path().join("player.mcr");
        let gme_path = dir.path().join("player.gme");
        std::fs::write(&raw_path, &raw).unwrap();
        std::fs::write(&gme_path, &gme).unwrap();

        let from_raw = legaia_engine_menus::save_select::card_block_snapshots(
            &MountedCard::open(&raw_path).unwrap(),
        );
        let from_gme = legaia_engine_menus::save_select::card_block_snapshots(
            &MountedCard::open(&gme_path).unwrap(),
        );
        assert_eq!(from_raw, from_gme);
        assert!(from_gme[2].present);
    }
}

//! The copies a launcher-started game keeps of itself, in the working
//! directory (the launcher's data directory):
//!
//! - [`INTERRUPTED_SAVE`]: the running game's recent copy, there while it
//!   runs and after it stopped without being quit.
//! - [`LEFT_OFF_SAVE`]: the game as the player last quit it.
//! - `interrupted-<n>.lgsf`: games another one took the place of, at most
//!   [`KEPT_MAX`].
//!
//! A copy may be written over only by a later point of the same play, and
//! play time cannot say that: another game may have been played longer. So
//! each copy carries its [`Lineage`], and the one before it goes only when
//! [`supersedes`] holds. Everything else is set aside.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use legaia_save::{SaveFile, SaveResume};

use super::{inspect_session, own_card_path, quick_save_summary};

/// Where the running game's recent copy is kept: the system may end a phone's
/// app that left the screen, and a desktop game may crash or be killed. The
/// launcher offers to continue it. Gone once the player quits.
pub const INTERRUPTED_SAVE: &str = "interrupted.lgsf";

/// The game the player quit, as it stood: what *Resume game* continues the
/// next time. [`INTERRUPTED_SAVE`] goes first when both are there.
pub const LEFT_OFF_SAVE: &str = "left-off.lgsf";

/// How many set-aside games there can be; the next one takes the place of
/// the one kept longest ago. The launcher says so once they are that many
/// ([`kept_games_full`]).
pub const KEPT_MAX: usize = 20;

/// The set-aside games' names: this, a number, `.lgsf`.
const SET_ASIDE_PREFIX: &str = "interrupted-";

/// Locked by the desktop game that writes [`INTERRUPTED_SAVE`] for as long as
/// it runs: a second launcher leaves that game's copy alone, and a second
/// game writes its own elsewhere.
const LOCK_FILE: &str = "interrupted.lock";

// --- Lineage -----------------------------------------------------------------

/// A point in one stretch of play: the stretch (from a New Game or a load to
/// the next one), how many copies it has made, and the points it goes back
/// to, oldest first. Resuming a copy or a save starts a new stretch from that
/// point, so two games resumed from one copy are told apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lineage {
    stretch: u64,
    copies: u32,
    from: Vec<(u64, u32)>,
}

/// Ends a copy that carries a lineage; the save reader stops ahead of it.
const LINEAGE_MAGIC: &[u8; 4] = b"LGKL";
/// How many points back a lineage remembers.
const LINEAGE_LEN: usize = 32;

impl Lineage {
    /// Play that goes back to no kept copy: a New Game, a save.
    pub fn fresh() -> Self {
        use std::hash::{BuildHasher, Hasher};
        // Seeded per process and per call.
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u32(std::process::id());
        if let Ok(t) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            h.write_u128(t.as_nanos());
        }
        Self {
            stretch: h.finish(),
            copies: 0,
            from: Vec::new(),
        }
    }

    /// Play that goes on from this point.
    pub fn resumed(&self) -> Self {
        let mut from = self.from.clone();
        from.push((self.stretch, self.copies));
        from.drain(..from.len().saturating_sub(LINEAGE_LEN));
        Self {
            from,
            ..Self::fresh()
        }
    }

    /// Play that goes on from the copy `bytes`; fresh for a file without a
    /// lineage.
    pub fn resuming(bytes: &[u8]) -> Self {
        Self::read(bytes).map_or_else(Self::fresh, |l| l.resumed())
    }

    /// `copy` marked as the next point of this play.
    pub fn stamp(&mut self, copy: &[u8]) -> Vec<u8> {
        self.copies = self.copies.saturating_add(1);
        self.write(copy)
    }

    fn write(&self, copy: &[u8]) -> Vec<u8> {
        let mut out = without_lineage(copy).to_vec();
        for (stretch, copies) in self.from.iter().chain([&(self.stretch, self.copies)]) {
            out.extend_from_slice(&stretch.to_le_bytes());
            out.extend_from_slice(&copies.to_le_bytes());
        }
        out.extend_from_slice(&(self.from.len() as u32 + 1).to_le_bytes());
        out.extend_from_slice(LINEAGE_MAGIC);
        out
    }

    fn read(bytes: &[u8]) -> Option<Self> {
        let body = lineage_body(bytes)?;
        let mut from: Vec<(u64, u32)> = body
            .as_chunks::<12>()
            .0
            .iter()
            .map(|c| {
                (
                    u64::from_le_bytes(c[..8].try_into().unwrap()),
                    u32::from_le_bytes(c[8..].try_into().unwrap()),
                )
            })
            .collect();
        let (stretch, copies) = from.pop()?;
        Some(Self {
            stretch,
            copies,
            from,
        })
    }

    /// Whether this point was reached by playing on from `earlier`.
    fn goes_back_to(&self, earlier: &Self) -> bool {
        self.from
            .iter()
            .chain([&(self.stretch, self.copies)])
            .any(|&(stretch, copies)| stretch == earlier.stretch && earlier.copies <= copies)
    }
}

/// The points at the end of `bytes`, without the count and the magic.
fn lineage_body(bytes: &[u8]) -> Option<&[u8]> {
    let rest = bytes.strip_suffix(LINEAGE_MAGIC)?;
    let (rest, count) = rest.split_last_chunk::<4>()?;
    let len = usize::try_from(u32::from_le_bytes(*count)).ok()?;
    let start = rest.len().checked_sub(len.checked_mul(12)?)?;
    (len > 0).then_some(&rest[start..])
}

fn without_lineage(bytes: &[u8]) -> &[u8] {
    lineage_body(bytes).map_or(bytes, |b| &bytes[..bytes.len() - 8 - b.len()])
}

/// What tells one save a session wrote from another when it is loaded again:
/// a card block keeps no lineage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveMark {
    clock: u32,
    money: i32,
    scene: String,
}

impl SaveMark {
    pub fn of(sf: &SaveFile, scene: &str) -> Self {
        Self {
            clock: sf.ext_v2.play_time_seconds,
            money: sf.ext.money,
            scene: scene.to_string(),
        }
    }
}

// --- What may take a copy's place --------------------------------------------

/// Whether nothing is lost when `new` takes the place of `old`: it was
/// reached by playing on from it, it is a later point of the same ironman run
/// (which has one save by its rule), or what `old` holds is on the card.
fn supersedes(new: &[u8], old: &[u8], card: &[(SaveFile, SaveResume)]) -> bool {
    let lineage = Lineage::read(new).zip(Lineage::read(old));
    if lineage.is_some_and(|(new, old)| new.goes_back_to(&old)) {
        return true;
    }
    let Ok((old, at)) = SaveFile::parse_with_resume(old) else {
        // Nothing can continue it.
        return true;
    };
    if let Ok((new, _)) = SaveFile::parse_with_resume(new) {
        use legaia_engine_menu_runtime::card_write::ironman_run_id;
        let run = ironman_run_id(&old);
        if run != 0
            && run == ironman_run_id(&new)
            && old.ext_v2.play_time_seconds <= new.ext_v2.play_time_seconds
        {
            return true;
        }
    }
    card.iter()
        .any(|(saved, saved_at)| nothing_unsaved(&old, &at, saved, saved_at))
}

/// Whether `saved` holds all `copy` does but the clock and the step the party
/// stands on.
fn nothing_unsaved(
    copy: &SaveFile,
    at: &SaveResume,
    saved: &SaveFile,
    saved_at: &SaveResume,
) -> bool {
    // A block holds the whole window, a session what it has touched of it.
    let flags = |sf: &SaveFile| {
        let mut bits = sf.ext.story_flag_bits.clone();
        bits.truncate(bits.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1));
        bits
    };
    at.scene == saved_at.scene
        && copy.party == saved.party
        && copy.ext.money == saved.ext.money
        && copy.ext.inventory == saved.ext.inventory
        && flags(copy) == flags(saved)
        && copy.ext.minigames == saved.ext.minigames
        && copy.ext_v2.expansion == saved.ext_v2.expansion
        && copy.ext_v2.run_rules == saved.ext_v2.run_rules
}

/// The saves on the game's own card.
fn card_saves(dir: &Path) -> Vec<(SaveFile, SaveResume)> {
    let Ok(card) = legaia_save::emu::MountedCard::open(&dir.join(own_card_path())) else {
        return Vec::new();
    };
    (0..15).filter_map(|cell| card.save_at(cell)).collect()
}

/// Make room at `dir`/`file` for `new`: what is there goes when `new`
/// [`supersedes`] it, and is set aside otherwise. `from` is the file `new` is
/// read from, which stays.
fn make_room(dir: &Path, file: &Path, new: &[u8], from: Option<&Path>) -> io::Result<()> {
    match std::fs::read(file) {
        Ok(old) if supersedes(new, &old, &card_saves(dir)) => Ok(()),
        Ok(_) => set_aside_file(dir, file, from),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

// --- The running game's copy -------------------------------------------------

/// The copy held in memory, for the panic hook.
static CRASH_COPY: Mutex<Option<Vec<u8>>> = Mutex::new(None);

/// Where this process writes its copy, and the lock on [`LOCK_FILE`] while
/// that is [`INTERRUPTED_SAVE`].
static CRASH_FILE: OnceLock<(PathBuf, Option<std::fs::File>)> = OnceLock::new();

fn crash_file() -> &'static Path {
    let (path, _) = CRASH_FILE.get_or_init(|| match lock_running(Path::new("")) {
        Ok(lock) => (INTERRUPTED_SAVE.into(), lock),
        // Another game runs from this folder.
        Err(()) => (free_name(Path::new("")), None),
    });
    path
}

/// Take the running game's lock. `Err` when another process holds it; no
/// lock on a file system that has none.
fn lock_running(dir: &Path) -> Result<Option<std::fs::File>, ()> {
    let Ok(file) = std::fs::File::create(dir.join(LOCK_FILE)) else {
        return Ok(None);
    };
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Err(()),
        Err(std::fs::TryLockError::Error(_)) => Ok(None),
    }
}

/// Whether [`INTERRUPTED_SAVE`] belongs to a game that runs now.
fn game_runs(dir: &Path) -> bool {
    dir.join(LOCK_FILE).exists() && lock_running(dir).is_err()
}

/// Hold `copy` as the game to keep (`None`: there is no game to keep, as at
/// the title screen) and, when it differs from the copy held, write it to
/// [`INTERRUPTED_SAVE`] whole or not at all. A crash that ends the process
/// outright (a driver fault, a kill) leaves that file; a panic on any thread
/// writes the held copy once more first ([`write_crash_copy`]).
pub fn publish_crash_copy(copy: Option<Vec<u8>>) {
    let Ok(mut held) = CRASH_COPY.lock() else {
        return;
    };
    if *held == copy {
        return;
    }
    if let Some(bytes) = copy.as_deref()
        && let Err(e) = write_whole(crash_file(), bytes)
    {
        log::warn!("could not keep the running game: {e}");
    }
    *held = copy;
}

/// The player left the game by choice: this process's copy goes, in memory
/// and on disk. Another game's stays.
pub fn forget_crash_copy() {
    if let Ok(mut held) = CRASH_COPY.lock() {
        *held = None;
    }
    if let Some((path, _)) = CRASH_FILE.get() {
        let _ = std::fs::remove_file(path);
    }
}

/// From the panic hook: write the held copy again, in case the file was
/// removed under it. Never blocks: a copy being replaced on the panicking
/// thread is skipped.
pub fn write_crash_copy() {
    let Ok(held) = CRASH_COPY.try_lock() else {
        return;
    };
    let Some((path, bytes)) = CRASH_FILE.get().map(|(p, _)| p).zip(held.as_deref()) else {
        return;
    };
    match write_whole(path, bytes) {
        Ok(()) => eprintln!("kept the running game in {}", path.display()),
        Err(e) => eprintln!("could not keep the running game: {e}"),
    }
}

/// Write `bytes` through a temporary file and a rename, so a crash mid-write
/// leaves the previous copy.
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("lgsf.tmp");
    std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path))
}

/// The game that stopped without being quit, while it can be continued.
pub fn stopped_game() -> Option<PathBuf> {
    let file = Path::new(INTERRUPTED_SAVE);
    (!game_runs(Path::new("")) && inspect_session(file).is_ok()).then(|| absolute(file))
}

// --- Quitting and starting ---------------------------------------------------

/// The player quits a game: `copy` ([`Lineage::stamp`]ed) becomes
/// [`LEFT_OFF_SAVE`]. The copy there before is set aside unless this one
/// [`supersedes`] it.
pub fn keep_left_off(copy: &[u8]) -> io::Result<()> {
    keep_left_off_in(Path::new(""), copy)
}

fn keep_left_off_in(dir: &Path, copy: &[u8]) -> io::Result<()> {
    let file = dir.join(LEFT_OFF_SAVE);
    make_room(dir, &file, copy, None)?;
    legaia_app_theme::settings_file::write_atomic(&file, copy)
}

/// [`LEFT_OFF_SAVE`] in the working directory, while it can be continued.
pub fn left_off_game() -> Option<PathBuf> {
    let file = Path::new(LEFT_OFF_SAVE);
    inspect_session(file).ok()?;
    Some(absolute(file))
}

/// Before a game starts on `resume` (`None`: at the title). The game that
/// stopped, unless it is the one to resume, is set aside: the new game's own
/// copy goes to [`INTERRUPTED_SAVE`]. On a desktop a kept game that is
/// resumed becomes [`LEFT_OFF_SAVE`] first, so it is still there if the new
/// session keeps nothing (quit while it loads, a crash on the way in, *No
/// enhancements*). Returns the file to resume.
pub fn set_aside_interrupted(resume: Option<&Path>) -> io::Result<Option<PathBuf>> {
    start_in(Path::new(""), resume, crate::platform::get().is_none())
}

fn start_in(dir: &Path, resume: Option<&Path>, desktop: bool) -> io::Result<Option<PathBuf>> {
    let stopped = dir.join(INTERRUPTED_SAVE);
    let name = resume.and_then(Path::file_name).and_then(|n| n.to_str());
    let resumes_stopped = name == Some(INTERRUPTED_SAVE);
    if !resumes_stopped && !game_runs(dir) {
        // One that cannot be continued is not worth a row.
        if inspect_session(&stopped).is_ok() {
            match resume.map(std::fs::read) {
                Some(Ok(new)) => make_room(dir, &stopped, &new, resume)?,
                _ => set_aside_file(dir, &stopped, resume)?,
            }
        }
        let _ = std::fs::remove_file(&stopped);
    }
    let Some(file) = resume else {
        return Ok(None);
    };
    let kept = resumes_stopped || name.is_some_and(is_set_aside);
    let left_off = name == Some(LEFT_OFF_SAVE);
    if !desktop {
        if name.is_some_and(is_set_aside) {
            std::fs::rename(file, &stopped)?;
            return Ok(Some(absolute(&stopped)));
        }
        return Ok(Some(file.to_path_buf()));
    }
    if !kept && !left_off {
        return Ok(Some(file.to_path_buf()));
    }
    let mut bytes = std::fs::read(file)?;
    // A copy without a lineage gets one, for the next copy to go back to.
    if Lineage::read(&bytes).is_none() {
        bytes = Lineage::fresh().stamp(&bytes);
        let age = std::fs::metadata(file).and_then(|m| m.modified());
        write_whole(file, &bytes)?;
        if let Ok(age) = age {
            let _ = std::fs::File::options()
                .write(true)
                .open(file)
                .and_then(|f| f.set_modified(age));
        }
    }
    let to = dir.join(LEFT_OFF_SAVE);
    if kept {
        make_room(dir, &to, &bytes, resume)?;
        std::fs::rename(file, &to)?;
    }
    Ok(Some(absolute(&to)))
}

fn absolute(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

// --- The set-aside games -----------------------------------------------------

/// Move the kept game `file` to the set-aside ones the Recent page lists.
pub fn set_aside_kept(file: &Path) -> io::Result<()> {
    set_aside_file(file.parent().unwrap_or(Path::new("")), file, None)
}

fn free_name(dir: &Path) -> PathBuf {
    (1u32..)
        .map(|n| dir.join(format!("{SET_ASIDE_PREFIX}{n}.lgsf")))
        .find(|p| !p.exists())
        .expect("a free number")
}

/// Give `file` a set-aside name, deleting the oldest such file past
/// [`KEPT_MAX`] but never this one or `in_use`.
fn set_aside_file(dir: &Path, file: &Path, in_use: Option<&Path>) -> io::Result<()> {
    let free = free_name(dir);
    std::fs::rename(file, &free)?;
    log::info!("set {} aside as {}", file.display(), free.display());
    let in_use = in_use.and_then(Path::file_name);
    let files = set_aside_files(dir);
    let extra = files.len().saturating_sub(KEPT_MAX);
    let spare = |p: &&PathBuf| **p != free && p.file_name() != in_use;
    for oldest in files.iter().rev().filter(spare).take(extra) {
        log::warn!(
            "more than {KEPT_MAX} kept games: deleting the oldest, {}",
            oldest.display()
        );
        let _ = std::fs::remove_file(oldest);
    }
    Ok(())
}

fn is_set_aside(name: &str) -> bool {
    name.strip_prefix(SET_ASIDE_PREFIX)
        .and_then(|n| n.strip_suffix(".lgsf"))
        .is_some_and(|n| n.parse::<u32>().is_ok())
}

/// The set-aside files, the last one kept first.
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

/// Whether the next game set aside takes the place of the oldest.
pub fn kept_games_full() -> bool {
    set_aside_files(Path::new("")).len() >= KEPT_MAX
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
        SaveFile::parse_with_resume(bytes).is_ok_and(|(sf, _)| {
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

#[cfg(test)]
mod tests;

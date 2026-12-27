//! Patches and language packs a player hands the launcher: what the file is,
//! which of the player's discs it goes onto, and the patched copy.
//!
//! Three kinds are applied ([`PatchKind`]): a PPF, an `.xdelta` (VCDIFF), the
//! two forms fan translations of a CD game are published in, and one of this
//! project's language packs (`.yaml`, `legaia_translate`). A patch file names
//! the disc it was made for by its checksums, so it is held against each of
//! the player's discs in turn ([`bases`]) and goes onto the one it fits: a
//! translation of the Spanish release finds the Spanish disc even while the
//! USA one is chosen. The player's own image is only ever read.

use super::*;
use legaia_disc_patch::{ppf, vcdiff};
use legaia_translate::LanguagePack;
use legaia_translate::language::{self, Language};
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, Ordering};

/// The largest file taken as a patch: a randomizer seed with every option on
/// is tens of megabytes.
const PATCH_MAX: u64 = 256 << 20;

/// File extensions of [`PatchKind`], as the pickers list them.
pub const PATCH_EXTENSIONS: &[&str] = &["ppf", "xdelta", "xdelta3", "vcdiff", "yaml", "yml"];

/// A kind of patch the launcher applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchKind {
    Ppf,
    Xdelta,
    /// A language pack of this project.
    Language,
}

impl PatchKind {
    /// What the file is, in a sentence.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ppf | Self::Xdelta => "disc patch",
            Self::Language => "language pack",
        }
    }

    /// What `path` is, by its first bytes, else by its extension: a file
    /// named like a patch that is none is still taken here, so that the
    /// refusal says what is wrong with it.
    pub fn of(path: &Path) -> Option<Self> {
        let mut head = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(4096).read_to_end(&mut head))
            .ok()?;
        if head.starts_with(b"PPF") {
            return Some(Self::Ppf);
        }
        if vcdiff::is_vcdiff(&head) {
            return Some(Self::Xdelta);
        }
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "ppf" => Some(Self::Ppf),
            "xdelta" | "xdelta3" | "vcdiff" => Some(Self::Xdelta),
            "yaml" | "yml" => Some(Self::Language),
            _ => None,
        }
    }
}

/// Whether `path` is a disc patch or a language pack the launcher applies.
pub fn is_disc_patch_file(path: &Path) -> bool {
    PatchKind::of(path).is_some()
}

/// Why a patch was not applied, and what to do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchProblem {
    pub why: String,
    pub fix: Option<String>,
}

impl PatchProblem {
    fn new(why: impl Into<String>, fix: &str) -> Self {
        Self {
            why: why.into(),
            fix: Some(fix.to_string()),
        }
    }

    fn plain(why: impl Into<String>) -> Self {
        Self {
            why: why.into(),
            fix: None,
        }
    }
}

const GET_AGAIN: &str = "Download or make the patch again.";
/// After a patch that fits none of the player's discs.
const OTHER_DISC_FIX: &str = "Choose that disc first, then the patch again.";

/// A patch file, read.
#[derive(Debug, Clone)]
pub struct Patch {
    /// The file's name.
    pub name: String,
    pub kind: PatchKind,
    bytes: Vec<u8>,
}

/// The patched copy and what it was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patched {
    pub info: DiscInfo,
    pub base: DiscInfo,
    /// For a language pack: how much of it did not fit.
    pub note: Option<String>,
}

impl Patch {
    pub fn read(path: &Path) -> std::result::Result<Self, PatchProblem> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let unread = |e: std::io::Error| PatchProblem::plain(format!("it could not be read ({e})"));
        let size = std::fs::metadata(path).map_err(unread)?.len();
        if size > PATCH_MAX {
            return Err(PatchProblem::plain(format!(
                "it is {}, far larger than any patch for this game",
                size_label(size)
            )));
        }
        let Some(kind) = PatchKind::of(path) else {
            return Err(PatchProblem::plain("it is not a patch the launcher knows"));
        };
        let bytes = std::fs::read(path).map_err(unread)?;
        Ok(Self { name, kind, bytes })
    }

    /// Apply the patch onto a copy of the disc among `bases` it was made for,
    /// written to `out_dir` with a `.cue` beside it, and check the result the
    /// way any chosen disc is checked. An earlier copy made from a patch of
    /// the same name is replaced. `progress` hears percentages.
    pub fn apply(
        &self,
        bases: &[DiscInfo],
        out_dir: &Path,
        progress: impl Fn(u8),
        stop: &AtomicBool,
    ) -> std::result::Result<Patched, PatchProblem> {
        std::fs::create_dir_all(out_dir).map_err(|e| {
            PatchProblem::plain(format!("{} could not be made ({e})", out_dir.display()))
        })?;
        let part = PartFile::new(out_dir);
        let (base, stem, note) = match self.kind {
            PatchKind::Ppf => (self.apply_ppf(bases, &part.0, progress, stop)?, None, None),
            PatchKind::Xdelta => (
                self.apply_xdelta(bases, &part.0, progress, stop)?,
                None,
                None,
            ),
            PatchKind::Language => {
                let (base, stem, note) = self.apply_language(bases, &part.0, progress, stop)?;
                (base, Some(stem), note)
            }
        };
        let stem = stem.unwrap_or_else(|| copy_name(&self.name));
        // The copy was whole when the player stopped it: still not wanted.
        let wanted = || match stop.load(Ordering::Relaxed) {
            true => Err(PatchProblem::plain("stopped")),
            false => Ok(()),
        };
        wanted()?;
        let written =
            |e: std::io::Error| PatchProblem::plain(format!("the copy could not be written ({e})"));
        // Checked before it replaces a copy that plays.
        validate_disc(&part.0).map_err(|p| {
            PatchProblem::new(
                format!(
                    "the patched copy does not start as Legend of Legaia: {}",
                    p.why()
                ),
                "The patch is likely for another disc, or changes what the port relies on.",
            )
        })?;
        wanted()?;
        let bin = out_dir.join(format!("{stem}.bin"));
        let cue = out_dir.join(format!("{stem}.cue"));
        std::fs::rename(&part.0, &bin).map_err(written)?;
        std::fs::write(
            &cue,
            format!("FILE \"{stem}.bin\" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\n"),
        )
        .map_err(written)?;
        let info = validate_disc(&cue).map_err(|p| PatchProblem::plain(p.why()))?;
        Ok(Patched {
            info,
            base: base.clone(),
            note,
        })
    }

    fn apply_ppf<'d>(
        &self,
        bases: &'d [DiscInfo],
        part: &Path,
        progress: impl Fn(u8),
        stop: &AtomicBool,
    ) -> std::result::Result<&'d DiscInfo, PatchProblem> {
        let patch = ppf::parse_ppf(&self.bytes)
            .map_err(|e| PatchProblem::new(format!("{e:#}"), GET_AGAIN))?;
        let mut unknown = None;
        let mut fits = None;
        for base in bases {
            let fit = std::fs::File::open(&base.bin)
                .and_then(|mut f| {
                    let len = f.metadata()?.len();
                    patch.fits(len, |at, buf| {
                        f.seek(SeekFrom::Start(at))?;
                        f.read_exact(buf)
                    })
                })
                .map_err(|e| disc_unread(base, &e))?;
            match fit {
                ppf::Fit::Yes => {
                    fits = Some(base);
                    break;
                }
                // Nothing in it names its disc: the first the player has.
                ppf::Fit::Unknown => unknown = unknown.or(Some(base)),
                ppf::Fit::No => {}
            }
        }
        let base = fits.or(unknown).ok_or_else(|| {
            PatchProblem::new(
                format!("it was made for a different disc, not {}", named(bases)),
                OTHER_DISC_FIX,
            )
        })?;
        copy_disc(&base.bin, part, progress, stop)?;
        ppf::apply_ppf_to_file(part, &self.bytes)
            .map_err(|e| PatchProblem::plain(format!("{e:#}")))?;
        Ok(base)
    }

    fn apply_xdelta<'d>(
        &self,
        bases: &'d [DiscInfo],
        part: &Path,
        progress: impl Fn(u8),
        stop: &AtomicBool,
    ) -> std::result::Result<&'d DiscInfo, PatchProblem> {
        use vcdiff::VcdiffError;
        let unusable = |e: VcdiffError| match e {
            VcdiffError::Unsupported(_) => PatchProblem::new(
                format!("{e}"),
                "Apply it with the xdelta program, then choose the patched .bin here.",
            ),
            e => PatchProblem::new(format!("{e}"), GET_AGAIN),
        };
        let made_from = vcdiff::Decoder::new(&self.bytes)
            .map_err(unusable)?
            .source_name()
            .map(str::to_string);
        for base in bases {
            let mut disc = std::fs::File::open(&base.bin).map_err(|e| disc_unread(base, &e))?;
            let out = std::fs::File::create(part).map_err(|e| not_copied(&e))?;
            let mut out = std::io::BufWriter::new(Stoppable { to: out, stop });
            // A wrong disc fails its first checksum, in the first windows.
            match vcdiff::apply_to(&self.bytes, &mut disc, &mut out, |at, of| {
                progress((at * 100 / of.max(1)) as u8);
            }) {
                Ok(_) => {
                    out.flush().map_err(|e| not_copied(&e))?;
                    return Ok(base);
                }
                Err(VcdiffError::WrongSource) => {}
                Err(VcdiffError::Io(e)) => return Err(not_copied(&e)),
                Err(e) => return Err(unusable(e)),
            }
        }
        Err(PatchProblem::new(
            match made_from {
                Some(name) => format!("it was made for \"{name}\", not for {}", named(bases)),
                None => format!("it was made for a different disc, not {}", named(bases)),
            },
            OTHER_DISC_FIX,
        ))
    }

    fn apply_language<'d>(
        &self,
        bases: &'d [DiscInfo],
        part: &Path,
        progress: impl Fn(u8),
        stop: &AtomicBool,
    ) -> std::result::Result<(&'d DiscInfo, String, Option<String>), PatchProblem> {
        let pack = std::str::from_utf8(&self.bytes)
            .ok()
            .and_then(|t| LanguagePack::from_yaml(t).ok())
            .ok_or_else(|| {
                PatchProblem::new(
                    "it is not a Legend of Legaia language pack",
                    "A pack is a .yaml file from the project's site.",
                )
            })?;
        if pack.sections.filled() == 0 {
            return Err(PatchProblem::plain("nothing in it is translated yet"));
        }
        let base = bases
            .iter()
            .find(|b| b.executable == USA_EXECUTABLE)
            .ok_or_else(|| {
                PatchProblem::new(
                    format!("language packs are for the USA disc, not {}", named(bases)),
                    "Choose a USA disc first.",
                )
            })?;
        progress(5);
        let image = std::fs::read(&base.bin).map_err(|e| disc_unread(base, &e))?;
        progress(30);
        let failed = |e: anyhow::Error| PatchProblem::plain(format!("{e:#}"));
        let mut disc = legaia_disc_patch::disc::DiscPatcher::open(image).map_err(failed)?;
        let report = legaia_translate::import_pack(&mut disc, &pack).map_err(failed)?;
        progress(60);
        std::fs::File::create(part)
            .and_then(|to| {
                let mut to = Stoppable { to, stop };
                // In pieces, so a stop does not wait for the whole disc.
                disc.image()
                    .chunks(4 << 20)
                    .try_for_each(|c| to.write_all(c))
            })
            .map_err(|e| not_copied(&e))?;
        let note = match report.issues.len() {
            0 => None,
            n => Some(format!("{n} lines stay English.")),
        };
        let code = copy_name(&pack.language);
        Ok((base, format!("Legend of Legaia ({code})"), note))
    }
}

/// A file that takes no more once the player has stopped the run: each kind
/// of patch writes the copy its own way, and all of them end here.
struct Stoppable<'a, W> {
    to: W,
    stop: &'a AtomicBool,
}

impl<W: Write> Write for Stoppable<'_, W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(std::io::Error::other("stopped"));
        }
        self.to.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.to.flush()
    }
}

/// The unfinished copy, removed unless it was renamed into place.
struct PartFile(PathBuf);

impl PartFile {
    fn new(dir: &Path) -> Self {
        Self(dir.join("patching.bin.part"))
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn disc_unread(disc: &DiscInfo, e: &std::io::Error) -> PatchProblem {
    PatchProblem::plain(format!("{} could not be read ({e})", file_name(&disc.bin)))
}

fn not_copied(e: &std::io::Error) -> PatchProblem {
    let mut p = PatchProblem::plain(format!("the copy could not be written ({e})"));
    if e.kind() == std::io::ErrorKind::StorageFull {
        p.fix = Some("It needs about 500 MB free. Mods lists copies you can remove.".into());
    }
    p
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The discs a patch was held against, for a refusal.
fn named(bases: &[DiscInfo]) -> String {
    let release = |b: &DiscInfo| format!("your {} disc", b.version().name());
    let mut names: Vec<String> = bases.iter().map(release).collect();
    names.dedup();
    match names.as_slice() {
        [] => "yours".into(),
        [one] => one.clone(),
        _ => "any of your discs".into(),
    }
}

fn copy_disc(
    from: &Path,
    to: &Path,
    progress: impl Fn(u8),
    stop: &AtomicBool,
) -> std::result::Result<(), PatchProblem> {
    let copy = || -> std::io::Result<()> {
        let mut from = std::fs::File::open(from)?;
        let len = from.metadata()?.len().max(1);
        let mut to = Stoppable {
            to: std::fs::File::create(to)?,
            stop,
        };
        let mut buf = vec![0u8; 4 << 20];
        let mut done = 0u64;
        loop {
            let n = from.read(&mut buf)?;
            if n == 0 {
                return Ok(());
            }
            to.write_all(&buf[..n])?;
            done += n as u64;
            progress((done * 100 / len).min(100) as u8);
        }
    };
    copy().map_err(|e| not_copied(&e))
}

/// The copy's file name for a patch called `name`: its stem, with nothing a
/// file system refuses.
fn copy_name(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "patched".into());
    stem.chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// The player's discs a patch may go onto, in the order to try them: `chosen`
/// (the disc in use, or the one a first run found), the remembered ones, then
/// the dumps in the chosen disc's folder. Never a patched copy, so a second
/// patch goes onto the original and not onto the first one's copy.
pub fn bases(
    chosen: Option<&DiscInfo>,
    settings: &LauncherSettings,
    patched_dir: Option<&Path>,
    validate: impl Fn(&Path) -> std::result::Result<DiscInfo, DiscProblem>,
) -> Vec<DiscInfo> {
    let patched = |p: &Path| patched_dir.is_some_and(|d| p.starts_with(d));
    let mut out: Vec<DiscInfo> = chosen
        .filter(|d| !patched(&d.path))
        .cloned()
        .into_iter()
        .collect();
    let remembered: Vec<PathBuf> = settings
        .disc
        .iter()
        .cloned()
        .chain(settings.other_recent_discs().map(Path::to_path_buf))
        .collect();
    let beside: Vec<PathBuf> = out
        .iter()
        .map(|d| d.path.as_path())
        .chain(remembered.iter().map(PathBuf::as_path))
        .filter(|p| !patched(p))
        .filter_map(|p| p.parent().map(Path::to_path_buf))
        .take(1)
        .collect();
    let beside = legaia_app_theme::folder_list::find_dumps(&beside, FIND_DISC_CANDIDATE_LIMIT);
    for p in remembered.into_iter().chain(beside) {
        if patched(&p) || out.iter().any(|d| d.path == p) {
            continue;
        }
        if let Ok(d) = validate(&p)
            && !out.iter().any(|o| o.bin == d.bin)
        {
            out.push(d);
        }
    }
    out
}

/// The player's own disc, unpatched: the first of [`bases`] without the
/// folder search, which a page that only names it does not need.
pub fn own_disc(
    settings: &LauncherSettings,
    patched_dir: Option<&Path>,
    validate: impl Fn(&Path) -> std::result::Result<DiscInfo, DiscProblem>,
) -> Option<DiscInfo> {
    settings
        .disc
        .iter()
        .map(PathBuf::as_path)
        .chain(settings.other_recent_discs())
        .filter(|p| !patched_dir.is_some_and(|d| p.starts_with(d)))
        .find_map(|p| validate(p).ok())
}

/// Whose text a disc carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiscText {
    /// The release's own program, or one the launcher cannot tell from it.
    #[default]
    Release,
    /// A USA disc whose game program was changed, in English.
    Patched,
    /// Text in a language the release is not in.
    Translated(&'static Language),
}

/// SHA-256 of the USA release's `SCUS_942.54`.
const USA_PROGRAM: [u8; 32] = [
    0x29, 0x22, 0x56, 0xe2, 0xe6, 0x6d, 0xb4, 0x27, 0x27, 0xf6, 0x13, 0x40, 0x67, 0x85, 0xe4, 0x44,
    0x25, 0x4d, 0x3f, 0x69, 0x95, 0x69, 0xe6, 0x11, 0xf6, 0x5f, 0xcf, 0x1c, 0x6d, 0x2f, 0x34, 0x82,
];

/// What `program` (the game program at the USA addresses, as
/// [`validate_disc`] reads it) of the release booting `executable` says.
/// The language is read off the item names and descriptions.
pub(super) fn disc_text(program: &[u8], executable: &str) -> DiscText {
    use sha2::Digest;
    let usa = executable.eq_ignore_ascii_case(USA_EXECUTABLE);
    if usa && sha2::Sha256::digest(program)[..] == USA_PROGRAM {
        return DiscText::Release;
    }
    let own = if usa {
        "en"
    } else {
        legaia_translate::lift::source_build_for_exe(executable).map_or("en", |b| b.lang)
    };
    let found = legaia_game_tables::item_names::ItemNameTable::from_scus(program).and_then(|t| {
        let texts = (0..=255u8).flat_map(|id| [t.name(id), t.desc(id)]);
        language::guess(texts.flatten())
    });
    match found {
        Some(l) if l.code != own => DiscText::Translated(l),
        _ if usa => DiscText::Patched,
        _ => DiscText::Release,
    }
}

/// A language pack on offer: one that came with the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageOffer {
    pub path: PathBuf,
    pub language: &'static Language,
    /// Who made it, as the pack credits them.
    pub by: Vec<String>,
}

impl LanguageOffer {
    /// The patched copy this pack makes, by its place in `patched_dir`.
    pub fn copy_in(&self, patched_dir: &Path) -> PathBuf {
        patched_dir.join(format!("Legend of Legaia ({}).cue", self.language.code))
    }
}

/// The language packs in `dir`, by their languages' names. Only the head of
/// each file is read.
pub fn language_offers(dir: &Path) -> Vec<LanguageOffer> {
    let mut out: Vec<LanguageOffer> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
        .filter_map(|path| {
            let mut head = Vec::new();
            std::fs::File::open(&path)
                .and_then(|f| f.take(16 << 10).read_to_end(&mut head))
                .ok()?;
            let head = String::from_utf8_lossy(&head).into_owned();
            let head = head.split("\nsections:").next()?;
            let unquoted = |s: &str| s.trim().trim_matches(['\'', '"']).replace("''", "'");
            let code = unquoted(head.lines().find_map(|l| l.strip_prefix("language:"))?);
            Some(LanguageOffer {
                language: language::by_code(&code)?,
                by: head
                    .lines()
                    .skip_while(|l| !l.starts_with("contributors:"))
                    .skip(1)
                    .map_while(|l| l.strip_prefix("- "))
                    .map(unquoted)
                    .collect(),
                path,
            })
        })
        .collect();
    out.sort_by_key(|o| o.language.english);
    out
}

/// The folder of language packs that came with the game.
pub fn bundled_languages() -> Option<PathBuf> {
    legaia_app_theme::release_layout::find_bundled_languages(&std::env::current_exe().ok()?)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A pack of one line, the first item name of the USA disc.
    pub const PACK: &str = "format: 'legaia-text-pack-v1'\nlanguage: 'pt-BR'\ncontributors:\n\
        - 'someone (text)'\n- 'one''s friend'\nsections:\n  items:\n  - key: 'scus:str:0x80011230'\n    \
        translation: 'Cartao'\n    budget: 15\n";

    fn retail() -> Option<DiscInfo> {
        let Some(bin) = std::env::var_os("LEGAIA_DISC_BIN").filter(|v| !v.is_empty()) else {
            eprintln!("[skip] LEGAIA_DISC_BIN not set");
            return None;
        };
        Some(validate_disc(Path::new(&bin)).expect("the disc validates"))
    }

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> Patch {
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        Patch::read(&p).unwrap()
    }

    #[test]
    fn a_patch_is_known_by_its_bytes_then_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let kind = |name: &str, bytes: &[u8]| {
            let p = dir.path().join(name);
            std::fs::write(&p, bytes).unwrap();
            PatchKind::of(&p)
        };
        assert_eq!(kind("a.bin", b"PPF30"), Some(PatchKind::Ppf));
        assert_eq!(kind("b", &[0xD6, 0xC3, 0xC4, 0]), Some(PatchKind::Xdelta));
        assert_eq!(kind("c.XDELTA", b"junk"), Some(PatchKind::Xdelta));
        assert_eq!(kind("d.yaml", b"format:"), Some(PatchKind::Language));
        assert_eq!(kind("e.bin", b"\0\xFF\xFF"), None);
        assert_eq!(PatchKind::of(&dir.path().join("none.ppf")), None);
    }

    #[test]
    fn a_broken_patch_says_what_is_wrong() {
        let dir = tempfile::tempdir().unwrap();
        for (name, why) in [
            ("a.ppf", "not a PPF"),
            ("b.xdelta", "not an xdelta"),
            ("c.yaml", "not a Legend of Legaia language pack"),
        ] {
            let e = write(dir.path(), name, b"<html>404")
                .apply(&[], dir.path(), |_| {}, &AtomicBool::new(false))
                .unwrap_err();
            assert!(e.why.contains(why), "{name}: {e:?}");
            assert!(e.fix.is_some(), "{name}");
        }
        let empty = PACK.replace("Cartao", "");
        let e = write(dir.path(), "d.yaml", empty.as_bytes())
            .apply(&[], dir.path(), |_| {}, &AtomicBool::new(false))
            .unwrap_err();
        assert!(e.why.contains("nothing in it"), "{e:?}");
    }

    #[test]
    fn packs_on_offer_name_their_language_and_makers() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("x.yaml"), PACK).unwrap();
        std::fs::write(dir.path().join("y.yaml"), "language: 'xx'\n").unwrap();
        std::fs::write(dir.path().join("z.txt"), PACK).unwrap();
        let offers = language_offers(dir.path());
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].language.english, "Brazilian Portuguese");
        assert_eq!(offers[0].by, ["someone (text)", "one's friend"]);
        // The packs the site carries are all on offer.
        let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/lang");
        let n = std::fs::read_dir(&site).unwrap().count();
        assert_eq!(language_offers(&site).len(), n);
    }

    /// Whether the original stays as it was, by its time of change.
    fn stamp(d: &DiscInfo) -> std::time::SystemTime {
        std::fs::metadata(&d.bin).unwrap().modified().unwrap()
    }

    /// A PPF lands as a checked patched copy, the original untouched; a patch
    /// past the disc's end is refused. Disc-gated, as the two below.
    #[test]
    fn a_ppf_applies_to_a_copy() {
        let Some(base) = retail() else { return };
        use ppf::{PatchRun, write_ppf3};
        assert_eq!(base.text, DiscText::Release);
        let before = stamp(&base);
        let dir = tempfile::tempdir().unwrap();
        // One byte in sector 0's user data: harmless to the file system.
        let run = |offset| {
            write_ppf3(
                "t",
                &[PatchRun {
                    offset,
                    bytes: vec![0x5A],
                }],
            )
        };
        let out = dir.path().join("patched");
        let bases = [base.clone()];
        let made = write(dir.path(), "seed 7.ppf", &run(124))
            .apply(&bases, &out, |_| {}, &AtomicBool::new(false))
            .expect("applied");
        assert_eq!(made.info.path, out.join("seed 7.cue"));
        assert_eq!(made.base, base);
        let mut b = [0u8; 1];
        let mut f = std::fs::File::open(&made.info.bin).unwrap();
        f.seek(SeekFrom::Start(124)).unwrap();
        f.read_exact(&mut b).unwrap();
        assert_eq!(b[0], 0x5A);
        assert_eq!(stamp(&base), before);
        let len = std::fs::metadata(&base.bin).unwrap().len();
        let e = write(dir.path(), "past.ppf", &run(len))
            .apply(&bases, &out, |_| {}, &AtomicBool::new(false))
            .unwrap_err();
        assert!(e.why.contains("different disc"), "{e:?}");
        assert_eq!(patched_copies(&out).len(), 1);
    }

    /// The published Brazilian Portuguese pack makes a disc that validates
    /// and is told as one in that language; its PPF finds the USA disc.
    #[test]
    fn a_language_pack_makes_a_translated_copy() {
        let Some(base) = retail() else { return };
        let before = stamp(&base);
        let dir = tempfile::tempdir().unwrap();
        let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/lang");
        let offer = language_offers(&site)
            .into_iter()
            .find(|o| o.language.code == "pt-BR")
            .unwrap();
        let made = Patch::read(&offer.path)
            .unwrap()
            .apply(
                std::slice::from_ref(&base),
                dir.path(),
                |_| {},
                &AtomicBool::new(false),
            )
            .expect("applied");
        assert_eq!(made.info.path, offer.copy_in(dir.path()));
        assert_eq!(made.info.text, DiscText::Translated(offer.language));
        assert_eq!(stamp(&base), before);
        // The same change as a PPF: told apart by the sectors' own codes.
        let (own, new) = (
            std::fs::read(&base.bin).unwrap(),
            std::fs::read(&made.info.bin).unwrap(),
        );
        let bytes = ppf::write_ppf3("pt-BR", &ppf::diff_runs(&own, &new));
        let parsed = ppf::parse_ppf(&bytes).unwrap();
        let fit = |image: &[u8]| {
            parsed
                .fits(image.len() as u64, |at, buf| {
                    buf.copy_from_slice(&image[at as usize..][..buf.len()]);
                    Ok(())
                })
                .unwrap()
        };
        assert_eq!(fit(&own), ppf::Fit::Yes);
        // An image whose sectors hold other data.
        let other: Vec<u8> = own
            .chunks(2352)
            .rev()
            .flat_map(|s| s.iter().copied())
            .collect();
        assert_eq!(fit(&other), ppf::Fit::No);
    }

    /// A stopped run writes nothing more, whichever kind of patch it is.
    #[test]
    fn a_stopped_copy_ends_early_and_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("disc.bin");
        std::fs::write(&from, [7u8; 4096]).unwrap();
        let part = PartFile::new(dir.path());
        let made = copy_disc(&from, &part.0, |_| {}, &AtomicBool::new(true));
        assert!(made.is_err());
        assert_eq!(std::fs::metadata(&part.0).unwrap().len(), 0);
        let path = part.0.clone();
        drop(part);
        assert!(!path.exists());
        assert_eq!(std::fs::read(&from).unwrap(), [7u8; 4096]);
    }
}

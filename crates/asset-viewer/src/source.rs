//! What the browser reads its files from: a disc image as it is, the folder
//! `legaia-extract` wrote, or a `PROT.DAT` alone.

use legaia_app_theme::folder_list::{DISC_IMAGES, has_extension};
use legaia_engine_scene::vfs::{DiscVfs, Vfs};
use legaia_font::{FONT_TIM_LEN, FONT_TIM_PROT_DAT_OFFSET, Font};
use legaia_prot::{archive::Archive, cdname};
use legaia_scene_formats::battle_backdrop::MirrorXTable;
use std::path::{Path, PathBuf};

use crate::browser::{Browser, find_font};

/// The archive to browse, and the dialog font when the source holds one.
pub(crate) struct Opened {
    pub(crate) browser: Browser,
    pub(crate) font: Option<Font>,
}

/// The `PROT.DAT` a folder names: its own, or that of an `extracted` folder
/// inside it.
pub(crate) fn prot_dat_in(dir: &Path) -> Option<PathBuf> {
    [dir.join("PROT.DAT"), dir.join("extracted").join("PROT.DAT")]
        .into_iter()
        .find(|p| p.is_file())
}

/// Open `path`. An error is a sentence for the player: what is wrong with
/// the file, and what to choose instead.
pub(crate) fn open(path: &Path) -> Result<Opened, String> {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into(),
    );
    if path.is_dir() {
        let Some(prot) = prot_dat_in(path) else {
            return Err(format!(
                "There is no PROT.DAT in {name}. Choose the folder legaia-extract wrote, or your \
                 disc image."
            ));
        };
        return open_archive(&prot, &name);
    }
    if !path.is_file() {
        return Err(format!(
            "{name} is not there. It was moved or renamed, or its drive is not connected."
        ));
    }
    if has_extension(path, DISC_IMAGES) {
        return open_disc(path, &name);
    }
    if has_extension(path, &["dat"]) {
        return open_archive(path, &name);
    }
    Err(format!(
        "{name} is not a disc image. Choose a .bin or .cue file, or the PROT.DAT of an unpacked \
         disc. Unpack a .zip or .7z first."
    ))
}

pub(crate) fn open_archive(prot: &Path, name: &str) -> Result<Opened, String> {
    let archive = Archive::open(prot).map_err(|e| {
        log::warn!("{}: {e:#}", prot.display());
        format!("{name} could not be read. Unpack your disc again, or choose the disc image.")
    })?;
    // `legaia-extract` writes both beside PROT.DAT.
    let beside = |file: &str| prot.parent().map(|d| d.join(file)).filter(|p| p.is_file());
    Ok(Opened {
        browser: Browser {
            archive,
            cdname: beside("CDNAME.TXT").and_then(|p| cdname::parse(&p).ok()),
            backdrop_mirror: crate::load_backdrop_mirror_table(None, prot),
            current: 0,
            last_count: 0,
            path: prot.to_path_buf(),
        },
        font: find_font(&[prot.to_path_buf()]),
    })
}

fn open_disc(path: &Path, name: &str) -> Result<Opened, String> {
    let not_a_disc = |e: anyhow::Error| {
        log::warn!("{}: {e:#}", path.display());
        format!(
            "{name} is not a disc image this viewer can read. Choose the .bin or .cue of your \
             Legend of Legaia disc."
        )
    };
    let vfs = DiscVfs::open(path).map_err(not_a_disc)?;
    if !vfs.exists("PROT.DAT") {
        return Err(format!(
            "{name} is another game's disc. Choose the .bin or .cue of your Legend of Legaia disc."
        ));
    }
    let incomplete = |e: anyhow::Error| {
        log::warn!("{}: {e:#}", path.display());
        format!("{name} is incomplete: part of the disc is missing. Copy your disc again.")
    };
    let prot = vfs.read("PROT.DAT").map_err(incomplete)?;
    let scus = legaia_prot::build_map::usa_executable(&|file| vfs.read(file)).ok();
    let at = FONT_TIM_PROT_DAT_OFFSET as usize;
    let font = prot
        .get(at..at + FONT_TIM_LEN)
        .zip(scus.as_deref())
        .and_then(|(tim, scus)| Font::from_disc_with_accents(tim, scus).ok());
    let archive = Archive::from_bytes(prot).map_err(incomplete)?;
    Ok(Opened {
        browser: Browser {
            archive,
            cdname: vfs
                .read("CDNAME.TXT")
                .ok()
                .and_then(|t| cdname::parse_str(&String::from_utf8_lossy(&t)).ok()),
            backdrop_mirror: scus.as_deref().and_then(MirrorXTable::from_scus),
            current: 0,
            last_count: 0,
            path: path.to_path_buf(),
        },
        font,
    })
}

/// The disc images the player chose in the other programs, the game's first:
/// what the first screen offers before anyone has to look for a file.
pub(crate) fn known_discs() -> Vec<PathBuf> {
    let config = |app: &str, file: &str| {
        let dir = legaia_app_theme::portable::dir(app)
            .or_else(|| dirs::config_dir().map(|d| d.join(app)))?;
        std::fs::read_to_string(dir.join(file)).ok()
    };
    let mut out: Vec<PathBuf> = Vec::new();
    if let Some(p) = config("legaia-engine", "launcher.toml").and_then(|t| game_disc(&t)) {
        out.push(p);
    }
    let explorer = config("legaia-explorer", "settings.json").unwrap_or_default();
    out.extend(explorer_discs(&explorer));
    let mut seen: Vec<PathBuf> = Vec::new();
    for p in out {
        let p = match legaia_app_theme::portable::root() {
            Some(root) => legaia_app_theme::portable::loaded_path(root, &p),
            None => p,
        };
        if p.is_file() && !seen.contains(&p) {
            seen.push(p);
        }
    }
    seen.truncate(3);
    seen
}

/// The theme the player fixed in the launcher (*Menu colours*, the game's
/// `ui_theme` option): `None` follows the desktop.
pub(crate) fn theme_dark() -> Option<bool> {
    let dir = legaia_app_theme::portable::dir("legaia-engine")
        .or_else(|| dirs::data_dir().map(|d| d.join("legaia-engine")))?;
    let text = std::fs::read_to_string(dir.join("legaia-options.toml")).ok()?;
    match text
        .parse::<toml::Table>()
        .ok()?
        .get("ui_theme")?
        .as_str()?
    {
        "dark" => Some(true),
        "light" => Some(false),
        _ => None,
    }
}

/// The disc the launcher starts, off its settings file's text.
fn game_disc(text: &str) -> Option<PathBuf> {
    let table = text.parse::<toml::Table>().ok()?;
    Some(PathBuf::from(table.get("disc")?.as_str()?))
}

/// The disc images Legaia Explorer opened, newest first.
fn explorer_discs(text: &str) -> Vec<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let recent = v["recent"].as_array().cloned().unwrap_or_default();
    std::iter::once(&v["last_source"])
        .chain(&recent)
        .filter_map(|s| s.as_str())
        .map(PathBuf::from)
        .filter(|p| has_extension(p, DISC_IMAGES))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("asset-viewer-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A chosen folder is the extracted folder itself, or the one above it.
    #[test]
    fn a_chosen_folder_finds_its_prot_dat() {
        let root = scratch("folder");
        let extracted = root.join("extracted");
        std::fs::create_dir_all(&extracted).unwrap();
        assert_eq!(prot_dat_in(&root), None);
        std::fs::write(extracted.join("PROT.DAT"), b"").unwrap();
        assert_eq!(prot_dat_in(&root), Some(extracted.join("PROT.DAT")));
        assert_eq!(prot_dat_in(&extracted), Some(extracted.join("PROT.DAT")));
        std::fs::remove_dir_all(&root).ok();
    }

    /// Every wrong choice is named, and says what to choose instead.
    #[test]
    fn a_wrong_choice_says_what_to_choose() {
        let root = scratch("wrong");
        let write = |n: &str, b: &[u8]| {
            std::fs::write(root.join(n), b).unwrap();
            root.join(n)
        };
        let why = |p: &Path| open(p).err().expect("refused");
        assert!(why(&root).contains("There is no PROT.DAT in"));
        assert!(why(&root.join("gone.bin")).contains("is not there"));
        assert!(why(&write("a.zip", b"PK")).contains("Unpack a .zip"));
        assert!(why(&write("a.bin", &[0; 5000])).contains("Choose the .bin or .cue"));
        assert!(why(&write("PROT.DAT", b"x")).contains("could not be read"));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_other_programs_settings_name_their_discs() {
        assert_eq!(
            game_disc("disc = \"/d/a.bin\"\nretail = false\n"),
            Some(PathBuf::from("/d/a.bin"))
        );
        assert_eq!(game_disc("not toml ["), None);
        let json = r#"{"last_source": "/d/b.cue", "recent": ["/d/out", "/d/c.bin"]}"#;
        assert_eq!(
            explorer_discs(json),
            [PathBuf::from("/d/b.cue"), PathBuf::from("/d/c.bin")]
        );
        assert!(explorer_discs("").is_empty());
    }

    /// The disc image opens as it is, with its entry names and its font.
    #[test]
    fn a_disc_image_opens_without_unpacking() {
        let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
            return;
        };
        let o = open(Path::new(&disc)).expect("the disc opens");
        assert!(o.browser.archive.entries.len() > 1000);
        assert!(o.browser.cdname.is_some() && o.browser.backdrop_mirror.is_some());
        assert!(o.font.is_some());
    }
}

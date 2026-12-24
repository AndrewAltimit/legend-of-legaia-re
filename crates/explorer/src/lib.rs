//! Legaia Explorer: a desktop asset browser and extractor over the user's own
//! Legend of Legaia disc image.
//!
//! The crate splits into a UI-free model ([`Explorer`] and the modules under
//! it, exercised headlessly by the tests) and the egui front end ([`app`]).
//! Every format is read through the existing library crates; the extraction
//! tab runs the same `legaia_extract::run` pipeline the `legaia-extract`
//! command line does. Nothing from the disc is bundled: the app reads the
//! image the user picks, at runtime.

pub mod actors;
pub mod analyze;
pub mod app;
pub mod arts;
pub mod export;
pub mod extract_job;
pub mod file_browser;
pub mod gamepad;
pub mod launch;
pub mod library;
pub mod media;
pub mod music;
pub mod people;
pub mod place;
pub mod player;
pub mod raster;
pub mod scene_vram;
pub mod settings;
pub mod theme;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use legaia_disc_audit::categorize::Class;
use rayon::prelude::*;

pub use analyze::Analysis;
pub use library::{Library, Source};
pub use settings::Settings;

/// The name a crash of Explorer is filed under
/// ([`legaia_app_theme::crash_report`]), beside its settings.
pub const CRASH_PROGRAM: &str = "legaia-explorer";

/// One CDNAME block in the browser tree: the entries that inherit its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub name: String,
    /// Positions in [`Library::entries`].
    pub entries: Vec<usize>,
}

/// The kinds the browse list names and its filter offers, in menu order.
pub const KINDS: [&str; 12] = [
    "Scene textures and models",
    "3D models",
    "Textures",
    "Sound and music",
    "Animation",
    "Characters",
    "Effects",
    "Maps and scripts",
    "Game code",
    "Packed data",
    "Empty or filler",
    "Unidentified",
];

/// Which of several dropped paths the window opens: the first that can be
/// a source (a disc image, a `.cue`, an extracted folder) rather than an
/// expansion pack or a memory card ([`library::not_a_source`]), else the
/// first, so its own message says what it is. A `.bin` dropped with its
/// `.cue` opens the `.cue`, which names the `.bin`.
pub fn pick_drop(dropped: &[PathBuf]) -> Option<&PathBuf> {
    let is_cue = |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("cue"));
    let sources: Vec<&PathBuf> = dropped
        .iter()
        .filter(|p| library::not_a_source(p).is_none())
        .collect();
    sources
        .iter()
        .copied()
        .find(|p| is_cue(p))
        .or(sources.first().copied())
        .or(dropped.first())
}

/// What a `legaia_disc_audit` category holds, in the words of someone who has
/// not read the format pages. A disc-wide classification by what the entry
/// mostly is: a scene's model stream carries textures too, which its tabs
/// count. The raw category stays on the row's hover and the Overview tab, and
/// the search finds either.
pub fn kind_of_class(class: &str) -> &'static str {
    match class {
        "scene_tmd_stream" | "tmd_size_prefix" | "stage_geometry" => "3D models",
        "tim_passthrough" | "tim_pack" => "Textures",
        "scene_vab_stream" | "seq_container" | "vab_multi_bank" | "monster_sound_bank"
        | "bse_bank" => "Sound and music",
        "anm_container" => "Animation",
        "battle_data_pack" => "Characters",
        "effect_bundle" | "efect_pack" | "summon_readef" => "Effects",
        // A scene's main bundle: where its textures live.
        "scene_asset_table" | "scene_scripted_asset_table" => "Scene textures and models",
        "field_map" | "scene_v12_table" | "scene_event_scripts" => "Maps and scripts",
        "mips_overlay" | "overlay_ptr_table" | "overlay_data_blob" | "init_pak" => "Game code",
        "data_field_streaming" | "data_field_truncated" | "pack" | "lzs_container" => "Packed data",
        "empty" | "tiny" | "all_zeros" | "mostly_zeros" | "constant_byte" | "pochi_filler" => {
            "Empty or filler"
        }
        _ => "Unidentified",
    }
}

/// The Overview's note after a scene bundle's contents when it carries no
/// texture list: some bundles (`town01`'s, and the other forms with no
/// `TimList` descriptor, `docs/formats/scene-bundles.md`) leave the place's
/// textures to another entry of the block, and an empty Textures tab under a
/// kind named for textures otherwise reads as a fault.
pub fn bundle_texture_note(kind: &str, textures: usize) -> Option<&'static str> {
    (kind == "Scene textures and models" && textures == 0).then_some(
        "; no textures of its own: this place loads them from another entry of its block",
    )
}

/// A dialog line in the language-pack markup with its item-name tokens
/// spliced: `{c2:XX}` and `{c4:XX}` are the game's item-name substitutions
/// (`docs/formats/dialog-font.md`), which the Text tab shows as the item
/// `name` gives for `XX`. A token with no name, and every other token, is
/// left as written.
pub fn splice_item_names(text: &str, name: impl Fn(u8) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let token = tail
            .get(..7)
            .filter(|t| (t.starts_with("{c2:") || t.starts_with("{c4:")) && t.ends_with('}'))
            .and_then(|t| Some((t, u8::from_str_radix(t.get(4..6)?, 16).ok()?)));
        match token.and_then(|(t, id)| name(id).map(|n| (t, n))) {
            Some((t, n)) => {
                out.push_str(&n);
                rest = &tail[t.len()..];
            }
            None => {
                out.push('{');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Where a map-side entry's dialog and scripts are: a "Maps and scripts"
/// entry this program shows nothing of has its place's dialog and field
/// scripts in the scene bundle of the same block (the bundle's MAN), which
/// the Overview names so the reader does not stop at the empty tabs.
pub fn scripts_live_in_bundle(kind: &str, shown_nothing: bool) -> bool {
    kind == "Maps and scripts" && shown_nothing
}

#[cfg(test)]
mod bundle_note_tests {
    use super::*;

    #[test]
    fn only_a_texture_less_bundle_gets_the_note() {
        assert!(bundle_texture_note("Scene textures and models", 0).is_some());
        assert!(bundle_texture_note("Scene textures and models", 18).is_none());
        assert!(bundle_texture_note("Packed data", 0).is_none());
        assert!(KINDS.contains(&"Scene textures and models"));
    }

    #[test]
    fn item_tokens_take_the_item_name() {
        let name = |id: u8| (id == 0x77).then(|| "Healing Leaf".to_string());
        assert_eq!(
            splice_item_names("There's a {c2:77}|in the cupboard!", name),
            "There's a Healing Leaf|in the cupboard!"
        );
        assert_eq!(
            splice_item_names("{c4:77} {c1:63}", name),
            "Healing Leaf {c1:63}"
        );
        // No name for the id, a short token, a lone brace: left as written.
        assert_eq!(splice_item_names("a {c2:7c} b", name), "a {c2:7c} b");
        assert_eq!(splice_item_names("x {c2:7", name), "x {c2:7");
        assert_eq!(splice_item_names("{", name), "{");
    }

    #[test]
    fn only_an_empty_map_entry_points_at_its_bundle() {
        assert!(scripts_live_in_bundle("Maps and scripts", true));
        assert!(!scripts_live_in_bundle("Maps and scripts", false));
        assert!(!scripts_live_in_bundle("Scene textures and models", true));
        assert!(KINDS.contains(&"Maps and scripts"));
    }
}

/// One sentence on what a [`kind_of_class`] kind is, for a player: the
/// Overview tab's line under the kind, with the format names kept for its
/// technical details.
pub fn kind_blurb(kind: &str) -> &'static str {
    match kind {
        "3D models" => "Shapes the game draws in 3D: characters, objects or pieces of a place.",
        "Textures" => "Pictures the game paints onto its 3D models or shows on screen.",
        "Sound and music" => {
            "Instrument samples and the note data the game plays its music and sound \
             effects from."
        }
        "Animation" => "Movement that makes the models walk, fight and gesture.",
        "Characters" => "A fighter's battle data: model, textures and moves.",
        "Effects" => "The flashes, sparks and spell graphics a battle shows.",
        "Scene textures and models" => {
            "The main bundle of one place: the pictures and shapes it is drawn with, \
             its dialog and the scripts that run its people."
        }
        "Maps and scripts" => {
            "The layout of a place: its floor and wall map, the tiles that start its \
             events, and its event tables."
        }
        "Game code" => {
            "Program code the game loads when it needs it: a battle, a menu, a minigame."
        }
        "Packed data" => "Data kept packed on the disc, unpacked when the game loads it.",
        "Empty or filler" => "Space on the disc with nothing in it, or placeholder bytes.",
        _ => "Data this program cannot name yet; the Hex tab shows its bytes.",
    }
}

/// What an entry holds, in plain words (`"18 textures, 70 3D models"`),
/// from the counts the analysis found: textures (TIM), 3D models (TMD),
/// sound banks (VAB), music tracks (SEQ), text blocks (MES), dialog lines
/// and compressed sections (LZS). Empty when it found none.
pub fn contents_plain(counts: &ContentCounts) -> Vec<String> {
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    [
        (counts.tims, "texture", "textures"),
        (counts.tmds, "3D model", "3D models"),
        (counts.vabs, "sound bank", "sound banks"),
        (counts.seqs, "music track", "music tracks"),
        (counts.mes, "text block", "text blocks"),
        (counts.dialog, "line of dialog", "lines of dialog"),
        (counts.lzs, "compressed section", "compressed sections"),
    ]
    .into_iter()
    .filter(|(n, ..)| *n > 0)
    .map(|(n, one, many)| plural(n, one, many))
    .collect()
}

/// The sub-asset counts [`contents_plain`] words.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContentCounts {
    pub tims: usize,
    pub tmds: usize,
    pub vabs: usize,
    pub seqs: usize,
    pub mes: usize,
    pub dialog: usize,
    pub lzs: usize,
}

/// The display name of the scene a CDNAME label names (`town01` -> `Rim
/// Elm`), from the curated scene-name table (`legaia_gamedata`,
/// `docs/reference/scene-names.md`). `None` for a label the table does not
/// name, or one whose display name is the label itself.
pub fn place_name(label: &str) -> Option<&'static str> {
    arts::gamedata()
        .scene_by_id(label)
        .map(|s| s.name.as_str())
        .filter(|n| !n.eq_ignore_ascii_case(label))
}

/// Group a library's entries under the CDNAME block each one belongs to on
/// the disc (the retail block, [`Library::retail_block`]), in disc order.
///
/// Not the label the extracted filenames carry: those apply the `#define`
/// numbers as extraction indices, so every filename block starts two
/// entries late, and the browse tree would file the first two entries of a
/// block under the one before it - extraction 0874, the field character
/// pack, under `befect_data` instead of `player_data`
/// (`docs/formats/cdname.md`, numbering space).
pub fn blocks(lib: &Library) -> Vec<Block> {
    group_blocks(
        lib.entries
            .iter()
            .map(|e| lib.retail_block(e.index).unwrap_or("(unnamed)")),
    )
}

/// Runs of equal names, in order, as blocks of positions.
fn group_blocks<'a>(names: impl Iterator<Item = &'a str>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for (pos, name) in names.enumerate() {
        let name = name.to_string();
        match out.last_mut() {
            Some(b) if b.name == name => b.entries.push(pos),
            _ => out.push(Block {
                name,
                entries: vec![pos],
            }),
        }
    }
    out
}

/// The UI-free application state.
pub struct Explorer {
    pub settings: Settings,
    settings_path: Option<PathBuf>,
    pub library: Option<Arc<Library>>,
    pub blocks: Vec<Block>,
    loading: Option<(PathBuf, Receiver<Result<Library, String>>)>,
    /// Per-entry class, filled in by a background pass after loading.
    pub classes: Arc<Mutex<Vec<Option<Class>>>>,
    pub selected: Option<usize>,
    pub analysis: Option<Arc<Analysis>>,
    analyzing: Option<(usize, Receiver<Analysis>)>,
    /// The last settings write failed and the banner has said so.
    settings_save_failed: bool,
    /// Last error worth showing the user.
    pub error: Option<String>,
    /// Last informational message (export written, ...).
    pub status: Option<String>,
}

impl Explorer {
    /// A fresh state with settings from `settings_path` (or defaults).
    pub fn new(settings_path: Option<PathBuf>) -> Self {
        let opened = settings_path.as_deref().map(Settings::open);
        let notice = opened.as_ref().and_then(|o| o.notice.clone());
        let settings_path = settings_path.filter(|_| opened.as_ref().is_none_or(|o| o.keep_file));
        let settings = opened.map(|o| o.settings).unwrap_or_default();
        Self {
            settings,
            settings_path,
            library: None,
            blocks: Vec::new(),
            loading: None,
            classes: Arc::new(Mutex::new(Vec::new())),
            selected: None,
            analysis: None,
            analyzing: None,
            settings_save_failed: false,
            error: notice,
            status: None,
        }
    }

    /// Stop writing the settings back (a scripted run): what this session
    /// changes stays in memory.
    pub fn keep_settings_read_only(&mut self) {
        self.settings_path = None;
    }

    /// Write the settings. A failure goes on the error banner, once: the
    /// recent list, the theme and the zoom would otherwise be quietly gone at
    /// the next start.
    pub fn save_settings(&mut self) {
        let Some(p) = &self.settings_path else {
            return;
        };
        match self.settings.save(p) {
            Ok(()) => self.settings_save_failed = false,
            Err(e) => {
                log::warn!("saving settings to {}: {e}", p.display());
                if !self.settings_save_failed {
                    self.settings_save_failed = true;
                    self.error = Some(format!(
                        "Could not save your settings to {}: {e}. Your recent list, theme and \
                         zoom will not carry over; check that folder can be written.",
                        p.display()
                    ));
                }
            }
        }
    }

    /// The path being loaded, while a load runs.
    pub fn loading(&self) -> Option<&Path> {
        self.loading.as_ref().map(|(p, _)| p.as_path())
    }

    pub fn is_analyzing(&self) -> bool {
        self.analyzing.is_some()
    }

    /// Start loading `path` on a worker thread; [`Self::poll`] picks it up.
    /// Validation runs first, synchronously, so a wrong file is reported at
    /// once.
    pub fn open(&mut self, path: &Path) {
        let source = match library::validate(path) {
            Ok(s) => s,
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                return;
            }
        };
        // A folder that held a dump: the dump is what is open, and what the
        // recent list offers again.
        let path = match &source {
            library::Source::Disc(bin) if path.is_dir() => bin.as_path(),
            _ => path,
        };
        let (tx, rx) = channel();
        let p = path.to_path_buf();
        std::thread::spawn(move || {
            let _ = tx.send(Library::open(&p).map_err(|e| format!("{e:#}")));
        });
        self.loading = Some((path.to_path_buf(), rx));
        self.error = None;
    }

    /// Load `path` on this thread (tests, scripted runs).
    pub fn open_blocking(&mut self, path: &Path) -> Result<()> {
        let lib = Library::open(path)?;
        self.install(path, lib);
        Ok(())
    }

    fn install(&mut self, path: &Path, lib: Library) {
        let lib = Arc::new(lib);
        self.blocks = blocks(&lib);
        self.selected = None;
        self.analysis = None;
        self.analyzing = None;
        self.settings.last_source = Some(path.to_path_buf());
        self.settings.remember_recent(path);
        self.save_settings();
        let classes = Arc::new(Mutex::new(vec![None; lib.entries.len()]));
        self.classes = Arc::clone(&classes);
        let bg = Arc::clone(&lib);
        std::thread::spawn(move || {
            (0..bg.entries.len()).into_par_iter().for_each(|pos| {
                if let Ok(bytes) = bg.entry_bytes(pos) {
                    let c = legaia_disc_audit::categorize::classify(&bytes).class;
                    if let Some(slot) = classes
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get_mut(pos)
                    {
                        *slot = Some(c);
                    }
                }
            });
        });
        self.library = Some(lib);
    }

    /// Select entry `pos` and analyse it on a worker thread.
    pub fn select(&mut self, pos: usize) {
        let Some(lib) = self.library.clone() else {
            return;
        };
        if self.selected == Some(pos) {
            return;
        }
        self.selected = Some(pos);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let index = lib.entries[pos].index;
            let bytes = lib.entry_bytes(pos).unwrap_or_default();
            let _ = tx.send(analyze::analyze(pos, index, bytes, lib.text_codec()));
        });
        self.analyzing = Some((pos, rx));
    }

    /// Select and analyse on this thread (tests, scripted runs).
    pub fn select_blocking(&mut self, pos: usize) -> Result<Arc<Analysis>> {
        let lib = self
            .library
            .clone()
            .ok_or_else(|| anyhow::anyhow!("nothing loaded"))?;
        let index = lib
            .entries
            .get(pos)
            .ok_or_else(|| anyhow::anyhow!("no entry {pos}"))?
            .index;
        let a = Arc::new(analyze::analyze(
            pos,
            index,
            lib.entry_bytes(pos)?,
            lib.text_codec(),
        ));
        self.selected = Some(pos);
        self.analysis = Some(Arc::clone(&a));
        self.analyzing = None;
        Ok(a)
    }

    /// Pick up finished background work. Returns `true` when something
    /// changed (the UI repaints).
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some((path, rx)) = &self.loading
            && let Ok(res) = rx.try_recv()
        {
            let path = path.clone();
            self.loading = None;
            match res {
                Ok(lib) => self.install(&path, lib),
                Err(e) => self.error = Some(e),
            }
            changed = true;
        }
        if let Some((pos, rx)) = &self.analyzing
            && let Ok(a) = rx.try_recv()
        {
            if Some(*pos) == self.selected {
                self.analysis = Some(Arc::new(a));
            }
            self.analyzing = None;
            changed = true;
        }
        changed
    }

    /// The class of entry `pos`, once the background pass has reached it.
    pub fn class_of(&self, pos: usize) -> Option<Class> {
        self.classes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(pos)
            .copied()
            .flatten()
    }

    /// Whether entry `pos` (in a block labelled `block`) passes the browser's
    /// search. Every whitespace-separated term of `query` must match, case
    /// blind, one of: the retail CDNAME block the tree groups it under, the
    /// label the filenames carry (the two differ by the +2 index shift), the entry's
    /// category, its PROT index (`865`, `0865` or `0x361`), or the display
    /// name of the scene its block names ([`place_name`]). `class`, when
    /// set, also requires that exact category.
    pub fn entry_matches(&self, pos: usize, block: &str, query: &str, class: Option<&str>) -> bool {
        let Some(lib) = &self.library else {
            return false;
        };
        let Some(e) = lib.entries.get(pos) else {
            return false;
        };
        let cat = self.class_of(pos).map(|c| c.name());
        // The filter holds a plain kind ("3D models") or a raw category.
        if class.is_some_and(|c| cat != Some(c) && cat.map(kind_of_class) != Some(c)) {
            return false;
        }
        // `block` is the retail block the tree groups under; the filename
        // label (two entries later in the define space) still finds it.
        let label = lib.label(e.index).unwrap_or("");
        let index_texts = [
            e.index.to_string(),
            format!("{:04}", e.index),
            format!("0x{:x}", e.index),
        ];
        let place = place_name(block).unwrap_or("").to_lowercase();
        query.split_whitespace().all(|term| {
            let t = term.to_lowercase();
            block.to_ascii_lowercase().contains(&t)
                || cat.is_some_and(|c| kind_of_class(c).to_lowercase().contains(&t))
                || place.contains(&t)
                || label.to_ascii_lowercase().contains(&t)
                || cat.is_some_and(|c| c.contains(&t))
                || index_texts.iter().any(|s| s.contains(&t))
        })
    }

    /// How many entries the background pass has classified.
    pub fn classified(&self) -> usize {
        self.classes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|c| c.is_some())
            .count()
    }
}

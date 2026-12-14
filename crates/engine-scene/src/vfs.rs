//! Virtual filesystem: where asset bytes come from (an extracted directory,
//! a disc image, or memory) and the bytes cache over it.

use crate::lock_poison_tolerant;
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Source of asset bytes.
///
/// Two backends planned: an extracted-directory backend (for development -
/// reads from `extracted/` produced by `legaia-extract`) and a disc-backed
/// backend (for end users - reads directly from a disc image).
///
/// Both yield raw bytes addressed by a logical name (e.g.
/// `"prot/0123_some_entry.bin"`). The asset crates above this layer turn
/// bytes into typed structures.
pub trait Vfs: Send + Sync {
    fn read(&self, name: &str) -> Result<Vec<u8>>;
    fn list(&self, prefix: &str) -> Result<Vec<String>>;
    fn exists(&self, name: &str) -> bool;
}

/// Filesystem-backed Vfs rooted at a directory (e.g. `extracted/`).
pub struct DirVfs {
    root: PathBuf,
}

impl DirVfs {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        if !root.is_dir() {
            anyhow::bail!("DirVfs root is not a directory: {}", root.display());
        }
        Ok(Self { root })
    }
}

impl Vfs for DirVfs {
    fn read(&self, name: &str) -> Result<Vec<u8>> {
        let p = self.root.join(name);
        if !p.exists()
            && let Some(view) =
                usa_executable_view(name, &|n| Ok(std::fs::read(self.root.join(n))?))
        {
            return Ok(view);
        }
        std::fs::read(&p).with_context(|| format!("read {}", p.display()))
    }

    fn list(&self, prefix: &str) -> Result<Vec<String>> {
        let dir = self.root.join(prefix);
        let mut out = Vec::new();
        if !dir.is_dir() {
            return Ok(out);
        }
        for ent in std::fs::read_dir(&dir).with_context(|| format!("list {}", dir.display()))? {
            let ent = ent?;
            let rel = ent
                .path()
                .strip_prefix(&self.root)
                .unwrap_or(Path::new(""))
                .to_string_lossy()
                .into_owned();
            out.push(rel);
        }
        out.sort();
        Ok(out)
    }

    fn exists(&self, name: &str) -> bool {
        self.root.join(name).exists()
    }
}

/// The build of the disc behind `vfs`, from its `SYSTEM.CNF` boot line.
/// `None` for a source without one (a bare `PROT.DAT`, a synthetic tree) or
/// one that names a program outside the game's retail builds.
pub fn disc_version(vfs: &dyn Vfs) -> Option<legaia_prot::DiscVersion> {
    legaia_prot::DiscVersion::from_system_cnf(&vfs.read("SYSTEM.CNF").ok()?)
}

/// What a request for the USA executable gets on a disc that does not carry
/// it: the disc's own executable laid out in `SCUS_942.54` coordinates
/// ([`legaia_prot::build_map::BuildMap::usa_view_of_exe`]), when a relocation
/// map is measured for its build. Every reader of a fixed USA table address
/// then reads this build's copy of that table.
///
/// `read` reads a file of the source by name. `None` for any other name, an
/// unmapped build, or an executable the map was not measured from.
pub fn usa_executable_view(name: &str, read: &dyn Fn(&str) -> Result<Vec<u8>>) -> Option<Vec<u8>> {
    use legaia_prot::build_map::BuildMap;
    use legaia_prot::disc_version::{DiscVersion, USA_EXECUTABLE};

    let bare = name.trim_start_matches(['/', '\\']);
    if !bare.eq_ignore_ascii_case(USA_EXECUTABLE) {
        return None;
    }
    let version = DiscVersion::from_system_cnf(&read("SYSTEM.CNF").ok()?)?;
    let map = BuildMap::for_version(version)?;
    map.usa_view_of_exe(&read(version.executable()).ok()?)
}

/// Vfs backed by a PSX `.bin` disc image. Reads files directly from the
/// ISO9660 filesystem using `psx-iso`.
///
/// Names are normalised to forward-slash, case-insensitive. Both
/// `"PROT.DAT"` and `"prot.dat"` resolve to the same entry.
///
/// `psx-iso` is `cfg(not(target_arch = "wasm32"))` only - DiscVfs is
/// only available on native targets. WASM builds keep `MemoryVfs`.
#[cfg(not(target_arch = "wasm32"))]
pub struct DiscVfs {
    raw: Mutex<psx_iso::raw::RawDisc>,
    /// Normalised lowercase forward-slash path → directory record.
    files: HashMap<String, psx_iso::iso9660::DirectoryRecord>,
}

#[cfg(not(target_arch = "wasm32"))]
impl DiscVfs {
    /// Open a `.bin` disc image and walk its ISO9660 tree once.
    ///
    /// Subsequent reads are O(1) lookups into the file map plus a sector
    /// fetch from the disc.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let mut raw = psx_iso::raw::RawDisc::open(path.as_ref())
            .with_context(|| format!("open disc image {}", path.as_ref().display()))?;
        let volume = psx_iso::iso9660::read_volume(&mut raw).context("read ISO9660 volume")?;
        let walked =
            psx_iso::iso9660::walk_files(&mut raw, &volume.root).context("walk ISO9660 tree")?;
        let mut files = HashMap::with_capacity(walked.len());
        for (path_in_iso, rec) in walked {
            let key = normalise_disc_name(&path_in_iso);
            files.insert(key, rec);
        }
        Ok(Self {
            raw: Mutex::new(raw),
            files,
        })
    }

    /// Number of files indexed. For a retail Legaia disc this is in the
    /// low hundreds (mostly inside `DATA/`).
    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// Iterator over the indexed file paths in arbitrary order.
    pub fn iter_paths(&self) -> impl Iterator<Item = &String> {
        self.files.keys()
    }

    /// Read raw bytes for a logical file name.
    fn read_record(&self, rec: &psx_iso::iso9660::DirectoryRecord) -> Result<Vec<u8>> {
        let sector_count = rec.size.div_ceil(psx_iso::raw::USER_DATA_SIZE as u32);
        let mut buf = Vec::with_capacity(rec.size as usize);
        lock_poison_tolerant(&self.raw)
            .read_user_data(rec.lba, sector_count, &mut buf)
            .with_context(|| format!("read disc file {}", rec.name))?;
        buf.truncate(rec.size as usize);
        Ok(buf)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Vfs for DiscVfs {
    fn read(&self, name: &str) -> Result<Vec<u8>> {
        let key = normalise_disc_name(name);
        let Some(rec) = self.files.get(&key).cloned() else {
            let own = |n: &str| -> Result<Vec<u8>> {
                let rec = self
                    .files
                    .get(&normalise_disc_name(n))
                    .ok_or_else(|| anyhow::anyhow!("DiscVfs: '{n}' not found in ISO9660 tree"))?;
                self.read_record(rec)
            };
            return usa_executable_view(name, &own)
                .ok_or_else(|| anyhow::anyhow!("DiscVfs: '{}' not found in ISO9660 tree", name));
        };
        self.read_record(&rec)
    }

    fn list(&self, prefix: &str) -> Result<Vec<String>> {
        let key_prefix = normalise_disc_name(prefix);
        let mut out: Vec<String> = self
            .files
            .keys()
            .filter(|k| k.starts_with(&key_prefix))
            .cloned()
            .collect();
        out.sort();
        Ok(out)
    }

    fn exists(&self, name: &str) -> bool {
        self.files.contains_key(&normalise_disc_name(name))
    }
}

/// Normalise a disc-relative path: backslashes → forward slashes,
/// lowercased, leading slash stripped.
#[cfg(not(target_arch = "wasm32"))]
fn normalise_disc_name(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if c == '\\' { '/' } else { c })
        .collect();
    s = s.to_ascii_lowercase();
    while let Some(stripped) = s.strip_prefix('/') {
        s = stripped.to_string();
    }
    s
}

/// In-memory Vfs backed by a `HashMap`. Useful for tests and WASM targets
/// where no real filesystem is available.
pub struct MemoryVfs {
    files: std::collections::HashMap<String, Vec<u8>>,
}

impl MemoryVfs {
    pub fn new() -> Self {
        Self {
            files: std::collections::HashMap::new(),
        }
    }

    pub fn insert(&mut self, name: impl Into<String>, bytes: Vec<u8>) {
        self.files.insert(name.into(), bytes);
    }
}

impl Default for MemoryVfs {
    fn default() -> Self {
        Self::new()
    }
}

impl Vfs for MemoryVfs {
    fn read(&self, name: &str) -> Result<Vec<u8>> {
        self.files
            .get(name)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("MemoryVfs: '{}' not found", name))
    }

    fn list(&self, prefix: &str) -> Result<Vec<String>> {
        let mut out: Vec<String> = self
            .files
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect();
        out.sort();
        Ok(out)
    }

    fn exists(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }
}

/// Trivial bytes cache keyed by Vfs name.
///
/// Lives behind a Mutex so it can be shared across loader threads later. The
/// API is intentionally narrow - a real engine would need eviction policy,
/// per-asset-type typed caches, and pinning. We add those when we need them.
pub struct AssetCache {
    inner: Mutex<HashMap<String, Arc<Vec<u8>>>>,
}

impl AssetCache {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }

    pub fn get_or_load(&self, vfs: &dyn Vfs, name: &str) -> Result<Arc<Vec<u8>>> {
        if let Some(b) = lock_poison_tolerant(&self.inner).get(name).cloned() {
            return Ok(b);
        }
        let bytes = Arc::new(vfs.read(name)?);
        lock_poison_tolerant(&self.inner).insert(name.to_string(), bytes.clone());
        Ok(bytes)
    }
}

impl Default for AssetCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn disc_vfs_name_normalisation() {
        // Mixed case + backslashes + leading slash → lowercase forward-slash
        // form. Disc paths come from the ISO9660 walker which uses
        // forward slashes already, but user input via --disc-relative
        // names may use the retail-style backslashes.
        assert_eq!(super::normalise_disc_name("PROT.DAT"), "prot.dat");
        assert_eq!(super::normalise_disc_name("/PROT.DAT"), "prot.dat");
        assert_eq!(
            super::normalise_disc_name("DATA\\FIELD\\TOWN01\\STAGE.LZS"),
            "data/field/town01/stage.lzs"
        );
        assert_eq!(
            super::normalise_disc_name("data/cdname.txt"),
            "data/cdname.txt"
        );
    }
}

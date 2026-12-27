//! The files of the pipeline cache: how one is named, checked, limited and
//! thrown away. [`super::pipes`] decides when to read and write.
//!
//! A `VkPipelineCache` only ever gains entries: what a driver is handed at
//! start it hands back at the end, with whatever this run compiled added. One
//! file for every version of the game therefore grew by each version's whole
//! set (7 MB on NVIDIA's driver) and never lost one, and a start reads the
//! file and hands it to the driver before its first frame.
//!
//! So a file belongs to one set of shaders: its name carries a hash of their
//! source ([`file_name`]). It is dropped and built anew once it has grown to
//! several times what one full build took ([`Header::limit`]), which a
//! changed graphics library or many screen formats could bring about. The
//! files of other versions, other graphics cards and ended processes go
//! ([`tidy`]).
//!
//! The driver trusts what it is handed, so the file starts with a header of
//! the length and a hash of the rest ([`Header`]): one cut short by a power
//! loss or a full disk is not handed on.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A quick hash that tells contents apart; nothing here is adversarial.
#[derive(Clone, Copy)]
pub(crate) struct Hash(u64);

impl Hash {
    pub(crate) fn new() -> Self {
        Hash(0x9E37_79B9_7F4A_7C15)
    }

    pub(crate) fn add(&mut self, bytes: &[u8]) {
        let mut word = |w: u64| {
            self.0 = (self.0 ^ w)
                .wrapping_mul(0xFF51_AFD7_ED55_8CCD)
                .rotate_left(31);
        };
        let (words, rest) = bytes.as_chunks::<8>();
        for w in words {
            word(u64::from_le_bytes(*w));
        }
        let mut last = [0; 8];
        last[..rest.len()].copy_from_slice(rest);
        word(u64::from_le_bytes(last));
        word(bytes.len() as u64);
    }

    pub(crate) fn value(self) -> u64 {
        (self.0 ^ (self.0 >> 33)).wrapping_mul(0xC4CE_B9FE_1A85_EC53)
    }

    fn of(bytes: &[u8]) -> u64 {
        let mut h = Hash::new();
        h.add(bytes);
        h.value()
    }
}

/// The cache file of the adapter `key` ([`wgpu::util::pipeline_cache_key`])
/// for the shaders that hash to `shaders`.
pub(crate) fn file_name(key: &str, shaders: u64) -> String {
    format!("{key}.{shaders:016x}.bin")
}

const MAGIC: [u8; 8] = *b"LGPIPES1";
const HEADER: usize = 32;
/// No file is dropped for its size below this.
const ALWAYS_ALLOWED: u64 = 32 << 20;

/// What stands before the driver's data in a cache file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Header {
    /// The data's length when every pipeline had been built once, from an
    /// empty cache; `0` until then.
    full: u64,
    len: u64,
    hash: u64,
}

impl Header {
    fn bytes(self) -> [u8; HEADER] {
        let mut b = [0; HEADER];
        b[..8].copy_from_slice(&MAGIC);
        b[8..16].copy_from_slice(&self.full.to_le_bytes());
        b[16..24].copy_from_slice(&self.len.to_le_bytes());
        b[24..].copy_from_slice(&self.hash.to_le_bytes());
        b
    }

    fn parse(b: &[u8; HEADER]) -> Option<Header> {
        let word = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().expect("eight bytes"));
        (b[..8] == MAGIC).then(|| Header {
            full: word(8),
            len: word(16),
            hash: word(24),
        })
    }

    /// The most data the next start takes from the file: four full builds.
    fn limit(self) -> u64 {
        self.full.saturating_mul(4).max(ALWAYS_ALLOWED)
    }
}

/// The driver's data in a cache file, and what is known of it.
#[derive(Default)]
pub(crate) struct Stored {
    pub(crate) data: Option<Vec<u8>>,
    full: u64,
    hash: Option<u64>,
}

/// Read a cache file; nothing from one that is missing, damaged or over its
/// limit, whose bytes are then not read.
pub(crate) fn read(file: &Path) -> Stored {
    match try_read(file) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Stored::default(),
        Err(e) => {
            log::warn!("pipeline cache: {} starts over: {e}", file.display());
            Stored::default()
        }
    }
}

fn try_read(file: &Path) -> std::io::Result<Stored> {
    let bad = |why: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, why.to_string());
    let mut f = std::fs::File::open(file)?;
    let on_disk = f.metadata()?.len();
    let mut head = [0; HEADER];
    f.read_exact(&mut head)?;
    let head = Header::parse(&head).ok_or_else(|| bad("not a pipeline cache"))?;
    if on_disk != head.len.saturating_add(HEADER as u64) {
        return Err(bad("cut short"));
    }
    if head.len > head.limit() {
        return Err(bad("grown over its limit"));
    }
    let mut data = Vec::with_capacity(head.len as usize);
    f.read_to_end(&mut data)?;
    if data.len() as u64 != head.len || Hash::of(&data) != head.hash {
        return Err(bad("damaged"));
    }
    // Used now, for [`tidy`] of another version's start.
    if let Ok(f) = std::fs::File::options().write(true).open(file) {
        let _ = f.set_modified(SystemTime::now());
    }
    Ok(Stored {
        data: Some(data),
        full: head.full,
        hash: Some(head.hash),
    })
}

/// The length on disk of a file with `data` bytes of the driver's.
pub(crate) fn file_len(data: usize) -> u64 {
    (data + HEADER) as u64
}

impl Stored {
    /// Whether the file has this very data.
    pub(crate) fn has(&self, data: &[u8]) -> bool {
        self.hash == Some(Hash::of(data))
    }

    /// Write `data` to `file` and note it as what the file has. `complete`:
    /// every pipeline is built.
    pub(crate) fn write(
        &mut self,
        file: &Path,
        data: &[u8],
        complete: bool,
    ) -> std::io::Result<()> {
        let head = Header {
            full: match self.full {
                0 if complete => data.len() as u64,
                n => n,
            },
            len: data.len() as u64,
            hash: Hash::of(data),
        };
        write_atomically(file, &[&head.bytes(), data])?;
        self.full = head.full;
        self.hash = Some(head.hash);
        Ok(())
    }
}

/// Write through a temporary file in the same directory and rename it over
/// `path`, so a killed process leaves the old file or the new one. The
/// temporary file of a killed process stays until [`tidy`] takes it.
pub(crate) fn write_atomically(path: &Path, parts: &[&[u8]]) -> std::io::Result<()> {
    use std::io::Write as _;
    static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_extension(format!("tmp{}-{n}", std::process::id()));
    let write = || {
        let mut f = std::fs::File::create(&tmp)?;
        for p in parts {
            f.write_all(p)?;
        }
        drop(f);
        std::fs::rename(&tmp, path)
    };
    // A full disk: not left half-written.
    write().inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// What every file here is named with first ([`wgpu::util::pipeline_cache_key`]).
/// The directory has other files (the GPU-driver guard's), which stay.
const PREFIX: &str = "wgpu_pipeline_cache_";
/// A write takes seconds; a temporary file this old has no writer left.
const TMP_AGE: Duration = Duration::from_secs(60 * 60);
/// How long the marks beside a cache wait for it: a first start leaves its
/// mark before there is a cache.
const MARK_AGE: Duration = Duration::from_secs(24 * 60 * 60);
/// How many caches besides the one in use are kept, for a player who goes
/// back a version or has two graphics cards,
const OTHERS_KEPT: usize = 3;
/// how large they may be together,
const OTHERS_BYTES: u64 = 64 << 20;
/// and for how long after their last use.
const OTHERS_AGE: Duration = Duration::from_secs(60 * 24 * 60 * 60);

/// A file as [`plan`] sees it: its name, its length, the time since it was
/// last written.
type Seen = (String, u64, Duration);

/// The cache a file belongs to: its name up to the shader hash, or up to the
/// adapter for the files of versions that had one cache per adapter.
fn group(name: &str) -> &str {
    let mut dots = name.match_indices('.').map(|(i, _)| i);
    let first = dots.next().unwrap_or(name.len());
    let second = dots.next().unwrap_or(name.len());
    let hash = name.get(first + 1..second).unwrap_or("");
    if hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        &name[..second]
    } else {
        &name[..first]
    }
}

fn is_tmp(name: &str) -> bool {
    name.rsplit_once(".tmp").is_some_and(|(_, id)| {
        id.split_once('-').is_some_and(|(pid, n)| {
            [pid, n]
                .iter()
                .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        })
    })
}

/// Which of the directory's `files` go, with `current` the cache file in use.
fn plan(files: &[Seen], current: &str) -> Vec<String> {
    let ours = || files.iter().filter(|(n, ..)| n.starts_with(PREFIX));
    let mut caches: Vec<&Seen> = ours()
        .filter(|(n, ..)| n.ends_with(".bin") && n != current)
        .collect();
    caches.sort_by_key(|(_, _, age)| *age);
    let mut kept = vec![group(current)];
    let mut bytes = 0;
    let mut gone = Vec::new();
    for (name, len, age) in caches {
        if kept.len() <= OTHERS_KEPT && bytes + len <= OTHERS_BYTES && *age <= OTHERS_AGE {
            bytes += len;
            kept.push(group(name));
        } else {
            gone.push(name.clone());
        }
    }
    gone.extend(
        ours()
            .filter(|(n, _, age)| {
                if is_tmp(n) {
                    *age > TMP_AGE
                } else {
                    !n.ends_with(".bin") && !kept.contains(&group(n)) && *age > MARK_AGE
                }
            })
            .map(|(n, ..)| n.clone()),
    );
    gone
}

/// What [`tidy`] would remove from `current`'s directory, with each length.
pub(crate) fn removable(current: &Path) -> Vec<(PathBuf, u64)> {
    let (Some(dir), Some(name)) = (current.parent(), current.file_name()) else {
        return Vec::new();
    };
    let now = SystemTime::now();
    let files: Vec<Seen> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok().filter(|m| m.is_file())?;
            // A time ahead of the clock's: just written.
            let age = now.duration_since(m.modified().ok()?).unwrap_or_default();
            Some((e.file_name().into_string().ok()?, m.len(), age))
        })
        .collect();
    let len = |n: &str| files.iter().find(|f| f.0 == n).map_or(0, |f| f.1);
    plan(&files, &name.to_string_lossy())
        .into_iter()
        .map(|n| (dir.join(&n), len(&n)))
        .collect()
}

/// Remove the files no start has a use for from `current`'s directory, on a
/// thread of its own: a start does not wait for it. One another process has
/// open on Windows stays until a later start. A cache another version of the
/// game is using can go too; that version then builds it again.
pub(crate) fn tidy(current: &Path) {
    let current = current.to_path_buf();
    let spawned = std::thread::Builder::new()
        .name("legaia-cache-tidy".into())
        .spawn(move || {
            let (mut n, mut bytes) = (0, 0);
            for (path, len) in removable(&current) {
                if std::fs::remove_file(&path).is_ok() {
                    n += 1;
                    bytes += len;
                }
            }
            if n > 0 {
                log::info!("pipeline cache: removed {n} old files, {bytes} bytes");
            }
        });
    if let Err(e) = spawned {
        log::debug!("pipeline cache: old files left ({e})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "wgpu_pipeline_cache_vulkan_4318_11794";
    const HOUR: u64 = 60 * 60;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("legaia-store-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_file_reads_back_and_a_damaged_one_does_not() {
        let d = dir("read");
        let file = d.join(file_name(KEY, 1));
        assert!(read(&file).data.is_none());
        let mut s = Stored::default();
        s.write(&file, b"driver data", false).unwrap();
        assert_eq!(read(&file).data.as_deref(), Some(&b"driver data"[..]));
        assert!(read(&file).has(b"driver data") && !read(&file).has(b"driver dat"));
        let whole = std::fs::read(&file).unwrap();
        assert_eq!(whole.len() as u64, file_len(b"driver data".len()));
        for bad in [
            &whole[..whole.len() - 1],
            &whole[..5],
            &[],
            // What an earlier version kept: the driver's data alone.
            b"\x20\0\0\0\x01\0\0\0 and forty more bytes of the driver's own",
        ] {
            std::fs::write(&file, bad).unwrap();
            assert!(read(&file).data.is_none());
        }
        let mut flipped = whole.clone();
        *flipped.last_mut().unwrap() ^= 1;
        std::fs::write(&file, flipped).unwrap();
        assert!(read(&file).data.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The limit follows the first full build, so a driver whose full set is
    /// large is not made to build it at every start.
    #[test]
    fn a_file_is_limited_by_its_first_full_build() {
        let head = |full| Header {
            full,
            ..Header::default()
        };
        assert_eq!(head(0).limit(), ALWAYS_ALLOWED);
        assert_eq!(head(7 << 20).limit(), ALWAYS_ALLOWED);
        assert_eq!(head(100 << 20).limit(), 400 << 20);
        let d = dir("limit");
        let file = d.join(file_name(KEY, 1));
        let mut s = Stored::default();
        s.write(&file, &[1; 10], false).unwrap();
        s.write(&file, &[1; 20], true).unwrap();
        s.write(&file, &[1; 30], true).unwrap();
        assert_eq!(read(&file).full, 20);
        s.write(&file, &vec![0; ALWAYS_ALLOWED as usize + 1], true)
            .unwrap();
        assert!(read(&file).data.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_belongs_to_its_shaders_or_to_its_adapter() {
        let new = file_name(KEY, 0xABC);
        let g = format!("{KEY}.0000000000000abc");
        assert_eq!(group(&new), g);
        assert_eq!(group(&format!("{g}.legaia-engine.ready")), g);
        assert_eq!(group(&format!("{KEY}.bin")), KEY);
        assert_eq!(group(&format!("{KEY}.legaia-engine.ready")), KEY);
        assert!(is_tmp(&format!("{g}.tmp12-0")));
        assert!(!is_tmp(&format!("{g}.tmp12")) && !is_tmp(&format!("{g}.tmp-0.ready")));
    }

    #[test]
    fn old_caches_and_orphans_go_and_a_running_writer_keeps_its_file() {
        let at = |h: u64| Duration::from_secs(h * HOUR);
        let cache = |n| file_name(KEY, n);
        let side = |n: u64, ext: &str| format!("{KEY}.{n:016x}.{ext}");
        let files = vec![
            (cache(1), 7 << 20, at(2000)),
            (cache(2), 7 << 20, at(1)),
            (cache(3), 7 << 20, at(2)),
            (cache(4), 7 << 20, at(3)),
            (cache(5), 7 << 20, at(4)),
            (side(1, "game.ready"), 100, at(2000)),
            (side(5, "game.ready"), 100, at(30)),
            (side(2, "game.ready"), 100, at(30)),
            // A first start under way, with no cache yet.
            (side(6, "warming"), 1, at(0)),
            (side(2, "tmp11-0"), 9, at(0)),
            (side(2, "tmp12-3"), 9, at(2)),
            (format!("{KEY}.bin"), 395 << 20, at(0)),
            (format!("{KEY}.game.ready"), 100, at(48)),
            (format!("{KEY}.tmp13-0"), 0, at(48)),
            ("gpu-guard.txt".into(), 50, at(9000)),
        ];
        let mut gone = plan(&files, &cache(1));
        gone.sort();
        let mut want = vec![
            cache(5),
            side(5, "game.ready"),
            side(2, "tmp12-3"),
            format!("{KEY}.bin"),
            format!("{KEY}.game.ready"),
            format!("{KEY}.tmp13-0"),
        ];
        want.sort();
        assert_eq!(gone, want);
        // Long unused.
        assert_eq!(plan(&[(cache(2), 1, at(1500))], &cache(1)), [cache(2)]);
    }

    /// Lists what a start would remove from a real directory and removes
    /// nothing: `LEGAIA_DIAG_PIPELINE_CACHE_DIR=<dir>`.
    #[test]
    fn list_what_a_start_would_remove() {
        let Some(d) = std::env::var_os("LEGAIA_DIAG_PIPELINE_CACHE_DIR") else {
            return;
        };
        for (path, len) in removable(&Path::new(&d).join(file_name(KEY, 0))) {
            println!("{len:>10} {}", path.display());
        }
    }
}

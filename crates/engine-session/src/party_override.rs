//! A pack's `party.toml` applied at boot: the heroes wear other models.
//!
//! The play-as-Delilas swap is the patcher's (`legaia_delilas_party`), and
//! it is written against a disc. The session runs it in memory and boots
//! from what it hands back; nothing is written to the player's disc.
//!
//! - **Native** ([`apply_party_image`]): over the whole disc image, every
//!   pass included, so the pack path is the patcher's `--delilas-party`
//!   down to the XA voice banks. The XA files the pass changed come back as
//!   an [`XaOverlay`] the audio staging reads in place of the disc's. The
//!   result is cached on disk by disc and party ([`PartyCache`]), so only
//!   the first boot pays for the pass.
//! - **Browser** ([`apply_party`]): over a disc assembled from the three
//!   files the page holds (`PROT.DAT`, `SCUS_942.54`, `CDNAME.TXT`), with
//!   `skip_xa`: every PROT edit lands, and the XA banks stay as on the disc.
//!   The play bundle does not link the pass: the page loads it as a module
//!   of its own (`legaia-web-party`) when a pack asks for a party, and hands
//!   the result to the runtime.
//!
//! The pass is the `party-override` feature; the types are always here.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[cfg(feature = "party-override")]
use anyhow::{Context, Result, bail};
#[cfg(feature = "party-override")]
use legaia_delilas_party::delilas_party::{
    CastRoutePolicy, DelilasMoveMode, DelilasPartyOptions, PartyMapping, Sibling,
    apply_delilas_party_with,
};
#[cfg(feature = "party-override")]
use legaia_delilas_party::delilas_voice_fx::ArtsVoiceMode;
#[cfg(feature = "party-override")]
use legaia_disc_patch::disc::{DiscPatcher, synth::synth_disc_files};
#[cfg(feature = "party-override")]
use legaia_expansion_format::party::{PartyMoves, PartySection, PartyVoice};
#[cfg(feature = "party-override")]
use sha2::{Digest, Sha256};

/// The boot files after the override.
#[derive(Debug, Clone)]
pub struct PartyFiles {
    pub prot: Vec<u8>,
    pub scus: Vec<u8>,
    /// What the swap did and left, one line each.
    pub notes: Vec<String>,
}

/// The XA files a native party pass rewrote, each as its raw 2352-byte
/// sectors, keyed by bare file name (`XA30.XA`, `crate::xa_banks::file_key`).
/// The audio staging reads a file here before the disc.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XaOverlay {
    pub files: BTreeMap<String, Vec<u8>>,
}

impl XaOverlay {
    /// The raw sectors of `key`'s file, when the pass rewrote it.
    pub fn file(&self, key: &str) -> Option<&[u8]> {
        self.files.get(key).map(Vec::as_slice)
    }
}

/// Everything a native boot takes from a party pass.
#[derive(Debug, Clone)]
pub struct PartyBoot {
    pub prot: Vec<u8>,
    pub scus: Vec<u8>,
    pub cdname: Option<String>,
    pub xa: XaOverlay,
    pub notes: Vec<String>,
}

#[cfg(feature = "party-override")]
/// The executable's name on the NA disc.
const SCUS: &str = "SCUS_942.54";

#[cfg(feature = "party-override")]
fn sibling(id: u16) -> Result<Sibling> {
    Ok(match id {
        162 => Sibling::Gi,
        163 => Sibling::Che,
        164 => Sibling::Lu,
        other => bail!("monster {other} is not a Delilas sibling"),
    })
}

#[cfg(feature = "party-override")]
fn voice(v: PartyVoice) -> ArtsVoiceMode {
    match v {
        PartyVoice::Original => ArtsVoiceMode::Original,
        PartyVoice::Adjusted => ArtsVoiceMode::Adjusted,
        PartyVoice::Removed => ArtsVoiceMode::Removed,
    }
}

#[cfg(feature = "party-override")]
/// Run the swap and the pack's names over `patcher`.
fn run_pass(patcher: &mut DiscPatcher, party: &PartySection, skip_xa: bool) -> Result<Vec<String>> {
    let worn = party
        .worn()
        .context("party.toml needs vahn, noa and gala each wearing a Delilas sibling")?;
    let mapping = PartyMapping {
        vahn: sibling(worn[0])?,
        noa: sibling(worn[1])?,
        gala: sibling(worn[2])?,
    };
    let report = apply_delilas_party_with(
        patcher,
        &mapping,
        if skip_xa {
            ArtsVoiceMode::Original
        } else {
            voice(party.arts_voice)
        },
        match party.moves {
            PartyMoves::Hybrid => DelilasMoveMode::Hybrid,
            PartyMoves::Delilas => DelilasMoveMode::Delilas,
        },
        CastRoutePolicy::Install,
        DelilasPartyOptions {
            keep_che_hammer: party.che_hammer,
            skip_xa,
        },
    )
    .context("the party swap")?;
    let mut notes = report.notes;
    if skip_xa && party.arts_voice != PartyVoice::Original {
        notes.push(
            "arts_voice: needs the XA banks, which this boot does not hold; retail shouts".into(),
        );
    }
    // Names the pack sets in place of the siblings' (the new-game template's
    // 10-byte fields, as the swap writes them).
    let names = party.names();
    if names.iter().any(Option::is_some) {
        let exe = patcher.read_named_file(SCUS).context("SCUS_942.54")?;
        let tmpl = legaia_game_tables::new_game::party_template_file_offset(&exe)
            .context("the starting-party template")? as u64;
        for (slot, name) in names.iter().enumerate() {
            let Some(name) = name else { continue };
            let mut field = vec![0u8; legaia_game_tables::new_game::NAME_LEN];
            let n = name.len().min(field.len() - 1);
            field[..n].copy_from_slice(&name.as_bytes()[..n]);
            let off = tmpl + (slot * legaia_game_tables::new_game::RECORD_STRIDE) as u64 + 16;
            patcher.patch_named_file(SCUS, off, &field)?;
            notes.push(format!("slot {slot}: new-game name {name:?}"));
        }
    }
    Ok(notes)
}

#[cfg(feature = "party-override")]
/// Apply `party` to the boot files the browser holds (`skip_xa`). `party`
/// must have passed the validator (three heroes, each wearing a distinct
/// sibling).
pub fn apply_party(
    prot: Vec<u8>,
    scus: Vec<u8>,
    cdname: Option<&str>,
    party: &PartySection,
) -> Result<PartyFiles> {
    let mut files: Vec<(&str, &[u8])> = vec![(SCUS, &scus)];
    if let Some(c) = cdname {
        files.push(("CDNAME.TXT", c.as_bytes()));
    }
    // PROT.DAT last: a relayout grows it into the end of the disc.
    files.push(("PROT.DAT", &prot));
    let image = synth_disc_files(&files);
    drop(prot);
    let mut patcher = DiscPatcher::open(image).context("the in-memory boot disc")?;
    let notes = run_pass(&mut patcher, party, true)?;
    let prot = patcher
        .read_named_file("PROT.DAT")
        .context("PROT.DAT after the swap")?;
    let scus = patcher
        .read_named_file(SCUS)
        .context("SCUS after the swap")?;
    Ok(PartyFiles { prot, scus, notes })
}

#[cfg(feature = "party-override")]
/// The raw sectors of every XA file on `image`, keyed by bare file name.
fn xa_files(image: &[u8]) -> BTreeMap<String, (u32, u32)> {
    psx_iso::image::walk_iso_source(image)
        .into_iter()
        .filter(|f| crate::xa_banks::clip_slot_of(&f.path).is_some())
        .map(|f| {
            let sectors = f.size.div_ceil(psx_iso::raw::USER_DATA_SIZE as u32);
            (crate::xa_banks::file_key(&f.path), (f.lba, sectors))
        })
        .collect()
}

#[cfg(feature = "party-override")]
fn raw_span(image: &[u8], lba: u32, sectors: u32) -> &[u8] {
    const RAW: usize = psx_iso::raw::SECTOR_SIZE;
    let a = (lba as usize * RAW).min(image.len());
    let b = ((lba + sectors) as usize * RAW).min(image.len());
    &image[a..b]
}

#[cfg(feature = "party-override")]
/// Apply `party` to a whole disc image, every pass included: the boot files
/// and the XA files the pass rewrote.
pub fn apply_party_image(image: Vec<u8>, party: &PartySection) -> Result<PartyBoot> {
    // Each XA file's digest before the pass: what changed is what the
    // overlay carries (the pass may move a file, by growing PROT.DAT).
    let before: BTreeMap<String, [u8; 32]> = xa_files(&image)
        .into_iter()
        .map(|(k, (lba, n))| (k, Sha256::digest(raw_span(&image, lba, n)).into()))
        .collect();
    let cdname = psx_iso::image::extract_cdname_txt(&image);
    let mut patcher = DiscPatcher::open(image).context("the disc image")?;
    let notes = run_pass(&mut patcher, party, false)?;
    let after = patcher.image();
    let mut xa = XaOverlay::default();
    for (k, (lba, n)) in xa_files(after) {
        let bytes = raw_span(after, lba, n);
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        if before.get(&k) != Some(&digest) {
            xa.files.insert(k, bytes.to_vec());
        }
    }
    let prot = patcher
        .read_named_file("PROT.DAT")
        .context("PROT.DAT after the swap")?;
    let scus = patcher
        .read_named_file(SCUS)
        .context("SCUS after the swap")?;
    Ok(PartyBoot {
        prot,
        scus,
        cdname,
        xa,
        notes,
    })
}

#[cfg(feature = "party-override")]
/// The on-disk cache of native party passes: one directory per disc and
/// party (`<root>/<key>/`), holding the rewritten `PROT.DAT`, executable and
/// XA files. The key hashes the whole disc image and the party section with
/// the engine version, so another disc, an edited `party.toml` or a new
/// engine never reads a stale pass. The files are the player's own disc,
/// rewritten, on the player's own machine; the newest
/// [`PartyCache::KEEP`] entries are kept.
pub struct PartyCache {
    pub root: PathBuf,
}

#[cfg(feature = "party-override")]
impl PartyCache {
    /// Entries kept; older ones are removed when a new one is stored.
    pub const KEEP: usize = 2;

    /// The cache key for `image` booted with `party`.
    pub fn key(image: &[u8], party: &PartySection) -> String {
        let disc = Sha256::digest(image);
        let mut h = Sha256::new();
        h.update(disc);
        h.update(toml::to_string(party).unwrap_or_default().as_bytes());
        h.update(legaia_expansion_format::manifest::ENGINE_VERSION.as_bytes());
        h.finalize()[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// The pass stored under `key`, when it is there whole.
    pub fn load(&self, key: &str) -> Option<PartyBoot> {
        let dir = self.root.join(key);
        let prot = std::fs::read(dir.join("PROT.DAT")).ok()?;
        let scus = std::fs::read(dir.join(SCUS)).ok()?;
        let cdname = std::fs::read_to_string(dir.join("CDNAME.TXT")).ok();
        let notes = std::fs::read_to_string(dir.join("notes.txt")).ok()?;
        let mut xa = XaOverlay::default();
        if let Ok(rd) = std::fs::read_dir(dir.join("xa")) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                xa.files.insert(name, std::fs::read(e.path()).ok()?);
            }
        }
        Some(PartyBoot {
            prot,
            scus,
            cdname,
            xa,
            notes: notes.lines().map(str::to_string).collect(),
        })
    }

    /// Store `boot` under `key` (written beside, then renamed into place, so
    /// a half-written entry is never loaded), and prune old entries.
    pub fn store(&self, key: &str, boot: &PartyBoot) -> Result<()> {
        let tmp = self.root.join(format!(".{key}.tmp"));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("xa"))?;
        std::fs::write(tmp.join("PROT.DAT"), &boot.prot)?;
        std::fs::write(tmp.join(SCUS), &boot.scus)?;
        if let Some(c) = &boot.cdname {
            std::fs::write(tmp.join("CDNAME.TXT"), c)?;
        }
        for (name, bytes) in &boot.xa.files {
            std::fs::write(tmp.join("xa").join(name), bytes)?;
        }
        std::fs::write(tmp.join("notes.txt"), boot.notes.join("\n"))?;
        let dest = self.root.join(key);
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::rename(&tmp, &dest)?;
        self.prune();
        Ok(())
    }

    fn prune(&self) {
        let Ok(rd) = std::fs::read_dir(&self.root) else {
            return;
        };
        let mut dirs: Vec<(std::time::SystemTime, PathBuf)> = rd
            .flatten()
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        dirs.sort_by_key(|d| std::cmp::Reverse(d.0));
        for (_, d) in dirs.into_iter().skip(Self::KEEP) {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// The pass for `image` and `party`: from the cache when it is there,
    /// else run and stored. The second value says whether it was cached.
    pub fn get_or_apply(&self, image: Vec<u8>, party: &PartySection) -> Result<(PartyBoot, bool)> {
        let key = Self::key(&image, party);
        if let Some(b) = self.load(&key) {
            return Ok((b, true));
        }
        let boot = apply_party_image(image, party)?;
        if let Err(e) = self.store(&key, &boot) {
            log::warn!("party.toml: the pass was not cached ({e:#})");
        }
        Ok((boot, false))
    }

    /// A boot in this many reads the whole image again and checks the fast
    /// key's answer against its hash ([`Self::get_or_apply_path`]).
    pub const FULL_CHECK_EVERY: u32 = 16;

    /// The index from fast keys to full keys, beside the entries (a dot
    /// file, so [`Self::prune`] leaves it be).
    const FAST_INDEX: &'static str = ".fast-keys.tsv";

    /// The fast key for the disc at `path` booted with `party`: its path,
    /// size and modification time instead of its bytes, so a cached boot
    /// need not read and hash a whole disc image.
    pub fn fast_key(path: &Path, meta: &std::fs::Metadata, party: &PartySection) -> String {
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        let canon = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let mut h = Sha256::new();
        h.update(canon.to_string_lossy().as_bytes());
        h.update(meta.len().to_le_bytes());
        h.update(mtime.to_le_bytes());
        h.update(toml::to_string(party).unwrap_or_default().as_bytes());
        h.update(legaia_expansion_format::manifest::ENGINE_VERSION.as_bytes());
        h.finalize()[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// `fast key -> (full key, fast hits since the last full check)`.
    fn read_fast_index(&self) -> BTreeMap<String, (String, u32)> {
        let text = std::fs::read_to_string(self.root.join(Self::FAST_INDEX)).unwrap_or_default();
        text.lines()
            .filter_map(|l| {
                let mut f = l.split('\t');
                let fast = f.next()?.to_string();
                let full = f.next()?.to_string();
                let hits = f.next()?.parse().ok()?;
                Some((fast, (full, hits)))
            })
            .collect()
    }

    /// Write the index back, keeping the rows whose entry is still there.
    fn write_fast_index(&self, index: &BTreeMap<String, (String, u32)>) {
        let text: String = index
            .iter()
            .filter(|(_, (full, _))| self.root.join(full).is_dir())
            .map(|(fast, (full, hits))| format!("{fast}\t{full}\t{hits}\n"))
            .collect();
        if std::fs::create_dir_all(&self.root).is_ok() {
            let _ = std::fs::write(self.root.join(Self::FAST_INDEX), text);
        }
    }

    /// The pass for the disc image at `path` booted with `party`, read off
    /// the disc only when it must be: a cached boot is found by the fast key
    /// ([`Self::fast_key`]) without reading the image, and one boot in
    /// [`Self::FULL_CHECK_EVERY`] (and every boot the fast key does not
    /// know) reads and hashes it, so an image changed under the same size
    /// and time is caught. The second value says whether it was cached.
    pub fn get_or_apply_path(
        &self,
        path: &Path,
        party: &PartySection,
    ) -> Result<(PartyBoot, bool)> {
        self.get_or_apply_path_with(path, party, apply_party_image)
            .map(|(b, how)| (b, how != CacheUse::Miss))
    }

    fn get_or_apply_path_with(
        &self,
        path: &Path,
        party: &PartySection,
        apply: impl FnOnce(Vec<u8>, &PartySection) -> Result<PartyBoot>,
    ) -> Result<(PartyBoot, CacheUse)> {
        let meta = std::fs::metadata(path)
            .with_context(|| format!("read disc image {}", path.display()))?;
        let fast = Self::fast_key(path, &meta, party);
        let mut index = self.read_fast_index();
        if let Some((full, hits)) = index.get(&fast).cloned()
            && hits + 1 < Self::FULL_CHECK_EVERY
            && let Some(b) = self.load(&full)
        {
            index.insert(fast, (full, hits + 1));
            self.write_fast_index(&index);
            return Ok((b, CacheUse::Fast));
        }
        let image =
            std::fs::read(path).with_context(|| format!("read disc image {}", path.display()))?;
        let full = Self::key(&image, party);
        let out = match self.load(&full) {
            Some(b) => (b, CacheUse::Full),
            None => {
                let boot = apply(image, party)?;
                if let Err(e) = self.store(&full, &boot) {
                    log::warn!("party.toml: the pass was not cached ({e:#})");
                }
                (boot, CacheUse::Miss)
            }
        };
        index.insert(fast, (full, 0));
        self.write_fast_index(&index);
        Ok(out)
    }
}

/// How [`PartyCache::get_or_apply_path`] found a pass.
#[cfg(feature = "party-override")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CacheUse {
    /// By the fast key, the image not read.
    Fast,
    /// By the image's hash.
    Full,
    /// Not cached: the pass ran.
    Miss,
}

#[cfg(all(test, feature = "party-override"))]
mod cache_tests {
    use super::*;

    /// A boot the fast key knows reads no image; one in
    /// `FULL_CHECK_EVERY` reads and hashes it again; a changed image (new
    /// size or time) misses the fast key and is hashed.
    #[test]
    fn the_fast_key_skips_the_image_with_a_periodic_full_check() {
        let dir = std::env::temp_dir().join(format!("legaia-party-fast-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let disc = dir.join("disc.bin");
        std::fs::write(&disc, b"a disc image").unwrap();
        let cache = PartyCache {
            root: dir.join("cache"),
        };
        let party = PartySection::default();
        let fake = |image: Vec<u8>, _: &PartySection| {
            Ok(PartyBoot {
                prot: image,
                scus: b"exe".to_vec(),
                cdname: None,
                xa: XaOverlay::default(),
                notes: vec!["ran".into()],
            })
        };
        let never = |_: Vec<u8>, _: &PartySection| -> Result<PartyBoot> { bail!("ran again") };
        let (b, how) = cache.get_or_apply_path_with(&disc, &party, fake).unwrap();
        assert_eq!(
            (b.prot.as_slice(), how),
            (&b"a disc image"[..], CacheUse::Miss)
        );
        let mut uses = Vec::new();
        for _ in 0..PartyCache::FULL_CHECK_EVERY {
            let (b, how) = cache.get_or_apply_path_with(&disc, &party, never).unwrap();
            assert_eq!(b.prot, b"a disc image");
            uses.push(how);
        }
        let fulls = uses.iter().filter(|u| **u == CacheUse::Full).count();
        assert_eq!(fulls, 1, "one full check in the run: {uses:?}");
        assert_eq!(uses[0], CacheUse::Fast);
        // Another image under the same path: a new size misses the fast
        // key, and the hash finds no entry, so the pass runs.
        std::fs::write(&disc, b"another disc image").unwrap();
        let (b, how) = cache.get_or_apply_path_with(&disc, &party, fake).unwrap();
        assert_eq!(
            (b.prot.as_slice(), how),
            (&b"another disc image"[..], CacheUse::Miss)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Where a native host keeps its party cache: `<data dir>/party-cache`.
pub fn cache_dir_in(data_dir: &Path) -> PathBuf {
    data_dir.join("party-cache")
}

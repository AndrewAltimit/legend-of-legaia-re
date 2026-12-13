//! Relocation maps: another build's executable and overlays presented in
//! `SCUS_942.54` coordinates.
//!
//! The French, German and Italian executables are the USA program re-linked:
//! the same routines and tables in the same order, with code and strings
//! inserted along the way, so a table sits a few hundred to a few thousand
//! bytes further on and the distance changes from one table to the next. No
//! single shift maps one build onto another, but a list of runs does - "these
//! `len` bytes at USA offset `usa` sit at offset `other` in this build" - and
//! such a list holds addresses only, so it can be committed.
//!
//! [`align`] measures the runs from the two images (it needs both discs).
//! [`BuildMap`] is the committed result for one build, and its two views are
//! what the engine reads:
//!
//! - [`BuildMap::usa_view_of_exe`] lays the build's executable out at the USA
//!   addresses, so every reader that takes a table at a fixed `SCUS_942.54`
//!   virtual address reads this build's copy of that table. The build's own
//!   image follows the USA-shaped one, and every pointer in the data segment
//!   is moved to point into that copy, so a string pointer still reaches the
//!   build's (longer or shorter) string.
//! - [`BuildMap::usa_view_of_entry`] does the layout half for a `PROT.DAT`
//!   entry whose contents moved (the field, battle and menu overlays among
//!   them).
//!
//! What a view cannot give: bytes the USA build has and this one lacks (they
//! read as zero), and anything a reader recognises by a USA *code* address -
//! a `jal` target or a `lui`/`addiu` pair in an overlay still names this
//! build's address. `docs/reference/pal-builds.md` lists what that leaves.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use anyhow::{Context, Result, bail};

use crate::disc_version::DiscVersion;

/// Size of a `PS-X EXE` header; the body follows it.
pub const EXE_HEADER: usize = 0x800;
/// Load address of every build's executable.
pub const EXE_LOAD_VA: u32 = 0x8001_0000;
/// Body length of `SCUS_942.54` (its header's `t_size`).
pub const USA_EXE_BODY: usize = 0x6_B800;

/// `len` bytes at `usa` in the USA image are at `other` in the other build's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seg {
    pub usa: u32,
    pub len: u32,
    pub other: u32,
}

/// The runs of one image (the executable's body, or one `PROT.DAT` entry).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BlobMap {
    /// Length of the USA image.
    pub usa_len: u32,
    /// Length of the other build's image.
    pub other_len: u32,
    /// Runs, ascending and disjoint on both sides.
    pub segs: Vec<Seg>,
    /// Ranges copied over the laid-out view afterwards: a USA table whose
    /// *role* is played by a different table on the other build.
    pub aliases: Vec<Seg>,
}

impl BlobMap {
    /// `true` when the two images are laid out identically, so the other
    /// build's bytes can be read at USA offsets as they are.
    pub fn is_identity(&self) -> bool {
        self.aliases.is_empty()
            && self.usa_len == self.other_len
            && self.segs.iter().all(|s| s.usa == s.other)
    }

    /// Where USA offset `usa` sits in the other build, when a run covers it.
    pub fn to_other(&self, usa: u32) -> Option<u32> {
        self.aliases
            .iter()
            .chain(&self.segs)
            .find(|s| (s.usa..s.usa + s.len).contains(&usa))
            .map(|s| s.other + (usa - s.usa))
    }

    /// The other build's image laid out at USA offsets. Bytes no run covers
    /// are zero.
    pub fn lay_out(&self, other: &[u8]) -> Vec<u8> {
        let mut out = vec![0u8; self.usa_len as usize];
        for s in self.segs.iter().chain(&self.aliases) {
            let (u, o, n) = (s.usa as usize, s.other as usize, s.len as usize);
            let n = n
                .min(out.len().saturating_sub(u))
                .min(other.len().saturating_sub(o));
            out[u..u + n].copy_from_slice(&other[o..o + n]);
        }
        out
    }

    /// Bytes of the USA image a run covers.
    pub fn covered(&self) -> u32 {
        self.segs.iter().map(|s| s.len).sum()
    }
}

/// One build's map onto USA coordinates.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BuildMap {
    /// Boot executable of the mapped build.
    pub executable: String,
    /// The executable's body (offsets are past the `0x800` header).
    pub exe: BlobMap,
    /// Body offset where the USA executable's data segment starts (past its
    /// last routine).
    pub usa_data_start: u32,
    /// The same boundary in the other build.
    pub other_data_start: u32,
    /// `PROT.DAT` entries whose layout differs, by extraction index. An entry
    /// that is absent reads the same at USA offsets on both builds.
    pub entries: BTreeMap<u32, BlobMap>,
}

const MAGIC: &str = "legaia-build-map 1";

impl BuildMap {
    /// The committed map for `version`, when one has been measured.
    pub fn for_version(version: DiscVersion) -> Option<&'static BuildMap> {
        static MAPS: OnceLock<HashMap<DiscVersion, BuildMap>> = OnceLock::new();
        MAPS.get_or_init(|| {
            let mut m = HashMap::new();
            for (v, text) in [
                (
                    DiscVersion::France,
                    include_str!("../data/build-map/SCES_019.44.map"),
                ),
                (
                    DiscVersion::Germany,
                    include_str!("../data/build-map/SCES_019.45.map"),
                ),
                (
                    DiscVersion::Italy,
                    include_str!("../data/build-map/SCES_019.46.map"),
                ),
            ] {
                if let Ok(map) = BuildMap::parse(text) {
                    m.insert(v, map);
                }
            }
            m
        })
        .get(&version)
    }

    /// Measure a map from the two builds' executables and the `PROT.DAT`
    /// entries that differ between them (`(index, usa bytes, other bytes)`).
    pub fn measure<'a>(
        executable: &str,
        usa_exe: &[u8],
        other_exe: &[u8],
        entries: impl IntoIterator<Item = (u32, &'a [u8], &'a [u8])>,
    ) -> Result<Self> {
        if usa_exe.len() < EXE_HEADER || other_exe.len() < EXE_HEADER {
            bail!("an executable is shorter than its header");
        }
        let (ub, ob) = (&usa_exe[EXE_HEADER..], &other_exe[EXE_HEADER..]);
        let mut map = BuildMap {
            executable: executable.to_string(),
            exe: align(ub, ob),
            usa_data_start: text_end(ub),
            other_data_start: text_end(ob),
            entries: BTreeMap::new(),
        };
        for (idx, u, o) in entries {
            let m = align(u, o);
            if !m.is_identity() {
                map.entries.insert(idx, m);
            }
        }
        Ok(map)
    }

    /// The map as text: one header line per image, one `s usa len other` line
    /// per run, all hex.
    pub fn to_text(&self) -> String {
        use std::fmt::Write;
        let mut t = String::new();
        let _ = writeln!(t, "{MAGIC}");
        let _ = writeln!(t, "build {}", self.executable);
        let blob = |t: &mut String, b: &BlobMap| {
            for (tag, list) in [("s", &b.segs), ("alias", &b.aliases)] {
                for s in list {
                    let _ = writeln!(t, "{tag} {:x} {:x} {:x}", s.usa, s.len, s.other);
                }
            }
        };
        let _ = writeln!(
            t,
            "exe {:x} {:x} {:x} {:x}",
            self.exe.usa_len, self.exe.other_len, self.usa_data_start, self.other_data_start
        );
        blob(&mut t, &self.exe);
        for (idx, b) in &self.entries {
            let _ = writeln!(t, "entry {idx} {:x} {:x}", b.usa_len, b.other_len);
            blob(&mut t, b);
        }
        t
    }

    /// Parse [`Self::to_text`]'s format. `#` starts a comment.
    pub fn parse(text: &str) -> Result<Self> {
        let mut lines = text
            .lines()
            .map(|l| l.split('#').next().unwrap_or("").trim())
            .filter(|l| !l.is_empty());
        if lines.next() != Some(MAGIC) {
            bail!("not a build map (expected `{MAGIC}`)");
        }
        let hex = |s: &str| u32::from_str_radix(s, 16).with_context(|| format!("bad hex `{s}`"));
        let mut map = BuildMap::default();
        // `None` until the `exe` line; then the entry being filled.
        let mut current: Option<Option<u32>> = None;
        for line in lines {
            let f: Vec<&str> = line.split_whitespace().collect();
            match (f[0], f.len()) {
                ("build", 2) => map.executable = f[1].to_string(),
                ("exe", 5) => {
                    map.exe.usa_len = hex(f[1])?;
                    map.exe.other_len = hex(f[2])?;
                    map.usa_data_start = hex(f[3])?;
                    map.other_data_start = hex(f[4])?;
                    current = Some(None);
                }
                ("entry", 4) => {
                    let idx: u32 = f[1]
                        .parse()
                        .with_context(|| format!("bad index `{}`", f[1]))?;
                    map.entries.insert(
                        idx,
                        BlobMap {
                            usa_len: hex(f[2])?,
                            other_len: hex(f[3])?,
                            ..Default::default()
                        },
                    );
                    current = Some(Some(idx));
                }
                ("s" | "alias", 4) => {
                    let seg = Seg {
                        usa: hex(f[1])?,
                        len: hex(f[2])?,
                        other: hex(f[3])?,
                    };
                    let blob = match current {
                        Some(None) => &mut map.exe,
                        Some(Some(idx)) => map.entries.get_mut(&idx).expect("inserted above"),
                        None => bail!("a run before any image: `{line}`"),
                    };
                    if seg
                        .usa
                        .checked_add(seg.len)
                        .is_none_or(|e| e > blob.usa_len)
                        || seg
                            .other
                            .checked_add(seg.len)
                            .is_none_or(|e| e > blob.other_len)
                    {
                        bail!("a run past its image: `{line}`");
                    }
                    if f[0] == "s" {
                        blob.segs.push(seg);
                    } else {
                        blob.aliases.push(seg);
                    }
                }
                _ => bail!("unreadable build-map line `{line}`"),
            }
        }
        if current.is_none() {
            bail!("build map has no `exe` line");
        }
        Ok(map)
    }

    /// The other build's executable in USA coordinates: its own header (with
    /// `t_size` grown to the whole view), its body laid out at the USA
    /// offsets, then its body as it is. Data-segment
    /// pointers into the image are moved into that trailing copy
    /// ([`Self::pointer_shift`]), in both halves, so following one always
    /// reads the build's own bytes.
    ///
    /// `None` when `other_exe` is not the image the map was measured from (by
    /// length).
    pub fn usa_view_of_exe(&self, other_exe: &[u8]) -> Option<Vec<u8>> {
        if !other_exe.starts_with(b"PS-X EXE")
            || other_exe.len() != EXE_HEADER + self.exe.other_len as usize
        {
            return None;
        }
        let mut body = other_exe[EXE_HEADER..].to_vec();
        let end = EXE_LOAD_VA + self.exe.other_len;
        let start = (self.other_data_start as usize) & !3;
        for w in body[start..].as_chunks_mut::<4>().0 {
            let v = u32::from_le_bytes(*w);
            if (EXE_LOAD_VA..end).contains(&v) {
                w.copy_from_slice(&(v + self.pointer_shift()).to_le_bytes());
            }
        }
        let mut out = Vec::with_capacity(EXE_HEADER + self.exe.usa_len as usize + body.len());
        out.extend_from_slice(&other_exe[..EXE_HEADER]);
        out.extend_from_slice(&self.exe.lay_out(&body));
        out.extend_from_slice(&body);
        // The header's `t_size` covers both halves: readers bound a pointer
        // by it before following one.
        let t_size = (out.len() - EXE_HEADER) as u32;
        out[0x1C..0x20].copy_from_slice(&t_size.to_le_bytes());
        Some(out)
    }

    /// What [`Self::usa_view_of_exe`] adds to a data pointer: the distance
    /// from the build's own image to its copy behind the USA-shaped one.
    pub fn pointer_shift(&self) -> u32 {
        self.exe.usa_len
    }

    /// `PROT.DAT` entry `idx` laid out at USA offsets, when its layout differs
    /// on this build. `None` for an entry to read as it is.
    pub fn usa_view_of_entry(&self, idx: u32, other: &[u8]) -> Option<Vec<u8>> {
        let m = self.entries.get(&idx)?;
        (other.len() == m.other_len as usize).then(|| m.lay_out(other))
    }
}

/// The executable a `SCUS_942.54` reader should be handed for the disc whose
/// files `read` reads by name: the USA executable itself on the USA disc, and
/// on a build with a measured map its own executable in USA coordinates
/// ([`BuildMap::usa_view_of_exe`]). An error names the build when nothing
/// maps it.
pub fn usa_executable(read: &dyn Fn(&str) -> Result<Vec<u8>>) -> Result<Vec<u8>> {
    use crate::disc_version::USA_EXECUTABLE;
    let version = read("SYSTEM.CNF")
        .ok()
        .and_then(|cnf| DiscVersion::from_system_cnf(&cnf));
    match version {
        None | Some(DiscVersion::Usa) => read(USA_EXECUTABLE),
        Some(v) => {
            let map = BuildMap::for_version(v).with_context(|| {
                format!(
                    "this is the {} release ({}); no relocation map onto {USA_EXECUTABLE} is \
                     measured for it",
                    v.name(),
                    v.executable()
                )
            })?;
            let own = read(v.executable())?;
            map.usa_view_of_exe(&own).with_context(|| {
                format!(
                    "{} is not the image its relocation map was measured from (a patched or \
                     damaged copy)",
                    v.executable()
                )
            })
        }
    }
}

/// Offset just past the last `jr ra` and its delay slot: where the text
/// section ends and the data section starts.
fn text_end(body: &[u8]) -> u32 {
    const JR_RA: u32 = 0x03E0_0008;
    let last = body
        .as_chunks::<4>()
        .0
        .iter()
        .rposition(|w| u32::from_le_bytes(*w) == JR_RA)
        .unwrap_or(0);
    ((last + 2) * 4).min(body.len()) as u32
}

/// A word with what a re-link changes masked out: jump targets, the
/// immediates of the instructions that form addresses, and pointer-shaped
/// data words.
fn mask(w: u32) -> u32 {
    let op = w >> 26;
    if op == 2 || op == 3 {
        return op << 26;
    }
    if (0x8001..=0x8008).contains(&(w >> 16)) || (0x801C..=0x801F).contains(&(w >> 16)) {
        return 0x8000_0000;
    }
    // addiu / ori / lui and the loads and stores.
    if matches!(op, 9 | 13 | 15) || (32..=46).contains(&op) {
        return w & 0xFFFF_0000;
    }
    w
}

/// Words per anchor.
const GRAM: usize = 6;

/// Measure how `other` lays out the contents of `usa`: unique runs of
/// [`GRAM`] masked words common to both anchor the alignment, the longest
/// in-order chain of anchors is kept, and each anchor grows over the words
/// around it that still agree.
///
/// A stretch of zero words between two runs goes to the later one: padding
/// follows a table, and a table may open with zeros.
pub fn align(usa: &[u8], other: &[u8]) -> BlobMap {
    let words = |b: &[u8]| -> Vec<u32> {
        b.as_chunks::<4>()
            .0
            .iter()
            .map(|w| mask(u32::from_le_bytes(*w)))
            .collect()
    };
    let (a, b) = (words(usa), words(other));
    let mut map = BlobMap {
        usa_len: usa.len() as u32,
        other_len: other.len() as u32,
        ..Default::default()
    };
    if a == b {
        if !a.is_empty() {
            map.segs.push(Seg {
                usa: 0,
                len: (a.len() * 4) as u32,
                other: 0,
            });
        }
        return map;
    }
    // Unique grams on each side; `usize::MAX` marks a repeated one.
    let grams = |m: &[u32]| -> HashMap<[u32; GRAM], usize> {
        let mut d: HashMap<[u32; GRAM], usize> = HashMap::new();
        for i in 0..m.len().saturating_sub(GRAM) {
            let g: [u32; GRAM] = m[i..i + GRAM].try_into().expect("GRAM words");
            let mut distinct = g.to_vec();
            distinct.sort_unstable();
            distinct.dedup();
            if distinct.len() <= 2 {
                continue;
            }
            d.entry(g).and_modify(|e| *e = usize::MAX).or_insert(i);
        }
        d
    };
    let (ga, gb) = (grams(&a), grams(&b));
    let mut pairs: Vec<(usize, usize)> = ga
        .iter()
        .filter(|(_, i)| **i != usize::MAX)
        .filter_map(|(g, &i)| match gb.get(g) {
            Some(&j) if j != usize::MAX => Some((i, j)),
            _ => None,
        })
        .collect();
    pairs.sort_unstable();
    // Longest chain increasing on both sides.
    let mut tails: Vec<usize> = Vec::new();
    let mut tail_idx: Vec<usize> = Vec::new();
    let mut prev: Vec<Option<usize>> = vec![None; pairs.len()];
    for (i, &(_, j)) in pairs.iter().enumerate() {
        let k = tails.partition_point(|&t| t < j);
        if k == tails.len() {
            tails.push(j);
            tail_idx.push(i);
        } else {
            tails[k] = j;
            tail_idx[k] = i;
        }
        prev[i] = (k > 0).then(|| tail_idx[k - 1]);
    }
    let mut chain = Vec::new();
    let mut at = tail_idx.last().copied();
    while let Some(i) = at {
        chain.push(pairs[i]);
        at = prev[i];
    }
    chain.reverse();
    // Anchors of one distance, in order, are one run (the words between them
    // that differ changed in place). `(start, end, a -> b distance)` in words.
    let mut runs: Vec<(usize, usize, isize)> = Vec::new();
    for (i, j) in chain {
        let d = j as isize - i as isize;
        match runs.last_mut() {
            Some(r) if r.2 == d => r.1 = i + GRAM,
            Some(r) if i < r.1 || (j as isize) < r.1 as isize + r.2 => {}
            _ => runs.push((i, i + GRAM, d)),
        }
    }
    let agree = |x: usize, d: isize| -> bool {
        let y = x as isize + d;
        y >= 0 && (y as usize) < b.len() && a[x] == b[y as usize]
    };
    for k in 0..runs.len() {
        // Forward over agreeing words, stopping at a zero word.
        let (hi_a, hi_b) = match runs.get(k + 1) {
            Some(n) => (n.0, n.0 as isize + n.2),
            None => (a.len(), b.len() as isize),
        };
        let d = runs[k].2;
        let mut e = runs[k].1;
        while e < hi_a && (e as isize + d) < hi_b && a[e] != 0 && agree(e, d) {
            e += 1;
        }
        runs[k].1 = e;
        // The next run backward, zeros included, down to this one's end.
        if let Some(&(ns, _, nd)) = runs.get(k + 1) {
            let mut s = ns;
            while s > e && (s as isize - 1 + nd) >= e as isize + d && agree(s - 1, nd) {
                s -= 1;
            }
            runs[k + 1].0 = s;
        }
    }
    if let Some(first) = runs.first_mut() {
        let d = first.2;
        let mut s = first.0;
        while s > 0 && agree(s - 1, d) {
            s -= 1;
        }
        first.0 = s;
    }
    map.segs = runs
        .into_iter()
        .map(|(s, e, d)| Seg {
            usa: (s * 4) as u32,
            len: ((e - s) * 4) as u32,
            other: ((s as isize + d) * 4) as u32,
        })
        .collect();
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic image: distinct words, so every gram is unique.
    fn image(seed: u32, words: usize) -> Vec<u8> {
        (0..words as u32)
            .flat_map(|i| {
                let w = (i + 1).wrapping_mul(0x9E37_79B1) ^ seed.wrapping_mul(0x85EB_CA6B);
                ((w & 0x00FF_FFFF) | 0x0100_0000).to_le_bytes()
            })
            .collect()
    }

    #[test]
    fn an_insertion_makes_two_runs() {
        let usa = image(1, 400);
        let mut other = usa[..400].to_vec();
        other.extend_from_slice(&image(2, 30));
        other.extend_from_slice(&usa[400..]);
        let m = align(&usa, &other);
        assert_eq!(m.segs.len(), 2, "{:?}", m.segs);
        assert_eq!(
            m.segs[0],
            Seg {
                usa: 0,
                len: 400,
                other: 0
            }
        );
        assert_eq!(m.segs[1].usa, 400);
        assert_eq!(m.segs[1].other, 400 + 120);
        assert_eq!(m.covered(), usa.len() as u32);
        assert_eq!(m.lay_out(&other), usa);
        assert_eq!(m.to_other(404), Some(524));
        assert!(!m.is_identity());
    }

    #[test]
    fn equal_images_are_the_identity() {
        let usa = image(3, 64);
        assert!(align(&usa, &usa).is_identity());
    }

    #[test]
    fn the_text_form_round_trips() {
        let usa = image(1, 400);
        let mut other = image(9, 8);
        other.extend_from_slice(&usa);
        let mut exe_u = vec![0u8; EXE_HEADER];
        exe_u.extend_from_slice(&usa);
        let mut exe_o = vec![0u8; EXE_HEADER];
        exe_o.extend_from_slice(&other);
        let mut map =
            BuildMap::measure("SCES_000.00", &exe_u, &exe_o, [(7, &usa[..], &other[..])]).unwrap();
        map.exe.aliases.push(Seg {
            usa: 8,
            len: 4,
            other: 0,
        });
        assert_eq!(map.entries.len(), 1);
        let back = BuildMap::parse(&map.to_text()).unwrap();
        assert_eq!(back, map);
        assert!(BuildMap::parse("nonsense").is_err());
        assert!(BuildMap::parse("legaia-build-map 1\nexe 10 10 0 0\ns 8 10 0\n").is_err());
    }

    /// A data pointer follows the build's own bytes into the trailing copy.
    #[test]
    fn the_view_moves_data_pointers_into_the_own_copy() {
        let mut usa = image(1, 300);
        let mut other = usa.clone();
        // `jr ra` + delay slot, then a data segment holding one pointer.
        for img in [&mut usa, &mut other] {
            img[400..404].copy_from_slice(&0x03E0_0008u32.to_le_bytes());
        }
        let extra = image(5, 10);
        other.splice(0..0, extra.iter().copied());
        let ptr_at = 800 + 40;
        other[ptr_at..ptr_at + 4].copy_from_slice(&(EXE_LOAD_VA + 0x10).to_le_bytes());
        let hdr = {
            let mut h = vec![0u8; EXE_HEADER];
            h[..8].copy_from_slice(b"PS-X EXE");
            h
        };
        let exe = |body: &[u8]| [hdr.clone(), body.to_vec()].concat();
        let map = BuildMap::measure("SCES_000.00", &exe(&usa), &exe(&other), []).unwrap();
        assert_eq!(map.usa_data_start, 408);
        assert_eq!(map.other_data_start, 448);
        let view = map.usa_view_of_exe(&exe(&other)).unwrap();
        assert_eq!(view.len(), EXE_HEADER + usa.len() + other.len());
        let t_size = u32::from_le_bytes(view[0x1C..0x20].try_into().unwrap());
        assert_eq!(t_size as usize, usa.len() + other.len());
        // Laid out at the USA offset, pointing into the trailing copy.
        let at = EXE_HEADER + 800;
        let v = u32::from_le_bytes(view[at..at + 4].try_into().unwrap());
        assert_eq!(v, EXE_LOAD_VA + 0x10 + usa.len() as u32);
        let target = (v - EXE_LOAD_VA) as usize + EXE_HEADER;
        assert_eq!(view[target..target + 4], other[0x10..0x14]);
        // Not the image the map was measured from.
        assert!(map.usa_view_of_exe(&exe(&usa)).is_none());
    }
}

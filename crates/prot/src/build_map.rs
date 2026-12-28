//! Relocation maps: another build's executable and overlays presented in
//! `SCUS_942.54` coordinates.
//!
//! The French, German, Italian and Spanish executables are the USA program
//! re-linked:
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
    /// Address the USA image loads at (`0` for the executable's body, whose
    /// load address is [`EXE_LOAD_VA`] on every build).
    pub usa_base: u32,
    /// Address the other build loads its image at, measured from the
    /// addresses the two images form; `0` when nothing in it names itself.
    pub other_base: u32,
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

    /// Where the other build's offset `other` sits in the USA image, when an
    /// alias or a run covers it.
    pub fn to_usa(&self, other: u32) -> Option<u32> {
        self.aliases
            .iter()
            .chain(&self.segs)
            .find(|s| (s.other..s.other + s.len).contains(&other))
            .map(|s| s.usa + (other - s.other))
    }

    /// Whether a text starts at `other` in the other build's image and runs
    /// past the end of the run that covers `other`.
    fn cuts_string(&self, image: &[u8], other: u32) -> bool {
        let Some(s) = (self.segs.iter()).find(|s| (s.other..s.other + s.len).contains(&other))
        else {
            return false;
        };
        let left = (s.other + s.len - other) as usize;
        let Some(tail) = image.get(other as usize..) else {
            return false;
        };
        let Some(end) = tail.iter().take(MAX_TEXT).position(|&b| b == 0) else {
            return false;
        };
        // Text, not a table or code: glyph cells, and the argument byte of
        // an escape after its lead byte. A function opens on `addiu sp,sp`.
        end >= left
            && tail.get(2..4) != Some(&[0xBD, 0x27][..])
            && end >= 2
            && (0..end).all(|i| tail[i] >= 0x20 || (i > 0 && tail[i - 1] >= 0xC0))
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
    /// `$gp` on the USA build (`0x8007B318`), `0` when the map carries none.
    pub usa_gp: u32,
    /// `$gp` on the other build: the base its small-data accesses add their
    /// 16-bit offsets to.
    pub other_gp: u32,
    /// The code overlays among the `PROT.DAT` entries that differ, by
    /// extraction index. An entry that is absent is data the build owns and
    /// reads as it is.
    pub entries: BTreeMap<u32, BlobMap>,
}

const MAGIC: &str = "legaia-build-map 1";

/// The longest text [`BlobMap::cuts_string`] follows.
const MAX_TEXT: usize = 256;

/// The NA advance table (`legaia_font::WIDTH_TABLE_VA`).
const NA_WIDTH_TABLE_VA: u32 = 0x8007_3F1C;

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
                (
                    DiscVersion::Spain,
                    include_str!("../data/build-map/SCES_019.47.map"),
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
            usa_gp: measure_gp(ub).unwrap_or(0),
            other_gp: measure_gp(ob).unwrap_or(0),
            entries: BTreeMap::new(),
        };
        for (idx, u, o) in entries {
            let mut m = align(u, o);
            m.usa_base = usa_overlay_base(idx);
            m.other_base = measure_other_base(&m, u, o).unwrap_or(0);
            map.entries.insert(idx, m);
        }
        // Overlays of one slot load at one address: an entry that names no
        // address of its own takes its slot's.
        let mut slot: HashMap<u32, HashMap<u32, u32>> = HashMap::new();
        for m in map.entries.values().filter(|m| m.other_base != 0) {
            *slot
                .entry(m.usa_base)
                .or_default()
                .entry(m.other_base)
                .or_default() += 1;
        }
        for m in map.entries.values_mut().filter(|m| m.other_base == 0) {
            if let Some(votes) = slot.get(&m.usa_base) {
                m.other_base = votes
                    .iter()
                    .max_by_key(|(base, n)| (**n, **base))
                    .map_or(0, |(b, _)| *b);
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
        if self.usa_gp != 0 && self.other_gp != 0 {
            let _ = writeln!(t, "gp {:x} {:x}", self.usa_gp, self.other_gp);
        }
        blob(&mut t, &self.exe);
        for (idx, b) in &self.entries {
            let _ = writeln!(
                t,
                "entry {idx} {:x} {:x} {:x} {:x}",
                b.usa_len, b.other_len, b.usa_base, b.other_base
            );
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
        // One copy of the field reader: inlined at each of its uses it was
        // most of this function, which the browser bundle carries.
        #[inline(never)]
        fn hex(s: &str) -> Result<u32> {
            u32::from_str_radix(s, 16).with_context(|| format!("bad hex `{s}`"))
        }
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
                ("gp", 3) => {
                    map.usa_gp = hex(f[1])?;
                    map.other_gp = hex(f[2])?;
                }
                ("entry", 6) => {
                    let idx: u32 = f[1]
                        .parse()
                        .with_context(|| format!("bad index `{}`", f[1]))?;
                    map.entries.insert(
                        idx,
                        BlobMap {
                            usa_len: hex(f[2])?,
                            other_len: hex(f[3])?,
                            usa_base: hex(f[4])?,
                            other_base: hex(f[5])?,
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
    /// reads the build's own bytes. The addresses the laid-out text forms
    /// are moved into USA coordinates ([`Self::rebase`]).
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
        // The laid-out text names USA addresses, as a mapped overlay's does:
        // a reader that finds a string through the `lui` pair that loads it
        // gets the USA address of a mapped one and the trailing copy's
        // address of a re-packed one.
        let mut laid = self.exe.lay_out(&body);
        let text = (self.usa_data_start as usize).min(laid.len()) & !3;
        self.rebase(EXE_TEXT, &BlobMap::default(), &body, &mut laid[..text]);
        out.extend_from_slice(&laid);
        out.extend_from_slice(&body);
        // The header's `t_size` covers both halves: readers bound a pointer
        // by it before following one.
        let t_size = (out.len() - EXE_HEADER) as u32;
        out[0x1C..0x20].copy_from_slice(&t_size.to_le_bytes());
        Some(out)
    }

    /// The map whose USA-coordinate view `view` is
    /// ([`Self::usa_view_of_exe`]). `None` for the NA executable and for
    /// anything else.
    ///
    /// A view's length (the USA-shaped half plus the build's own image)
    /// does not name the build: two PAL executables are the same size. The
    /// map is the one that also places the build's second advance table,
    /// `0xE0` past where it sends the NA table, on the bytes the view shows
    /// at the NA table's address - the same table, reached both ways.
    pub fn of_view(view: &[u8]) -> Option<&'static BuildMap> {
        use crate::DiscVersion as V;
        let na = (NA_WIDTH_TABLE_VA - EXE_LOAD_VA) as usize + EXE_HEADER;
        let shown = view.get(na + 0x20..na + 0x80)?;
        [V::France, V::Germany, V::Italy, V::Spain]
            .into_iter()
            .filter_map(Self::for_version)
            .filter(|m| view.len() == EXE_HEADER + (m.exe.usa_len + m.exe.other_len) as usize)
            .find(|m| {
                m.own_table_at(view, 0xE0 + 0x20, 0x60)
                    .is_some_and(|own| own == shown)
            })
    }

    /// `len` bytes of the view's own copy, `skip` past where the map sends
    /// the NA advance table.
    fn own_table_at<'a>(&self, view: &'a [u8], skip: usize, len: usize) -> Option<&'a [u8]> {
        let at = (self.own_copy_va(NA_WIDTH_TABLE_VA)? - EXE_LOAD_VA) as usize + EXE_HEADER + skip;
        view.get(at..at + len)
    }

    /// The advance table a PAL build's unpadded text measures by, out of
    /// its view: the 256 bytes where the map sends the NA table
    /// (`0x80073F1C`), in the view's own copy of the image. The table at
    /// the NA address of the view is the padded lines' one, `0xE0` bytes on
    /// in the build - the one that carries the NA table's bytes. `None`
    /// for a view this is not.
    pub fn menu_face_widths(view: &[u8]) -> Option<[u8; 256]> {
        Self::of_view(view)?
            .own_table_at(view, 0, 256)?
            .try_into()
            .ok()
    }

    /// Where the build's own byte for USA address `usa_va` sits in
    /// [`Self::usa_view_of_exe`]'s trailing copy, as a virtual address of
    /// the view. A reader that needs bytes *around* a mapped table - a second
    /// table the build adds beside it - goes through this.
    pub fn own_copy_va(&self, usa_va: u32) -> Option<u32> {
        let other = self.exe.to_other(usa_va.checked_sub(EXE_LOAD_VA)?)?;
        Some(EXE_LOAD_VA + self.pointer_shift() + other)
    }

    /// What [`Self::usa_view_of_exe`] adds to a data pointer: the distance
    /// from the build's own image to its copy behind the USA-shaped one.
    pub fn pointer_shift(&self) -> u32 {
        self.exe.usa_len
    }

    /// `PROT.DAT` entry `idx` in USA coordinates, when it is one of the mapped
    /// overlays: laid out at the USA offsets, with the addresses its code and
    /// pointer tables form moved to where the USA build has the same thing
    /// ([`Self::rebase`]). When some address names bytes only this build has
    /// (a re-packed string pool), the entry as it is follows the USA-shaped
    /// half and those addresses point into it.
    ///
    /// `None` for an entry to read as it is, or one that is not the image
    /// the map was measured from (by length).
    pub fn usa_view_of_entry(&self, idx: u32, other: &[u8]) -> Option<Vec<u8>> {
        let m = self.entries.get(&idx)?;
        if other.len() != m.other_len as usize {
            return None;
        }
        let mut out = m.lay_out(other);
        if self.rebase(idx, m, other, &mut out) {
            out.extend_from_slice(other);
        }
        Some(out)
    }

    /// A whole `PROT.DAT` with every mapped overlay replaced by its view
    /// ([`Self::usa_view_of_entry`]), for a reader that slices one buffer by
    /// the table of contents. A view longer than the entry's sectors pushes
    /// what follows further on, and the start sectors after it move with it,
    /// so an entry keeps its index and not its offset. The regions ahead of
    /// the first overlay stay where they are.
    ///
    /// The archive comes back as it was when its table does not read.
    pub fn usa_view_of_prot(&self, mut prot: Vec<u8>) -> Vec<u8> {
        const SECTOR: usize = 0x800;
        let Some(list) = crate::toc_index::parse_prot_toc(&prot) else {
            return prot;
        };
        // `(row, start, own length, view)`, in archive order.
        let mut views: Vec<(usize, usize, usize, Vec<u8>)> = list
            .iter()
            .filter_map(|e| {
                let (at, len) = (e.byte_offset as usize, e.size_bytes as usize);
                let mut view = self.usa_view_of_entry(e.index, prot.get(at..at + len)?)?;
                view.resize(view.len().max(len).next_multiple_of(SECTOR), 0);
                Some((e.index as usize, at, len, view))
            })
            .collect();
        views.sort_unstable_by_key(|v| v.1);
        let Some(toc) = crate::toc_index::toc_words(&prot) else {
            return prot;
        };
        let mut end = prot.len();
        let mut grown: usize = views.iter().map(|v| v.3.len() - v.2).sum();
        prot.resize(end + grown, 0);
        // From the last overlay back, so nothing is written over before it
        // has moved.
        for (_, at, len, view) in views.iter().rev() {
            prot.copy_within(at + len..end, at + len + grown);
            grown -= view.len() - len;
            prot[at + grown..at + grown + view.len()].copy_from_slice(view);
            end = *at;
        }
        for w in prot[toc].as_chunks_mut::<4>().0 {
            let start = u32::from_le_bytes(*w);
            let by: usize = views
                .iter()
                .filter(|v| v.1 / SECTOR < start as usize)
                .map(|v| (v.3.len() - v.2) / SECTOR)
                .sum();
            *w = (start + by as u32).to_le_bytes();
        }
        prot
    }

    /// Where the address `va`, formed on the other build by overlay `idx`,
    /// points in USA coordinates, and whether that is into the entry's own
    /// trailing copy. `None` for an address outside every mapped image (a
    /// RAM cell, another slot's overlay).
    ///
    /// `own` is the image being laid out. A string of it whose first bytes
    /// are in a run and whose rest is not - a translation that opens like
    /// the USA text, or shares a word with it - is read from the trailing
    /// copy, where it is whole.
    fn translate(&self, idx: u32, m: &BlobMap, own: &[u8], va: u32) -> Option<(u32, bool)> {
        let within = |b: &BlobMap| {
            b.other_base != 0 && (b.other_base..b.other_base + b.other_len).contains(&va)
        };
        if within(m) {
            let off = va - m.other_base;
            return Some(match m.to_usa(off).filter(|_| !m.cuts_string(own, off)) {
                Some(u) => (m.usa_base + u, false),
                None => (m.usa_base + m.usa_len + off, true),
            });
        }
        // A cast module runs beside the battle overlay and calls into it.
        if let Some(r) = resident_overlay(idx).and_then(|r| self.entries.get(&r))
            && within(r)
        {
            return r.to_usa(va - r.other_base).map(|u| (r.usa_base + u, false));
        }
        if (EXE_LOAD_VA..EXE_LOAD_VA + self.exe.other_len).contains(&va) {
            let off = va - EXE_LOAD_VA;
            let whole = |_: &u32| idx != EXE_TEXT || !self.exe.cuts_string(own, off);
            return Some(match self.exe.to_usa(off).filter(whole) {
                Some(u) => (EXE_LOAD_VA + u, false),
                None => (va + self.pointer_shift(), false),
            });
        }
        None
    }

    /// Move every address the laid-out overlay forms into USA coordinates:
    /// jump targets, pointer words, `lui` + low-half pairs and `$gp`-relative
    /// offsets. A `lui` whose
    /// users would need different high halves afterwards is left alone, as is
    /// any address [`Self::translate`] cannot place. Returns whether some
    /// address now points into the entry's trailing copy.
    fn rebase(&self, idx: u32, m: &BlobMap, own: &[u8], out: &mut [u8]) -> bool {
        let n = out.len() / 4;
        let get = |out: &[u8], i: usize| {
            u32::from_le_bytes([out[i * 4], out[i * 4 + 1], out[i * 4 + 2], out[i * 4 + 3]])
        };
        let put = |out: &mut [u8], i: usize, w: u32| {
            out[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
        };
        let mut needs_copy = false;
        // `lui` index -> (register high half, users as (index, is `ori`, address)).
        let mut groups: BTreeMap<usize, (u32, Vec<LowHalf>)> = BTreeMap::new();
        let mut last_lui: [Option<(usize, u32)>; 32] = [None; 32];
        for i in 0..n {
            let w = get(out, i);
            let (op, rs, rt) = (
                w >> 26,
                ((w >> 21) & 31) as usize,
                ((w >> 16) & 31) as usize,
            );
            let imm = w & 0xFFFF;
            if is_address_high(w >> 16) {
                // A pointer word.
                if let Some((to, copy)) = self.translate(idx, m, own, w) {
                    put(out, i, to);
                    needs_copy |= copy;
                }
                continue;
            }
            match op {
                2 | 3 => {
                    let target = 0x8000_0000 | ((w & 0x03FF_FFFF) << 2);
                    if let Some((to, _)) = self.translate(idx, m, own, target) {
                        put(out, i, (op << 26) | ((to >> 2) & 0x03FF_FFFF));
                    }
                }
                15 => {
                    last_lui[rt] = is_address_high(imm)
                        .then_some((i, imm))
                        .or_else(|| is_address_high(imm.wrapping_sub(1)).then_some((i, imm)));
                    continue;
                }
                // A small-data access: `$gp` plus a 16-bit offset. The
                // offset is this build's; where the cell it names has a USA
                // counterpart in reach of the USA `$gp`, it becomes that
                // cell's offset. (`addiu gp, gp, lo` completing the `lui`
                // that sets `$gp` is a pair, handled below.) Only in the
                // executable's text: an overlay mixes code and data, a data
                // word can read as such an access, and measured against USA
                // the move loses more overlay words than it gains.
                9 | 32..=46
                    if idx == EXE_TEXT
                        && rs == GP
                        && last_lui[GP].is_none()
                        && self.other_gp != 0 =>
                {
                    let target = self.other_gp.wrapping_add(imm as i16 as i32 as u32);
                    if let Some(off) = target.checked_sub(EXE_LOAD_VA)
                        && let Some(usa) = self.exe.to_usa(off)
                    {
                        let d = (EXE_LOAD_VA + usa).wrapping_sub(self.usa_gp) as i32;
                        if let Ok(d) = i16::try_from(d) {
                            put(out, i, (w & 0xFFFF_0000) | u32::from(d as u16));
                        }
                    }
                }
                9 | 13 | 32..=46 => {
                    if let Some((li, hi)) = last_lui[rs]
                        && i - li <= LUI_WINDOW
                    {
                        let addr = if op == 13 {
                            (hi << 16) | imm
                        } else {
                            (hi << 16).wrapping_add(imm as i16 as i32 as u32)
                        };
                        groups
                            .entry(li)
                            .or_insert((hi, Vec::new()))
                            .1
                            .push((i, op == 13, addr));
                    }
                }
                _ => {}
            }
            // The register an instruction writes no longer holds the `lui`.
            let dest = match op {
                0 => ((w >> 11) & 31) as usize,
                3 => 31,
                8..=14 | 32..=38 => rt,
                _ => 0,
            };
            if dest != 0 {
                last_lui[dest] = None;
            }
        }
        for (li, (hi, users)) in groups {
            let moved: Vec<Option<(u32, bool)>> = users
                .iter()
                .map(|u| self.translate(idx, m, own, u.2))
                .collect();
            let halves = |to: u32, ori: bool| -> (u32, u32) {
                if ori {
                    (to >> 16, to & 0xFFFF)
                } else {
                    let lo = to & 0xFFFF;
                    (to.wrapping_sub(lo as i16 as i32 as u32) >> 16, lo)
                }
            };
            // The high half every user needs after the move; a user that
            // stays put needs the one it has.
            let mut need = users.iter().zip(&moved).map(|(u, mv)| match mv {
                Some((to, _)) => halves(*to, u.1).0,
                None => hi,
            });
            let Some(new_hi) = need.next() else { continue };
            if need.any(|h| h != new_hi) {
                continue;
            }
            put(out, li, (get(out, li) & 0xFFFF_0000) | new_hi);
            for (u, mv) in users.iter().zip(&moved) {
                if let Some((to, copy)) = mv {
                    put(out, u.0, (get(out, u.0) & 0xFFFF_0000) | halves(*to, u.1).1);
                    needs_copy |= copy;
                }
            }
        }
        needs_copy
    }
}

/// The index [`BuildMap::rebase`] takes for the executable's text section,
/// which is no `PROT.DAT` entry.
const EXE_TEXT: u32 = u32::MAX;

/// Register number of `$gp`.
const GP: usize = 28;

/// The value an executable loads into `$gp` at its entry: the `lui gp` /
/// `addiu gp, gp` pair.
fn measure_gp(body: &[u8]) -> Option<u32> {
    let words = body.as_chunks::<4>().0;
    words.windows(2).find_map(|w| {
        let (a, b) = (u32::from_le_bytes(w[0]), u32::from_le_bytes(w[1]));
        (a >> 16 == 0x3C1C && b >> 16 == 0x279C)
            .then(|| ((a & 0xFFFF) << 16).wrapping_add(b as u16 as i16 as i32 as u32))
    })
}

/// A user of a `lui`: its word index, whether it is an `ori`, and the address
/// the pair forms.
type LowHalf = (usize, bool, u32);

/// How many instructions past its `lui` a low half is still paired with it.
const LUI_WINDOW: usize = 16;

/// `true` for the high half of an address inside the executable or the
/// overlay window.
fn is_address_high(hi: u32) -> bool {
    (0x8001..=0x8008).contains(&hi) || (0x801C..=0x801F).contains(&hi)
}

/// Address the USA build loads overlay entry `idx` at
/// (`crates/asset/data/static-overlays.toml`): the resident slot for the
/// field, battle, menu and minigame programs, the slot above it for the
/// summon and cast modules.
pub fn usa_overlay_base(idx: u32) -> u32 {
    match idx {
        896 => 0x801D_4DF0,
        900 | 901 | 903..=969 | 978 => 0x801F_69D8,
        _ => 0x801C_E818,
    }
}

/// The overlay resident beside entry `idx`, whose routines it calls: the
/// battle overlay for the summon and cast modules.
fn resident_overlay(idx: u32) -> Option<u32> {
    matches!(idx, 903..=969).then_some(898)
}

/// The other build's load address for an overlay, from the addresses the two
/// images form at aligned words: a jump or pointer the USA image aims at its
/// own offset `x` is aimed by the other build at its base plus where `x`
/// went. The most-voted base wins; `None` when the image names none of its
/// own addresses.
fn measure_other_base(m: &BlobMap, usa: &[u8], other: &[u8]) -> Option<u32> {
    let word = |b: &[u8], off: u32| -> Option<u32> {
        let o = off as usize;
        Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
    };
    let target = |w: u32| -> Option<u32> {
        match w >> 26 {
            2 | 3 => Some(0x8000_0000 | ((w & 0x03FF_FFFF) << 2)),
            _ => ((0x801C..=0x801F).contains(&(w >> 16))).then_some(w),
        }
    };
    let mut votes: HashMap<u32, u32> = HashMap::new();
    for s in &m.segs {
        for k in (0..s.len).step_by(4) {
            let (Some(wu), Some(wo)) = (word(usa, s.usa + k), word(other, s.other + k)) else {
                continue;
            };
            let (Some(tu), Some(to)) = (target(wu), target(wo)) else {
                continue;
            };
            if (wu >> 26) != (wo >> 26) || !(m.usa_base..m.usa_base + m.usa_len).contains(&tu) {
                continue;
            }
            if let Some(there) = m.to_other(tu - m.usa_base)
                && let Some(base) = to.checked_sub(there)
            {
                *votes.entry(base).or_default() += 1;
            }
        }
    }
    votes
        .into_iter()
        .filter(|(_, n)| *n >= 2)
        .max_by_key(|(base, n)| (*n, *base))
        .map(|(base, _)| base)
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

/// The `PROT.DAT` a reader of USA overlay offsets should be handed for the
/// same disc ([`BuildMap::usa_view_of_prot`]): `prot` itself on the USA disc
/// and on a build nothing maps.
pub fn usa_prot_dat(read: &dyn Fn(&str) -> Result<Vec<u8>>, prot: Vec<u8>) -> Vec<u8> {
    let map = read("SYSTEM.CNF")
        .ok()
        .and_then(|cnf| DiscVersion::from_system_cnf(&cnf))
        .and_then(BuildMap::for_version);
    match map {
        Some(map) => map.usa_view_of_prot(prot),
        None => prot,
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
        assert_eq!(map.entries[&7].usa_base, 0x801C_E818);
        let back = BuildMap::parse(&map.to_text()).unwrap();
        assert_eq!(back, map);
        assert!(BuildMap::parse("nonsense").is_err());
        assert!(BuildMap::parse("legaia-build-map 1\nexe 10 10 0 0\ns 8 10 0\n").is_err());
    }

    /// An overlay that moved and grew: a call into itself, a pointer word and
    /// a `lui` pair all come back naming the USA address of the same thing,
    /// and a pair naming bytes only the other build has points past the
    /// USA-shaped half.
    #[test]
    fn an_overlay_view_names_usa_addresses() {
        const USA: u32 = 0x801C_E818;
        const OTHER: u32 = USA + 0x890;
        let usa = image(1, 400);
        let mut other = usa[..800].to_vec();
        other.extend_from_slice(&image(2, 20)); // 80 bytes only the other build has
        other.extend_from_slice(&usa[800..]);
        let m = BlobMap {
            usa_len: usa.len() as u32,
            other_len: other.len() as u32,
            segs: vec![
                Seg {
                    usa: 0,
                    len: 800,
                    other: 0,
                },
                Seg {
                    usa: 800,
                    len: 800,
                    other: 880,
                },
            ],
            usa_base: USA,
            other_base: OTHER,
            ..Default::default()
        };
        let put = |img: &mut [u8], off: usize, w: u32| {
            img[off..off + 4].copy_from_slice(&w.to_le_bytes())
        };
        // In the other build, at offsets inside the first run:
        //   jal  -> its offset 0x380 (USA offset 0x330)
        //   word -> its offset 0x10
        //   lui/addiu -> its offset 0x388 (USA 0x338)
        //   lui/addiu -> its offset 0x330 (the inserted bytes)
        put(
            &mut other,
            0x40,
            0x0C00_0000 | (((OTHER + 0x380) >> 2) & 0x03FF_FFFF),
        );
        put(&mut other, 0x48, OTHER + 0x10);
        let pair = |img: &mut [u8], off: usize, to: u32| {
            let lo = to & 0xFFFF;
            let hi = to.wrapping_sub(lo as i16 as i32 as u32) >> 16;
            put(img, off, 0x3C04_0000 | hi);
            put(img, off + 4, 0x2484_0000 | lo);
        };
        pair(&mut other, 0x50, OTHER + 0x388);
        pair(&mut other, 0x60, OTHER + 0x330);
        let mut map = BuildMap::default();
        map.exe.usa_len = 0x1000;
        map.entries.insert(897, m);
        let view = map.usa_view_of_entry(897, &other).unwrap();
        let get = |off: usize| u32::from_le_bytes(view[off..off + 4].try_into().unwrap());
        let formed = |off: usize| {
            (get(off) << 16).wrapping_add((get(off + 4) & 0xFFFF) as i16 as i32 as u32)
        };
        assert_eq!(0x8000_0000 | ((get(0x40) & 0x03FF_FFFF) << 2), USA + 0x330);
        assert_eq!(get(0x48), USA + 0x10);
        assert_eq!(formed(0x50), USA + 0x338);
        // Into the trailing copy, which is the other build's entry as it is.
        assert_eq!(view.len(), usa.len() + other.len());
        assert_eq!(formed(0x60), USA + usa.len() as u32 + 0x330);
        let at = (formed(0x60) - USA) as usize;
        assert_eq!(view[at..at + 80], other[0x330..0x330 + 80]);
        // Another image: not viewed.
        assert!(map.usa_view_of_entry(897, &usa).is_none());
        assert!(map.usa_view_of_entry(5, &other).is_none());
    }

    /// A string that opens like the USA one and goes on past the run is read
    /// from the trailing copy; a function there is not taken for one, and an
    /// alias names an address no run places.
    #[test]
    fn a_string_a_run_cuts_is_read_whole() {
        const USA: u32 = 0x801C_E818;
        const PAL: u32 = 0x801C_F0A8;
        let mut own = vec![0u8; 0x200];
        own[0x40..0x4F].copy_from_slice(b"Meta a acquis \xC2");
        own[0x4F..0x52].copy_from_slice(b"\x05.\0");
        own[0xFC..0x100].copy_from_slice(&0x27BD_FFE0u32.to_le_bytes());
        own[0x100..0x103].copy_from_slice(b"abc");
        let run = |usa, len, other| Seg { usa, len, other };
        let m = BlobMap {
            usa_len: 0x200,
            other_len: 0x200,
            segs: vec![run(0x40, 0x05, 0x40), run(0x80, 0x20, 0xE0)],
            aliases: vec![run(0x180, 4, 0x1C0)],
            usa_base: USA,
            other_base: PAL,
        };
        assert!(m.cuts_string(&own, 0x40));
        assert!(!m.cuts_string(&own, 0xFC));
        let map = BuildMap::default();
        let to = |off| map.translate(897, &m, &own, PAL + off);
        assert_eq!(to(0x40), Some((USA + 0x200 + 0x40, true)));
        assert_eq!(to(0xFC), Some((USA + 0x9C, false)));
        assert_eq!(to(0x1C0), Some((USA + 0x180, false)));

        // A text ends on its zero: a run that stops short of the zero cuts it,
        // one that holds the zero does not. One letter is no text.
        let cut = |text: &[u8], len: u32| {
            let mut own = vec![0u8; 0x200];
            own[0x40..0x40 + text.len()].copy_from_slice(text);
            let segs = vec![run(0x40, len, 0x40)];
            BlobMap { segs, ..m.clone() }.cuts_string(&own, 0x40)
        };
        assert!(cut(b"Oui", 3));
        assert!(!cut(b"Oui", 4));
        assert!(!cut(b"O", 1));
        assert!(!cut(b"Ou\x05i", 2), "a control byte is no text");

        // An address both a run and an alias place reads as the alias.
        let mut both = m.clone();
        both.aliases.push(run(0x190, 4, 0xF0));
        assert_eq!(both.to_usa(0xF0), Some(0x190));

        // An executable's own pointer is held to the rule; an overlay's
        // pointer into the executable has no trailing copy to go to.
        let mut map = BuildMap::default();
        map.exe.other_len = 0x200;
        map.exe.usa_len = 0x200;
        map.exe.segs = vec![run(0x20, 5, 0x40)];
        let none = BlobMap::default();
        let exe = |idx| map.translate(idx, &none, &own, EXE_LOAD_VA + 0x40);
        let laid = Some((EXE_LOAD_VA + 0x20, false));
        assert_eq!(exe(897), laid);
        assert_ne!(exe(EXE_TEXT), laid);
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

    /// An archive with two mapped entries: each reads as its view, the
    /// others as they were, and the head of the archive keeps its place.
    #[test]
    fn an_archive_view_keeps_every_entry_at_its_index() {
        const ROWS: usize = 140;
        let sectors = |p: usize| 1 + p % 3;
        let mut prot = vec![0u8; 0x1000];
        prot[4..8].copy_from_slice(&(ROWS as u32 + 1).to_le_bytes());
        let put = |b: &mut [u8], w: usize, v: usize| {
            b[8 + w * 4..12 + w * 4].copy_from_slice(&(v as u32).to_le_bytes())
        };
        prot[8..12].copy_from_slice(&1u32.to_le_bytes());
        for p in 0..ROWS {
            let at = prot.len() / 0x800;
            put(&mut prot, p + 2, at);
            prot.extend(image(p as u32 + 1, sectors(p) * 0x200));
        }
        let end = prot.len() / 0x800;
        put(&mut prot, ROWS + 2, end);
        let list = crate::toc_index::parse_prot_toc(&prot).unwrap();
        let own = |b: &[u8], e: &crate::toc_index::EntryMeta| {
            b[e.byte_offset as usize..][..e.size_bytes as usize].to_vec()
        };
        let mut map = BuildMap::default();
        // One longer than its sectors, one shorter, one as long.
        for (idx, usa_len) in [(40u32, 0x2000u32), (50, 0x800), (90, 0x800)] {
            let len = (sectors(idx as usize) * 0x800) as u32;
            let segs = vec![Seg {
                usa: 0,
                len: len.min(usa_len) - 0x100,
                other: 0x100,
            }];
            map.entries.insert(
                idx,
                BlobMap {
                    usa_len,
                    other_len: len,
                    segs,
                    ..Default::default()
                },
            );
        }
        let view = map.usa_view_of_prot(prot.clone());
        let seen = crate::toc_index::parse_prot_toc(&view).unwrap();
        assert_eq!(seen.len(), list.len());
        assert_eq!(view.len(), prot.len() + 0x1000);
        for (e, v) in list.iter().zip(&seen) {
            assert_eq!(e.index, v.index);
            let was = own(&prot, e);
            let sectors = was.len();
            let mut want = map.usa_view_of_entry(e.index, &was).unwrap_or(was);
            want.resize(want.len().max(sectors), 0);
            assert_eq!(own(&view, v), want, "entry {}", e.index);
        }
        assert_eq!(view[0x800..0x1000], prot[0x800..0x1000]);
    }
}

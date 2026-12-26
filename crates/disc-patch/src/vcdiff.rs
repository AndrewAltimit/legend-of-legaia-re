//! VCDIFF (RFC 3284) patch reader, with the additions `xdelta3` makes to it:
//! the per-window Adler-32 of the output, the file names in the application
//! header, and DJW ([`crate::djw`]) or LZMA secondary compression. An
//! `.xdelta` file is one of these; most fan translations of a CD game are
//! published as one, because it can describe an image that grew.
//!
//! A patch is a list of **windows**. Each builds the next few megabytes of
//! the patched image from a **source segment** (a span of the original) and
//! data the patch carries. [`Decoder`] works one window at a time and never
//! asks for the whole original: the caller reads the segment
//! [`Decoder::next_window`] names and hands it to [`Decoder::decode`]. The
//! native [`apply_to`] does that over files; the play page does it over a
//! browser `Blob`.
//!
//! Not read, and refused by name: custom code tables, windows that copy from
//! the output already written (`VCD_TARGET`; `xdelta3` writes neither) and
//! FGK secondary compression.

use std::fmt;

const MAGIC: [u8; 3] = [0xD6, 0xC3, 0xC4];

const HDR_SECONDARY: u8 = 0x01;
const HDR_CODE_TABLE: u8 = 0x02;
const HDR_APP_HEADER: u8 = 0x04;

const WIN_SOURCE: u8 = 0x01;
const WIN_TARGET: u8 = 0x02;
const WIN_ADLER32: u8 = 0x04;

const SECONDARY_DJW: u8 = 1;
const SECONDARY_LZMA: u8 = 2;

/// The largest source segment or window this reader takes. `xdelta3` reads
/// the original through a 64 MiB buffer unless told otherwise; a CD holds
/// under 800 MB.
const MAX_SPAN: u64 = 1 << 30;

/// The largest image a patch may make: a window of a few bytes can ask for
/// [`MAX_SPAN`] of one repeated byte, and a file of such windows would fill
/// the drive.
const MAX_IMAGE: u64 = 1 << 30;

/// The memory a packed section's LZMA stream may ask for, in KiB: the
/// dictionary of `xdelta3`'s highest level is 64 MiB.
const LZMA_MEMORY_KIB: u32 = 100 << 10;

/// Why a patch did not apply.
#[derive(Debug)]
pub enum VcdiffError {
    /// The original is not the file the patch was made from.
    WrongSource,
    /// The patch uses something this reader does not have.
    Unsupported(&'static str),
    /// The patch is damaged or cut short.
    Corrupt(&'static str),
    /// Reading the original or writing the result failed.
    Io(std::io::Error),
}

impl fmt::Display for VcdiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongSource => f.write_str("the patch was made for a different disc image"),
            Self::Unsupported(what) => write!(f, "the patch uses {what} that is not supported"),
            Self::Corrupt(what) => write!(f, "the patch is damaged or incomplete ({what})"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for VcdiffError {}

impl From<std::io::Error> for VcdiffError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

type Result<T> = std::result::Result<T, VcdiffError>;

const CUT: VcdiffError = VcdiffError::Corrupt("it ends early");

/// An empty buffer with room for `n` bytes, or an error where the device has
/// no such room: `n` is what the patch says, which may be anything.
fn room_for(n: usize) -> Result<Vec<u8>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| VcdiffError::Io(std::io::ErrorKind::OutOfMemory.into()))?;
    Ok(v)
}

/// Whether `head` opens a VCDIFF file.
pub fn is_vcdiff(head: &[u8]) -> bool {
    head.starts_with(&MAGIC)
}

/// A cursor over patch bytes.
#[derive(Clone, Copy)]
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn u8(&mut self) -> Result<u8> {
        let (&b, rest) = self.0.split_first().ok_or(CUT)?;
        self.0 = rest;
        Ok(b)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if n > self.0.len() {
            return Err(CUT);
        }
        let (a, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(a)
    }

    /// A base-128 big-endian integer.
    fn int(&mut self) -> Result<u64> {
        let mut v = 0u64;
        loop {
            let b = self.u8()?;
            if v >> 57 != 0 {
                return Err(VcdiffError::Corrupt("a number is out of range"));
            }
            v = (v << 7) | u64::from(b & 0x7F);
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
    }

    /// [`Self::int`] as a length held in memory.
    fn len(&mut self) -> Result<usize> {
        let v = self.int()?;
        if v > MAX_SPAN {
            return Err(VcdiffError::Corrupt("a length is out of range"));
        }
        Ok(v as usize)
    }
}

/// The span of the original a window is built from, and how much it makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSpan {
    /// First byte of the original the window may copy.
    pub source_pos: u64,
    /// How many bytes of the original it may copy (`0`: none).
    pub source_len: usize,
    /// How many bytes of the patched image it makes.
    pub target_len: usize,
}

/// One window's header and sections, still packed.
struct Window<'a> {
    span: WindowSpan,
    packed: u8,
    adler: Option<u32>,
    data: &'a [u8],
    inst: &'a [u8],
    addr: &'a [u8],
}

/// A VCDIFF patch, read window by window.
pub struct Decoder<'a> {
    rest: Bytes<'a>,
    secondary: Option<u8>,
    source_name: Option<String>,
    next: Option<Window<'a>>,
    /// Bytes the windows read so far make.
    made: u64,
    /// The LZMA stream of each section kind (data, instructions, addresses):
    /// one stream runs through every window.
    lzma: [Option<lzma_rust2::XzStream>; 3],
}

impl<'a> Decoder<'a> {
    /// Read the patch's header.
    pub fn new(patch: &'a [u8]) -> Result<Self> {
        if !is_vcdiff(patch) {
            return Err(VcdiffError::Corrupt("it is not an xdelta patch"));
        }
        let mut b = Bytes(&patch[MAGIC.len()..]);
        if b.u8()? != 0 {
            return Err(VcdiffError::Unsupported("a newer patch format"));
        }
        let flags = b.u8()?;
        let secondary = if flags & HDR_SECONDARY != 0 {
            let id = b.u8()?;
            if !matches!(id, SECONDARY_DJW | SECONDARY_LZMA) {
                return Err(VcdiffError::Unsupported("a rare kind of compression"));
            }
            Some(id)
        } else {
            None
        };
        if flags & HDR_CODE_TABLE != 0 {
            return Err(VcdiffError::Unsupported("its own instruction table"));
        }
        let mut source_name = None;
        if flags & HDR_APP_HEADER != 0 {
            let n = b.len()?;
            source_name = source_name_of(b.take(n)?);
        }
        let mut d = Self {
            rest: b,
            secondary,
            source_name,
            next: None,
            made: 0,
            lzma: [None, None, None],
        };
        d.next = d.read_window()?;
        if d.next.is_none() {
            return Err(CUT);
        }
        Ok(d)
    }

    /// The file name the patch's author made it from, when `xdelta3` recorded
    /// it: the disc to look for.
    pub fn source_name(&self) -> Option<&str> {
        self.source_name.as_deref()
    }

    /// What the next window needs and makes; `None` after the last.
    pub fn next_window(&self) -> Option<WindowSpan> {
        self.next.as_ref().map(|w| w.span)
    }

    fn read_window(&mut self) -> Result<Option<Window<'a>>> {
        let b = &mut self.rest;
        if b.0.is_empty() {
            return Ok(None);
        }
        let flags = b.u8()?;
        if flags & WIN_TARGET != 0 {
            return Err(VcdiffError::Unsupported("copies of its own output"));
        }
        let (source_len, source_pos) = if flags & WIN_SOURCE != 0 {
            (b.len()?, b.int()?)
        } else {
            (0, 0)
        };
        let delta_len = b.len()?;
        let mut d = Bytes(b.take(delta_len)?);
        let target_len = d.len()?;
        self.made += target_len as u64;
        if self.made > MAX_IMAGE {
            return Err(VcdiffError::Corrupt("the image is larger than a disc"));
        }
        let packed = d.u8()?;
        let (data, inst, addr) = (d.len()?, d.len()?, d.len()?);
        let adler = if flags & WIN_ADLER32 != 0 {
            let s = d.take(4)?;
            Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
        } else {
            None
        };
        Ok(Some(Window {
            span: WindowSpan {
                source_pos,
                source_len,
                target_len,
            },
            packed,
            adler,
            data: d.take(data)?,
            inst: d.take(inst)?,
            addr: d.take(addr)?,
        }))
    }

    /// Build the window [`Self::next_window`] describes from `source`, its
    /// source segment, and step to the one after it. A window that carries a
    /// checksum and does not meet it means `source` is not the original.
    pub fn decode(&mut self, source: &[u8]) -> Result<Vec<u8>> {
        let Some(w) = self.next.take() else {
            return Err(CUT);
        };
        if source.len() != w.span.source_len {
            return Err(VcdiffError::WrongSource);
        }
        let data = self.section(0, &w, w.data)?;
        let inst = self.section(1, &w, w.inst)?;
        let addr = self.section(2, &w, w.addr)?;
        let out = run(source, w.span.target_len, &data, &inst, &addr)?;
        if w.adler.is_some_and(|want| adler32(&out) != want) {
            return Err(VcdiffError::WrongSource);
        }
        self.next = self.read_window()?;
        Ok(out)
    }

    /// Section `kind` of `w`, unpacked when its flag says it is packed.
    fn section(&mut self, kind: usize, w: &Window<'a>, bytes: &'a [u8]) -> Result<Packed<'a>> {
        if w.packed & (1 << kind) == 0 {
            return Ok(Packed::Plain(bytes));
        }
        let mut b = Bytes(bytes);
        let size = b.len()?;
        // An instruction is a byte and an address at most five, each making
        // at least one byte of output.
        if size == 0 || size > w.span.target_len.saturating_mul(6).saturating_add(64) {
            return Err(VcdiffError::Corrupt("a section has an impossible size"));
        }
        match self.secondary {
            Some(SECONDARY_DJW) => crate::djw::decode(b.0, size)
                .map(Packed::Unpacked)
                .ok_or(VcdiffError::Corrupt("a section does not unpack")),
            Some(SECONDARY_LZMA) => {
                let stream = self.lzma[kind].get_or_insert_with(|| {
                    lzma_rust2::XzStream::new_mem_limit(false, LZMA_MEMORY_KIB)
                });
                unpack_lzma(stream, b.0, size).map(Packed::Unpacked)
            }
            _ => Err(VcdiffError::Corrupt("a packed section names no method")),
        }
    }
}

enum Packed<'a> {
    Plain(&'a [u8]),
    Unpacked(Vec<u8>),
}

impl std::ops::Deref for Packed<'_> {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Self::Plain(b) => b,
            Self::Unpacked(v) => v,
        }
    }
}

/// The next `size` bytes of an LZMA stream that `xdelta3` flushed at the end
/// of `input`.
fn unpack_lzma(
    stream: &mut lzma_rust2::XzStream,
    mut input: &[u8],
    size: usize,
) -> Result<Vec<u8>> {
    // Grown as it fills: `size` is only what the patch says.
    let mut out = Vec::new();
    let mut part = [0u8; 16 << 10];
    while out.len() < size {
        let want = part.len().min(size - out.len());
        let step = stream
            .process(input, &mut part[..want], lzma_rust2::Action::Run)
            .map_err(|_| VcdiffError::Corrupt("a section does not unpack"))?;
        input = &input[step.bytes_consumed..];
        out.extend_from_slice(&part[..step.bytes_produced]);
        if step.bytes_consumed == 0 && step.bytes_produced == 0 {
            return Err(VcdiffError::Corrupt("a section is short"));
        }
    }
    Ok(out)
}

/// The original's file name in `xdelta3`'s application header:
/// `output/method/original/method`, `//` when nothing was unpacked first, and
/// `-` for a file the author piped in. Folders are taken off.
fn source_name_of(header: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(header);
    let name = text.split('/').nth(2)?;
    let name = name.rsplit('\\').next()?.trim_matches(['\0', ' ']);
    (!name.is_empty() && name != "-").then(|| name.to_string())
}

/// One half of an instruction: what it does, its size (`0`: the size follows
/// in the instruction stream) and, for a copy, its address mode.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    None,
    Add(u8),
    Run,
    Copy(u8, u8),
}

/// RFC 3284 section 5.6's default instruction table.
fn code_table() -> [(Op, Op); 256] {
    let mut t = [(Op::None, Op::None); 256];
    let mut i = 0;
    let mut push = |a, b| {
        t[i] = (a, b);
        i += 1;
    };
    push(Op::Run, Op::None);
    for size in 0..=17 {
        push(Op::Add(size), Op::None);
    }
    for mode in 0..9 {
        push(Op::Copy(0, mode), Op::None);
        for size in 4..=18 {
            push(Op::Copy(size, mode), Op::None);
        }
    }
    for mode in 0..6 {
        for add in 1..=4 {
            for copy in 4..=6 {
                push(Op::Add(add), Op::Copy(copy, mode));
            }
        }
    }
    for mode in 6..9 {
        for add in 1..=4 {
            push(Op::Add(add), Op::Copy(4, mode));
        }
    }
    for mode in 0..9 {
        push(Op::Copy(4, mode), Op::Add(1));
    }
    t
}

const NEAR: usize = 4;
const SAME: usize = 3;

/// The addresses copied from lately (RFC 3284 section 5.1).
struct AddressCache {
    near: [u64; NEAR],
    next: usize,
    same: [u64; SAME * 256],
}

impl AddressCache {
    fn read(&mut self, mode: u8, here: u64, addr: &mut Bytes<'_>) -> Result<u64> {
        let bad = VcdiffError::Corrupt("a copy address is out of range");
        let mode = usize::from(mode);
        let at = match mode {
            0 => addr.int()?,
            1 => here.checked_sub(addr.int()?).ok_or(bad)?,
            m if m < 2 + NEAR => self.near[m - 2].checked_add(addr.int()?).ok_or(bad)?,
            m => self.same[(m - 2 - NEAR) * 256 + usize::from(addr.u8()?)],
        };
        self.near[self.next] = at;
        self.next = (self.next + 1) % NEAR;
        self.same[(at % (SAME as u64 * 256)) as usize] = at;
        Ok(at)
    }
}

/// Run a window's instructions.
fn run(source: &[u8], target_len: usize, data: &[u8], inst: &[u8], addr: &[u8]) -> Result<Vec<u8>> {
    let table = code_table();
    let mut cache = AddressCache {
        near: [0; NEAR],
        next: 0,
        same: [0; SAME * 256],
    };
    let (mut data, mut inst, mut addr) = (Bytes(data), Bytes(inst), Bytes(addr));
    let mut out = room_for(target_len)?;
    while !inst.0.is_empty() {
        let (a, b) = table[usize::from(inst.u8()?)];
        for op in [a, b] {
            let size = match op {
                Op::None => continue,
                Op::Add(0) | Op::Copy(0, _) | Op::Run => inst.len()?,
                Op::Add(n) | Op::Copy(n, _) => usize::from(n),
            };
            if size > target_len - out.len() {
                return Err(VcdiffError::Corrupt("a window overflows"));
            }
            match op {
                Op::None => {}
                Op::Add(_) => out.extend_from_slice(data.take(size)?),
                Op::Run => {
                    let b = data.u8()?;
                    out.resize(out.len() + size, b);
                }
                Op::Copy(_, mode) => {
                    let here = (source.len() + out.len()) as u64;
                    let at = cache.read(mode, here, &mut addr)?;
                    if at >= here {
                        return Err(VcdiffError::Corrupt("a copy address is out of range"));
                    }
                    copy(source, &mut out, at as usize, size);
                }
            }
        }
    }
    if out.len() != target_len {
        return Err(VcdiffError::Corrupt("a window is short"));
    }
    Ok(out)
}

/// Copy `size` bytes from address `at` of the source segment followed by the
/// output so far. A copy may run into what it is writing.
fn copy(source: &[u8], out: &mut Vec<u8>, at: usize, size: usize) {
    let from_source = size.min(source.len().saturating_sub(at));
    out.extend_from_slice(&source[at.min(source.len())..][..from_source]);
    let mut left = size - from_source;
    let mut at = (at + from_source) - source.len().min(at + from_source);
    while left > 0 {
        let n = left.min(out.len() - at);
        out.extend_from_within(at..at + n);
        at += n;
        left -= n;
    }
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    // The most bytes whose sums stay inside a u32.
    for chunk in bytes.chunks(5552) {
        for &x in chunk {
            a += u32::from(x);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

/// Apply `patch` to `source`, writing the patched image to `out`. Returns how
/// many bytes were written. `out` holds part of an image after an error.
/// `progress` hears the bytes of the patch read so far, out of its length.
pub fn apply_to(
    patch: &[u8],
    source: &mut (impl std::io::Read + std::io::Seek),
    out: &mut impl std::io::Write,
    mut progress: impl FnMut(usize, usize),
) -> Result<u64> {
    use std::io::SeekFrom;
    let mut d = Decoder::new(patch)?;
    let source_size = source.seek(SeekFrom::End(0))?;
    let mut segment = Vec::new();
    let mut written = 0u64;
    while let Some(w) = d.next_window() {
        let end = w.source_pos.checked_add(w.source_len as u64);
        if w.source_len > 0 && end.is_none_or(|e| e > source_size) {
            return Err(VcdiffError::WrongSource);
        }
        segment.resize(w.source_len, 0);
        if w.source_len > 0 {
            source.seek(SeekFrom::Start(w.source_pos))?;
            source.read_exact(&mut segment)?;
        }
        let built = d.decode(&segment)?;
        out.write_all(&built)?;
        written += built.len() as u64;
        progress(patch.len() - d.rest.0.len(), patch.len());
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn noise(n: usize, seed: u32) -> Vec<u8> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7FFF_FFFF;
                (x >> 16) as u8
            })
            .collect()
    }

    fn text(n: usize, seed: u32) -> Vec<u8> {
        const WORDS: [&str; 8] = [
            "lorem",
            "ipsum",
            "dolor",
            "sit",
            "amet",
            "consectetur",
            "adipiscing",
            "elit",
        ];
        let mut out = Vec::new();
        for r in noise(n, seed) {
            out.extend_from_slice(WORDS[usize::from(r % 8)].as_bytes());
            out.push(b' ');
        }
        out.truncate(n);
        out
    }

    /// What `testdata/*.xdelta` were made from and make, with
    /// `xdelta3 -e -W 65536 -S <none|djw|lzma> -s a.bin b.bin`: an image with
    /// edits, 11,000 bytes put in the middle and a piece of it at the end.
    fn images() -> (Vec<u8>, Vec<u8>) {
        let a = noise(200_000, 7);
        let mut t = a.clone();
        for i in 0..60usize {
            t[1000 + i * 3000..][..40].copy_from_slice(&text(40, i as u32 + 1));
        }
        let b = [
            &t[..90_000],
            &text(6000, 99),
            &[0; 5000],
            &t[90_000..],
            &t[500..900],
        ]
        .concat();
        (a, b)
    }

    const PATCHES: [(&str, &[u8]); 3] = [
        ("plain", include_bytes!("testdata/plain.xdelta")),
        ("djw", include_bytes!("testdata/djw.xdelta")),
        ("lzma", include_bytes!("testdata/lzma.xdelta")),
    ];

    #[test]
    fn xdelta3_patches_apply_with_every_packing() {
        let (a, b) = images();
        for (name, patch) in PATCHES {
            assert!(is_vcdiff(patch));
            let d = Decoder::new(patch).unwrap();
            assert_eq!(d.source_name(), Some("a.bin"), "{name}");
            let mut out = Vec::new();
            let n = apply_to(patch, &mut Cursor::new(&a), &mut out, |_, _| {})
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(n, b.len() as u64, "{name}");
            assert!(out == b, "{name}: the image differs");
        }
    }

    #[test]
    fn another_original_is_told_apart() {
        let (a, _) = images();
        let mut other = a.clone();
        other[150_000] ^= 1;
        for (name, patch) in PATCHES {
            for source in [&other[..], &a[..100_000], &[]] {
                let e = apply_to(patch, &mut Cursor::new(source), &mut Vec::new(), |_, _| {})
                    .unwrap_err();
                assert!(matches!(e, VcdiffError::WrongSource), "{name}: {e:?}");
            }
        }
    }

    /// Cut or damaged at any byte, a patch is refused and never panics.
    #[test]
    fn a_damaged_patch_is_refused() {
        let (a, b) = images();
        let run = |p: &[u8]| {
            let mut out = Vec::new();
            apply_to(p, &mut Cursor::new(&a), &mut out, |_, _| {}).map(|_| out)
        };
        for (name, patch) in PATCHES {
            for i in (0..patch.len()).step_by(7) {
                assert!(
                    run(&patch[..i]).map_or(true, |o| o.len() < b.len()),
                    "{name} cut at {i}"
                );
                let mut p = patch.to_vec();
                p[i] ^= 0x55;
                if let Ok(out) = run(&p) {
                    // The file names are the only bytes nothing checks.
                    assert!(out == b, "{name} damaged at {i}");
                }
            }
        }
    }

    /// A base-128 number.
    fn int(mut v: u64) -> Vec<u8> {
        let mut out = vec![(v & 0x7F) as u8];
        while v > 0x7F {
            v >>= 7;
            out.insert(0, (v & 0x7F) as u8 | 0x80);
        }
        out
    }

    /// A window of `target` bytes with the three sections, `packed` flags.
    fn window(target: u64, packed: u8, sections: [&[u8]; 3]) -> Vec<u8> {
        let mut body = [int(target), vec![packed]].concat();
        for s in sections {
            body.extend(int(s.len() as u64));
        }
        body.extend(sections.concat());
        [vec![0], int(body.len() as u64), body].concat()
    }

    fn patch(secondary: Option<u8>, windows: &[Vec<u8>]) -> Vec<u8> {
        let mut p = vec![0xD6, 0xC3, 0xC4, 0, u8::from(secondary.is_some())];
        p.extend(secondary);
        p.extend(windows.concat());
        p
    }

    /// Sizes come from the patch, so none is believed: a few bytes that ask
    /// for more than a disc are refused before anything is written.
    #[test]
    fn a_patch_that_would_fill_the_drive_is_refused() {
        struct Count(u64);
        impl std::io::Write for Count {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0 += b.len() as u64;
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        // `RUN` of 128 MiB of one byte, in every window.
        let size = 128u64 << 20;
        let run = window(size, 0, [&[7], &[vec![0], int(size)].concat(), &[]]);
        let p = patch(None, &vec![run; 64]);
        assert!(p.len() < 2048);
        let mut out = Count(0);
        let e = apply_to(&p, &mut Cursor::new(&[]), &mut out, |_, _| {}).unwrap_err();
        assert!(matches!(e, VcdiffError::Corrupt(_)), "{e:?}");
        assert!(out.0 <= MAX_IMAGE, "{} bytes written", out.0);
    }

    /// A copy address past every number is an error in every address mode.
    #[test]
    fn a_copy_address_that_overflows_is_refused() {
        // Add one byte, copy it twice to fill two `near` slots, then copy
        // from the first slot plus the largest number.
        let table = code_table();
        let op = |want| table.iter().position(|t| *t == (want, Op::None)).unwrap() as u8;
        let inst = [op(Op::Add(2)), op(Op::Copy(4, 1)), op(Op::Copy(4, 2))];
        let addr = [int(1), [vec![0x81], vec![0xFF; 8], vec![0x7F]].concat()].concat();
        let p = patch(None, &[window(10, 0, [&[1, 2], &inst, &addr])]);
        let e = apply_to(&p, &mut Cursor::new(&[]), &mut Vec::new(), |_, _| {}).unwrap_err();
        assert!(matches!(e, VcdiffError::Corrupt(_)), "{e:?}");
    }

    /// Random damage of several bytes at a time, sizes included.
    #[test]
    fn scrambled_patches_are_refused_or_apply() {
        let (a, _) = images();
        for (_, patch) in PATCHES {
            for seed in 0..400u32 {
                let mut p = patch.to_vec();
                let n = noise(24, seed + 1);
                for e in n.chunks(4) {
                    let at = usize::from(e[0]) << 8 | usize::from(e[1]);
                    // Half the edits fall in the headers.
                    let len = if e[2] & 1 == 0 { p.len() } else { 48 };
                    p[at % len] = e[3];
                }
                let _ = apply_to(&p, &mut Cursor::new(&a), &mut std::io::sink(), |_, _| {});
            }
        }
    }

    #[test]
    fn the_name_of_the_original_loses_its_folders() {
        assert_eq!(
            source_name_of(b"out.bin//C:\\games\\Legaia (Spain).bin/").as_deref(),
            Some("Legaia (Spain).bin")
        );
        assert_eq!(source_name_of(b"out.bin//-/"), None);
        assert_eq!(source_name_of(b"note"), None);
    }
}

//! PPF (PlayStation Patch File) writer and reader. The writer makes PPF 3.0;
//! the reader also takes PPF 1.0 and 2.0, which older translation patches use.
//!
//! A PPF patch is the portable, redistributable deliverable: it carries only
//! the *bytes that changed* between the user's original disc and the patched
//! one, keyed by absolute file offset. Applying it to a fresh copy of the same
//! disc reproduces the patch. Because it ships only deltas the user already
//! owns (they supply the original disc), it embeds no standalone Sony asset -
//! the diff is meaningless without the original image.
//!
//! Format (PPF 3.0, "Undo data not available" variant):
//!
//! ```text
//! +0x00  5    magic  "PPF30"
//! +0x05  1    encoding = 0x02 (PPF 3.0)
//! +0x06  50   description (ASCII, space-padded)
//! +0x38  1    image-type = 0x00 (image is a raw disc; not a PSX EXE)
//! +0x39  1    block-check = 0x00 (no validation block)
//! +0x3A  1    undo-data   = 0x00 (none)
//! +0x3B  1    dummy       = 0x00
//! +0x3C  ...  records: [u64 LE offset][u8 length][length bytes]
//! ```
//!
//! Each record overwrites `length` bytes at the absolute disc offset. Records
//! are emitted in ascending offset order; runs longer than 255 bytes are split
//! across consecutive records.
//!
//! PPF 1.0 (`PPF10`, encoding 0) starts its records at `+0x38`; PPF 2.0
//! (`PPF20`, encoding 1) puts the image's length (u32) and always a 1024-byte
//! validation block between the two, so its records start at `+0x43C`. Both
//! have u32 offsets and no undo data.

/// Maximum bytes a single PPF 3.0 record can carry (the length field is `u8`).
const MAX_RUN: usize = 255;

/// A contiguous changed span: `bytes` overwrites the image at `offset`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchRun {
    pub offset: u64,
    pub bytes: Vec<u8>,
}

/// Diff `original` against `patched` (which must be the same length) into the
/// minimal set of contiguous changed runs, in ascending offset order.
pub fn diff_runs(original: &[u8], patched: &[u8]) -> Vec<PatchRun> {
    assert_eq!(
        original.len(),
        patched.len(),
        "PPF diff requires equal-length images (the patcher only does same-size edits)"
    );
    let mut runs = Vec::new();
    let mut i = 0usize;
    while i < original.len() {
        if original[i] == patched[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < original.len() && original[i] != patched[i] {
            i += 1;
        }
        // Split the changed span into <=255-byte records.
        let mut off = start;
        while off < i {
            let len = (i - off).min(MAX_RUN);
            runs.push(PatchRun {
                offset: off as u64,
                bytes: patched[off..off + len].to_vec(),
            });
            off += len;
        }
    }
    runs
}

/// Serialize changed runs into a PPF 3.0 patch file. `description` is truncated
/// or space-padded to the 50-byte field.
pub fn write_ppf3(description: &str, runs: &[PatchRun]) -> Vec<u8> {
    let mut out = Vec::with_capacity(0x3C + runs.len() * 16);
    out.extend_from_slice(b"PPF30");
    out.push(0x02); // encoding: PPF 3.0
    let mut desc = [b' '; 50];
    for (d, s) in desc.iter_mut().zip(description.bytes()) {
        *d = s;
    }
    out.extend_from_slice(&desc);
    out.push(0x00); // image type: disc image
    out.push(0x00); // block check: none
    out.push(0x00); // undo data: none
    out.push(0x00); // dummy
    for run in runs {
        debug_assert!(!run.bytes.is_empty() && run.bytes.len() <= MAX_RUN);
        out.extend_from_slice(&run.offset.to_le_bytes());
        out.push(run.bytes.len() as u8);
        out.extend_from_slice(&run.bytes);
    }
    out
}

/// Where a patch's validation block is compared on a disc image: 1024 bytes
/// from this offset (sector 16, the volume descriptor, of a Mode 2/2352
/// image).
pub const BLOCK_CHECK_OFFSET: u64 = 0x9320;
/// The PPF 3.0 image-type byte of a raw image. The other type keeps its
/// validation block at another offset, so that block is not compared.
const IMAGE_TYPE_BIN: u8 = 0;
/// The length of the validation block.
pub const BLOCK_CHECK_LEN: usize = 1024;

/// One changed span of a parsed patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record<'a> {
    /// Where on the image the bytes go.
    pub offset: u64,
    pub bytes: &'a [u8],
    /// What the image held there, when the patch carries undo data.
    pub undo: Option<&'a [u8]>,
}

/// A parsed patch: its description, the optional validation block, and its
/// records in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ppf<'a> {
    /// The 50-byte description field, trailing spaces and NULs trimmed.
    pub description: String,
    /// The 1024 bytes the target image must hold at [`BLOCK_CHECK_OFFSET`],
    /// when the patch carries a block check.
    pub block_check: Option<&'a [u8]>,
    pub records: Vec<Record<'a>>,
}

/// What a patch says about the image it is held against ([`Ppf::fits`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// The patch names its image, and this is it.
    Yes,
    /// The patch was made for another image.
    No,
    /// The patch carries nothing to tell by.
    Unknown,
}

/// Sectors [`Ppf::fits`] checks by their error-detection code.
const FIT_SECTORS: usize = 64;
const RAW_SECTOR: u64 = 2352;
/// Mode 2 Form 1: the error-detection code's place in the sector, over the
/// bytes from the subheader to it.
const EDC_AT: usize = 0x818;
const SUBHEADER_AT: usize = 0x10;

impl Ppf<'_> {
    /// One past the last byte any record writes.
    pub fn end(&self) -> u64 {
        self.records
            .iter()
            .map(|r| r.offset.saturating_add(r.bytes.len() as u64))
            .max()
            .unwrap_or(0)
    }

    /// Whether `head` (the image's bytes at [`BLOCK_CHECK_OFFSET`]) matches
    /// the patch's validation block. A patch without one matches every image.
    pub fn block_check_matches(&self, head: &[u8]) -> bool {
        self.block_check
            .is_none_or(|b| head.get(..b.len()) == Some(b))
    }

    /// Whether the patch was made for the image `read` reads
    /// (`read(offset, buf)` fills `buf`, or fails past the end), `len` bytes
    /// long. Told by, in turn: the validation block; the undo data, which is
    /// what the image must hold; and, for a patch that rewrites the
    /// error-detection code of the sectors it changes, whether that code is
    /// right once its bytes are laid over this image's.
    pub fn fits(
        &self,
        len: u64,
        mut read: impl FnMut(u64, &mut [u8]) -> std::io::Result<()>,
    ) -> std::io::Result<Fit> {
        if self.end() > len {
            return Ok(Fit::No);
        }
        if let Some(want) = self.block_check {
            let mut head = vec![0u8; want.len()];
            read(BLOCK_CHECK_OFFSET, &mut head)?;
            return Ok(if head == want { Fit::Yes } else { Fit::No });
        }
        let mut undone = false;
        for r in self.records.iter().take(FIT_SECTORS) {
            let Some(undo) = r.undo.filter(|u| !u.is_empty()) else {
                continue;
            };
            let mut held = vec![0u8; undo.len()];
            read(r.offset, &mut held)?;
            if held != undo {
                return Ok(Fit::No);
            }
            undone = true;
        }
        if undone {
            return Ok(Fit::Yes);
        }
        self.fits_by_edc(&mut read)
    }

    /// [`Self::fits`]' last test.
    fn fits_by_edc(
        &self,
        read: &mut impl FnMut(u64, &mut [u8]) -> std::io::Result<()>,
    ) -> std::io::Result<Fit> {
        let mut sectors: Vec<u64> = Vec::new();
        for r in &self.records {
            let (at, end) = (r.offset % RAW_SECTOR, r.bytes.len() as u64);
            let edc = EDC_AT as u64;
            if at < edc + 4 && at + end > edc && sectors.last() != Some(&(r.offset / RAW_SECTOR)) {
                sectors.push(r.offset / RAW_SECTOR);
                if sectors.len() == FIT_SECTORS {
                    break;
                }
            }
        }
        let (mut right, mut wrong) = (0usize, 0usize);
        for s in sectors {
            let start = s * RAW_SECTOR;
            let mut raw = vec![0u8; RAW_SECTOR as usize];
            if read(start, &mut raw).is_err() {
                continue;
            }
            // Form 2 sectors keep their code elsewhere.
            if raw[0x12] & 0x20 != 0 {
                continue;
            }
            for r in &self.records {
                let end = r.offset + r.bytes.len() as u64;
                if end <= start || r.offset >= start + RAW_SECTOR {
                    continue;
                }
                let from = r.offset.max(start);
                let to = end.min(start + RAW_SECTOR);
                raw[(from - start) as usize..(to - start) as usize].copy_from_slice(
                    &r.bytes[(from - r.offset) as usize..(to - r.offset) as usize],
                );
            }
            let stored = u32::from_le_bytes([
                raw[EDC_AT],
                raw[EDC_AT + 1],
                raw[EDC_AT + 2],
                raw[EDC_AT + 3],
            ]);
            if psx_iso::write::edc_compute(&raw[SUBHEADER_AT..EDC_AT]) == stored {
                right += 1;
            } else {
                wrong += 1;
            }
        }
        // A sector the patch leaves as it was on both images checks out on
        // either, and a tool may leave one wrong: the majority decides.
        Ok(match right.cmp(&wrong) {
            std::cmp::Ordering::Greater => Fit::Yes,
            std::cmp::Ordering::Less => Fit::No,
            std::cmp::Ordering::Equal => Fit::Unknown,
        })
    }
}

/// Parse a PPF patch, as written by this crate or by the PPF tools: every
/// version, the validation block, per-record undo data and a trailing
/// `FILE_ID.DIZ`.
pub fn parse_ppf(ppf: &[u8]) -> anyhow::Result<Ppf<'_>> {
    use anyhow::{bail, ensure};
    ensure!(ppf.starts_with(b"PPF"), "this file is not a PPF disc patch");
    let version = match ppf.get(3..5) {
        Some(b"10") => 1,
        Some(b"20") => 2,
        Some(b"30") => 3,
        _ => bail!("this is an unknown version of the PPF format"),
    };
    ensure!(ppf.len() >= 0x38, "the PPF patch is cut short");
    let description = String::from_utf8_lossy(&ppf[6..0x38])
        .trim_end_matches([' ', '\0'])
        .to_string();
    // A FILE_ID.DIZ, when present, closes the file: records stop there.
    let body_end = find(ppf, b"@BEGIN_FILE_ID.DIZ").unwrap_or(ppf.len());
    let (mut pos, checked, undo) = match version {
        1 => (0x38, false, false),
        2 => (0x3C, true, false),
        _ => {
            ensure!(ppf.len() >= 0x3C, "the PPF patch is cut short");
            (0x3C, ppf[0x39] != 0, ppf[0x3A] != 0)
        }
    };
    let mut block_check = None;
    if checked {
        ensure!(
            pos + BLOCK_CHECK_LEN <= body_end,
            "the PPF patch is cut short"
        );
        if version == 2 || ppf[0x38] == IMAGE_TYPE_BIN {
            block_check = Some(&ppf[pos..pos + BLOCK_CHECK_LEN]);
        }
        pos += BLOCK_CHECK_LEN;
    }
    let offset_len = if version == 3 { 8 } else { 4 };
    let mut records = Vec::new();
    while pos < body_end {
        ensure!(
            pos + offset_len < body_end,
            "the PPF patch is cut short (a record header at {pos})"
        );
        let mut offset = [0u8; 8];
        offset[..offset_len].copy_from_slice(&ppf[pos..pos + offset_len]);
        let offset = u64::from_le_bytes(offset);
        let len = ppf[pos + offset_len] as usize;
        pos += offset_len + 1;
        let end = pos + if undo { len * 2 } else { len };
        ensure!(
            end <= body_end,
            "the PPF patch is cut short (a record at {pos})"
        );
        records.push(Record {
            offset,
            bytes: &ppf[pos..pos + len],
            undo: undo.then(|| &ppf[pos + len..end]),
        });
        pos = end;
    }
    Ok(Ppf {
        description,
        block_check,
        records,
    })
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Apply a PPF patch's records to an image in place. Returns the number of records
/// applied. Used by the round-trip test (and handy for verification tooling).
/// A patch whose validation block does not match the image is refused.
pub fn apply_ppf(image: &mut [u8], ppf: &[u8]) -> anyhow::Result<usize> {
    let p = parse_ppf(ppf)?;
    let at = BLOCK_CHECK_OFFSET as usize;
    anyhow::ensure!(
        p.block_check_matches(image.get(at..).unwrap_or(&[])),
        "the PPF patch was made for a different disc image (its validation block does not match)"
    );
    for &Record { offset, bytes, .. } in &p.records {
        let dst = usize::try_from(offset)
            .ok()
            .and_then(|at| image.get_mut(at..at.checked_add(bytes.len())?))
            .ok_or_else(|| anyhow::anyhow!("PPF record at {offset} past end of image"))?;
        dst.copy_from_slice(bytes);
    }
    Ok(p.records.len())
}

/// Apply a PPF patch to the image file at `path` in place, record by
/// record, without reading the whole image into memory. Everything is
/// checked before the first write: the validation block, and that every
/// record lands inside the file. Returns the number of records applied.
#[cfg(not(target_arch = "wasm32"))]
pub fn apply_ppf_to_file(path: &std::path::Path, ppf: &[u8]) -> anyhow::Result<usize> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let p = parse_ppf(ppf)?;
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?;
    let len = f.metadata()?.len();
    anyhow::ensure!(
        p.end() <= len,
        "the PPF patch writes past the end of the image ({} bytes, the patch needs {})",
        len,
        p.end()
    );
    if let Some(b) = p.block_check {
        let mut head = vec![0u8; b.len()];
        f.seek(SeekFrom::Start(BLOCK_CHECK_OFFSET))?;
        f.read_exact(&mut head)?;
        anyhow::ensure!(
            p.block_check_matches(&head),
            "the PPF patch was made for a different disc image (its validation block does not match)"
        );
    }
    let mut w = std::io::BufWriter::new(f);
    for &Record { offset, bytes, .. } in &p.records {
        w.seek(SeekFrom::Start(offset))?;
        w.write_all(bytes)?;
    }
    w.flush()?;
    Ok(p.records.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record at the end of the number range is past every image.
    #[test]
    fn a_record_past_every_number_is_refused() {
        let run = PatchRun {
            offset: u64::MAX,
            bytes: vec![1, 2],
        };
        let patch = write_ppf3("t", &[run]);
        assert!(apply_ppf(&mut [0; 16], &patch).is_err());
    }

    #[test]
    fn diff_finds_only_changed_runs() {
        let orig = vec![0u8; 16];
        let mut patched = orig.clone();
        patched[3] = 1;
        patched[4] = 2;
        patched[10] = 9;
        let runs = diff_runs(&orig, &patched);
        assert_eq!(
            runs,
            vec![
                PatchRun {
                    offset: 3,
                    bytes: vec![1, 2]
                },
                PatchRun {
                    offset: 10,
                    bytes: vec![9]
                },
            ]
        );
    }

    #[test]
    fn long_run_splits_at_255() {
        let orig = vec![0u8; 600];
        let patched = vec![0xABu8; 600];
        let runs = diff_runs(&orig, &patched);
        assert_eq!(runs.len(), 3, "600 changed bytes -> 255 + 255 + 90");
        assert_eq!(runs[0].bytes.len(), 255);
        assert_eq!(runs[1].bytes.len(), 255);
        assert_eq!(runs[2].bytes.len(), 90);
        assert_eq!(runs[1].offset, 255);
    }

    #[test]
    fn write_then_apply_round_trips() {
        let orig: Vec<u8> = (0..1000u32).map(|i| (i * 13) as u8).collect();
        let mut patched = orig.clone();
        for i in [7usize, 8, 9, 400, 401, 999] {
            patched[i] = patched[i].wrapping_add(0x55);
        }
        let runs = diff_runs(&orig, &patched);
        let ppf = write_ppf3("test patch", &runs);
        assert_eq!(&ppf[0..5], b"PPF30");
        assert_eq!(ppf[5], 0x02);

        let mut rebuilt = orig.clone();
        let n = apply_ppf(&mut rebuilt, &ppf).unwrap();
        assert_eq!(n, runs.len());
        assert_eq!(rebuilt, patched, "PPF apply reproduces the patched image");
    }

    #[test]
    fn empty_diff_yields_no_records() {
        let img = vec![1u8, 2, 3, 4];
        let runs = diff_runs(&img, &img);
        assert!(runs.is_empty());
        let ppf = write_ppf3("noop", &runs);
        assert_eq!(ppf.len(), 0x3C, "header only, no records");
    }

    fn header(block_check: bool, undo: bool) -> Vec<u8> {
        let mut out = write_ppf3("t", &[]);
        out[0x39] = block_check as u8;
        out[0x3A] = undo as u8;
        out
    }

    #[test]
    fn writer_output_round_trips_through_the_parser() {
        let runs = vec![
            PatchRun {
                offset: 3,
                bytes: vec![1, 2],
            },
            PatchRun {
                offset: 10,
                bytes: vec![9],
            },
        ];
        let ppf = write_ppf3("seed 1", &runs);
        let p = parse_ppf(&ppf).unwrap();
        assert_eq!(p.description, "seed 1");
        let got: Vec<_> = p.records.iter().map(|r| (r.offset, r.bytes)).collect();
        assert_eq!(got, vec![(3, &[1u8, 2][..]), (10, &[9u8][..])]);
        assert_eq!(p.end(), 11);
        let mut img = vec![0u8; 16];
        assert_eq!(apply_ppf(&mut img, &ppf).unwrap(), 2);
        assert_eq!(&img[3..5], &[1, 2]);
    }

    /// Undo data rides after each record's bytes and a FILE_ID.DIZ closes
    /// the file; neither is written to the image.
    #[test]
    fn undo_data_and_file_id_diz_are_skipped() {
        let mut ppf = header(false, true);
        ppf.extend_from_slice(&4u64.to_le_bytes());
        ppf.push(2);
        ppf.extend_from_slice(&[7, 8]); // new bytes
        ppf.extend_from_slice(&[0, 0]); // undo bytes
        ppf.extend_from_slice(b"@BEGIN_FILE_ID.DIZhello@END_FILE_ID.DIZ");
        ppf.extend_from_slice(&5u32.to_le_bytes());
        let p = parse_ppf(&ppf).unwrap();
        assert_eq!(
            p.records,
            vec![Record {
                offset: 4,
                bytes: &[7, 8],
                undo: Some(&[0, 0]),
            }]
        );
        let on = |image: [u8; 8]| {
            p.fits(8, |at, buf| {
                buf.copy_from_slice(&image[at as usize..][..buf.len()]);
                Ok(())
            })
            .unwrap()
        };
        assert_eq!(on([0; 8]), Fit::Yes);
        assert_eq!(on([5; 8]), Fit::No);
    }

    /// A validation block that does not match the image refuses the patch.
    #[test]
    fn a_mismatched_block_check_refuses() {
        let mut ppf = header(true, false);
        ppf.extend_from_slice(&[0xAA; BLOCK_CHECK_LEN]);
        ppf.extend_from_slice(&0u64.to_le_bytes());
        ppf.push(1);
        ppf.push(5);
        let size = BLOCK_CHECK_OFFSET as usize + BLOCK_CHECK_LEN;
        let mut img = vec![0u8; size];
        assert!(apply_ppf(&mut img, &ppf).is_err());
        img[BLOCK_CHECK_OFFSET as usize..].fill(0xAA);
        assert_eq!(apply_ppf(&mut img, &ppf).unwrap(), 1);
        assert_eq!(img[0], 5);
    }

    #[test]
    fn older_ppf_versions_are_read() {
        let mut one = b"PPF10\x00".to_vec();
        one.resize(0x38, b' ');
        let mut two = b"PPF20\x01".to_vec();
        two.resize(0x38, b' ');
        two.extend_from_slice(&40_000u32.to_le_bytes());
        two.extend_from_slice(&[0xAA; BLOCK_CHECK_LEN]);
        for p in [&mut one, &mut two] {
            p.extend_from_slice(&7u32.to_le_bytes());
            p.extend_from_slice(&[2, 0x11, 0x22]);
        }
        let mut img = vec![0u8; 40_000];
        assert_eq!(apply_ppf(&mut img, &one).unwrap(), 1);
        assert_eq!(&img[6..10], &[0, 0x11, 0x22, 0]);
        // PPF 2.0 always carries the validation block.
        assert!(apply_ppf(&mut img, &two).is_err());
        img[BLOCK_CHECK_OFFSET as usize..].fill(0xAA);
        assert_eq!(apply_ppf(&mut img, &two).unwrap(), 1);
        let e = parse_ppf(b"PPF40").unwrap_err();
        assert!(format!("{e}").contains("unknown version"), "{e}");
    }

    /// A patch that fixes the error-detection code of the sectors it changes
    /// fits the image it was made from and no other.
    #[test]
    fn a_patch_with_edc_tells_its_image() {
        let image = |seed: u8| {
            let mut img = vec![0u8; 3 * RAW_SECTOR as usize];
            for (s, raw) in img.chunks_mut(RAW_SECTOR as usize).enumerate() {
                for (i, b) in raw[0x18..EDC_AT].iter_mut().enumerate() {
                    *b = seed.wrapping_mul(i as u8).wrapping_add(s as u8);
                }
                let edc = psx_iso::write::edc_compute(&raw[SUBHEADER_AT..EDC_AT]);
                raw[EDC_AT..EDC_AT + 4].copy_from_slice(&edc.to_le_bytes());
            }
            img
        };
        let (own, other) = (image(3), image(5));
        let mut patched = own.clone();
        let sector = &mut patched[RAW_SECTOR as usize..2 * RAW_SECTOR as usize];
        sector[0x40..0x48].fill(0xEE);
        let edc = psx_iso::write::edc_compute(&sector[SUBHEADER_AT..EDC_AT]);
        sector[EDC_AT..EDC_AT + 4].copy_from_slice(&edc.to_le_bytes());
        let ppf = write_ppf3("t", &diff_runs(&own, &patched));
        let p = parse_ppf(&ppf).unwrap();
        let fit = |img: &[u8]| {
            p.fits(img.len() as u64, |at, buf| {
                buf.copy_from_slice(&img[at as usize..][..buf.len()]);
                Ok(())
            })
            .unwrap()
        };
        assert_eq!(fit(&own), Fit::Yes);
        assert_eq!(fit(&other), Fit::No);
        assert_eq!(fit(&own[..RAW_SECTOR as usize]), Fit::No);
        // Without the code there is nothing to tell by.
        let bare = write_ppf3(
            "t",
            &[PatchRun {
                offset: 0x40,
                bytes: vec![1],
            }],
        );
        let p = parse_ppf(&bare).unwrap();
        assert_eq!(p.fits(9000, |_, _| Ok(())).unwrap(), Fit::Unknown);
    }

    #[test]
    fn the_file_applier_matches_the_in_memory_one() {
        let dir = std::env::temp_dir().join(format!("legaia-ppf-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("img.bin");
        std::fs::write(&path, vec![0u8; 64]).unwrap();
        let runs = vec![PatchRun {
            offset: 60,
            bytes: vec![1, 2, 3, 4],
        }];
        let ppf = write_ppf3("t", &runs);
        assert_eq!(apply_ppf_to_file(&path, &ppf).unwrap(), 1);
        let img = std::fs::read(&path).unwrap();
        assert_eq!(&img[60..], &[1, 2, 3, 4]);
        // A record past the end is refused before anything is written.
        let past = write_ppf3(
            "t",
            &[PatchRun {
                offset: 62,
                bytes: vec![9, 9, 9],
            }],
        );
        assert!(apply_ppf_to_file(&path, &past).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), img);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

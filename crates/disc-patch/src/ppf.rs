//! PPF 3.0 (PlayStation Patch File) writer and reader.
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

/// Where a PPF 3.0 file's validation block is compared on a disc image:
/// 1024 bytes from this offset (sector 16, the volume descriptor, of a
/// Mode 2/2352 image), per the PPF 3.0 spec's `BIN` image type.
pub const PPF3_BLOCK_CHECK_OFFSET: u64 = 0x9320;
/// The length of the validation block.
pub const PPF3_BLOCK_CHECK_LEN: usize = 1024;

/// A parsed PPF 3.0 patch: its description, the optional validation block,
/// and its records in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ppf3<'a> {
    /// The 50-byte description field, trailing spaces and NULs trimmed.
    pub description: String,
    /// The 1024 bytes the target image must hold at
    /// [`PPF3_BLOCK_CHECK_OFFSET`], when the patch carries a block check.
    pub block_check: Option<&'a [u8]>,
    /// `(offset, bytes)` pairs, each overwriting the image at `offset`.
    pub records: Vec<(u64, &'a [u8])>,
}

impl Ppf3<'_> {
    /// One past the last byte any record writes.
    pub fn end(&self) -> u64 {
        self.records
            .iter()
            .map(|(o, b)| o + b.len() as u64)
            .max()
            .unwrap_or(0)
    }

    /// Whether `head` (the image's bytes at [`PPF3_BLOCK_CHECK_OFFSET`])
    /// matches the patch's validation block. A patch without one matches
    /// every image.
    pub fn block_check_matches(&self, head: &[u8]) -> bool {
        self.block_check
            .is_none_or(|b| head.get(..b.len()) == Some(b))
    }
}

/// Parse a PPF 3.0 patch, as written by this crate or by the PPF tools: the
/// optional 1024-byte validation block, per-record undo data and a trailing
/// `FILE_ID.DIZ` are all understood. PPF 1.0 / 2.0 files are refused by
/// name.
pub fn parse_ppf3(ppf: &[u8]) -> anyhow::Result<Ppf3<'_>> {
    use anyhow::{bail, ensure};
    if ppf.starts_with(b"PPF10") || ppf.starts_with(b"PPF20") {
        bail!(
            "this is an older PPF {} patch; only PPF 3.0 is supported",
            ppf[3] as char
        );
    }
    ensure!(
        ppf.starts_with(b"PPF30"),
        "this file is not a PPF disc patch"
    );
    ensure!(ppf.len() >= 0x3C, "PPF too short");
    ensure!(ppf[5] == 0x02, "unsupported PPF encoding {:#x}", ppf[5]);
    let description = String::from_utf8_lossy(&ppf[6..0x38])
        .trim_end_matches([' ', '\0'])
        .to_string();
    let block_check_flag = ppf[0x39] != 0;
    let undo = ppf[0x3A] != 0;
    // A FILE_ID.DIZ, when present, closes the file: records stop there.
    let body_end = find(ppf, b"@BEGIN_FILE_ID.DIZ").unwrap_or(ppf.len());
    let mut pos = 0x3C;
    let block_check = if block_check_flag {
        ensure!(
            pos + PPF3_BLOCK_CHECK_LEN <= body_end,
            "PPF validation block is truncated"
        );
        let b = &ppf[pos..pos + PPF3_BLOCK_CHECK_LEN];
        pos += PPF3_BLOCK_CHECK_LEN;
        Some(b)
    } else {
        None
    };
    let mut records = Vec::new();
    while pos < body_end {
        if pos + 9 > body_end {
            bail!("truncated PPF record header at {pos}");
        }
        let offset = u64::from_le_bytes(ppf[pos..pos + 8].try_into().unwrap());
        let len = ppf[pos + 8] as usize;
        pos += 9;
        let skip = if undo { len * 2 } else { len };
        if pos + skip > body_end {
            bail!("truncated PPF record body at {pos}");
        }
        records.push((offset, &ppf[pos..pos + len]));
        pos += skip;
    }
    Ok(Ppf3 {
        description,
        block_check,
        records,
    })
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Apply PPF 3.0 records to an image in place. Returns the number of records
/// applied. Used by the round-trip test (and handy for verification tooling).
/// A patch whose validation block does not match the image is refused.
pub fn apply_ppf3(image: &mut [u8], ppf: &[u8]) -> anyhow::Result<usize> {
    let p = parse_ppf3(ppf)?;
    let at = PPF3_BLOCK_CHECK_OFFSET as usize;
    anyhow::ensure!(
        p.block_check_matches(image.get(at..).unwrap_or(&[])),
        "the PPF patch was made for a different disc image (its validation block does not match)"
    );
    for &(offset, bytes) in &p.records {
        let offset = usize::try_from(offset)?;
        let dst = image
            .get_mut(offset..offset + bytes.len())
            .ok_or_else(|| anyhow::anyhow!("PPF record at {offset} past end of image"))?;
        dst.copy_from_slice(bytes);
    }
    Ok(p.records.len())
}

/// Apply a PPF 3.0 patch to the image file at `path` in place, record by
/// record, without reading the whole image into memory. Everything is
/// checked before the first write: the validation block, and that every
/// record lands inside the file. Returns the number of records applied.
#[cfg(not(target_arch = "wasm32"))]
pub fn apply_ppf3_to_file(path: &std::path::Path, ppf: &[u8]) -> anyhow::Result<usize> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let p = parse_ppf3(ppf)?;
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
        f.seek(SeekFrom::Start(PPF3_BLOCK_CHECK_OFFSET))?;
        f.read_exact(&mut head)?;
        anyhow::ensure!(
            p.block_check_matches(&head),
            "the PPF patch was made for a different disc image (its validation block does not match)"
        );
    }
    let mut w = std::io::BufWriter::new(f);
    for &(offset, bytes) in &p.records {
        w.seek(SeekFrom::Start(offset))?;
        w.write_all(bytes)?;
    }
    w.flush()?;
    Ok(p.records.len())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let n = apply_ppf3(&mut rebuilt, &ppf).unwrap();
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
        let p = parse_ppf3(&ppf).unwrap();
        assert_eq!(p.description, "seed 1");
        assert_eq!(p.records, vec![(3, &[1u8, 2][..]), (10, &[9u8][..])]);
        assert_eq!(p.end(), 11);
        let mut img = vec![0u8; 16];
        assert_eq!(apply_ppf3(&mut img, &ppf).unwrap(), 2);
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
        let p = parse_ppf3(&ppf).unwrap();
        assert_eq!(p.records, vec![(4, &[7u8, 8][..])]);
    }

    /// A validation block that does not match the image refuses the patch.
    #[test]
    fn a_mismatched_block_check_refuses() {
        let mut ppf = header(true, false);
        ppf.extend_from_slice(&[0xAA; PPF3_BLOCK_CHECK_LEN]);
        ppf.extend_from_slice(&0u64.to_le_bytes());
        ppf.push(1);
        ppf.push(5);
        let size = PPF3_BLOCK_CHECK_OFFSET as usize + PPF3_BLOCK_CHECK_LEN;
        let mut img = vec![0u8; size];
        assert!(apply_ppf3(&mut img, &ppf).is_err());
        img[PPF3_BLOCK_CHECK_OFFSET as usize..].fill(0xAA);
        assert_eq!(apply_ppf3(&mut img, &ppf).unwrap(), 1);
        assert_eq!(img[0], 5);
    }

    #[test]
    fn older_ppf_versions_are_named() {
        let e = parse_ppf3(b"PPF20\x01xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx")
            .unwrap_err();
        assert!(format!("{e}").contains("PPF 2"), "{e}");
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
        assert_eq!(apply_ppf3_to_file(&path, &ppf).unwrap(), 1);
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
        assert!(apply_ppf3_to_file(&path, &past).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), img);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

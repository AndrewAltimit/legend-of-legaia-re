//! A read of the whole image, for the player who wants to know whether their
//! disc copy is good: every sector against the checksum the disc stores in
//! it, and the file's SHA-256 against the known copies.
//!
//! A raw 2352-byte dump keeps each sector's EDC, so damage shows without
//! anything to compare with. Opening a disc reads a few sectors only, and an
//! image with a hole in the middle opens fine.

use crate::iso9660;
use crate::raw::{RawDisc, SECTOR_SIZE, SECTOR_SYNC, USER_DATA_SIZE};
use crate::write::{edc_compute, is_form2};
use sha2::{Digest, Sha256};
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Known-good SHA-256 hashes for supported disc images.
///
/// The .bin hashes here are full-image SHA-256 for Mode2/2352 dumps. Different
/// dumping tools / settings may produce different hashes for the same disc;
/// canonical per-track verification belongs to the Redump project. These
/// hashes are recorded against the project author's dump as a sanity check.
pub const KNOWN_HASHES: &[(&str, &str)] = &[
    (
        "Legend of Legaia (USA) - SCUS-94254 - Mode2/2352 .bin",
        "e6120a5d70716dd2f026a2da32d0171d52651971b52c4347a68541299f75258c",
    ),
    // The PAL builds the engine plays through a relocation map
    // (experimental): docs/reference/pal-builds.md.
    (
        "Legend of Legaia (France) - SCES-01944 - Mode2/2352 .bin (experimental)",
        "13e2971e518ecad0d01447cf70b810017e181a8f268bea681453dc57beb0c307",
    ),
    (
        "Legend of Legaia (Germany) - SCES-01945 - Mode2/2352 .bin (experimental)",
        "56a798ad58fa86def09e257d7f2fb8a16376a4f0d83b36779ff2aecd988f9931",
    ),
    (
        "Legend of Legaia (Italy) - SCES-01946 - Mode2/2352 .bin (experimental)",
        "7780f9c23fc4415c11aff7d177b292cdfa54e9b1064311ffeed700de6bfabdc1",
    ),
    (
        "Legend of Legaia (Spain) - SCES-01947 - Mode2/2352 .bin (experimental)",
        "a2023b98e3605f0d69968b54c81956590f781edfb775fe868a8e5310a22c26da",
    ),
];

/// The [`KNOWN_HASHES`] label for `sha256` (hex, either case).
pub fn known_copy(sha256: &str) -> Option<&'static str> {
    KNOWN_HASHES
        .iter()
        .find(|(_, h)| h.eq_ignore_ascii_case(sha256))
        .map(|(label, _)| *label)
}

/// What reading the whole image found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// Sectors read.
    pub sectors: u64,
    /// Sectors that do not match their own checksum, or are no sector at all.
    pub bad: u64,
    /// The files those sectors belong to, in disc order.
    pub bad_files: Vec<String>,
    /// The file's SHA-256, lower-case hex.
    pub sha256: String,
}

/// How a [`Check`] reads to a player: one line, and what to do or know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub good: bool,
    pub what: String,
    pub more: String,
}

impl Check {
    /// The result in words. `patched` is whether the image is already known
    /// to be a patched or translated copy, which some patches leave with
    /// checksums they never updated.
    pub fn verdict(&self, patched: bool) -> Verdict {
        if known_copy(&self.sha256).is_some() {
            return Verdict {
                good: true,
                what: "This disc copy is complete and correct.".into(),
                more: "It is the same as the known good copy, byte for byte.".into(),
            };
        }
        if self.bad == 0 {
            return Verdict {
                good: true,
                what: "No damage found in this disc copy.".into(),
                more: if patched {
                    "It differs from the original disc because it is patched.".into()
                } else {
                    "It is not the same file as the known copy, as with some other dump \
                     programs or a patch."
                        .into()
                },
            };
        }
        let (count, are) = match self.bad {
            1 => ("1 sector".to_string(), "is"),
            n => (format!("{n} sectors"), "are"),
        };
        let place = match self.bad_files.as_slice() {
            [] => String::new(),
            [one] => format!(" in {one}"),
            [one, two] => format!(" in {one} and {two}"),
            [one, rest @ ..] => format!(" in {one} and {} more files", rest.len()),
        };
        if patched {
            return Verdict {
                good: false,
                what: format!("{count}{place} {are} changed."),
                more: "Some patches do this and still play. If the game stops, patch a fresh copy."
                    .into(),
            };
        }
        Verdict {
            good: false,
            what: format!("This disc copy is damaged: {count}{place} {are} wrong."),
            more: "The game can stop or look wrong there. Copy your disc again.".into(),
        }
    }

    /// [`Self::verdict`] where nothing says whether the image is patched.
    pub fn verdict_of_any(&self) -> Verdict {
        let mut v = self.verdict(false);
        if !v.good {
            v.more
                .push_str(" A patched copy can show this and still play.");
        }
        v
    }
}

/// Whether one raw sector matches the checksum stored in it. A Form 2 sector
/// may leave its checksum blank, and then has none to miss.
pub fn sector_is_good(sector: &[u8]) -> bool {
    if sector.len() != SECTOR_SIZE || sector[..12] != SECTOR_SYNC {
        return false;
    }
    let (range, at) = if is_form2(sector) {
        (16..0x92C, 0x92C)
    } else {
        (16..0x818, 0x818)
    };
    let stored = u32::from_le_bytes([sector[at], sector[at + 1], sector[at + 2], sector[at + 3]]);
    (stored == 0 && is_form2(sector)) || edc_compute(&sector[range]) == stored
}

/// Read all of `bin`. `progress` hears percentages. `Ok(None)` when `stop`
/// was set before the end.
pub fn check_image(
    bin: &Path,
    mut progress: impl FnMut(u8),
    stop: &AtomicBool,
) -> io::Result<Option<Check>> {
    let mut file = std::fs::File::open(bin)?;
    let len = file.metadata()?.len().max(1);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; SECTOR_SIZE * 512];
    let (mut sectors, mut done) = (0u64, 0u64);
    let mut bad: Vec<u64> = Vec::new();
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let mut have = 0;
        while have < buf.len() {
            match file.read(&mut buf[have..]) {
                Ok(0) => break,
                Ok(n) => have += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        if have == 0 {
            break;
        }
        hasher.update(&buf[..have]);
        // A tail shorter than a sector is not a sector of the disc.
        for s in buf[..have].as_chunks::<SECTOR_SIZE>().0 {
            if !sector_is_good(s) {
                bad.push(sectors);
            }
            sectors += 1;
        }
        done += have as u64;
        progress((done * 100 / len).min(100) as u8);
    }
    let sha256 = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(Some(Check {
        sectors,
        bad: bad.len() as u64,
        bad_files: files_at(bin, &bad),
        sha256,
    }))
}

/// The disc's files that hold any of `sectors` (ascending), in disc order.
/// Empty when the file table itself is unreadable.
fn files_at(bin: &Path, sectors: &[u64]) -> Vec<String> {
    if sectors.is_empty() {
        return Vec::new();
    }
    let Some(mut files) = RawDisc::open(bin).ok().and_then(|mut disc| {
        let vol = iso9660::read_volume(&mut disc).ok()?;
        iso9660::walk_files(&mut disc, &vol.root).ok()
    }) else {
        return Vec::new();
    };
    files.sort_by_key(|(_, f)| f.lba);
    files
        .into_iter()
        .filter(|(_, f)| {
            let start = u64::from(f.lba);
            let end = start + u64::from(f.size).div_ceil(USER_DATA_SIZE as u64);
            let i = sectors.partition_point(|&s| s < start);
            sectors.get(i).is_some_and(|&s| s < end)
        })
        .map(|(name, _)| name)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::write::encode_mode2_form1_sector;

    fn sector(fill: u8) -> Vec<u8> {
        let mut s = vec![fill; SECTOR_SIZE];
        s[..12].copy_from_slice(&SECTOR_SYNC);
        s[15] = 2;
        s[16..24].copy_from_slice(&[0, 0, 8, 0, 0, 0, 8, 0]);
        encode_mode2_form1_sector(&mut s).unwrap();
        s
    }

    fn checked(image: &[u8]) -> Check {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("d.bin");
        std::fs::write(&p, image).unwrap();
        check_image(&p, |_| {}, &AtomicBool::new(false))
            .unwrap()
            .unwrap()
    }

    #[test]
    fn one_changed_byte_and_a_hole_are_counted() {
        let mut image: Vec<u8> = (0..600u32).flat_map(|i| sector(i as u8)).collect();
        assert_eq!((checked(&image).sectors, checked(&image).bad), (600, 0));
        image[SECTOR_SIZE * 40 + 100] ^= 1;
        image[SECTOR_SIZE * 550..SECTOR_SIZE * 553].fill(0);
        let c = checked(&image);
        assert_eq!(c.bad, 4);
        assert!(!c.verdict(false).good);
    }

    #[test]
    fn a_form_2_sector_may_leave_its_checksum_blank() {
        let mut s = vec![7u8; SECTOR_SIZE];
        s[..12].copy_from_slice(&SECTOR_SYNC);
        s[16..24].copy_from_slice(&[1, 0, 0x64, 0, 1, 0, 0x64, 0]);
        assert!(!sector_is_good(&s));
        s[0x92C..].fill(0);
        assert!(sector_is_good(&s));
    }

    #[test]
    fn a_stopped_read_has_no_result() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("d.bin");
        std::fs::write(&p, sector(1)).unwrap();
        assert_eq!(
            check_image(&p, |_| {}, &AtomicBool::new(true)).unwrap(),
            None
        );
    }

    #[test]
    fn the_verdict_says_where_and_what_to_do() {
        let c = |bad, files: &[&str]| Check {
            sectors: 9,
            bad,
            bad_files: files.iter().map(|s| s.to_string()).collect(),
            sha256: String::new(),
        };
        let v = c(1, &["PROT.DAT"]).verdict(false);
        assert_eq!(
            v.what,
            "This disc copy is damaged: 1 sector in PROT.DAT is wrong."
        );
        assert!(v.more.contains("Copy your disc again"));
        assert!(c(1, &[]).verdict_of_any().more.contains("patched copy"));
        assert!(!c(0, &[]).verdict_of_any().more.contains("patched copy"));
        let v = c(12, &["A", "B", "C"]).verdict(true);
        assert!(
            v.what
                .starts_with("12 sectors in A and 2 more files are changed")
        );
        assert!(v.more.contains("still play"));
        assert!(c(0, &[]).verdict(true).good);
        let known = Check {
            sha256: KNOWN_HASHES[0].1.to_uppercase(),
            ..c(0, &[])
        };
        assert!(known.verdict(false).what.contains("correct"));
    }
}

//! The last expansion pack read from its bundle.
//!
//! The page asks for one bundle several times over: to list it, to load it,
//! and again for every map the workbench opens. [`PackRead`] keeps the last
//! one, so the same bytes are read once, and reads it a part at a time for a
//! page that wants its thread back in between. Whoever asks gets what
//! reading the bytes there and then gives.

use std::sync::Arc;

use legaia_expansion_format::ExpansionPack;
use legaia_expansion_format::share::{ImportError, PackSummary, ReadJob};
use legaia_expansion_format::validate::Issue;

/// A bundle through every import gate.
pub(crate) struct ReadPack {
    bytes: Vec<u8>,
    /// Whether the validator ran: [`Self::issues`] are its.
    validated: bool,
    pub pack: Arc<ExpansionPack>,
    pub summary: PackSummary,
    pub issues: Vec<Issue>,
}

/// A read under way.
struct Reading {
    bytes: Vec<u8>,
    validate: bool,
    job: ReadJob,
}

impl Reading {
    fn new(bytes: &[u8], validate: bool) -> Self {
        Self {
            bytes: bytes.to_vec(),
            validate,
            job: ReadJob::new(bytes.to_vec(), validate),
        }
    }

    /// Whether what this reads answers a request for `bytes`.
    fn serves(&self, bytes: &[u8], validate: bool) -> bool {
        self.bytes == bytes && (self.validate || !validate)
    }
}

/// The last bundle read, and the one being read.
#[derive(Default)]
pub(crate) struct PackRead {
    last: Option<ReadPack>,
    reading: Option<Reading>,
}

impl PackRead {
    fn has(&self, bytes: &[u8], validate: bool) -> bool {
        (self.last.as_ref()).is_some_and(|r| r.bytes == bytes && (r.validated || !validate))
    }

    /// Start reading `bytes`, unless they are the last ones read. A read of
    /// other bytes under way is dropped.
    pub fn begin(&mut self, bytes: &[u8], validate: bool) {
        self.reading = (!self.has(bytes, validate)).then(|| Reading::new(bytes, validate));
    }

    /// Drop the read under way, if any. The last bundle read is kept.
    pub fn drop_reading(&mut self) {
        self.reading = None;
    }

    /// Run the next part of the read. `true` while more is left.
    pub fn step(&mut self) -> bool {
        self.try_step().unwrap_or(false)
    }

    fn try_step(&mut self) -> Result<bool, ImportError> {
        let Some(mut r) = self.reading.take() else {
            return Ok(false);
        };
        match r.job.step()? {
            None => self.reading = Some(r),
            Some((i, issues)) => {
                self.last = Some(ReadPack {
                    bytes: r.bytes,
                    validated: r.validate,
                    pack: Arc::new(i.pack),
                    summary: i.summary,
                    issues,
                });
            }
        }
        Ok(self.reading.is_some())
    }

    /// The pack in `bytes`: the last one read, or read now - to its end where
    /// a read of it is under way. `validate` asks for its issues.
    pub fn of(&mut self, bytes: &[u8], validate: bool) -> Result<&ReadPack, ImportError> {
        if !self.has(bytes, validate) {
            if !(self.reading.as_ref()).is_some_and(|r| r.serves(bytes, validate)) {
                self.reading = Some(Reading::new(bytes, validate));
            }
            while self.try_step()? {}
        }
        Ok(self.last.as_ref().expect("just read"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(name: &str) -> Vec<u8> {
        let mut f = legaia_expansion_format::PackFiles::new();
        let manifest = format!("id = \"{name}\"\nname = \"\"\nversion = \"1.0.0\"\n");
        f.insert("pack.toml".into(), manifest.into_bytes());
        legaia_expansion_format::bundle::write_bundle(&f).expect("bundle")
    }

    /// A read asked for in the middle of another, or of a bundle that was
    /// replaced, gives the bundle asked for with its own issues.
    #[test]
    fn a_read_overtaken_answers_for_what_is_asked() {
        let (a, b) = (bundle("a"), bundle("b"));
        let mut r = PackRead::default();
        r.begin(&a, true);
        assert!(r.step());
        r.begin(&b, true);
        assert!(r.step());
        assert_eq!(r.of(&a, true).unwrap().pack.manifest.id, "a");
        r.begin(&b, true);
        r.step();
        assert_eq!(r.of(&b, true).unwrap().pack.manifest.id, "b");
        // Finished in steps, the same pack is handed out again.
        r.begin(&a, true);
        while r.step() {}
        let first = r.of(&a, true).unwrap().pack.clone();
        assert!(Arc::ptr_eq(&first, &r.of(&a, false).unwrap().pack));
        // An unvalidated read does not stand in for a validated one.
        while r.step() {}
        r.begin(&b, false);
        while r.step() {}
        assert!(r.of(&b, false).unwrap().issues.is_empty());
        assert!(
            !r.of(&b, true).unwrap().issues.is_empty(),
            "a pack with no name"
        );
        // A refused bundle leaves the last one alone.
        r.begin(b"no pack", true);
        while r.step() {}
        assert!(r.of(b"no pack", true).is_err());
        assert_eq!(r.of(&b, true).unwrap().pack.manifest.id, "b");
    }
}

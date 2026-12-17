//! The director's command record: every command a host's routing hands the
//! director, as issued, folded into a running digest.
//!
//! What sounds depends on the output (a voice keys only while one is free, a
//! CD-XA clip only once its span is staged), so two hosts with different
//! outputs can sound different things from the same commands. What the host
//! **asks** for depends on the host's routing alone. This is the ask: the BGM
//! commands, the SFX cues enqueued and those that came due (keyed or not), the
//! retail-ring cues that came due, the immediate blips, the CD-XA clip and
//! arts-shout requests. Two hosts fed one pad script must issue the same
//! sequence; `host_trace` compares the digest frame by frame.

use std::collections::VecDeque;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// One command the director received.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioCommand {
    /// A BGM start (op `0x35`), by id, before the director's re-emit dedupe.
    BgmStart(u16),
    /// A BGM start that stages its own VAB (a global-pool track).
    BgmStartOwned(u16),
    BgmPause,
    BgmResume,
    BgmStop,
    BgmUnhaltPause,
    /// A cue queued on the delay scheduler: `(id, frames)`.
    SfxEnqueue(u16, u16),
    /// A queued cue that came due this frame, keyed or not.
    SfxDue(u16),
    /// A retail-ring cue that came due this frame, keyed or not.
    RingDue(i16),
    /// A cue fired at once, off the scheduler (a UI blip).
    SfxNow(u16),
    /// The sustained-cue teardown (`FUN_80017910`).
    SfxReleaseSustained,
    /// A CD-XA clip request: `(clip slot, channel, duration sectors)`.
    XaClip(u32, u32, u32),
    /// The sounding CD-XA clip stopped (the battle module pager's queue,
    /// `FUN_8003ED04`).
    XaStop,
    /// An arts-voice shout request: `(character slot, action)`.
    Shout(u8, u8),
    /// The CD input's reverb send turned on or off (`SPUCNT` bit 2), logged
    /// on the edge.
    CdReverb(bool),
    /// An expansion pack's own track started: `(music id, fade frames)`.
    PackTrack(u16, u16),
    /// A retail track started cross-fading (a pack's music zone):
    /// `(id, fade frames)`.
    BgmFade(u16, u16),
    /// An expansion pack's sound played, by a hash of its key.
    PackSound(u64),
}

/// How many recent commands [`AudioCommandLog::recent`] keeps for a report.
const RECENT: usize = 32;

/// The running record (see the module docs).
#[derive(Debug, Clone, Default)]
pub struct AudioCommandLog {
    digest: u64,
    count: u64,
    recent: VecDeque<AudioCommand>,
}

/// A hasher whose `usize` is 64 bits on every target: a slice's length prefix
/// and an enum's discriminant digest alike on `wasm32` and on a native host,
/// so the two hosts' traces compare across a process boundary
/// (`scripts/ci/host-pair.mjs`).
pub(crate) struct TargetFreeHasher(DefaultHasher);

impl TargetFreeHasher {
    pub(crate) fn new() -> Self {
        Self(DefaultHasher::new())
    }
}

impl Hasher for TargetFreeHasher {
    fn write(&mut self, bytes: &[u8]) {
        self.0.write(bytes);
    }
    fn write_usize(&mut self, n: usize) {
        self.0.write_u64(n as u64);
    }
    fn finish(&self) -> u64 {
        self.0.finish()
    }
}

impl AudioCommandLog {
    /// Fold one command in.
    pub fn push(&mut self, cmd: AudioCommand) {
        let mut h = TargetFreeHasher::new();
        self.digest.hash(&mut h);
        cmd.hash(&mut h);
        self.digest = h.finish();
        self.count += 1;
        if self.recent.len() == RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back(cmd);
    }

    /// The digest of every command so far, in order.
    pub fn digest(&self) -> u64 {
        self.digest
    }

    /// How many commands have been folded in.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// The last few commands, oldest first.
    pub fn recent(&self) -> impl Iterator<Item = &AudioCommand> {
        self.recent.iter()
    }
}

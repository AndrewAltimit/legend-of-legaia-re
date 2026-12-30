//! Tick-driven sequencer: drives a [`crate::Spu`] from a parsed
//! [`psx_seq::Seq`] + a loaded [`crate::vab_bind::VabBank`].
//!
//! Models the public surface of Sony's libsnd SsAPI sequencer
//! (`SsSeqOpen`/`SsSeqPlay`/`SsSeqClose`/`SsSeqSetVol`) without copying any
//! Sony bytes. The mapping it implements:
//!
//! - One sequencer drives **one** SEQ + **one** VAB bank.
//! - Channels 0..=15 map to **logical voice slots**; the sequencer assigns
//!   physical SPU voices on key-on by linear scan over the 24 voices, picks
//!   the first idle one, and remembers the `(channel, key) → voice` binding
//!   so the matching key-off can shut it down.
//! - Tempo is stored as microseconds-per-quarter-note; the SsAPI runtime
//!   advances a tick clock at `ppqn` ticks per quarter note.
//! - Timing uses an **exact integer accumulator** clocked in SPU samples
//!   (44.1 kHz) - no floating-point per-tick rate, so there is no drift on
//!   long tracks and playback is bit-deterministic. The accumulator counts
//!   in units of `sample × ppqn × 1_000_000`; an event whose delta is
//!   `d` ticks fires once the accumulator reaches `d × tempo_us × 44100`
//!   (the algebraic rearrangement of `elapsed_seconds ≥ d × tempo_us /
//!   (ppqn × 1e6)`), which keeps every term an integer.
//! - Tempo events from the SEQ override the running tempo at the event
//!   time (matching libsnd's mid-stream `0xFF 0x51`).
//! - Loop points are read **from the stream**: PSX SEQ encodes them as
//!   NRPN-style control changes on status `0xB0` - controller 99 (`0x63`)
//!   value 20 = Loop Start, value 30 = Loop Forever. When a Loop Start fires
//!   the sequencer remembers the position; a later Loop Forever (or an
//!   end-of-track that follows a Loop Start) rewinds to that marker rather
//!   than to the beginning. An external [`Sequencer::set_loop_to`] remains as
//!   a fallback for the handful of retail tracks that carry no markers.
//!
//! Tests use synthetic SEQs + a stubbed `VabBank` shape so no Sony bytes
//! are ever instantiated.

use crate::spu::voice::SPU_INTERNAL_RATE;
use crate::vab_bind::VabBank;
use psx_seq::Seq;

mod channel_math;
mod clock;
mod events;
mod records;
mod transport;
mod voices;

pub use channel_math::channel_tail;
use channel_math::*;
pub use records::VoiceRecord;
use voices::SILENT_RING_LEN;
pub use voices::choose_voice;
pub use voices::{flush_key_on_lag, flush_key_on_lag_with};

/// Number of MIDI channels (the SsAPI dispatcher iterates 0..=15).
pub const CHANNELS: usize = 16;

/// libsnd default initial tempo when the SEQ header is broken: 120 BPM.
pub const DEFAULT_TEMPO_US_PER_QN: u32 = 500_000;

/// [`crate::seq_calc::retail_effective_us_per_qn`], falling back to the
/// exact tempo where retail's slow mode would apply.
fn retail_play_tempo(us_per_qn: u32, ppqn: u16) -> u32 {
    crate::seq_calc::retail_effective_us_per_qn(us_per_qn, ppqn)
        .unwrap_or(us_per_qn)
        .max(1)
}

/// [`retail_play_tempo`] for the header tempo, which the SEQ open rounds to
/// the nearest BPM where the tempo meta handler truncates
/// ([`crate::seq_calc::header_bpm`]).
fn retail_header_play_tempo(us_per_qn: u32, ppqn: u16) -> u32 {
    crate::seq_calc::retail_effective_header_us_per_qn(us_per_qn, ppqn)
        .unwrap_or(us_per_qn)
        .max(1)
}

/// NRPN-style controller that carries SEQ loop markers (controller 99).
const CC_LOOP_MARKER: u8 = 0x63;
/// Data entry (CC 6): after a Loop Start, the loop's count.
const CC_DATA_ENTRY: u8 = 0x06;
/// NRPN LSB (CC 98): after a Loop Start, the loop's count as well. Retail's
/// control-change dispatch `FUN_8006171C` sends CC 6 to `FUN_80060A94` and
/// CC 98 to `FUN_8006126C` (`0x800617E8..0x800618B4`), and both store the
/// count the same way (`0x80060B24..0x80060B58`, `0x800612BC..0x800612E8`).
const CC_NRPN_LSB: u8 = 0x62;
/// The count that loops for good.
const LOOP_REPEAT_FOREVER: u8 = 0x7F;
/// `CC_LOOP_MARKER` value marking a Loop Start point.
const LOOP_START_VALUE: u8 = 20;
/// `CC_LOOP_MARKER` value marking Loop Forever (jump to the last Loop Start).
const LOOP_FOREVER_VALUE: u8 = 30;

/// Per-channel state carried across events.
#[derive(Debug, Clone, Copy)]
struct ChannelState {
    /// Current program (set by `ProgramChange`).
    program: u8,
    /// Per-channel volume (CC 7), 0..=127.
    volume: u8,
    /// Per-channel pan (CC 10), 0..=127.
    pan: u8,
    /// Last program-change tick. Diagnostic only.
    _last_pc_tick: u64,
}

impl Default for ChannelState {
    fn default() -> Self {
        Self {
            program: 0,
            volume: 127,
            pan: PAN_CENTER,
            _last_pc_tick: 0,
        }
    }
}

/// What retail's per-voice driver record (`0x801CDB50`, stride `0x36`) tells a
/// bend about the note last keyed on the voice. It outlives the note: retail's
/// bend tests the record alone, so a releasing voice still bends.
#[derive(Debug, Clone, Copy)]
struct VoiceNote {
    program: usize,
    tone: usize,
    key: u8,
    /// The record's channel (`+0x0C`), raw velocity (`+0x08`) and the channel
    /// pan the note keyed with (`+0x0A`): what a sequence-volume walk rebuilds
    /// the voice from.
    channel: u8,
    velocity: u8,
    pan: u8,
    /// The voice's key-on count right after this note keyed it; `None` until
    /// the flush does. A different count means a cue took the voice.
    stamp: Option<u32>,
    /// A bend that reached the note before its flush: retail's writes the
    /// shadow pitch register the flush hands over.
    staged_wheel: Option<u8>,
    /// The same for a volume walk: the shadow volume registers.
    staged_mix: Option<(i16, i16)>,
}

/// Where the delta-time pump stands: the pending wait and the live tempo
/// ([`Sequencer::pump_clock`]).
#[derive(Debug, Clone, Copy)]
pub struct PumpClock {
    wait: Option<i64>,
    tempo_us_per_qn: u32,
    header_tempo: bool,
}

impl PumpClock {
    /// The clock of a score whose last tempo came from a tempo meta: `wait`
    /// tenths of a tick to its next event, at `tempo_us_per_qn`.
    pub fn at(wait: i64, tempo_us_per_qn: u32) -> Self {
        Self {
            wait: Some(wait),
            tempo_us_per_qn,
            header_tempo: false,
        }
    }
}

/// The voice records a closed sequence leaves on its slot
/// ([`Sequencer::tail_records`], [`Sequencer::adopt_tail_records`]).
#[derive(Debug, Clone, Copy)]
pub struct TailRecords([Option<VoiceNote>; crate::spu::NUM_VOICES]);

impl TailRecords {
    /// No record left.
    pub const fn none() -> Self {
        Self([None; crate::spu::NUM_VOICES])
    }

    /// How many voices hold a record.
    pub fn len(&self) -> usize {
        self.0.iter().flatten().count()
    }

    /// No voice holds a record.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Active note tracker: `(channel, key, voice)` so a NoteOff can find the
/// voice that was started for the matching NoteOn.
#[derive(Debug, Clone, Copy)]
struct ActiveNote {
    channel: u8,
    voice: u8,
    /// The note's raw velocity, program and layer tone: a CC7 or CC10
    /// re-derives the voice volume from these through the whole retail chain
    /// ([`Sequencer::note_volume`]), as libsnd's re-key does, rather than
    /// rescaling an already-rounded value.
    velocity: u8,
    program: usize,
    tone: usize,
    /// The voice's [`crate::spu::voice::Voice::key_on_count`] right after
    /// this note keyed it. A different count means an SFX cue re-keyed the
    /// voice under the note; the note then no longer owns it. For a note
    /// still [`Self::pending`], the count before its key-on.
    key_on_stamp: u32,
    /// `Some(id)` while the note's key-on waits for the next flush
    /// ([`Sequencer::flush_key_ons`]); `None` once it has keyed the voice.
    pending: Option<u32>,
}

/// One layer of a note-on staged for the next flush: the voice is chosen and
/// reserved, the key-on itself is not yet written.
#[derive(Debug, Clone, Copy)]
struct PendingKey {
    id: u32,
    voice: u8,
    key: u8,
    velocity: u8,
    program: usize,
    tone: usize,
}

/// The sequence volume the game gives every BGM sequence: `FUN_8002614C`
/// passes its argument to `FUN_80064890` (`SsSeqSetVol`, both sides) for each
/// sound-source record, and its callers pass `(DAT_8007B6EC << 15) >> 16` -
/// `215` in 90 of the 98 catalogued states, so `107`. The mednafen library's
/// field and battle states read `107` in the playing sequence's `+0x58` /
/// `+0x5A`.
pub const RETAIL_BGM_SEQ_VOL: u8 = 107;

/// SPU samples between two retail key-on flushes: libsnd's `SsSeqCalc` runs
/// once per vsync, processes every event due, then flushes the staged
/// key-off and key-on masks (`FUN_80065BAC`).
pub const FLUSH_SAMPLES: u64 = (SPU_INTERNAL_RATE / 60) as u64;

/// The vsync rate new sequencers clock their `SsSeqCalc` at: `60`, or `50`
/// for the PAL clock ([`set_vsync_hz`]).
static VSYNC_HZ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(60);

/// Clock every sequencer at `hz` vsyncs a second: `50` on the PAL clock,
/// `60` otherwise (any other value reads as `60`). A sequencer created from
/// here on starts on it; one already playing takes it up at its next flush
/// boundary.
///
/// A PAL program calls `SsSetTickMode(4)` where the NA one calls
/// `SsSetTickMode(1)` (Spanish `0x80026688`, `li a0,4`, against NA
/// `move a0,v0` with `v0 = 1`), and libsnd's arm for mode `4`
/// (`0x80064720`) installs a tick divisor of `50` where mode `1` installs
/// `60`. With the vsync at 50 Hz the tempo budget is spent fifty times a
/// second in `882`-sample flush periods, so a score keeps its tempo in
/// seconds within the budget's rounding.
pub fn set_vsync_hz(hz: u32) {
    VSYNC_HZ.store(
        if hz == 50 { 50 } else { 60 },
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// The rate [`set_vsync_hz`] last chose.
pub fn vsync_hz() -> u32 {
    VSYNC_HZ.load(std::sync::atomic::Ordering::Relaxed)
}

/// What a vsync's score events cost by the voice records they touch: the
/// handlers walk the driver's voice file, and most of what separates a cheap
/// event from a dear one is how many records match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoiceWalks {
    /// The cycles the allocation scan `FUN_80066B00` spent on the busy voices
    /// ahead of the ones it returned.
    pub scan_cycles: u32,
    /// Voices the volume and pan changes re-mixed (`FUN_8006861C`).
    pub remixed: u32,
    /// Voices the note-offs released (`FUN_80067480`, one call each).
    pub released: u32,
}

/// Sequencer state machine. One per playing SEQ.
pub struct Sequencer {
    seq: Seq,
    bank: VabBank,

    /// Index of the *next* event to fire (events[next..]).
    next: usize,
    /// Integer time accumulated since the last fired event, in units of
    /// `sample × ppqn × 1_000_000`. We accumulate elapsed time (not ticks)
    /// so a mid-stream `SetTempo` correctly applies to the *future* gap
    /// rather than re-pricing already-elapsed real-time. See [`Self::fire_at`]
    /// for the exact-integer fire threshold.
    accum: u64,
    /// Accumulator increment per SPU sample: `ppqn × 1_000_000`. Constant for
    /// the life of the sequencer (ppqn is fixed by the header).
    accum_per_sample: u64,
    /// Fractional-sample carry for the `tick_us(f64)` entry point so repeated
    /// non-integer microsecond deltas convert to whole samples without drift.
    /// The sample-clocked [`Self::tick_sample`] path never touches this.
    sample_carry: f64,
    /// Current tempo (us/qn).
    tempo_us_per_qn: u32,
    /// The quarter-note length events are actually spaced at: the retail
    /// driver's integer per-vsync tick budget
    /// ([`crate::seq_calc::retail_effective_us_per_qn`]) unless
    /// [`Self::set_exact_tempo`] asked for the score's exact tempo.
    play_us_per_qn: u32,
    /// Play the score's exact tempo instead of retail's quantised one.
    exact_tempo: bool,
    /// The tempo is still the header's (no tempo meta has fired), which the
    /// SEQ open rounds to the nearest BPM rather than truncating.
    header_tempo: bool,
    /// Absolute tick offset of the playhead (sum of fired event deltas).
    abs_tick: u64,
    /// Has end-of-track been reached.
    finished: bool,
    /// External loop fallback: restart at this event index when EOT is
    /// reached *and* no in-stream Loop Start marker has been seen. 0 means
    /// "loop to beginning"; `usize::MAX` means "no looping". In-stream markers
    /// (see [`Self::loop_start`]) take precedence over this.
    loop_to: usize,
    /// Event index recorded when an in-stream Loop Start marker (CC 99 value
    /// 20) fires - the position a Loop Forever marker or a following EOT
    /// rewinds to. It points at the event *after* the marker, so a rewind
    /// neither re-fires the marker nor re-applies its delta. `None` until the
    /// first Loop Start is seen; persists across loop rewinds so repeated
    /// loops keep returning to the same bar.
    loop_start: Option<usize>,
    /// A Loop Start fired and its count has not been read (retail's `+0x1C`).
    loop_armed: bool,
    /// A loop's count is running (retail's `+0x15`).
    loop_busy: bool,
    /// The loop's remaining count (retail's `+0x1D`): zero, as `FUN_80062410`
    /// opens it, until a data entry follows a Loop Start.
    loop_repeats: u8,
    /// Set when a Loop Forever marker (CC 99 value 30) fires; the advance loop
    /// consumes it, rewinds, and clears it.
    pending_loop_forever: bool,
    /// Voices holding a register write for this vsync's flush, by a volume or a
    /// pitch change since the last one.
    staged_voices: u32,
    /// Voices a caller outside the score flagged since the last flush
    /// ([`Self::stage_external_voices`]).
    external_staged: u32,
    /// How many voices the last flush wrote registers for.
    last_flush_staged: u32,
    /// Note-ons (a key-on event, velocity above zero) the last vsync's pump
    /// fired: each is one call of libsnd's note trigger `FUN_80066308` inside
    /// the vblank's score calc ([`Self::vsync_note_ons`]).
    vsync_note_ons: u32,
    /// Channel volume and pan changes (control `0x07`, `0x0A`) the last
    /// vsync's pump fired: each re-mixes the channel's sounding voices
    /// through `FUN_8006861C` ([`Self::vsync_mixes`]).
    vsync_mixes: u32,
    /// Pitch-bend events the last vsync's pump fired: each re-pitches the
    /// channel's voices through `FUN_80067C1C` ([`Self::vsync_bends`]).
    vsync_bends: u32,
    /// Note-offs (a note-off event, or a note-on of velocity zero) the last
    /// vsync's pump fired: each keys off the voices holding the key through
    /// `FUN_80067480` ([`Self::vsync_note_offs`]).
    vsync_note_offs: u32,
    /// Program changes the last vsync's pump fired (`FUN_80061BF8`,
    /// [`Self::vsync_programs`]).
    vsync_programs: u32,
    /// Control changes other than volume and pan the last vsync's pump
    /// fired (`FUN_8006171C`'s other arms, [`Self::vsync_controls`]).
    vsync_controls: u32,
    /// Tones the last vsync's note-ons keyed past each note's first: a
    /// layered program runs the allocation scan and key-on once a covering
    /// tone ([`Self::vsync_extra_layers`]).
    vsync_extra_layers: u32,
    /// The voice records the last vsync's pump walked for its events
    /// ([`Self::vsync_walks`]).
    vsync_walks: VoiceWalks,

    channels: [ChannelState; CHANNELS],
    /// Active note → voice mappings. Linear search; bounded by SPU voice
    /// count (24), so this stays cheap.
    active: Vec<ActiveNote>,
    /// Master sequencer volume (libsnd `mvol`), 0..=127.
    master_vol: u8,
    /// [`Self::set_master_vol`] changed the volume since the last flush: the
    /// flush re-volumes every sounding note ([`Self::remix_all`]).
    master_vol_dirty: bool,
    /// The sequence's volume-slide fields (`+0x48` / `+0x4A` / `+0x4C` /
    /// `+0x9C` / `+0xA0` and the slide bits of `+0x98`), on the retail
    /// channel record's own layout so the slide runs through
    /// [`crate::seq_calc::volume_slide_tick`]. Armed by
    /// [`Self::set_decrescendo`], ticked once a vsync by the flush.
    vol_slide: crate::seq_calc::SeqChannel,
    /// Monotonic count of loop rewinds. Bumped on every [`Self::rewind_to`],
    /// so an outside observer can detect a loop-back even when the playhead
    /// tick peaks and resets within a single sample (a marker-less EOT whose
    /// last event is zero-delta). Read via [`Self::loop_count`].
    loop_count: u64,
    /// Per-voice allocation **priority** - the VAB tone `prior` byte the note
    /// occupying the voice was keyed on with. Retail keeps this in the
    /// driver's per-voice record block (`0x801CDB50`, stride `0x36`, field
    /// `+0x1A`); the allocation scan may only steal a voice whose priority is
    /// `<=` the incoming note's. Written on every successful allocation.
    voice_prio: [u8; crate::spu::NUM_VOICES],
    /// The note each voice was last allocated to, for a bend's voice scan.
    voice_note: [Option<VoiceNote>; crate::spu::NUM_VOICES],
    /// Per-voice allocation **age** counter (retail per-voice record `+0x02`):
    /// every successful allocation increments every voice's age by one and
    /// zeroes the winner's, so the largest age marks the least-recently
    /// allocated voice. Used as the final steal tie-break. u16 with wrapping
    /// add, matching the retail halfword.
    voice_age: [u16; crate::spu::NUM_VOICES],
    /// The voices the allocation scan counts as held (retail's record `+0x1D`):
    /// raised by a key-on, a cue's included, lowered by the note-off or by the
    /// silent history.
    voice_held: u32,
    /// The envelope the allocation scan reads (record `+0x06`), which is `ENVX`
    /// as the flush last read it, ahead of that flush's own KON and KOFF.
    voice_env: [u16; crate::spu::NUM_VOICES],
    /// This flush's reading, for the next one: the port writes its KON at the
    /// end of the vsync the note-on fired in, retail at the top of the next.
    voice_env_next: [u16; crate::spu::NUM_VOICES],
    /// The flush's silent history (`0x801CE208`): one mask per flush, a bit up
    /// for a voice whose envelope read zero.
    silent_ring: [u32; SILENT_RING_LEN],
    /// The ring's write index (`_DAT_801CE204`).
    silent_at: usize,
    /// Each voice's key-on count as last seen: a change nobody here made is a
    /// cue taking the voice.
    voice_keys_seen: [u32; crate::spu::NUM_VOICES],
    /// [`Self::voice_keys_seen`] holds this SPU's counts.
    voices_seen: bool,
    /// Samples advanced since the last key-on flush, `0..FLUSH_SAMPLES`.
    flush_pos: u64,
    /// SPU samples per flush period: [`FLUSH_SAMPLES`] at 60 Hz, `882` at
    /// 50 Hz ([`set_vsync_hz`]).
    flush_samples: u64,
    /// libsnd's tick divisor `0x801CD2BC`: the vsync rate.
    tick_divisor: u32,
    /// Note layers allocated since the last flush, keyed at the next one.
    pending: Vec<PendingKey>,
    /// A dropped layer's stray store: the staged voice-0 key-on whose ADSR2
    /// it zeroed ([`Self::note_dropped`]).
    voice0_adsr2_zeroed: Option<u32>,
    /// Id source for [`PendingKey::id`].
    next_pending_id: u32,
    /// The retail pump's `+0x90`: tenths of a tick still to wait before
    /// `events[next]` fires. `None` until the pump first runs, or after an
    /// outside [`Self::rewind_to`] - then it is seeded from that event's own
    /// delta, as the stream read after a seek does.
    pump_wait: Option<i64>,
}

impl Sequencer {
    /// Stand the silent history's write index where a retail state's stands.
    ///
    /// The index is libsnd's, not the score's: the flush steps it once a
    /// calc from boot, whatever plays, and the release test ANDs the fixed
    /// words `0..15` of the ring, so where the index stands when a voice falls
    /// silent decides whether its run of silent flushes crosses the unread
    /// word `15`: fifteen flushes or sixteen before the voice is free again.
    pub fn set_silent_ring_phase(&mut self, at: usize) {
        self.silent_at = at % SILENT_RING_LEN;
    }
}

#[cfg(test)]
mod tests;

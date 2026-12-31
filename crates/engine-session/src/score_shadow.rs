//! The score's note-ons a vsync, counted off the world alone.
//!
//! The vblank handler runs the score calc `FUN_80062F98` every vsync, and a
//! vsync whose calc keys several notes costs the game frame that spans it
//! (`field_frame_units::SCORE_NOTE_ON_CYCLES`, `World::charge_score_vblank`).
//! The frame-cost model therefore needs the count of each vsync, and the
//! count must not come from the audio device: the native window's sequencer
//! runs in the device callback and the page's on a user gesture, so two
//! hosts (or one host with and without audio) would price the same frame
//! differently.
//!
//! [`ScoreShadow`] is a second sequencer that renders nothing. It follows
//! the world's own record of the score: the track word the field VM's
//! op `0x35` writes (`AudioState::current_bgm`, `_DAT_8007BAC8`), the swap
//! poller that installs it (`AudioState::bgm_swap_in_flight`,
//! `FUN_800243F0`) and the script's pause bit
//! (`AudioState::bgm_script_paused`). The session's frame
//! ([`crate::session::BootSession::tick`]), which both play hosts run,
//! steps it one vsync a world tick. A director, a device or a gesture
//! changes nothing it reads.
//!
//! REF: FUN_80062F98, FUN_800243F0

use legaia_engine_audio::{PumpClock, Sequencer, Spu, SpuAllocator, VabBank};
use legaia_engine_core::world::field_frame_units::ScoreEvents;
use legaia_engine_core::world::{BGM_PARK_SENTINEL, World};
use legaia_engine_scene_host::scene_host::{SceneHost, bgm_bank_id};

/// The shadow sequencer and what it last read off the world.
#[derive(Default)]
pub struct ScoreShadow {
    /// The track word the shadow plays, `None` for silence.
    track: Option<u16>,
    sequencer: Option<Sequencer>,
    /// Its own SPU: key-ons land here and nothing renders it. It holds the
    /// track's samples for their lengths alone, which end a voice and free it
    /// for the next note.
    spu: Option<Spu>,
    /// The voices whose records a score has keyed, as of the calc the last
    /// step returned. A track change keeps them: retail's records carry the
    /// sequence's number, the same for every track of the slot, and only the
    /// driver's start (`FUN_80065FE8`) clears it.
    owned: u32,
    /// The script's pause bit as last read: a rise holds the calc, a fall
    /// replays the score from its top (sub-op `4`'s `FUN_80026478` resets
    /// the read cursor before it sets the play flag), with the clock the
    /// pause held.
    paused: bool,
    /// How many times the shadow has started a score from its top: a track
    /// change or a replay.
    starts: u32,
    /// The world's slot-stop count as last read
    /// ([`legaia_engine_core::world::AudioState::bgm_slot_stops`]).
    stops: u32,
    /// The slot's occupant was stopped and no start has installed since.
    stopped: bool,
    /// The world's slot-close count as last read
    /// ([`legaia_engine_core::world::AudioState::bgm_slot_closes`]).
    closes: u32,
    /// The world's slot-install count as last read
    /// ([`legaia_engine_core::world::AudioState::bgm_slot_installs`]).
    installs: u32,
    /// The track word the slot's occupant was last settled under: until the
    /// word moves, the occupant stays whatever it names.
    word: Option<u16>,
    /// The world's sub-op `4` replay count as last read
    /// ([`legaia_engine_core::world::AudioState::bgm_replays`]).
    replays: u32,
    /// The last step's events besides its note-ons.
    events: ScoreEvents,
    /// The calcs the sequencer has run ahead of the one the last step
    /// returned, oldest first: it stands [`AHEAD`] vblanks past the world,
    /// so a frame priced as it opens can read the blanks its time will span
    /// ([`Self::blank_cycles`]).
    ahead: std::collections::VecDeque<(u32, ScoreEvents, u32)>,
    /// The pump's clock ahead of each calc in [`Self::ahead`]: what a replay
    /// keeps, since the calcs in hand are ones retail has not run.
    clocks: std::collections::VecDeque<PumpClock>,
    /// The tones the last returned calc keyed, and the calc before it: the
    /// flush of the next vblank writes their voices.
    keyed: [u32; 2],
    /// The last returned calc's note-ons.
    last: u32,
}

/// Vblanks the shadow's sequencer runs ahead of the world.
const AHEAD: usize = legaia_engine_core::world::SCORED_BLANKS - 1;

/// Where the shadow's own SPU keeps a track's samples: all of sound RAM past
/// the capture buffers.
const SAMPLE_BASE: u32 = 0x1010;
const SAMPLE_ROOM: u32 = 0x8_0000 - SAMPLE_BASE;

impl ScoreShadow {
    /// The track the world's score stands on: the occupant until the track
    /// word moves, and then the word's own, unless a swap is still walking
    /// toward it (the outgoing score sounds until the install), the word was
    /// only latched over the occupant (sound-flag bit 2), or it is the park
    /// sentinel, which keeps a slot nothing has closed. Without
    /// `WorldToggles::field_cost_counted_paths` the word alone names it, and a
    /// park is silence.
    fn wanted(&mut self, world: &World) -> Option<u16> {
        let audio = &world.audio;
        let by_slot = world.toggles.field_cost_counted_paths;
        // An empty slot stays silent through the walk too: `attack_wall`'s
        // record selects its battle track over silence, and retail's calc
        // finds nothing playing until the install.
        if audio.bgm_swap_in_flight() && (self.track.is_some() || by_slot) {
            return self.track;
        }
        if !by_slot {
            return audio.current_bgm.filter(|&w| w != BGM_PARK_SENTINEL);
        }
        if self.word == audio.current_bgm {
            return self.track;
        }
        self.word = audio.current_bgm;
        match audio.current_bgm {
            Some(BGM_PARK_SENTINEL) if !audio.bgm_parked_over_track => None,
            Some(BGM_PARK_SENTINEL) => self.track,
            Some(_) if audio.bgm_word_latched() && self.track.is_some() => self.track,
            word => word,
        }
    }

    /// Stand the score where a retail state's stands: `track` from its top,
    /// a calc at a time, until the sequencer waits on `event` with `wait`
    /// left. `false`, with the shadow as it was, where the bank lacks the
    /// track or the position is never reached within `reach` calcs. A
    /// harness seat; `owned` are the state's voices a score has keyed.
    pub fn seat(
        &mut self,
        host: &SceneHost,
        track: u16,
        event: usize,
        wait: i64,
        reach: usize,
        owned: u32,
    ) -> bool {
        let mut spu = Spu::new();
        let Some(mut seq) = Self::load(host, track, &mut spu) else {
            return false;
        };
        let mut calcs = 0;
        while seq.next_event() != event || seq.pump_wait() != Some(wait) {
            if calcs >= reach {
                return false;
            }
            seq.step_vsync_silent(&mut spu);
            calcs += 1;
        }
        let audio = &host.world.audio;
        *self = Self {
            track: Some(track),
            sequencer: Some(seq),
            spu: Some(spu),
            owned,
            paused: audio.bgm_script_paused(),
            starts: self.starts,
            stops: audio.bgm_slot_stops(),
            closes: audio.bgm_slot_closes(),
            installs: audio.bgm_slot_installs(),
            word: audio.current_bgm,
            replays: audio.bgm_replays(),
            ..Self::default()
        };
        true
    }

    /// A sequencer over `word`'s score with its instruments in `spu`, `None`
    /// when the bank lacks it. The instruments decide how many voices a note
    /// takes and how long it holds them.
    fn load(host: &SceneHost, word: u16, spu: &mut Spu) -> Option<Sequencer> {
        let entry = host.music_bank_entry_bytes(bgm_bank_id(word)).ok()??;
        let split = legaia_engine_system::chunk_install::owned_bank_offsets(&entry)?;
        let seq = psx_seq::Seq::parse(entry.get(split.seq..)?).ok()?;
        let vab = entry.get(split.vab..)?;
        spu.cut_voices(u32::MAX);
        let bank = match psx_vab::parse(vab, 0) {
            Ok(report) => {
                let mut alloc = SpuAllocator::new(SAMPLE_BASE, SAMPLE_ROOM);
                VabBank::upload(spu, &mut alloc, &report, vab)
            }
            // The notes and events still count without their instruments.
            Err(_) => VabBank {
                master_vol: 0,
                samples: Vec::new(),
                programs: Vec::new(),
            },
        };
        Some(Sequencer::new(seq, bank))
    }

    /// One vsync of the world's score: follow the world's track and pause
    /// word, step the calc once, and return its note-ons.
    pub fn step(&mut self, host: &SceneHost) -> u32 {
        self.events = ScoreEvents::default();
        let world = &host.world;
        let wanted = self.wanted(world);
        let paused = world.audio.bgm_script_paused();
        // Sub-op 4's replay starts the score from its top paused or not, a
        // score a stop silenced included (`bubu2` `P2[2]`'s fade stops its
        // score at vsync `4554` and the replay plays it again from `5109`).
        let replays = world.audio.bgm_replays();
        let replayed = replays != self.replays;
        self.replays = replays;
        // The other ops that lower the pause bit (a start, a commit) call no
        // replay: the held score stays silent until an install. The commit
        // of `town01`'s attack record lowers it at vsync `1072`, two game
        // frames ahead of the re-attach that plays the battle track.
        let by_slot = world.toggles.field_cost_counted_paths;
        let lowered = self.paused && !paused;
        let replay = replayed || (lowered && !by_slot);
        // A stop of the slot's occupant (the timed release's expiry, a
        // commit's release of the held score) silences it until the next
        // start installs: `korb3` `P2[2]`'s release fades and stops its score
        // at vsync `792`, and the commit's install plays the next from `1130`.
        let stops = world.audio.bgm_slot_stops();
        if stops != self.stops {
            self.stops = stops;
            self.stopped = true;
        }
        self.stopped |= by_slot && lowered && !replayed;
        let closes = world.audio.bgm_slot_closes();
        self.stopped |= by_slot && closes != self.closes;
        self.closes = closes;
        let installs = world.audio.bgm_slot_installs();
        let installed = by_slot && installs != self.installs && self.stopped;
        self.installs = installs;
        // The replay moves the read position alone (`Sequencer::replay`): a
        // score it finds playing, or held by the pause, keeps its pending
        // wait and tempo, and one still playing misses no calc. Behind a stop
        // the score is back at its start whole, as a fresh load is.
        // REF: FUN_800628F0, FUN_800641EC
        let kept = replay && wanted == self.track && !self.stopped && self.sequencer.is_some();
        if kept && let Some(seq) = self.sequencer.as_mut() {
            if let Some(clock) = self.clocks.front() {
                seq.set_pump_clock(*clock);
            }
            seq.replay();
            self.starts += 1;
            self.ahead.clear();
            self.clocks.clear();
        }
        let resumed = kept && self.paused;
        let changed = wanted != self.track;
        let started = changed || installed || (replay && !kept);
        if started {
            self.track = wanted;
            let spu = self.spu.get_or_insert_with(Spu::new);
            self.sequencer = wanted.and_then(|w| Self::load(host, w, spu));
            self.starts += 1;
            self.stopped = false;
            self.ahead.clear();
            self.clocks.clear();
        }
        self.keyed = [0, self.keyed[0]];
        self.last = 0;
        self.paused = paused;
        // Either start runs `FUN_80026478`, whose volume sets flag every
        // record a score has keyed: the calc behind it flushes them all.
        let reattached = if by_slot && (started || kept) {
            self.voices()
        } else {
            0
        };
        // The world installs a swapped score on a game frame, and this step
        // reads it on the vsync behind: the vblank that opens it is the
        // first whose calc `FUN_80062F98` finds the slot playing, so it
        // counts. Retail's voice masks key the new score's first note on the
        // same calc for `dolk` `P2[9]`'s, `bylon` `P2[17]`'s and `deroa`
        // `P2[9]`'s starts on frames of two vsyncs and `ropeway` `P2[31]`'s
        // and `uru` `P2[30]`'s on frames of three. A replay's first calc is
        // the same vblank's: the read cursor of `vozz` `P2[7]`'s replayed
        // score and `conc3` `P2[9]`'s moves on the vsync the sequencer's
        // does.
        // Without `field_cost_counted_paths` it is the vblank's after.
        let late = !by_slot && ((started && !changed) || resumed);
        if paused || self.stopped || late {
            return 0;
        }
        let Some(seq) = self.sequencer.as_mut() else {
            return 0;
        };
        let spu = self.spu.get_or_insert_with(Spu::new);
        // The sequencer keeps `AHEAD` calcs in hand past the one returned;
        // what a step returns is the same calc it would have run in step
        // with the world, since nothing but a start, a pause or a stop
        // (each of which drops the calcs in hand) moves the score.
        while self.ahead.len() <= AHEAD {
            self.clocks.push_back(seq.pump_clock());
            seq.step_vsync_silent(spu);
            self.ahead.push_back((
                seq.vsync_note_ons(),
                ScoreEvents {
                    mixes: seq.vsync_mixes(),
                    bends: seq.vsync_bends(),
                    note_offs: seq.vsync_note_offs(),
                    programs: seq.vsync_programs(),
                    controls: seq.vsync_controls(),
                    extra_layers: seq.vsync_extra_layers(),
                    reattached: 0,
                    scan_cycles: seq.vsync_walks().scan_cycles,
                    remixed: seq.vsync_walks().remixed,
                    released: seq.vsync_walks().released,
                },
                seq.owned_voices(),
            ));
        }
        let (note_ons, events, owned) = self.ahead.pop_front().unwrap_or_default();
        self.owned |= owned;
        self.clocks.pop_front();
        self.events = ScoreEvents {
            reattached,
            ..events
        };
        self.keyed[0] = note_ons + events.extra_layers;
        self.last = note_ons;
        note_ons
    }

    /// The score calc's cycles over a quiet vblank for the vblank the last
    /// [`Self::step`] counted and the [`AHEAD`] behind it
    /// (`field_frame_units::score_vblank_cycles`, `World::note_score_blank_cycles`):
    /// each one's own note-ons and events, and the flush of the tones the
    /// vblank before it keyed. A score that is paused, stopped or replayed
    /// from a stop reads quiet.
    pub fn blank_cycles(&self) -> legaia_engine_core::world::ScoreBlanks {
        use legaia_engine_core::world::field_frame_units::score_vblank_cycles;
        let mut out = [0; AHEAD + 1];
        let mut flushed = self.keyed[1];
        let calcs = std::iter::once((self.last, self.events))
            .chain(self.ahead.iter().map(|&(n, ev, _)| (n, ev)));
        for (slot, (note_ons, events)) in out.iter_mut().zip(calcs) {
            *slot = score_vblank_cycles(note_ons, flushed, events);
            flushed = note_ons + events.extra_layers;
        }
        out
    }

    /// The last step's events besides its note-ons (`Sequencer::vsync_mixes`,
    /// `Sequencer::vsync_bends` and the rest), which the calc prices beside
    /// them (`World::note_score_vsync_events`).
    pub fn last_events(&self) -> ScoreEvents {
        self.events
    }

    /// How many voices' records the score owns, which its volume fade walks
    /// (`World::note_score_voices`). A sound effect takes a voice's record over
    /// on retail; the shadow does not see those, two to four a scene.
    pub fn voices(&self) -> u32 {
        self.owned.count_ones()
    }

    /// Add `owned` to the voices a score has keyed: what a retail state's
    /// records held before the replay's score ran. A harness seat.
    pub fn seat_owned_voices(&mut self, owned: u32) {
        self.owned |= owned;
    }

    /// The track the shadow plays.
    pub fn track(&self) -> Option<u16> {
        self.track
    }

    /// How many times the shadow has started a score from its top (a track
    /// change or a replay off the pause bit). A harness that seats the
    /// score's position off a retail state hands the count back to the
    /// shadow once it moves past the start it seated.
    pub fn starts(&self) -> u32 {
        self.starts
    }
}

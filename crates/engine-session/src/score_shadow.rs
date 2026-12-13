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

use legaia_engine_audio::{Sequencer, Spu, VabBank};
use legaia_engine_core::world::field_frame_units::ScoreEvents;
use legaia_engine_core::world::{BGM_PARK_SENTINEL, World};
use legaia_engine_scene_host::scene_host::{SceneHost, bgm_bank_id};

/// The shadow sequencer and what it last read off the world.
#[derive(Default)]
pub struct ScoreShadow {
    /// The track word the shadow plays, `None` for silence.
    track: Option<u16>,
    sequencer: Option<Sequencer>,
    /// Its own SPU: key-ons land here and nothing renders it.
    spu: Option<Spu>,
    /// The script's pause bit as last read: a rise holds the calc, a fall
    /// replays the score from its top (sub-op `4`'s `FUN_80026478` resets
    /// the read cursor before it sets the play flag).
    paused: bool,
    /// How many times the shadow has started a score from its top: a track
    /// change or a replay.
    starts: u32,
    /// The world's slot-stop count as last read
    /// ([`legaia_engine_core::world::AudioState::bgm_slot_stops`]).
    stops: u32,
    /// The slot's occupant was stopped and no start has installed since.
    stopped: bool,
    /// The last step's events besides its note-ons.
    events: ScoreEvents,
}

impl ScoreShadow {
    /// The track the world's score stands on: the track word, unless a swap
    /// is still walking toward it (the outgoing score sounds until the
    /// install), or the word is the park sentinel.
    fn wanted(world: &World, playing: Option<u16>) -> Option<u16> {
        let word = world.audio.current_bgm?;
        if word == BGM_PARK_SENTINEL {
            return None;
        }
        if world.audio.bgm_swap_in_flight() && playing.is_some() {
            return playing;
        }
        Some(word)
    }

    /// A sequencer over `word`'s score, `None` when the bank lacks it.
    fn load(host: &SceneHost, word: u16) -> Option<Sequencer> {
        let entry = host.music_bank_entry_bytes(bgm_bank_id(word)).ok()??;
        let split = legaia_engine_system::chunk_install::owned_bank_offsets(&entry)?;
        let seq = psx_seq::Seq::parse(entry.get(split.seq..)?).ok()?;
        // The count reads the score's events alone; no voice needs a sample.
        let bank = VabBank {
            master_vol: 0,
            samples: Vec::new(),
            programs: Vec::new(),
        };
        Some(Sequencer::new(seq, bank))
    }

    /// One vsync of the world's score: follow the world's track and pause
    /// word, step the calc once, and return its note-ons.
    pub fn step(&mut self, host: &SceneHost) -> u32 {
        self.events = ScoreEvents::default();
        let world = &host.world;
        let wanted = Self::wanted(world, self.track);
        let paused = world.audio.bgm_script_paused();
        let replay = self.paused && !paused;
        // A stop of the slot's occupant (the timed release's expiry, a
        // commit's release of the held score) silences it until the next
        // start installs: `korb3` `P2[2]`'s release fades and stops its score
        // at vsync `792`, and the commit's install plays the next from `1130`.
        let stops = world.audio.bgm_slot_stops();
        if stops != self.stops {
            self.stops = stops;
            self.stopped = true;
        }
        let started = wanted != self.track || replay;
        if started {
            self.track = wanted;
            self.sequencer = wanted.and_then(|w| Self::load(host, w));
            self.starts += 1;
            self.stopped = false;
        }
        self.paused = paused;
        // A score started on this tick runs no calc on it: its first calc
        // is the next vblank's. Walk films of four mid-film starts
        // (`ropeway` `P2[31]`, `teien` `P2[1]`, `koin1b` `P2[5]`, `uru`
        // `P2[30]`, retail's voice masks against the engine's counts) key
        // every note of the new score one vsync behind a shadow that
        // stepped on the start's own tick, where the notes of a score the
        // state already plays land on retail's vsyncs.
        if paused || self.stopped || started {
            return 0;
        }
        let Some(seq) = self.sequencer.as_mut() else {
            return 0;
        };
        let spu = self.spu.get_or_insert_with(Spu::new);
        seq.step_vsync(spu);
        self.events = ScoreEvents {
            mixes: seq.vsync_mixes(),
            bends: seq.vsync_bends(),
            note_offs: seq.vsync_note_offs(),
            programs: seq.vsync_programs(),
            controls: seq.vsync_controls(),
            extra_layers: seq.vsync_extra_layers(),
        };
        seq.vsync_note_ons()
    }

    /// The last step's events besides its note-ons (`Sequencer::vsync_mixes`,
    /// `Sequencer::vsync_bends` and the rest), which the calc prices beside
    /// them (`World::note_score_vsync_events`).
    pub fn last_events(&self) -> ScoreEvents {
        self.events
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

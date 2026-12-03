//! The score's note-ons a vblank, seated where a retail state's score stands.
//!
//! The vblank handler runs the score calc `FUN_80062F98` every vsync, and a
//! vsync whose calc keys several notes costs the frame that spans it about
//! `5860` cycles a note-on on PCSX-Redux's films
//! (`field_frame_units::score_note_ons_x100`). A
//! play host hands the world its own sequencer's count each vsync
//! (`World::note_score_vsync`); a film's session plays no score, so the film
//! runs one here: the state's track, stepped vsync by vsync until the
//! sequencer stands where the state's libsnd record stands (the event the
//! read cursor waits on, with the same `+0x90` left; the alignment
//! [`crate::pcm_retail::render_aligned`] uses), and on from there one vsync a
//! film tick. A harness seat of the score's position; the counts are the
//! engine's own sequencer's.

use legaia_engine_scene_host::scene_host::{BgmDirector, SceneHost};

use crate::audio_sweep::{RetailAudio, TrackBank};
use crate::audio_trace_oracle::TraceBgmDirector;

/// A search bound: ten minutes of vsyncs from the score's top.
const SEARCH_VSYNCS: usize = 60 * 600;

/// The note-ons of each vblank after a state's instant.
pub(super) struct ScoreTimeline {
    /// The vblanks after it, one a film tick from the first.
    pub after: Vec<u8>,
}

/// The score timeline of the state whose main RAM is `ram`, `ahead` vblanks
/// on. `None` with no open sequence, a track the extraction lacks, or a
/// position the sequencer never reaches.
pub(super) fn score_timeline(host: &SceneHost, ram: &[u8], ahead: usize) -> Option<ScoreTimeline> {
    let bank = TrackBank::load(host);
    let audio = RetailAudio::from_ram(ram, &bank, None);
    let track = audio.music_slot()?.track?;
    let bytes = host.music_bank_entry_bytes(track).ok()??;
    let pos = crate::pcm_retail::retail_position(ram, &bank, &bytes).ok()?;
    let mut d = TraceBgmDirector::new();
    d.master_vol = pos.seq_vol;
    d.start_owned_vab(pos.track, &bytes);
    let step = |d: &mut TraceBgmDirector| -> u8 {
        let spu: *mut legaia_engine_audio::Spu = d.spu_mut();
        let Some(s) = d.sequencer_mut() else {
            return 0;
        };
        // SAFETY: the director's SPU and sequencer are disjoint fields.
        s.step_vsync(unsafe { &mut *spu });
        s.vsync_note_ons().min(u32::from(u8::MAX)) as u8
    };
    let mut searched = 0;
    loop {
        let (next, wait) = d.sequencer().map(|s| (s.next_event(), s.pump_wait()))?;
        if next == pos.event && wait == Some(pos.wait) {
            break;
        }
        if searched >= SEARCH_VSYNCS {
            return None;
        }
        step(&mut d);
        searched += 1;
    }
    let after = (0..ahead).map(|_| step(&mut d)).collect();
    Some(ScoreTimeline { after })
}

//! The score's note-ons a vblank, seated where a retail state's score stands.
//!
//! The vblank handler runs the score calc `FUN_80062F98` every vsync, and a
//! vsync whose calc keys several notes costs the frame that spans it about
//! `5860` cycles a note-on on PCSX-Redux's films
//! (`field_frame_units::score_note_ons_x100`). The session's own shadow
//! sequencer counts them off the world (`ScoreShadow`), from the top of the
//! scene's track; a film opens mid-score, so its shadow is stepped until it
//! stands where the state's libsnd record stands (the event the read cursor
//! waits on, with the same `+0x90` left; the alignment
//! [`crate::pcm_retail::render_aligned`] uses) and counts on from there. A
//! harness seat of the score's position; the counts are the engine's own.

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

/// Stand the session's score shadow (`ScoreShadow`) where the state whose
/// main RAM is `ram` has its score. `false` with no open sequence, a track
/// the extraction lacks, or a position the sequencer never reaches; the
/// shadow is then as the seed left it.
pub(super) fn seat_shadow(
    shadow: &mut legaia_engine_session::score_shadow::ScoreShadow,
    host: &SceneHost,
    ram: &[u8],
) -> bool {
    let bank = TrackBank::load(host);
    let audio = RetailAudio::from_ram(ram, &bank, None);
    let Some(track) = audio.music_slot().and_then(|s| s.track) else {
        return false;
    };
    let Ok(Some(bytes)) = host.music_bank_entry_bytes(track) else {
        return false;
    };
    let Ok(pos) = crate::pcm_retail::retail_position(ram, &bank, &bytes) else {
        return false;
    };
    let owned = owned_voices(ram);
    shadow.seat(host, pos.track, pos.event, pos.wait, SEARCH_VSYNCS, owned)
}

/// The voices whose libsnd records a score keyed: the owner halfword (`+0x10`)
/// of the 24 `0x36`-byte records at `0x801CDB50` holds the field slot's
/// sequence, `0xFF` where nothing has keyed the voice and `0x21` where a cue
/// did.
///
/// REF: FUN_80067E9C, FUN_80065FE8
pub(super) fn owned_voices(ram: &[u8]) -> u32 {
    const RECORDS: usize = 0x1C_DB50;
    const FIELD_SEQUENCE: u16 = 1;
    (0..24)
        .filter(|v| {
            let at = RECORDS + v * 0x36 + 0x10;
            ram.get(at..at + 2)
                .is_some_and(|b| u16::from_le_bytes([b[0], b[1]]) == FIELD_SEQUENCE)
        })
        .fold(0, |mask, v| mask | 1 << v)
}

/// The score calc's cycles over a quiet vblank for each of the `ahead`
/// vblanks after a state's instant
/// (`field_frame_units::score_vblank_cycles`): its note-ons and other
/// events, and the flush of the tones the vblank before keyed. The battle
/// frame's grounded table charges them to the frames whose time spans each
/// blank (`World::note_score_blank_cycles`); a cast film seats them where
/// its recording starts (`LEGAIA_DIAG_FILM_SCORE_STATE`). `None` as
/// [`seat_shadow`] returns `false`.
pub fn score_blank_cycles_after(host: &SceneHost, ram: &[u8], ahead: usize) -> Option<Vec<u32>> {
    use legaia_engine_core::world::field_frame_units::{ScoreEvents, score_vblank_cycles};
    let bank = TrackBank::load(host);
    let audio = RetailAudio::from_ram(ram, &bank, None);
    let track = audio.music_slot()?.track?;
    let bytes = host.music_bank_entry_bytes(track).ok()??;
    let pos = crate::pcm_retail::retail_position(ram, &bank, &bytes).ok()?;
    let mut d = TraceBgmDirector::new();
    d.master_vol = pos.seq_vol;
    d.start_owned_vab(pos.track, &bytes);
    let step = |d: &mut TraceBgmDirector| -> (u32, ScoreEvents) {
        let spu: *mut legaia_engine_audio::Spu = d.spu_mut();
        let Some(s) = d.sequencer_mut() else {
            return Default::default();
        };
        // SAFETY: the director's SPU and sequencer are disjoint fields.
        s.step_vsync(unsafe { &mut *spu });
        (
            s.vsync_note_ons(),
            ScoreEvents {
                mixes: s.vsync_mixes(),
                bends: s.vsync_bends(),
                note_offs: s.vsync_note_offs(),
                programs: s.vsync_programs(),
                controls: s.vsync_controls(),
                extra_layers: s.vsync_extra_layers(),
                reattached: 0,
                scan_cycles: s.vsync_walks().scan_cycles,
                remixed: s.vsync_walks().remixed,
                released: s.vsync_walks().released,
            },
        )
    };
    let mut searched = 0;
    let mut flushed = 0;
    loop {
        let (next, wait) = d.sequencer().map(|s| (s.next_event(), s.pump_wait()))?;
        if next == pos.event && wait == Some(pos.wait) {
            break;
        }
        if searched >= SEARCH_VSYNCS {
            return None;
        }
        let (n, ev) = step(&mut d);
        flushed = n + ev.extra_layers;
        searched += 1;
    }
    Some(
        (0..ahead)
            .map(|_| {
                let (n, ev) = step(&mut d);
                let c = score_vblank_cycles(n, flushed, ev);
                flushed = n + ev.extra_layers;
                c
            })
            .collect(),
    )
}

/// [`score_blank_cycles_after`] off a state file's main RAM, PCSX-Redux's or
/// Mednafen's.
pub fn score_blank_cycles_after_state(
    host: &SceneHost,
    sstate: &std::path::Path,
    ahead: usize,
) -> Option<Vec<u32>> {
    if let Ok(st) = psx_pcsx_redux::SaveState::from_path(sstate) {
        return score_blank_cycles_after(host, st.main_ram(), ahead);
    }
    let st = psx_mednafen::SaveState::from_path(sstate).ok()?;
    score_blank_cycles_after(host, st.main_ram().ok()?, ahead)
}

/// The voices the score owns in a state file's main RAM ([`owned_voices`]),
/// PCSX-Redux's or Mednafen's: what a level change marks until the replay's
/// own score has keyed as many.
pub fn score_voices_of_state(sstate: &std::path::Path) -> Option<u32> {
    if let Ok(st) = psx_pcsx_redux::SaveState::from_path(sstate) {
        return Some(owned_voices(st.main_ram()));
    }
    let st = psx_mednafen::SaveState::from_path(sstate).ok()?;
    Some(owned_voices(st.main_ram().ok()?))
}

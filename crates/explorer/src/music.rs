//! The game's music as a list of named songs: the music bank's tracks in the
//! order of the game's own sound test, each under the name of the place or
//! scene it plays in (`legaia_gamedata`'s music table,
//! [`docs/reference/music-tracks.md`](../../../docs/reference/music-tracks.md)).
//!
//! A song on the disc is a score and an instrument bank, not a recording.
//! [`render`] performs it once through on the engine's SPU and sequencer, so
//! it has a length, can be moved through and saves as a WAV.

use anyhow::{Context, Result, bail};
use legaia_engine_audio::spu::ram::SPU_RAM_BYTES;
use legaia_engine_audio::{Sequencer, Spu, SpuAllocator, VabBank, render_bgm_to_pcm};
use legaia_engine_system::music_labels as labels;

use crate::library::Library;
use crate::media::XaTrack;

/// One song of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    /// Its number in the game's sound test.
    pub index: u32,
    /// Where it plays, or the sound test's own title in English.
    pub title: String,
    /// The soundtrack album's title in English, where it is on the album.
    pub album: Option<String>,
    /// The sound test's label (`M17`).
    pub id: Option<String>,
    /// The archive entry that holds it.
    pub entry: u32,
}

/// Whether an archive entry holds a song: an instrument bank and a score.
/// A few slots of the sound test were left as filler.
fn holds_song(bytes: &[u8]) -> bool {
    let has = |magic: &[u8; 4]| bytes.windows(4).any(|w| w == magic);
    has(b"pBAV") && has(b"pQES")
}

/// The songs on `lib`, in the sound test's order.
pub fn songs(lib: &Library) -> Vec<Song> {
    (0..labels::MUSIC_TRACK_COUNT)
        .filter_map(|index| {
            let t = labels::track_for_sound_test_index(index)?;
            let entry = labels::prot_entry_for_sound_test_index(index)?;
            let pos = lib.position_of(entry)?;
            holds_song(&lib.entry_bytes(pos).ok()?).then(|| Song {
                index,
                title: t
                    .context
                    .clone()
                    .or_else(|| t.debug_gloss.clone())
                    .or_else(|| t.ost_gloss.clone())
                    .unwrap_or_else(|| format!("Track {index}")),
                album: t.ost_gloss.clone(),
                id: t.id.clone(),
                entry,
            })
        })
        .collect()
}

impl Song {
    /// The spelling the settings file and `LEGAIA_EXPLORER_MEDIA` use.
    pub fn key(&self) -> String {
        format!("music:{}", self.index)
    }

    /// Whether every word of `query` is in one of its names.
    pub fn matches(&self, query: &str) -> bool {
        let names = format!(
            "{} {} {} {} music",
            self.title,
            self.album.as_deref().unwrap_or(""),
            self.id.as_deref().unwrap_or(""),
            self.index
        )
        .to_lowercase();
        query
            .to_lowercase()
            .split_whitespace()
            .all(|w| names.contains(w))
    }

    /// A file name for its WAV: the number, then the title with what a file
    /// system refuses taken out.
    pub fn file_stem(&self) -> String {
        let mut title = String::new();
        for c in self.title.chars() {
            if c.is_ascii_alphanumeric() {
                title.push(c);
            } else if !title.is_empty() && !title.ends_with('_') {
                title.push('_');
            }
        }
        format!("{:02}_{}", self.index, title.trim_end_matches('_'))
    }
}

/// The rate the SPU performs at.
const SAMPLE_RATE: u32 = 44_100;
/// The longest a performance runs before it is cut: no song comes near it,
/// and a score that neither ends nor loops would otherwise never stop.
const LONGEST_SECS: usize = 10 * 60;
/// How long the notes ring after a song that ends.
const TAIL_SECS: usize = 2;
/// The step the end is looked for in: a twentieth of a second.
const STEP: usize = SAMPLE_RATE as usize / 20;

/// Perform the song in archive entry `entry` once: to its end, or to where
/// it starts over.
pub fn render(lib: &Library, entry: u32) -> Result<XaTrack> {
    let pos = lib.position_of(entry).context("no such archive entry")?;
    let a = crate::analyze::analyze(pos, entry, lib.entry_bytes(pos)?, lib.text_codec());
    let (Some(vab), Some(seq)) = (a.vabs.first(), a.seqs.first()) else {
        bail!("this slot of the sound test holds no song on this disc");
    };
    let song = psx_seq::Seq::parse(&a.bytes[seq.offset..]).context("reading the score")?;
    let mut spu = Spu::new();
    let mut alloc = SpuAllocator::new(0x1000, SPU_RAM_BYTES as u32 - 0x1000);
    let bank = VabBank::upload(&mut spu, &mut alloc, &vab.report, &a.bytes);
    let mut sequencer = Sequencer::new(song, bank);
    let mut pcm = Vec::new();
    let most = LONGEST_SECS * SAMPLE_RATE as usize * 2;
    while pcm.len() < most {
        pcm.extend(render_bgm_to_pcm(&mut sequencer, &mut spu, STEP));
        if sequencer.loop_count() > 0 {
            fade_out(&mut pcm, STEP);
            break;
        }
        if sequencer.is_finished() {
            let tail = TAIL_SECS * SAMPLE_RATE as usize;
            pcm.extend(render_bgm_to_pcm(&mut sequencer, &mut spu, tail));
            fade_out(&mut pcm, STEP);
            break;
        }
    }
    Ok(XaTrack {
        file_no: 0,
        ch_no: 0,
        pcm,
        sample_rate: SAMPLE_RATE,
        channels: psx_xa::Channels::Stereo,
    })
}

/// Bring the last `frames` stereo frames down to silence, so the cut where a
/// song starts over does not click.
fn fade_out(pcm: &mut [i16], frames: usize) {
    let frames = frames.min(pcm.len() / 2);
    let start = pcm.len() - frames * 2;
    for (i, s) in pcm[start..].iter_mut().enumerate() {
        let left = frames - i / 2;
        *s = (i32::from(*s) * left as i32 / frames.max(1) as i32) as i16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, album: Option<&str>) -> Song {
        Song {
            index: 16,
            title: title.into(),
            album: album.map(str::to_string),
            id: Some("M17".into()),
            entry: 1004,
        }
    }

    #[test]
    fn a_song_is_found_by_any_of_its_names() {
        let s = song("Rim Elm theme", Some("A quiet village"));
        for q in ["rim elm", "ELM rim", "quiet", "m17", "16", "music rim", ""] {
            assert!(s.matches(q), "{q}");
        }
        assert!(!s.matches("rim battle"));
    }

    #[test]
    fn a_song_names_a_file_every_system_takes() {
        assert_eq!(
            song("Juno's death/Rim Elm sunrise", None).file_stem(),
            "16_Juno_s_death_Rim_Elm_sunrise"
        );
        assert_eq!(song("Level up?", None).file_stem(), "16_Level_up");
    }

    #[test]
    fn the_fade_ends_in_silence_and_leaves_the_rest() {
        let mut pcm = vec![1000i16; 20];
        fade_out(&mut pcm, 5);
        assert_eq!(pcm[..10], [1000; 10]);
        assert!(pcm[18] < 300 && pcm[19] == pcm[18]);
        fade_out(&mut [], 5);
    }
}

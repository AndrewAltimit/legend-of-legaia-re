//! The director under ticks nobody sees: a skipped cast
//! (`legaia_engine_battle_loop::cast_pace`) runs its ticks many to a frame,
//! and every effect and voice line they raise would sound at once.
//!
//! Only what *starts* a sound is dropped. The music's sequencer is clocked by
//! the mix and keeps its tempo, and the duck ramp, voice releases, bank
//! residency and the cue scheduler run on each tick as ever, so the tick that
//! is shown again finds the volumes and banks where a watched cast leaves
//! them.

use super::*;

impl<S: AudioSink> AudioDirector<S> {
    /// The ticks from here on go undrawn: cut the CD-XA line and the sounding
    /// effect voices, and key nothing until [`Self::end_undrawn`].
    pub fn begin_undrawn(&mut self) {
        self.undrawn = true;
        self.xa_fade = None;
        self.audio.stop_xa();
        // A line still waiting on the page's disc slice stages and stays
        // silent.
        for p in &mut self.xa_pending {
            p.replay = false;
        }
        self.release_sustained_sfx();
        // The effect bus alone: the score's voices share the range.
        let voices: Vec<u8> = self.audio.with_spu(|spu| {
            (0u8..)
                .zip(&spu.voices)
                .filter(|(_, v)| v.bus == legaia_engine_audio::spu::VoiceBus::Sfx)
                .map(|(i, _)| i)
                .collect()
        });
        self.mute_sfx_voices(&voices);
    }

    /// The next tick is shown: sounds start again.
    pub fn end_undrawn(&mut self) {
        self.undrawn = false;
    }

    /// Fade the sounding CD-XA line out over `frames` audio frames and stop
    /// it. A line that starts meanwhile replaces it at its own level.
    pub fn fade_out_xa(&mut self, frames: u8) {
        if self.audio.xa_active() {
            let frames = frames.max(1);
            self.xa_fade = Some((frames, frames));
        }
    }

    /// One audio frame of [`Self::fade_out_xa`].
    pub(super) fn tick_xa_fade(&mut self) {
        let Some((left, of)) = self.xa_fade else {
            return;
        };
        if left <= 1 {
            self.xa_fade = None;
            self.audio.stop_xa();
            return;
        }
        self.xa_fade = Some((left - 1, of));
        let gain = u32::from(XA_CUE_GAIN) * u32::from(left - 1) / u32::from(of);
        self.audio.set_xa_gain(gain as u16);
    }
}

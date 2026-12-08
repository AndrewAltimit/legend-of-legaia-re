//! The cast speed controls' session half: the one controller both play hosts
//! step ([`legaia_engine_battle_loop::cast_pace::CastPace`]), over the
//! session's world and its audio director.
//!
//! A host's display step with the controls is
//!
//! 1. [`BootSession::cast_pace_press`] on the step's fresh presses,
//! 2. the step's sim tick,
//! 3. [`BootSession::cast_pace_again`] - and, while it answers `true`,
//!    another tick on the held pad and the question again.
//!
//! With the option off the first is a no-op and the third is always `false`,
//! so a retail-faithful, scripted or scoring run ticks exactly as it did.

use legaia_engine_audio::AudioSink;
use legaia_engine_battle_loop::cast_pace::{CastPace, CastPaceSound};

use super::BootSession;

/// Audio frames the cast's voice line fades over when the skip is pressed:
/// the length of the picture's own fade.
const SKIP_VOICE_FADE: u8 = legaia_engine_battle_loop::cast_pace::SKIP_CLOSE_STEPS;
/// ... and when a doubled cast ends with its line still running.
const OUTRUN_VOICE_FADE: u8 = 45;

impl<S: AudioSink> BootSession<S> {
    /// Take the option's value. `held` is the host's veto: a multiplayer
    /// room keeps every peer on one tick a step, and a scripted run counts
    /// its ticks.
    pub fn set_cast_pace(&mut self, on: bool, held: bool) {
        let sound = self.cast_pace.set_enabled(on && !held);
        self.cast_pace_sound(sound, SKIP_VOICE_FADE);
    }

    /// The tick's just-pressed and held pad bits, ahead of it. Returns the
    /// bits the world must not see this tick
    /// ([`CastPace::swallowed`]).
    pub fn cast_pace_press(&mut self, edge: u16, held: u16) -> u16 {
        let sound = self.cast_pace.press(edge, held);
        self.cast_pace_sound(sound, SKIP_VOICE_FADE);
        self.cast_pace.swallowed()
    }

    /// After a sim tick: whether to run another before the frame is drawn.
    /// `in_budget` is the host's frame clock
    /// ([`legaia_engine_battle_loop::cast_pace::CastPace::ticked`]).
    pub fn cast_pace_again(&mut self, in_budget: bool) -> bool {
        let view = self.host.world.cast_pace_view();
        let (again, sound) = self.cast_pace.ticked(&view, in_budget);
        self.cast_pace_sound(sound, OUTRUN_VOICE_FADE);
        again
    }

    /// The controller, for the hosts' curtain and hint.
    pub fn cast_pace(&self) -> &CastPace {
        &self.cast_pace
    }

    fn cast_pace_sound(&mut self, sound: Option<CastPaceSound>, fade: u8) {
        let (Some(sound), Some(bgm)) = (sound, self.bgm.as_mut()) else {
            return;
        };
        match sound {
            CastPaceSound::FadeVoice => bgm.fade_out_xa(fade),
            CastPaceSound::Silence => bgm.begin_undrawn(),
            CastPaceSound::Resume => bgm.end_undrawn(),
        }
    }
}

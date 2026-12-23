//! A scene change on the director - a door's field-init close, or a direct
//! switch (the scene picker, a card load, a New Game): the outgoing scene's
//! sound fades to silence before the incoming scene's bank is uploaded.
//!
//! The engine's scene load is instant. Without this the old score's notes
//! and the old scene's cue voices were keyed off at full level, and the
//! entry script's track start uploaded the new bank over the BGM region on
//! the next frame - under those voices, whose release tails then read the
//! new bank's bytes and sounded as a stray horn or chime for as long as
//! each release ran. Retail never reaches that state: the field init ramps
//! the field score down while the next map reads (`FUN_801D6704`,
//! `0x801D6AC0`, the ramp `FUN_80062004(.., 0x78)`) and keys the cue voices
//! off with their volume zeroed (`0x801D6BB0..0x801D6BDC`), closes the
//! source (`0x801D7164`), and the new bank arrives a CD read later.
//!
//! So the field init's close ([`AudioDirector::fade_out_for_field_close`])
//! and a direct entry ([`AudioDirector::begin_scene_switch`]) start a short
//! fade of everything sounding
//! ([`legaia_engine_audio::AudioSink::fade_to_silence`]) - retail's ramp, run
//! in the time the engine's load does not take - and the director holds the
//! BGM commands the new scene issues until the fade has cut what was
//! sounding, then replays them in order. A door behind op-`0x35` sub-op `6`
//! has no close and takes none of this.

use super::*;

/// The switch fade: 30 ms at the SPU rate. Long enough that the cut is not
/// a click, short enough that the next scene's track is not noticeably
/// late.
pub const SCENE_SWITCH_FADE_SAMPLES: u32 = 1_323;

/// The sequence volume the field init's decrescendo ends on.
const RAMPED_DOWN_VOLUME: u8 = 1;

/// The most audio frames a held command waits for the fade. A host whose
/// output is not pulling samples (no device) ends the fade here instead of
/// holding the next scene's music for ever.
pub const SCENE_SWITCH_HOLD_MAX_FRAMES: u16 = 6;

/// A BGM command issued while a switch fade runs, replayed once it ends.
#[derive(Debug)]
pub(super) enum HeldCommand {
    Start(u16, Vec<u8>),
    StartOwned(u16, Vec<u8>),
    StartOwnedFaded(u16, Vec<u8>, u16),
    Stop,
    Pause,
    StopSource,
    Resume,
    UnhaltPause,
    TimedReleaseFade(i16),
    Decrescendo(i16, i32),
}

/// The director's switch-fade state.
#[derive(Debug, Default)]
pub(super) struct SceneSwitchHold {
    /// A switch fade is running and commands are being held.
    active: bool,
    /// Audio frames left before the hold ends regardless.
    frames_left: u16,
    /// The held commands, in issue order.
    queued: Vec<HeldCommand>,
    /// A New Game's `LaunchFade` holds the commands: the title theme plays
    /// on under the black and nothing ends the hold but
    /// [`AudioDirector::end_launch_hold`].
    launch: bool,
    /// The launch frame has stopped the title theme
    /// ([`AudioDirector::stop_launch_source`]); the opening's commands still
    /// wait for the field init's load.
    launch_source_stopped: bool,
    /// The highest level a held launch stores ([`AudioDirector::launch_level`]):
    /// the title's own `254`, or the level a carried load found.
    launch_level_cap: Option<u8>,
}

impl<S: AudioSink> AudioDirector<S> {
    /// Start a direct scene entry's audio: drop the cues queued against the
    /// old scene, clear the dedupe latch (so the entry's own start is
    /// honoured even for the track already playing, re-staging its bank),
    /// and fade out what is sounding ([`SCENE_SWITCH_FADE_SAMPLES`]). The
    /// BGM commands the new scene issues before the fade ends are held and
    /// replayed after it. Nothing sounding: no fade and no hold.
    pub fn begin_scene_switch(&mut self) {
        if self.switch.launch {
            // The opening's entry under a New Game's launch: the title theme
            // is still the launch's to fade, and the entry's commands join
            // the hold.
            self.clear_sfx();
            return;
        }
        self.clear_sfx();
        self.last_started = None;
        self.release_pack_music();
        self.switch.queued.clear();
        self.audio.fade_to_silence(SCENE_SWITCH_FADE_SAMPLES);
        self.switch.active = self.audio.silence_pending();
        self.switch.frames_left = SCENE_SWITCH_HOLD_MAX_FRAMES;
    }

    /// The field init's close on a door ([`BgmDirector::close_field_source`]):
    /// the source is released - pack track, dedupe latch, pause gate - and
    /// everything sounding fades out and is cut before the next scene's
    /// bank loads, the same hold a direct entry takes. The cue queue is the
    /// session's to drop (its after-swap step does, on a door).
    ///
    /// Under a held load the ramp has already run on the sequence's own
    /// volume and stands at `1` by the close. Nothing is left to fade there:
    /// the source is closed and every voice reset, as retail does it, and the
    /// reverb of the faded score rings out under the rest of the load.
    ///
    /// PORT: FUN_801D6704 (0x801D6AC0 the decrescendo, 0x801D7164..0x801D716C the close)
    pub(super) fn fade_out_for_field_close(&mut self) {
        self.release_pack_music();
        self.last_started = None;
        self.audio.set_sequencer_paused(false);
        self.switch.queued.clear();
        let ramped_down = self
            .audio
            .sequencer_progress()
            .is_some_and(|p| p.master_vol <= RAMPED_DOWN_VOLUME);
        if ramped_down {
            self.audio.close_ramped_down();
            self.switch.active = false;
            return;
        }
        self.audio.fade_to_silence(SCENE_SWITCH_FADE_SAMPLES);
        self.switch.active = self.audio.silence_pending();
        self.switch.frames_left = SCENE_SWITCH_HOLD_MAX_FRAMES;
    }

    /// Whether a switch fade is holding the BGM commands.
    pub fn scene_switch_holding(&self) -> bool {
        self.switch.active
    }

    /// Hold `cmd` if a switch fade is running; `false` (and `cmd` unused)
    /// otherwise.
    pub(super) fn hold_for_switch(&mut self, cmd: impl FnOnce() -> HeldCommand) -> bool {
        if !self.switch.active {
            return false;
        }
        self.switch.queued.push(cmd());
        true
    }

    /// One audio frame of the hold: once the fade has cut what was sounding
    /// (or the frame cap runs out, which cuts it now), replay the held
    /// commands.
    pub(super) fn tick_scene_switch(&mut self) {
        if !self.switch.active || self.switch.launch {
            return;
        }
        self.switch.frames_left = self.switch.frames_left.saturating_sub(1);
        if self.audio.silence_pending() && self.switch.frames_left > 0 {
            return;
        }
        self.audio.finish_silence();
        self.switch.active = false;
        self.replay_held();
    }

    /// A New Game's `LaunchFade`: from the NEW GAME confirm the title theme
    /// plays on - the arm stores the live audio level over it each frame
    /// (`launch_fade_music_level`), `254` through the hold and down to `0`
    /// over the ramp - and the opening scene's BGM commands, issued at its
    /// entry ahead of the black, wait for the launch. The cue queue is
    /// dropped as the slate's stop dropped it.
    pub fn begin_launch_hold(&mut self) {
        self.clear_sfx();
        self.switch.queued.clear();
        self.switch.active = true;
        self.switch.launch = true;
        self.switch.launch_source_stopped = false;
        self.switch.launch_level_cap = None;
    }

    /// The same hold for a load the host shows a loading window over: what is
    /// playing goes on, at the level it has, until the window leaves
    /// ([`Self::end_launch_hold`]), and the loaded scene's own commands wait.
    /// A New Game started under it takes over with [`Self::begin_launch_hold`].
    pub fn begin_load_hold(&mut self) {
        self.begin_launch_hold();
        self.switch.launch_level_cap = Some(self.duck_level);
    }

    /// Give up a [`Self::begin_load_hold`]: the load failed, what was playing
    /// plays on, and nothing the load asked for is heard.
    pub fn cancel_load_hold(&mut self) {
        if !self.switch.launch {
            return;
        }
        self.switch = SceneSwitchHold::default();
        self.rest_audio_level();
    }

    /// The level a held launch stores at `ramp` of its fade: retail's
    /// ([`legaia_engine_menus::save_select::launch_fade_music_level`]), never
    /// above what a carried load found.
    pub fn launch_level(&self, ramp: i32) -> u8 {
        let level = legaia_engine_menus::save_select::launch_fade_music_level(ramp);
        self.switch
            .launch_level_cap
            .map_or(level, |cap| level.min(cap))
    }

    /// Whether a New Game's launch is holding the BGM commands.
    pub fn launch_holding(&self) -> bool {
        self.switch.launch
    }

    /// The launch frame: retail's `LaunchGame` (sub-mode `6`) stops the
    /// title's source (`FUN_800266E0(0x8007052C)` then `FUN_80026520`,
    /// `0x801DFB60..0x801DFB80`), already at level `0`. The level stays where
    /// the ramp left it and the opening's commands stay held through the
    /// field init's load ([`Self::end_launch_hold`]). Once per launch.
    ///
    /// PORT: FUN_801DD35C (LaunchGame's source stop, `0x801DFB5C..0x801DFB80`)
    pub fn stop_launch_source(&mut self) {
        if !self.switch.launch || self.switch.launch_source_stopped {
            return;
        }
        self.switch.launch_source_stopped = true;
        // The title's stop is the launch's own, not a held command.
        self.switch.active = false;
        BgmDirector::stop(self);
        self.switch.active = true;
        self.last_started = None;
    }

    /// The field's first frame after a New Game's load: the MAN load has
    /// rested the level on the configured one (`0x8003B6B4`) and the
    /// opening's held commands run. A retail key-on census from
    /// `title_menu_idle` (Up, Cross) reads master mode `2` at vsync `202`,
    /// the rest at `418`, mode `3` at `582` and the opening's first note at
    /// `595`: nothing sounds under the load's black. Stops the title theme
    /// first when the launch frame has not ([`Self::stop_launch_source`]).
    pub fn end_launch_hold(&mut self) {
        if !self.switch.launch {
            return;
        }
        self.stop_launch_source();
        self.switch.launch = false;
        self.switch.launch_source_stopped = false;
        self.switch.launch_level_cap = None;
        self.switch.active = false;
        self.rest_audio_level();
        self.replay_held();
    }

    fn replay_held(&mut self) {
        for cmd in std::mem::take(&mut self.switch.queued) {
            match cmd {
                HeldCommand::Start(id, seq) => BgmDirector::start(self, id, &seq),
                HeldCommand::StartOwned(id, entry) => {
                    BgmDirector::start_owned_vab(self, id, &entry)
                }
                HeldCommand::StartOwnedFaded(id, entry, frames) => {
                    BgmDirector::start_owned_vab_faded(self, id, &entry, frames)
                }
                HeldCommand::Stop => BgmDirector::stop(self),
                HeldCommand::Pause => BgmDirector::pause(self),
                HeldCommand::StopSource => BgmDirector::stop_source(self),
                HeldCommand::Resume => BgmDirector::resume(self),
                HeldCommand::UnhaltPause => BgmDirector::unhalt_pause(self),
                HeldCommand::TimedReleaseFade(d) => BgmDirector::timed_release_fade(self, d),
                HeldCommand::Decrescendo(a, t) => BgmDirector::decrescendo(self, a, t),
            }
        }
    }
}

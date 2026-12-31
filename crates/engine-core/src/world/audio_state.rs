//! Audio-side state: BGM selection and resume, the SFX cue / delay slots, sound-bank handshakes and the battle SFX / XA / shout cue queues.
//!
//! One subsystem's state, held as a unit on the composite [`World`].
//! Fields keep their retail provenance notes.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// The `FieldEvent::Bgm` sub-op the **engine** raises to stop the score -
/// the battle and minigame restores when no field track was playing. It is
/// not a retail op-`0x35` word: the field overlay's arm table (`0x801CEE00`)
/// is indexed `sub - 1` behind `sltiu 0xB`, so this value would be a no-op
/// in retail's dispatcher, and the disc-wide census carries no sub-op outside
/// `1..=0xA`. Retail's sub-op `4` - which this port once routed as the stop -
/// is the re-attach (`0x801E0180`: clear pause bit 1, `FUN_80026478` on the
/// BGM slot).
pub const BGM_SUB_OP_ENGINE_STOP: u8 = 0xFF;

/// The `FieldEvent::Bgm` sub-op the **engine** raises for a sub-op `1` / `9`
/// start the swap poller latches without loading: sound-flag bit 2 is up
/// (op-`0x35` sub-op `6`, "music not change"), so `FUN_800243F0` copies the
/// requested index onto the loaded-index barrier (`0x80024518..0x8002456C`:
/// `_DAT_8007BA9C = _DAT_8007BAB8`) and never reaches its load. The track
/// word takes the id; the slot keeps sounding what it held. Like
/// [`BGM_SUB_OP_ENGINE_STOP`], not a retail op-`0x35` word.
pub const BGM_SUB_OP_ENGINE_LATCH: u8 = 0xFE;

/// The `FieldEvent::Bgm` sub-op the **engine** raises for the field init's
/// close of the field-BGM source: with sound-flag bit 2 clear,
/// `FUN_801D6704` detaches and closes `0x8007052C` (`0x801D7154..0x801D7170`)
/// when that source is open (`_DAT_80070534`, tested with bit 2 at
/// `0x801D6A84`). The ending theme sounds from source 10 (`0x800705BC`), not
/// that one, so the close leaves it alone. Not a retail op-`0x35` word.
pub const BGM_SUB_OP_ENGINE_FIELD_CLOSE: u8 = 0xFD;

/// The `FieldEvent::Bgm` sub-op the **engine** raises for an expansion
/// pack's cross-fading start - a music zone, a boss phase, a mode's music:
/// a sub-op `1` start whose director fades the outgoing track over
/// `World::expansion.audio.fade_frames` instead of cutting. Only a pack
/// raises it; like [`BGM_SUB_OP_ENGINE_STOP`], not a retail op-`0x35` word.
pub const BGM_SUB_OP_ENGINE_FADE: u8 = 0xFC;

/// The `FieldEvent::Bgm` sub-op the **engine** raises to start a track again
/// from its head when it may already be the one sounding: the host stops the
/// slot first, so the director's same-track suppression (a sub-op `1` of the
/// sounding id plays on) does not swallow it. The fishing overlay's first
/// shore arrival raises it (`World::fishing_shore_replay`). Not a retail
/// op-`0x35` word.
pub const BGM_SUB_OP_ENGINE_RESTART: u8 = 0xFB;

/// The `FieldEvent::Bgm` sub-op the **engine** raises for a decrescendo a
/// minigame overlay hands straight to `FUN_80062004` on the sounding track:
/// `text_id` is the ramp's length in vsyncs, the amount the whole sequence
/// volume ([`BGM_DECRESCENDO_AMOUNT`], which the shim clamps to the level).
/// The fishing lift's (`FUN_801D4948`, `0x801D4B04..0x801D4B18`) is the one
/// producer. Not a retail op-`0x35` word.
pub const BGM_SUB_OP_ENGINE_DECRESCENDO: u8 = 0xFA;

/// The amount the overlay decrescendos pass (`li a1,0xff`).
pub const BGM_DECRESCENDO_AMOUNT: i16 = 0xFF;

/// A store the field makes into the live audio level `_DAT_8007B910`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldAudioLevel {
    /// Op `4C 4D`: `share` of the configured level in `1/0x1000`, outright or
    /// ramped over `ticks`.
    Script { share: i32, ticks: u16 },
    /// The MAN loader's store of the configured level.
    Rest,
}

/// The live audio level `_DAT_8007B910`. Field scripts (op `4C 4D`), the battle's
/// ducks and the MAN loader all store in this one cell, and nothing between a
/// script and a fight's first action does: a fight started from a scene that
/// turned the music down plays its theme at the scene's level until the first
/// `0x51` band raises it to the configured one.
///
/// The audio director steps its own copy of the cell for the sound. This one
/// is what the world prices its frames by, with or without a sound device.
#[derive(Debug, Clone, Default)]
pub struct LiveAudioLevel {
    /// The stored level, `None` while it rests on the configured one.
    stored: Option<i32>,
    /// A timed `4C 4D`'s job in the shared ramp pool.
    ramp: legaia_engine_motion_vm::ambient_motion::RampScheduler,
    /// The job was installed this tick, whose own step it does not take.
    fresh: bool,
}

impl LiveAudioLevel {
    /// The cell, over the `configured` level `_DAT_8008457C`.
    pub fn get(&self, configured: i32) -> i32 {
        self.stored.unwrap_or(configured)
    }

    pub(crate) fn store(&mut self, level: i32) {
        self.stored = Some(level);
    }

    /// The MAN loader's and the `0x51` band's store of the configured level.
    pub(crate) fn rest(&mut self) {
        *self = Self::default();
    }

    /// Op `4C 4D`: `share` of `configured` in `1/0x1000`, outright or over
    /// `ticks` (`0x801E16F0..0x801E1764`).
    pub(crate) fn script(&mut self, share: i32, ticks: u16, configured: i32) {
        use legaia_engine_motion_vm::ambient_motion::{Ramp, RampKind, script_ramp_ticks};
        let end = share.wrapping_mul(configured) >> 12;
        self.ramp.reset_pool();
        if ticks == 0 {
            self.stored = Some(end);
            return;
        }
        self.ramp.install(Ramp {
            dest: 0,
            owner: 0,
            start: self.get(configured),
            end,
            total: script_ramp_ticks(ticks),
            remaining: script_ramp_ticks(ticks),
            kind: RampKind::U32,
        });
        self.fresh = true;
    }

    /// One tick of the pool at `speed` ([`crate::world::World::ramp_pool_step`]).
    pub(crate) fn step(&mut self, speed: u8) {
        if speed > 0 && !std::mem::take(&mut self.fresh) {
            for w in self.ramp.tick(speed) {
                self.stored = Some(w.value);
            }
        }
    }
}

/// Audio-side state: BGM selection and resume, the SFX cue / delay slots, sound-bank handshakes and the battle SFX / XA / shout cue queues.
#[derive(Debug)]
pub struct AudioState {
    /// "Sound bank ready" gate.
    pub sound_bank_ready: bool,
    /// Per-strike battle sound cues surfaced this frame for the host to play
    /// through its SFX bank (the art-record `HitCue` sound cues that
    /// [`crate::world::World::fold_battle_event`] resolves from an `ApplyArtStrike` outcome -
    /// previously dropped). Cosmetic, like [`legaia_engine_battle_loop::battle_state::BattleState::hit_fx`]: no gameplay
    /// state depends on them. Drained via [`crate::world::World::drain_battle_sfx_cues`];
    /// cleared on battle exit.
    pub battle_sfx_cues: Vec<BattleSfxCue>,
    /// CD-XA one-shot clip requests the battle raised this tick - the
    /// `FUN_8003D53C(clip, channel, dur)` calls the melee kernel makes (the
    /// per-character `XA30` grunt) and the party voice leg of the sound
    /// funnel resolves (`XA27` for `0x10C`). Drained by the hosts into the
    /// XA mixing path ([`crate::world::World::drain_battle_xa_cues`]).
    pub battle_xa_cues: Vec<legaia_engine_system::sound_state::XaVoiceClip>,
    /// The clip file a cast module's head seek parked the drive on
    /// (`FUN_8003EAE4(0, slot)`), or state `0x6E`'s for a module that seeks
    /// nothing itself (the acting monster's voice file). `None` outside a
    /// cast. A clip in another file takes the seek before it sounds.
    pub xa_parked_clip: Option<u32>,
    /// CPU cycles from the opening of the pass that raised the last clip of
    /// [`Self::battle_xa_cues`] to its file's first sector at the CD input,
    /// for a clip whose drive the port times on Mednafen's law (an arts
    /// shout, `World::time_mednafen_shout`). `None` for every other clip,
    /// which takes `legaia_engine_audio::xa_start_delay`'s parked or seeking
    /// figure. Drained with the clip by the host's audio route.
    pub battle_xa_start_cycles: Option<u64>,
    /// Cast voices this round's committed spells **may** raise, listed at the
    /// round's start so a host whose clip decode is asynchronous can have
    /// them resident before the cast arms
    /// ([`crate::world::World::drain_battle_xa_prestage`]). Advisory: nothing
    /// plays from this list; the cast still raises its clip on
    /// [`Self::battle_xa_cues`].
    pub battle_xa_prestage: Vec<legaia_engine_system::sound_state::XaVoiceClip>,
    /// Vsyncs the drive word `0x8007BC20` (`gp+0x908`, the `xa_flag` debug
    /// counter) holds `2` after a clip start: the starter `FUN_8003D53C` stores
    /// it (`0x8003D658..0x8003D65C`) and sets the read's end sector `dur * 2.5`
    /// on (`(dur * 150 + 0x95) / 60` at `0x8003D698..0x8003D6D8`), so at double
    /// speed the clip reads for `dur` vsyncs, after which the read callback's
    /// stop `FUN_8003EE00` zeroes the word (`0x8003DA90`). Its readers are the
    /// shout's CD-busy fallback (`FUN_800508DC`, `0x80050A28..0x80050A34`) and
    /// the melee grunt's `< 2` gate (`0x801EEAA8..0x801EEAB8`). It is **not**
    /// the funnel's `FUN_8003DE7C(1)` poll, which asks for a data stream read
    /// (`World::battle_stream_read_in_flight`): a voice request while a clip
    /// sounds replaces it. Counted down once per battle tick. The word's
    /// other clear is the stop `FUN_8003ED04` a seek or a stream-queue load
    /// issues. The selector seeks only at `0`, a module seeks ahead of its
    /// cue, and the side-band applier holds while the word is `2`
    /// (`World::tick_sideband_token`), but the battle module pager does
    /// land on a sounding clip: its queue `FUN_8003E800` stops any clip
    /// still armed (`0x8003E850`), so a capture or a summon that pages its
    /// module cuts the line (`World::battle_pager_stops_clip`).
    pub battle_xa_busy_frames: u16,
    /// The battle module pager stopped the sounding clip this tick
    /// ([`crate::world::World::battle_pager_stops_clip`]): a host cuts its
    /// CD-XA line ([`crate::world::World::take_battle_xa_stop`]).
    pub battle_xa_stop: bool,
    /// Whether the clip [`Self::battle_xa_busy_frames`] counts down loads
    /// the battle frame (`frame_clock::XA_STREAM_FRAME_COST`). A clip the
    /// cue funnel, the arts voice or a capture-band module starts does: an
    /// item's or a Spirit's cue clamps the ring for its whole span, and Lapis
    /// Wave's arms read the clamp while its clip plays. A summon module's
    /// voice, whose file the module seeks on an arm ahead of the cue
    /// (`module_drive_arms`), does not: the PCSX-Redux summon films run
    /// step-`1` and `2` frames at `200` to `460` hblanks after the cue
    /// (Viguro's dispatch of `0x130` at `0x801F6C28`, then its arms 3..10;
    /// Palma's arms 4 and 5) and their Done bands at about `330`.
    pub battle_xa_frame_load: bool,
    /// Vsyncs the clip's polls go on loading the frame from its cue: the
    /// clip's span, and on PCSX-Redux its read tail past it
    /// (`frame_clock::XA_READ_TAIL_VSYNCS`). Counted down beside
    /// [`Self::battle_xa_busy_frames`], which keeps gating the drive.
    pub battle_xa_load_frames: u16,
    /// Vsyncs of the loading clip's read span retail would still have left:
    /// [`Self::battle_xa_load_frames`] counted on retail's frames, each
    /// loaded pass taking the vsyncs its frame runs there rather than the
    /// ticks the port's frame runs (`World::close_pass_frame_cost`). What the
    /// line's load is cut to when the action reaches its Done band.
    pub battle_xa_retail_left: u16,
    /// Whether the loading clip's frames cost their work under the polls'
    /// share (`frame_clock::xa_loaded_frame_cost`): a clip the cue funnel or
    /// the arts voice starts. A capture-band module's line loads the frame at
    /// the item's measured floor only: retail's frames under one run from no
    /// overrun (Death Game's `425`-vsync line, four-vsync frames at step `4`)
    /// to five and more (Bloody Horns', Lapis Wave's), which no one share reads.
    pub battle_xa_poll_load: bool,
    /// The battle frame the newest loading clip was started on
    /// ([`Self::battle_xa_frame_load`]): its sectors reach the frame's cost
    /// only after it ([`legaia_engine_battle_loop::frame_clock::xa_stream_pass_cost`]).
    pub battle_xa_cue_frame: Option<u64>,
    /// Hblanks from the opening of the next priced pass to the loading clip's
    /// first poll, for a clip whose seek the port times: an arts shout on
    /// PCSX-Redux (`frame_clock::ARTS_SHOUT_PARKED_POLL_HBLANKS`,
    /// `ARTS_SHOUT_SEEK_POLL_HBLANKS`). Each priced pass takes its span off it.
    /// `None` for every other clip, whose passes keep the cue / onset /
    /// loaded steps of `frame_clock::xa_stream_pass_cost`.
    pub battle_xa_poll_wait: Option<u32>,
    /// Hblanks the last vsync of [`Self::battle_xa_load_frames`] falls short
    /// by: an arts shout's window ends at the stop watch's `Pause`, part way
    /// into a vsync (`frame_clock::arts_shout_window_hblanks`,
    /// `WorldToggles::battle_arts_shout_window`). Zero for every other clip.
    pub battle_xa_load_short: u16,
    /// The battle's runtime SFX descriptor bank - `bse.dat` (PROT 888), the
    /// rows behind ring ids `>= 0x200` while a battle is on screen
    /// (`docs/formats/bse-dat.md`). A fresh copy is installed at every battle
    /// entry (retail reloads it in battle init `FUN_800513F0`), and the cue
    /// router writes each enqueued row's `+4` category through it
    /// (`gp+0x678`, [`legaia_engine_battle::sfx_cue::route_sfx_cue`]'s `element_write`), so
    /// a host resolving a runtime ring id reads the category the firing actor
    /// chose. `None` outside battle or on a disc-free boot.
    pub battle_sfx_bank: Option<Vec<u8>>,
    /// CD-XA one-shot clip requests the **field** raised this tick - the
    /// field VM's op `0x36` bit-15-clear arm (`FUN_8003D53C(arg >> 3,
    /// arg & 7, sel)` at `0x801E0420`) and the scripted-scene programs' voice
    /// leg. Drained by both hosts' field SFX routing
    /// ([`crate::world::World::drain_field_xa_cues`]); see
    /// [`crate::world::World::push_field_xa_cue`].
    pub(crate) field_xa_cues: Vec<legaia_engine_system::sound_state::XaVoiceClip>,
    /// Every CD-XA one-shot the loaded scene's field scripts can start,
    /// listed at scene load so a host whose clip decode is asynchronous can
    /// have them resident before the op fires
    /// ([`crate::world::World::drain_field_xa_prestage`], filled by
    /// [`crate::world::field_xa::scene_xa_prestage`], and extended with a
    /// minigame chrome's announcer lines by
    /// [`crate::world::World::queue_xa_prestage`]). Advisory, like
    /// [`Self::battle_xa_prestage`]: the op still raises its clip on
    /// [`Self::field_xa_cues`].
    pub field_xa_prestage: Vec<legaia_engine_system::sound_state::XaVoiceClip>,
    /// Vsyncs the modelled drive stays busy after a field clip start - the
    /// field's reading of `_DAT_8007BC20 != 0`, which a one-shot holds at `2`
    /// until the callback ring's end-of-clip teardown. Same `dur`-vsyncs span
    /// as [`Self::battle_xa_busy_frames`]; counted down once per
    /// `World::tick`.
    pub(crate) field_xa_busy_frames: u16,
    /// The seek-ahead starter's state word `0x8007B9C8` (`FUN_80019794`,
    /// stages `0..=4`): the field VM's op `0x36` seek holds its script while
    /// the starter steps, and runs on once it reads `4`. A clip start zeroes
    /// it (`0x8003D5C0`), as does a field entry (the mode-init clear of the
    /// busy byte `0x8007B648`, which the starter's entry test turns into a
    /// restart). See [`crate::world::World::field_xa_seek_ahead`].
    pub(crate) field_xa_seek_stage: u8,
    /// The drive word `0x8007BC20` at `1`: the seek-ahead's `FUN_8003EAE4`
    /// stores it (`0x8003EB78`) and nothing clears it until a clip start
    /// (`0x8003D5D8`) or a mode init (`0x8001DD9C`). It installs no
    /// callback, so no poll runs behind it.
    pub(crate) field_xa_seek_parked: bool,
    /// The last clip start found the head elsewhere: no seek-ahead ran since
    /// the one before it ([`crate::world::World::field_xa_cue_seeks`]).
    pub(crate) field_xa_cue_seeks: bool,
    /// The retail state a capture replays toward reads the drive word down
    /// (`retail-compare`'s scripted stills): op `36 FF FF`, the wait on a
    /// voice line's read, passes. The replay runs its frames unpriced, so it
    /// reaches the op ahead of the line retail had long finished.
    pub replay_xa_spent: bool,
    /// Vsyncs left before the seek the starter issued at stage `2` settles,
    /// under PCSX-Redux's CD timing
    /// ([`crate::world::FIELD_XA_SEEK_SETTLE_VSYNCS`]) or on a drive that
    /// takes time to seek: stage `3`'s
    /// `FUN_8003F2B8(1)` reads the seek still running until then.
    pub(crate) field_xa_seek_settle: u16,
    /// Hblanks left of the `CdlSeekL` a field one-shot issued with the head
    /// not parked on its file ([`crate::world::FIELD_XA_ONESHOT_SEEK_HBLANKS`]):
    /// the stop watch's polls start once it completes, so the frames before
    /// run unloaded. `0` once the seek has completed or the head was parked.
    pub(crate) field_xa_seek_left: u32,
    /// The static `SCUS_942.54` XA cue duration table (`DAT_800788B8`) the
    /// voice legs read (`legaia_game_tables::xa_cue_table`); installed at boot,
    /// `None` on a disc-free build (a voice cue then requests no span and
    /// is dropped).
    pub xa_cue_durations: Option<Vec<u16>>,
    /// The raw `SCUS_942.54` bytes the arts-voice selector `FUN_8004C140`
    /// reads (range, the three first-half pool variants, the second-half
    /// pools, the per-channel durations); installed at boot. `None` on a
    /// disc-free build, where a shout cue goes to the host unresolved and
    /// the host's own bank picks the channel.
    pub arts_voice_tables: Option<std::sync::Arc<legaia_art::arts_voice::ArtsVoiceSelectorTables>>,
    /// The selector's party-wide last pick, `gp+0xA4A` (`0x8007BD62`): the
    /// channel it re-rolls away from. Every action's seed resets it
    /// (`legaia_engine_battle::arts_voice_cue::LAST_PICK_NONE`).
    pub arts_voice_last_channel: u8,
    /// Tactical-Arts **shout** cues queued this frame - one per call of the
    /// arts-voice selector `FUN_8004C140`, which the anim commit makes when a
    /// known art's `0x19` starter clip installs (see
    /// [`legaia_engine_battle::battle_events::BattleShoutCue`]). With
    /// [`Self::arts_voice_tables`] staged the world resolves the call itself
    /// and the clip rides [`Self::battle_xa_cues`]; otherwise the host's bank
    /// picks it. Cosmetic: nothing here mutates gameplay state. Drained via [`crate::world::World::drain_battle_shout_cues`]; cleared on
    /// battle exit.
    pub battle_shout_cues: Vec<legaia_engine_battle::battle_events::BattleShoutCue>,
    /// Last BGM the field VM started (op 0x35 sub-1 / sub-9). `None` until
    /// a scene starts one. Updated synchronously when the VM emits the
    /// corresponding `Bgm` event.
    pub current_bgm: Option<u16>,
    /// The track word is the park sentinel and the field-BGM slot still holds
    /// the track it named before (`_DAT_80070534` up under `0x1000`). The
    /// swap poller copies a park onto the loaded index and leaves the slot
    /// as it is (`0x80024558`), so a park over a sounding track is silent
    /// only once something closes the slot.
    pub bgm_parked_over_track: bool,
    /// BGM id to swap to when a live-loop encounter begins, restored to the
    /// field track when the battle ends. `None` (the default) leaves music
    /// untouched across the Battle transition - set it via
    /// [`crate::world::World::set_battle_bgm`] to enable the swap. The swap is routed as an
    /// ordinary `FieldEvent::Bgm` start (sub-op 1), so the host's existing
    /// BGM director resolves the SEQ and cross-fades exactly like a field
    /// op-`0x35` start.
    pub(crate) battle_bgm: Option<u16>,
    /// `_DAT_8007B880` - the **battle sound set** the field script selects
    /// for the next fight: op-`0x35` sub-op `7` stores its operand, or `-1`
    /// for an operand whose high byte is `0xFF` (`0x801E01DC..0x801E0208`;
    /// any other operand lands as its signed halfword); the scene
    /// map-init `FUN_8003AEB0` zeroes it on every scene entry
    /// (`0x8003B4F8`). The battle intro reads it: `-1` loads no battle
    /// track and the field score plays through the fight (a scripted boss
    /// whose theme the event already started), `0` the configured default
    /// theme, `N > 0` battle bundle `0x36F + N`
    /// ([`legaia_engine_system::music_labels::battle_bank_bgm_id`]).
    pub battle_sound_set: i32,
    /// The set the last field init zeroed: what the fight just left ran on,
    /// which the init's reads and its volume ramp go by
    /// (`0x801D6B44..0x801D6B50`, ahead of the loader's store).
    pub sound_set_before_reset: i32,
    /// Field track stashed at battle entry so `World::restore_field_bgm`
    /// can resume it after the encounter. Managed by the swap helpers; not
    /// meant to be set directly.
    pub field_bgm_resume: Option<u16>,
    /// The battle intro's init keyed off the field track (`FUN_801CE8CC`,
    /// sound set `0`) and the attach at its completion is still owed.
    pub(crate) bgm_keyed_off_for_intro: bool,
    /// The intro init's audio half has run for the transition in flight
    /// (`World::silence_field_audio_for_intro`); cleared outside a transition.
    pub(crate) intro_audio_silenced: bool,
    /// `true` while the battle track is playing (set by
    /// `World::swap_to_battle_bgm`, cleared by
    /// `World::restore_field_bgm`). Guards against double-swap / spurious
    /// restore.
    pub battle_bgm_active: bool,
    /// The fight a party wipe ended played its own score, on the battle
    /// source: the wipe's load ramps that source down and leaves the field
    /// source's stop nothing to stop
    /// ([`legaia_engine_system::mode_entry_init::party_wipe_audio_step`]).
    /// Set by `World::finish_battle` on a wipe.
    pub wipe_on_battle_source: bool,
    /// Field track stashed when an in-world minigame's overlay init took the
    /// score over with its own global-pool track
    /// ([`crate::world::World::swap_to_minigame_bgm`]), resumed by
    /// [`crate::world::World::restore_minigame_bgm`] on the mode-24 return
    /// warp. Managed by that pair; not meant to be set directly.
    pub(crate) minigame_bgm_resume: Option<u16>,
    /// `true` while a minigame's own track owns the director. Guards the
    /// restore so a minigame that started no track of its own (the slot
    /// machine, fishing - both inherit the host scene's BGM) does not
    /// re-emit the field track on exit.
    pub(crate) minigame_bgm_active: bool,
    /// Retail's timed sound-source auto-release (`gp+0x808`/`0x814`/`0x81C`),
    /// serviced by the frame-begin driver once a game frame by that frame's
    /// step, so its count is vsyncs. Advanced by [`crate::world::World::tick`]
    /// by one a tick, a tick being one vsync.
    ///
    /// REF: FUN_800267FC, FUN_8001698C
    pub(crate) sound_release: legaia_engine_system::sound_state::SoundReleaseTimer,
    /// Set by [`crate::world::World::tick`] on the frame [`crate::world::AudioState::sound_release`] expires;
    /// hosts drain it with [`crate::world::World::take_pending_sound_release`] and stop the
    /// bound voice. Retail does the stop inline through libsnd
    /// (`FUN_8002657C` + `FUN_80064370`), which the engine replaces with its
    /// own voice pool - so the port surfaces the *event*, not the teardown.
    pub(crate) pending_sound_release: bool,
    /// How many times the field-BGM slot's occupant has been stopped by the
    /// slot's stop `FUN_800266E0`: op `0x35` sub-op `2`, the timed release's expiry, whose arm is
    /// that stop's body, and the sub-op `0xA` commit's release of a held
    /// occupant (`FUN_800266E0` + `FUN_80026520`). A score counted off the
    /// world ([`Self::bgm_slot_stops`]) falls silent at each until the next
    /// start installs.
    pub(crate) bgm_slot_stops: u32,
    /// How many times the field init's close or a mid-scene start's teardown
    /// (stage 2, `0x80024648`) has silenced the slot, beside
    /// [`Self::bgm_slot_stops`].
    pub(crate) bgm_slot_closes: u32,
    /// How many times a track has been loaded onto the field-BGM slot from
    /// its top whatever the track word did: the swap poller's stage-6
    /// re-attach, the sub-op `0xA` commit of a held select the slot already
    /// has loaded, and the load behind a field init that closed the slot
    /// (the init forces the loaded index to `-100` at `0x801D70D4`, so the
    /// same id loads afresh).
    pub(crate) bgm_slot_installs: u32,
    /// A field init has closed the slot and its poller loop has still to
    /// load the track word ([`Self::bgm_slot_installs`]).
    pub(crate) bgm_init_load_owed: bool,
    /// The track word was stored under sound-flag bit 2, so the poller
    /// copied it onto the loaded index and the slot sounds what it held
    /// before (`0x80024518` -> `0x80024560`).
    pub(crate) bgm_word_latched: bool,
    /// How many times op `0x35` sub-op `4` has replayed the slot's score
    /// (`FUN_80026478` at `0x801E0180`), which starts it from its top
    /// whether or not a pause held it.
    pub(crate) bgm_replays: u32,
    /// Vsyncs left of the score's volume fade a timed release's arm started
    /// (`FUN_80062004`'s decrescendo; [`super::field_frame_units::score_fade_vsyncs`]).
    /// A stop of the slot's occupant ends it.
    pub(crate) bgm_fade_vsyncs: u16,
    /// The vsyncs between two steps of the fade and what its tick count
    /// leaves over them (`field_frame_units::score_fade_steps`).
    pub(crate) bgm_fade_period: (u16, u16),
    /// Retail's sound-flag bit 0 (`_DAT_8007B750`): a script-owned track
    /// start is pending its commit. Op-`0x35` sub-op `9` raises it
    /// (`0x801E0260`); the sub-op `0xA` commit and the scene loader
    /// `FUN_8003AEB0` end it. While it is up the swap poller `FUN_800243F0`
    /// leaves the **outgoing** track in the BGM slot, so a sub-op `5` timed
    /// release that expires inside the window releases that outgoing track,
    /// and the BGM router holds the incoming one until the commit.
    pub(crate) start_pending_commit: bool,
    /// Bit 1 of the sound flags `_DAT_8007B750`: the script has paused the
    /// BGM slot. Op-`0x35` sub-ops `2` / `3` raise it (`0x801E0150`,
    /// `0x801E0174`); sub-ops `1`, `4` and `0xA` and the scene loader end it,
    /// and a held start (sub-op `9`) leaves it as it stands. The engine keeps the bit so a host whose audio output arrives
    /// after the pause (the browser page's gesture-gated one) can bring the
    /// track up paused rather than sounding ([`Self::bgm_script_paused`]).
    pub(crate) bgm_script_paused: bool,
    /// Bit 2 of the sound flags `_DAT_8007B750`: keep the audio across the
    /// next field init. Op-`0x35` sub-op `6` raises it (`0x801E01D8`); the
    /// field init `FUN_801D6704` tests it before its key-off of voices
    /// `0x10..0x17` (`0x801D6B88`) and clears it (`0x801D7348`).
    pub(crate) keep_audio_across_field_init: bool,
    /// The field init's script-install slice is open with bit 2 still up.
    /// `FUN_801D6704` runs the MAN install `FUN_8003AEB0`, whose
    /// `FUN_8003AB2C` runs the scene script's first frame slice, then drives
    /// the swap poller to completion (`0x801D72D4..0x801D7320`) and only then
    /// clears bit 2 (`0x801D7348`). So the entry script's head start is
    /// latched, not loaded, when the door raised bit 2. Raised by
    /// [`crate::world::World::release_field_init_voices`] when it consumes
    /// bit 2; ended by the first system-script slice after the entry.
    pub(crate) bgm_entry_latch: bool,
    /// The field init's script-install slice is open, whatever bit 2 holds:
    /// a start the entry script makes there is loaded by the init's own run
    /// of the swap poller to completion (`0x801D72D4..0x801D7320`), before
    /// the scene's first frame, so it does not run [`Self::bgm_swap`]'s
    /// clock. Raised by [`crate::world::World::release_field_init_voices`],
    /// ended with [`Self::bgm_entry_latch`].
    pub(crate) bgm_field_init_open: bool,
    /// The entry script stored the park word as its side-band request inside
    /// the field init's window ([`Self::bgm_field_init_open`]). The init's
    /// poll (`0x801D72D4..0x801D7320`) then finds the side-band pair level
    /// after one pass (`0x800244C0..0x800244F0` copies a park onto the
    /// acknowledge) and reads no bank, so the load is over at the floor:
    /// `opdeene` -> `opstati` and `opstati` -> `opurud`, whose slices park
    /// both slots, hold game mode `2` for `131` and `130` vsyncs on
    /// PCSX-Redux, against a door's `185` with the read. Read by the scene
    /// host's hold ([`crate::world::World::field_init_side_band_parked`]).
    pub(crate) field_init_side_band_park: bool,
    /// The credits latch `_DAT_8007B9B8`: raised once the ending theme
    /// ([`legaia_engine_system::mode_entry_init::FIELD_BGM_TWO_PART_ID`]) has
    /// been started (retail's field init sets it as it stages the two-part
    /// load, `0x801D71CC`); a new game clears it, as the executable reload
    /// behind the credits' soft reset does. While it is up a scene change
    /// holds for the field init's load
    /// ([`legaia_engine_system::mode_entry_init::CREDITS_FIELD_INIT_HOLD_VSYNCS`]).
    pub credits_latch: bool,
    /// The swap poller `FUN_800243F0`'s clock between a mid-scene start and
    /// its install ([`legaia_engine_system::sound_state::BgmSwapPoller`]):
    /// armed by an op-`0x35` sub-op `1` / `9` that changes the track word
    /// outside the field init, ticked once a vsync by the world tick.
    pub(crate) bgm_swap: legaia_engine_system::sound_state::BgmSwapPoller,
    /// The poller's stage 6 ran: the host attaches the held track
    /// ([`crate::world::World::take_bgm_install_due`]).
    pub(crate) bgm_install_due: bool,
    /// The BGM slot's walk was in flight as this tick's poller call opened:
    /// the call runs that branch (to its stage 6), not the battle
    /// pre-stage's ([`crate::world::World::tick_battle_prestage`]).
    pub(crate) bgm_swap_held_call: bool,
    /// What the poller's stage 5 install of the track in flight costs the
    /// CPU (`legaia_engine_system::chunk_install::install_cycles` of its
    /// stream), which the host hands over with the start
    /// ([`crate::world::World::set_bgm_install_cycles`]).
    pub(crate) bgm_install_cycles: u32,
    /// A start the swap poller's walk began and whose install no host has
    /// priced yet: the track word (`World::take_bgm_install_price_owed`).
    pub(crate) bgm_install_price_owed: Option<u16>,
    /// The swap poller's stage 6 runs on the next frame to open: the frame
    /// after the install's.
    pub(crate) bgm_reattach_price_due: bool,
    /// What stage 4's install of the second slot's bank costs the CPU, as
    /// [`Self::bgm_install_cycles`] is the track's
    /// ([`crate::world::World::set_side_band_install_cycles`]).
    pub(crate) side_band_install_cycles: u32,
    /// A second-slot bank whose walk began and whose install no host has
    /// priced yet (`World::take_side_band_install_price_owed`).
    pub(crate) side_band_install_price_owed: Option<SideBandBank>,
    /// The start in flight found its slot's source open and holds it for no
    /// commit: the poller's stage 2 closes it
    /// (`FUN_80026520` at `0x80024654`), whose `VSync(0)` holds that frame a
    /// vblank. The kept-track word `_DAT_8007BAD0` a field init raises, which
    /// leaves the close to stage 5, is not carried.
    pub(crate) bgm_slot_close_due: bool,
    /// The attach ([`Self::bgm_attach_count`]) a stop last took the slot's
    /// volume down on; `None` since a field init.
    pub(crate) bgm_muted_attach: Option<u32>,
    /// The swap poller's last payload read, either slot's: its sectors and
    /// the vsyncs since the frame that kicked it.
    pub(crate) poller_read: Option<(u16, i32)>,
    /// The five `gp` cells retail's **arm** half writes alongside
    /// [`crate::world::AudioState::sound_release`] (`gp+0x80C`/`0x810`), latched by
    /// [`crate::world::World::arm_sound_release`]. `None` until the field VM's BGM op
    /// sub-`5` arms the release.
    ///
    /// REF: FUN_800267A8
    pub sound_arm: Option<legaia_engine_system::scus_leaf_kernels::TimedSoundArm>,
    /// The per-slot SFX-cue delay table (`DAT_8007C338`) the field VM's op
    /// `0x36` sub-`4` writes.
    ///
    /// REF: FUN_80035BAC
    pub(crate) sfx_cue_delays: legaia_engine_system::scus_leaf_kernels::SfxCueDelays,
    /// This frame's calls into the SFX cue ring's producer trio, in call
    /// order, for the host's audio scheduler to replay onto its own ring
    /// (`legaia_engine_audio::SfxScheduler`). Retail's producers write the
    /// ring directly; the engine's ring lives with the SPU on the host side of
    /// the crate boundary, so the calls cross it as data. Drained by
    /// [`crate::world::World::take_sfx_ring_ops`].
    pub(crate) sfx_ring_ops: Vec<SfxRingOp>,
    /// A diagnostic copy of every op [`crate::world::World::take_sfx_ring_ops`]
    /// hands out, kept only while a harness has opened it
    /// ([`crate::world::World::open_sfx_ring_tap`]): the parity walk film reads
    /// the cues a tick pushed after the session has drained them. Never
    /// read by a play path.
    pub(crate) sfx_ring_tap: Option<Vec<SfxRingOp>>,
    /// A copy of every direct voice key and stop handed out, opened with the
    /// ring's tap ([`crate::world::World::open_sfx_ring_tap`]): the parity
    /// minigame film reads it for its `voices` column. `Err(voice)` is a
    /// stop.
    pub(crate) sfx_voice_tap:
        Option<Vec<Result<legaia_engine_minigames::other_game_overlay::VoiceAttrCue, u8>>>,
    /// The slot the SFX enqueue last parked (`gp+0x15A`) - the index
    /// [`crate::world::AudioState::sfx_cue_delays`] is written through.
    pub(crate) sfx_parked_slot: i16,
    /// The enqueue's round-robin write cursor (`gp+0x158`), wrapping at
    /// [`legaia_engine_system::scus_leaf_kernels::SFX_CUE_SLOTS`].
    pub(crate) sfx_cue_cursor: i16,
    /// The side-band sound-bank request / acknowledge pair
    /// `_DAT_8007BABC` / `_DAT_8007BAA0`, which op `0x36`'s bit-15 subs
    /// `1` and `2` drive and whose settled state gates sub `0` and the
    /// whole bit-15-clear XA arm.
    ///
    /// REF: FUN_800243F0
    pub(crate) sound_stream: legaia_engine_system::scus_leaf_kernels::SoundStreamRequest,
    /// The swap poller's second-slot walk between a side-band request and
    /// its acknowledge ([`crate::world::World::request_side_band`]).
    pub(crate) side_band_load: legaia_engine_system::sound_state::SideBandLoad,
    /// The poller's battle pre-stage and its read in flight
    /// ([`crate::world::BattlePrestage`]).
    pub battle_prestage: crate::world::BattlePrestage,
    /// `_DAT_8007BA88` (`gp+0x770`), the cue drainer's forced-channel
    /// latch, as the bank whose load raised it. The swap poller raises it
    /// when a side-band load into slot `6` lands (`sw v0,0x770(gp)` at
    /// `0x80024B04`, behind `s1 == 6`); while it is up the drainer keys every
    /// cue through mixer record `6` (`li s3,0x6` at `0x80016CC8`), the actor
    /// tick keys its emitters there too (`0x8002251C..0x8002252C`), and the
    /// poller acknowledges a new request without loading it
    /// (`0x800244C0..0x800244F0`). Only the side-band teardown (op `0x36`
    /// sub `3`, `FUN_801D8450`) clears it.
    pub(crate) sfx_forced_bank: Option<SideBandBank>,
    /// `_DAT_8007B868` - the dev/dual-mode gate. Retail boots it `0` and no
    /// static writer ever sets it non-zero, so the engine keeps it `0`; the
    /// field applies it as retail does (it *skips* op `0x36`'s whole
    /// bit-15-set arm and *bypasses* the bit-15-clear arm's stream barrier).
    pub(crate) dual_mode_gate: i32,
    /// The one-shot sound-detach latch (`gp+0x804`). Idempotent: the mode-INIT
    /// chain can call it repeatedly and only the first has any effect.
    ///
    /// REF: FUN_8002689C
    pub(crate) sound_detach: legaia_engine_system::sound_state::SoundDetachLatch,
    /// Which bank the SPU region VAB slots `2` and `6` share holds, and the
    /// field-bank latch `0x8007BAFC` - see
    /// [`crate::world::World::sync_sfx_residency`].
    pub(crate) residency: legaia_engine_mode::sfx_residency::SfxBankResidency,
    /// SPU voices a field-VM op asked the host to stop this tick (the
    /// side-band teardown's `FUN_800653C8(0x17)` / `(0x16)`), drained by
    /// [`crate::world::World::take_sfx_voice_stops`].
    pub(crate) sfx_voice_stops: Vec<u8>,
    /// SPU voices the field init silences this tick - volume `0`, then key
    /// off (`FUN_800657D0(v, 0, 0)` + `FUN_800653C8(v)`, `0x801D6BB0..`),
    /// so their release runs unheard. Drained by
    /// [`crate::world::World::take_sfx_voice_mutes`].
    pub(crate) sfx_voice_mutes: Vec<u8>,
    /// SPU voices a minigame keyed directly this tick (`FUN_80065034` with
    /// no ring descriptor - the slot machine's reel motor), drained by
    /// [`crate::world::World::take_sfx_voice_keys`].
    pub(crate) sfx_voice_keys: Vec<legaia_engine_minigames::other_game_overlay::VoiceAttrCue>,
    /// The positional emitters' driver calls this tick (the part tick's
    /// render-mode-5 arm, [`legaia_engine_vm::sfx_emitter`]), drained by
    /// [`crate::world::World::take_sfx_emitter_ops`].
    pub(crate) sfx_emitter_ops: Vec<legaia_engine_vm::sfx_emitter::EmitterOp>,
    /// The two audio-level words the live-state window (and so every save)
    /// carries: the configured level `_DAT_8008457C` - the reference the MAN
    /// loader resets the live level `_DAT_8007B910` to on every scene load
    /// and the battle duck takes its percentage of - and the voice / SFX
    /// volume `_DAT_80084580` each voice-attr key-on halves. Cold reset
    /// `(0xD7, 200)`; `WorldSaveState::load_full` (`legaia-engine-save-state`) installs a save's
    /// pair and `WorldSaveState::save_full` (`legaia-engine-save-state`) writes it back.
    pub levels: legaia_save::card::RetailAudioLevels,
    /// Stores into the live audio level the field made this tick, waiting for
    /// the session's audio frame
    /// ([`crate::world::World::take_field_audio_levels`]).
    pub(crate) field_levels: Vec<FieldAudioLevel>,
    /// The live audio level those stores and the battle's ducks move.
    pub(crate) live_level: LiveAudioLevel,
}

impl AudioState {
    /// Sound-flag bit 0 ([`Self::start_pending_commit`]'s field): a sub-op
    /// `9` select is waiting for its commit. The BGM router holds the
    /// selected track while it is up.
    pub fn start_pending_commit(&self) -> bool {
        self.start_pending_commit
    }

    /// Raise or end the window by hand - the field-VM arms and the MAN loader
    /// are its writers; this is for a driver that routes BGM events without
    /// running the op.
    pub fn set_start_pending_commit(&mut self, on: bool) {
        self.start_pending_commit = on;
    }

    /// A mid-scene track change is between its start and its install
    /// ([`Self::bgm_swap`]): the BGM router holds the incoming track until
    /// [`crate::world::World::take_bgm_install_due`].
    pub fn bgm_swap_in_flight(&self) -> bool {
        self.bgm_swap.in_flight()
    }

    /// The times the slot has been attached or replayed outside a field init,
    /// each of which sets its volume (`FUN_80026478`).
    pub(crate) fn bgm_attach_count(&self) -> u32 {
        self.bgm_slot_installs.wrapping_add(self.bgm_replays)
    }

    /// How many times the field-BGM slot's occupant has been stopped (sub-op
    /// `2`, the timed release's expiry and the sub-op `0xA` commit's
    /// release): a
    /// score counted off the world is silent from a stop to the next start.
    ///
    /// REF: FUN_800266E0, FUN_800267FC
    pub fn bgm_slot_stops(&self) -> u32 {
        self.bgm_slot_stops
    }

    /// How many times the field init's close or a mid-scene start's teardown
    /// has silenced the slot, beside [`Self::bgm_slot_stops`].
    pub fn bgm_slot_closes(&self) -> u32 {
        self.bgm_slot_closes
    }

    /// How many times a track has been loaded onto the field-BGM slot from
    /// its top: the poller's stage-6 re-attach, a commit of the track the
    /// slot has loaded, and the load behind a field init's close.
    pub fn bgm_slot_installs(&self) -> u32 {
        self.bgm_slot_installs
    }

    /// Whether the track word names a track the slot does not hold because a
    /// start under sound-flag bit 2 only latched it.
    pub fn bgm_word_latched(&self) -> bool {
        self.bgm_word_latched
    }

    /// The field init's install slice ends: the poller loop behind it
    /// (`0x801D72D4..0x801D7320`) loads the track word onto a slot the init
    /// closed.
    pub(crate) fn end_field_init_bgm_window(&mut self) {
        self.bgm_entry_latch = false;
        self.bgm_field_init_open = false;
        if std::mem::take(&mut self.bgm_init_load_owed) {
            self.bgm_slot_installs = self.bgm_slot_installs.wrapping_add(1);
        }
    }

    /// How many times op `0x35` sub-op `4` has replayed the slot's score
    /// from its top (`FUN_80026478`): a score counted off the world goes back
    /// to its first event at each, paused or stopped before it or not.
    ///
    /// REF: FUN_80026478
    pub fn bgm_replays(&self) -> u32 {
        self.bgm_replays
    }

    /// Whether the field script holds the BGM slot paused (sound-flags bit
    /// 1; see the field's doc).
    pub fn bgm_script_paused(&self) -> bool {
        self.bgm_script_paused
    }

    pub fn new() -> Self {
        Self {
            sound_bank_ready: true,
            battle_sfx_cues: Vec::new(),
            battle_xa_cues: Vec::new(),
            xa_parked_clip: None,
            battle_xa_start_cycles: None,
            battle_xa_prestage: Vec::new(),
            battle_xa_busy_frames: 0,
            battle_xa_stop: false,
            battle_xa_frame_load: false,
            battle_xa_load_frames: 0,
            battle_xa_retail_left: 0,
            battle_xa_poll_load: false,
            battle_xa_cue_frame: None,
            battle_xa_poll_wait: None,
            battle_xa_load_short: 0,
            battle_sfx_bank: None,
            field_xa_cues: Vec::new(),
            field_xa_prestage: Vec::new(),
            field_xa_busy_frames: 0,
            field_xa_seek_stage: 0,
            field_xa_seek_parked: false,
            field_xa_cue_seeks: false,
            replay_xa_spent: false,
            field_xa_seek_settle: 0,
            field_xa_seek_left: 0,
            xa_cue_durations: None,
            arts_voice_tables: None,
            arts_voice_last_channel: 0,
            battle_shout_cues: Vec::new(),
            current_bgm: None,
            bgm_parked_over_track: false,
            battle_bgm: None,
            battle_sound_set: 0,
            sound_set_before_reset: 0,
            field_bgm_resume: None,
            bgm_keyed_off_for_intro: false,
            intro_audio_silenced: false,
            battle_bgm_active: false,
            wipe_on_battle_source: false,
            minigame_bgm_resume: None,
            minigame_bgm_active: false,
            sound_release: legaia_engine_system::sound_state::SoundReleaseTimer::default(),
            pending_sound_release: false,
            bgm_slot_stops: 0,
            bgm_slot_closes: 0,
            bgm_slot_installs: 0,
            bgm_init_load_owed: false,
            bgm_word_latched: false,
            bgm_replays: 0,
            bgm_fade_vsyncs: 0,
            bgm_fade_period: (1, 0),
            start_pending_commit: false,
            bgm_script_paused: false,
            keep_audio_across_field_init: false,
            bgm_entry_latch: false,
            bgm_field_init_open: false,
            field_init_side_band_park: false,
            credits_latch: false,
            bgm_swap: legaia_engine_system::sound_state::BgmSwapPoller::default(),
            bgm_install_cycles: 0,
            bgm_install_price_owed: None,
            bgm_reattach_price_due: false,
            side_band_install_cycles: 0,
            side_band_install_price_owed: None,
            bgm_slot_close_due: false,
            bgm_muted_attach: None,
            poller_read: None,
            bgm_install_due: false,
            bgm_swap_held_call: false,
            sound_arm: None,
            levels: legaia_save::card::RetailAudioLevels::COLD_RESET,
            field_levels: Vec::new(),
            live_level: LiveAudioLevel::default(),
            sfx_cue_delays: legaia_engine_system::scus_leaf_kernels::SfxCueDelays::new(
                legaia_engine_system::scus_leaf_kernels::SFX_CUE_SLOTS,
            ),
            sfx_ring_ops: Vec::new(),
            sfx_ring_tap: None,
            sfx_voice_tap: None,
            sfx_parked_slot: 0,
            sfx_cue_cursor: 0,
            // Retail's field init writes `(8, -1)` (`0x801D6880`) and
            // `FUN_800243F0` latches it settled on the next frame. The
            // engine's bank loads are synchronous - there is no in-flight
            // window - so the pair is born settled instead, the same way the
            // BGM barrier is satisfied on arrival.
            sound_stream: legaia_engine_system::scus_leaf_kernels::SoundStreamRequest::IDLE_PAIR,
            side_band_load: legaia_engine_system::sound_state::SideBandLoad::default(),
            battle_prestage: crate::world::BattlePrestage::parked(),
            sfx_forced_bank: None,
            dual_mode_gate: 0,
            sound_detach: legaia_engine_system::sound_state::SoundDetachLatch::default(),
            residency: legaia_engine_mode::sfx_residency::SfxBankResidency::default(),
            sfx_voice_stops: Vec::new(),
            sfx_voice_mutes: Vec::new(),
            sfx_voice_keys: Vec::new(),
            sfx_emitter_ops: Vec::new(),
        }
    }
}

impl Default for AudioState {
    fn default() -> Self {
        Self::new()
    }
}

// The SFX-ring producer ops, from `legaia_engine_system::sound_state`.
use legaia_engine_system::sound_state::SfxRingOp;

/// Where a side-band bank request lands: the VAB slot `FUN_800243F0` installs
/// it into and the PROT entry (extraction index) it streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SideBandBank {
    /// The request id (`_DAT_8007BABC`) this resolves.
    pub request: i32,
    /// VAB slot: `3` (the side-band slot) or `6` (the field bank's slot, which
    /// a `>= 3000` request refills).
    pub slot: u8,
    /// Extraction-frame PROT index (raw TOC index `- 2`).
    pub prot_entry: u32,
}

impl SideBandBank {
    /// The Muscle Dome arena's slot-`3` side bank, which its init streams
    /// directly rather than through a request
    /// (`legaia_minigame_formats::minigame_sfx::ARENA_SIDE_BANK_PROT_INDEX`).
    pub const ARENA: Self = Self {
        request: ARENA_SIDE_BAND_REQUEST,
        slot: 3,
        prot_entry: legaia_minigame_formats::minigame_sfx::ARENA_SIDE_BANK_PROT_INDEX,
    };
}

/// Raw in-RAM TOC index of the `vab_01` block, `*(0x8007BBE4)` - `1072`, the
/// CDNAME `#define vab_01 1072`. Read as a runtime word from every catalogued
/// mednafen state checked (field and battle alike).
pub const VAB_01_RAW_BASE: u32 = 1072;

/// The request id [`World::tail_side_band_bank`] tags the Muscle Dome arena's
/// side bank with. The arena streams it without a request, so this is a tag
/// no script can issue (`vab_01` rows are requested as `2000 + n`), only for
/// a host's "is this the bank I already staged" test.
pub const ARENA_SIDE_BAND_REQUEST: i32 = -0x977;

/// The side-band request the field overlay seeds at init (`(8, -1)` at
/// `0x801D6880`), which the driver settles on the next frame.
pub const FIELD_INIT_SIDE_BAND_REQUEST: i32 = 8;

/// The BGM slot's park sentinel: an op-`0x35` start of `0x1000` stores the
/// id into `_DAT_8007BAC8` like any other, and the resolver (`0x8002454C`)
/// loads nothing for it, so the slot keeps the track the previous scene left
/// playing - the arrival inherits its music.
pub const BGM_PARK_SENTINEL: u16 = legaia_engine_system::sound_state::BGM_PARK_WORD;

/// The streaming slots' park sentinel: a `0x1000` request copies itself onto
/// the acknowledge cell (`0x800244CC..0x800244F0`) and loads nothing, so the
/// slot keeps whatever bank it held.
pub const SIDE_BAND_PARK: i32 = 0x1000;

/// Resolve a side-band bank request the way `FUN_800243F0`'s second streaming
/// slot does (`0x800248B4..0x8002494C`, read off the disassembly).
///
/// The arms run in sequence and later ones overwrite earlier ones:
///
/// 1. `s0 = id + *(0x80084540)`, `s1 = 3` - a scene-local index;
/// 2. `1000 <= id < 2000`: `s0 = id + base - 1000`, `s1 = 6`;
/// 3. `2000 <= id < 3000`: `s0 = *(0x8007BBE4) + id - 2000`, `s1 = 3`;
/// 4. `id >= 3000`: `s0 = *(0x8007BBE4) + id - 3000`, `s1 = 6`;
/// 5. `id < 2000`: `s0 = *(0x8007BBE4) + 2`, and `gp+0x72C = id`.
///
/// Arm 5 overwrites both scene-local indices, so arms 1 and 2 survive only as
/// the slot choice: every request below 2000 streams `vab_01 + 2`. The field
/// init request `8` is one of those. The disc's scripts request only the two
/// global arms (every op-`0x36` sub-`1` operand is `>= 2000`).
///
/// Returns `None` for the park sentinel and for a negative (idle) id.
pub fn side_band_bank_for_request(id: i32) -> Option<SideBandBank> {
    if id < 0 || id == SIDE_BAND_PARK {
        return None;
    }
    let (raw, slot) = if id < 2000 {
        let slot = if (1000..2000).contains(&id) { 6 } else { 3 };
        (VAB_01_RAW_BASE + 2, slot)
    } else if id < 3000 {
        (VAB_01_RAW_BASE + (id - 2000) as u32, 3)
    } else {
        (VAB_01_RAW_BASE + (id - 3000) as u32, 6)
    };
    Some(SideBandBank {
        request: id,
        slot,
        prot_entry: raw.checked_sub(2)?,
    })
}

impl World {
    /// Drain this frame's SFX ring producer calls ([`SfxRingOp`]), oldest
    /// first. Both hosts replay them onto their `SfxScheduler` before its
    /// per-frame tick, which is the order retail's frame runs them in
    /// (producers inside the game-logic phase, the drainer after).
    pub fn take_sfx_ring_ops(&mut self) -> Vec<SfxRingOp> {
        let mut ops = std::mem::take(&mut self.audio.sfx_ring_ops);
        // The drainer's stream gate (`0x80016BC0..0x80016BD4`): while the
        // side-band pair is apart this frame's drain walks no slot, and the
        // cues due on it are lost to the next frame's ager.
        if !self.audio.sound_stream.is_settled() {
            ops.push(SfxRingOp::HoldDrain);
        }
        if let Some(tap) = self.audio.sfx_ring_tap.as_mut() {
            tap.extend(ops.iter().copied());
        }
        ops
    }

    /// How many ring ops this frame has queued so far: the mark
    /// [`Self::settle_load_cues`] takes.
    pub fn queued_sfx_ring_ops(&self) -> usize {
        self.audio.sfx_ring_ops.len()
    }

    /// Put the ring ops queued since `from`, all written inside a scene load,
    /// through what the load leaves of them: a cue with no countdown is lost,
    /// one with a countdown stands.
    ///
    /// The drainer `FUN_80016B6C` runs at the end of a mode `3` frame and the
    /// field init's mode `2` runs none, so the ring is next touched by the
    /// first field frame's begin pass `FUN_8001698C`, whose ager clears every
    /// slot whose countdown reads zero (`0x80016B14..0x80016B28`) before any
    /// drain. PCSX-Redux write watch on the ring over `jouind` `P2[4]`'s door:
    /// the install writes `0x20C` on vsync 2753, the ager clears it on 2961,
    /// and no voice keys; `map03` to `concnow` the same with `0x205`.
    ///
    /// REF: FUN_8001698C, FUN_80016B6C, FUN_801D6704
    pub fn settle_load_cues(&mut self, from: usize) {
        let ops = &mut self.audio.sfx_ring_ops;
        let queued = ops.split_off(from.min(ops.len()));
        for (at, op) in queued.iter().enumerate() {
            let stands = match op {
                SfxRingOp::Push(_)
                | SfxRingOp::PushUnlessSustained { .. }
                | SfxRingOp::ReplaceLast(_) => {
                    matches!(queued.get(at + 1), Some(SfxRingOp::SetLastDelay(d)) if *d > 0)
                }
                SfxRingOp::SetLastDelay(d) | SfxRingOp::ArmSlot(_, _, d) => *d > 0,
                SfxRingOp::WriteSlot(..) => false,
                SfxRingOp::ReleaseSustained | SfxRingOp::HoldDrain => true,
            };
            if stands {
                ops.push(*op);
            }
        }
    }

    /// Stand the cue ring's four slots (`0x8007B6D8` ids, `0x8007C338`
    /// countdowns) on a capture's, over whatever the frame has queued. A
    /// harness seat.
    pub fn seat_sfx_ring(&mut self, ring: [(i16, i16); 4]) {
        self.audio.sfx_ring_ops.extend(
            (0u8..)
                .zip(ring)
                .map(|(slot, (id, wait))| SfxRingOp::ArmSlot(slot, id, wait)),
        );
    }

    /// Keep a copy of every op [`Self::take_sfx_ring_ops`] hands out, for a
    /// harness to read with [`Self::take_sfx_ring_tap`].
    pub fn open_sfx_ring_tap(&mut self) {
        self.audio.sfx_ring_tap.get_or_insert_with(Vec::new);
        self.audio.sfx_voice_tap.get_or_insert_with(Vec::new);
    }

    /// The direct voice stops and keys handed out since the last call, in
    /// the order the hosts apply them (a frame's stops, then its keys);
    /// `Err(voice)` is a stop. Empty with the tap closed.
    pub fn take_sfx_voice_tap(
        &mut self,
    ) -> Vec<Result<legaia_engine_minigames::other_game_overlay::VoiceAttrCue, u8>> {
        self.audio
            .sfx_voice_tap
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// The ops handed out since the last call, oldest first (empty with the
    /// tap closed).
    pub fn take_sfx_ring_tap(&mut self) -> Vec<SfxRingOp> {
        self.audio
            .sfx_ring_tap
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Queue `FUN_80035B50(id)` - the push producer - for the host ring, and
    /// advance the engine-core mirror of the cursor pair the way field-VM op
    /// `0x36` sub `0` does: write the cursor's slot, park it, advance.
    pub fn push_sfx_cue(&mut self, id: i16) {
        let slot = self.audio.sfx_cue_cursor;
        self.audio.sfx_cue_cursor = self.audio.sfx_cue_delays.park(slot);
        self.audio.sfx_parked_slot = slot;
        self.audio.sfx_ring_ops.push(SfxRingOp::Push(id));
    }

    /// Queue the sustained-cue teardown `FUN_80017910` for the host: the
    /// held sustained run (voices `7 ..`) is keyed off ahead of the frame's
    /// drain ([`SfxRingOp::ReleaseSustained`]). Retail's mode init
    /// `FUN_8001DCF8` runs it on every mode entry (`0x8001DDA8`), which is
    /// the seat a scene load takes.
    ///
    /// Back-to-back requests collapse into one: the teardown clears the held
    /// count, so a second one keys nothing off, and a host that reloads the
    /// scene it just loaded queues the same frame another host queues once.
    pub fn release_sustained_sfx(&mut self) {
        if self.audio.sfx_ring_ops.last() == Some(&SfxRingOp::ReleaseSustained) {
            return;
        }
        self.audio.sfx_ring_ops.push(SfxRingOp::ReleaseSustained);
    }

    /// Queue `FUN_80035BD0(id)` - the overwrite producer - for the host ring.
    /// The engine-core mirror of the cursor pair is unchanged by it (it
    /// neither advances the cursor nor moves the parked slot); only the parked
    /// slot's delay is zeroed, as retail's `sw zero` does.
    pub fn replace_last_sfx_cue(&mut self, id: i16) {
        let parked = self.audio.sfx_parked_slot;
        self.audio.sfx_cue_delays.set_delay(parked, 0);
        self.audio.sfx_ring_ops.push(SfxRingOp::ReplaceLast(id));
    }

    /// The runtime-bank descriptor row for ring id `id` (`>= 0x200`), out of
    /// the current field scene's prescript bundle.
    ///
    /// `FUN_80016B6C` `0x80016C30..0x80016C70`: load the current-bundle
    /// pointer `gp+0x5B8` (`_DAT_8007B8D0`), take the bundle header's `+2`
    /// halfword (`offsets[0]`, rounded toward zero to even), and index
    /// `(id - 0x200) * 8` past it. In the field that bundle is the scene's
    /// prescript (`docs/formats/sfx-table.md`), which the engine holds as
    /// [`crate::world::FieldPropState::stager_bytes`]. Returns `None` below
    /// `0x200`, with no bundle, or past its end - retail reads whatever lies
    /// there, the port declines to.
    // REF: FUN_80016B6C
    pub fn runtime_sfx_descriptor(&self, id: i16) -> Option<[u8; 8]> {
        runtime_sfx_descriptor_in(self.runtime_sfx_bundle(), id)
    }

    /// The bundle the drainer resolves ring ids `>= 0x200` against - retail's
    /// current-bundle slot `gp+0x5B8`. In battle that is `bse.dat`
    /// ([`AudioState::battle_sfx_bank`], which battle init loads over the
    /// slot), everywhere else the field scene's prescript record 0
    /// ([`crate::world::FieldPropState::stager_bytes`]). Both hosts mirror
    /// this into their runtime-row resolver every tick.
    /// The slot machine overlay's init points the slot at the machine's own
    /// `efect.dat` (extraction PROT 1199), which the scene host stages on the
    /// warp ([`legaia_engine_minigame_scenes::minigame_state::MinigameState::slot_sfx_bundle`]); the Muscle
    /// Dome's arena init points it at the arena's own bundle
    /// ([`legaia_engine_minigame_scenes::minigame_state::MinigameState::muscle_sfx_bundle`]); the dance
    /// overlay's init at its own `efect.dat`
    /// ([`legaia_engine_minigame_scenes::minigame_state::MinigameState::dance_sfx_bundle`]).
    // REF: FUN_8001FA88, FUN_8001F7C0
    pub fn runtime_sfx_bundle(&self) -> &[u8] {
        match (&self.mode, self.audio.battle_sfx_bank.as_deref()) {
            (SceneMode::Battle, Some(bank)) => bank,
            (SceneMode::SlotMachine, _) if !self.minigames.slot_sfx_bundle.is_empty() => {
                &self.minigames.slot_sfx_bundle
            }
            (SceneMode::MuscleDome, _) if !self.minigames.muscle_sfx_bundle.is_empty() => {
                &self.minigames.muscle_sfx_bundle
            }
            (SceneMode::Dance, _) if !self.minigames.dance_sfx_bundle.is_empty() => {
                &self.minigames.dance_sfx_bundle
            }
            (SceneMode::Fishing, _) if !self.minigames.fishing_sfx_bundle.is_empty() => {
                &self.minigames.fishing_sfx_bundle
            }
            _ => &self.props.stager_bytes,
        }
    }

    /// Install a fresh copy of the battle's runtime SFX bank (`bse.dat`) -
    /// retail's per-battle reload in `FUN_800513F0` -> `FUN_8001FA88`, which
    /// also discards the previous battle's `+4` category writes.
    pub fn install_battle_sfx_bank(&mut self, bse_dat: &[u8]) {
        self.audio.battle_sfx_bank = Some(bse_dat.to_vec());
    }

    /// Write a runtime row's `+4` category - the router's `gp+0x678` store
    /// (`FUN_8004FE5C` `0x8004FFEC` / `0x80050084`). `ring_id` is the
    /// enqueued id (`>= 0x200`); a row past the bank, or no bank, is skipped.
    // REF: FUN_8004FE5C
    pub(in crate::world) fn write_battle_sfx_category(&mut self, ring_id: u16, category: u8) {
        let Some(bank) = self.audio.battle_sfx_bank.as_mut() else {
            return;
        };
        let Some(row) = ring_id.checked_sub(0x200) else {
            return;
        };
        let Some(hdr) = bank.get(2..4).map(|b| i16::from_le_bytes([b[0], b[1]])) else {
            return;
        };
        let Ok(rec0) = usize::try_from((hdr / 2) * 2) else {
            return;
        };
        let at = rec0 + usize::from(row) * 8 + 4;
        if let Some(b) = bank.get_mut(at) {
            *b = category;
        }
    }

    /// Store a side-band bank request as op `0x36` sub `1` does, and start
    /// the swap poller's walk to its acknowledge. Returns `false` (nothing
    /// stored) while an earlier request is still in flight - retail halts the
    /// script at its PC there.
    ///
    /// The acknowledge is not the store's: `FUN_800243F0` latches it at the
    /// end of its second slot's stage walk, a CD read later
    /// ([`legaia_engine_system::sound_state::SideBandLoad`]), and until then
    /// the pair reads apart - subs `0` / `2` hold, and the cue drainer skips
    /// the ring. Three requests are acknowledged with no walk: one made under
    /// the slot-6 latch and the park word (`0x800244C0..0x800244F0`, the copy
    /// ahead of the stage table), and one made inside the field init, whose
    /// loop calls the poller with no vsync wait until both pairs are level
    /// (`0x801D72D4..0x801D7320` in PROT 0897).
    ///
    /// PORT: FUN_800243F0 (0x800244C0..0x800244F0, the second slot's request)
    // REF: FUN_801D6704
    pub fn request_side_band(&mut self, id: i32) -> bool {
        if self.audio.bgm_field_init_open {
            self.audio.field_init_side_band_park = id == SIDE_BAND_PARK;
        }
        if !self.audio.sound_stream.request(id) {
            return false;
        }
        if !self.audio.sound_stream.is_settled() && self.audio.bgm_field_init_open {
            self.land_side_band();
        }
        self.poll_side_band();
        true
    }

    /// The poller's test of the second slot ahead of its stage table: a
    /// pair that is apart under the slot-6 latch, or on the park word, is
    /// levelled with no load (`0x800244C0..0x800244F0`); any other opens the
    /// stage walk, whoever stored the request.
    fn poll_side_band(&mut self) {
        let pair = self.audio.sound_stream;
        if pair.is_settled() {
            self.audio.side_band_load.cancel();
        } else if self.audio.sfx_forced_bank.is_some() || pair.requested == SIDE_BAND_PARK {
            self.land_side_band();
        } else if !self.audio.side_band_load.in_flight() {
            let bank = side_band_bank_for_request(pair.requested);
            let slot6 = bank.is_some_and(|bank| bank.slot == 6);
            self.audio.side_band_load.start(slot6);
            // A slot-6 bank's two part installs are not measured.
            self.audio.side_band_install_cycles = 0;
            self.audio.side_band_install_price_owed = bank.filter(|_| !slot6);
        }
    }

    /// The poller's stage-10 pass: the acknowledge takes the request, and a
    /// load into slot 6 raises the forced-channel latch `_DAT_8007BA88`
    /// (`0x80024AE0..0x80024B04`). A request acknowledged under the latch
    /// loads nothing.
    ///
    /// PORT: FUN_800243F0 (0x80024AE0..0x80024B04)
    pub(crate) fn land_side_band(&mut self) {
        self.audio.side_band_load.cancel();
        let id = self.audio.sound_stream.requested;
        self.audio.sound_stream.settle();
        if self.audio.sfx_forced_bank.is_none()
            && let Some(bank) = side_band_bank_for_request(id)
            && bank.slot == 6
        {
            self.audio.sfx_forced_bank = Some(bank);
        }
    }

    /// One tick of the second slot's walk, `vsyncs` long: it stands while
    /// the BGM slot is in flight and lands the acknowledge when its read and
    /// stages have run.
    pub(crate) fn tick_side_band_load(&mut self, vsyncs: u16) {
        self.poll_side_band();
        // The poller is called once a game frame.
        let game_frame = self.clock.game_tick_fired || !self.clock.game_tick_live;
        let bgm = self.audio.bgm_swap.in_flight();
        // Stages `0` and `1` wait on `FUN_8003DE7C(1)`: the battle
        // pre-stage's read in flight holds them (`uru` `P2[32]`'s request
        // at vsync `364` meets `PLAYER`'s `16`-sector head read, the stream
        // queue word `gp+0x988` up for `18` vsyncs, and stands at stage `0`
        // until it lands).
        let busy = self.battle_prestage_reading();
        if game_frame && !bgm && self.audio.side_band_load.kicks_next() {
            self.audio.poller_read = Some((self.side_band_read_sectors(), 0));
        }
        if game_frame
            && !bgm
            && let Some(part) = self.audio.side_band_load.read_due()
        {
            let read = self.side_band_read_vsyncs(part);
            self.audio.side_band_load.set_next_read(read);
        }
        if self
            .audio
            .side_band_load
            .tick(vsyncs, bgm, busy, game_frame)
        {
            // The walk's stage 10 re-arms the battle pre-stage
            // (`0x80024AB0..0x80024ACC`); a pair levelled with no walk does
            // not.
            self.rearm_battle_prestage();
            self.land_side_band();
        }
    }

    /// Sectors stage 2 asks for of the bank the second slot is loading: the
    /// whole `0x34800`-byte window, or a slot-6 bank's first `0x25800`.
    ///
    /// REF: FUN_800243F0 (0x800249E4, 0x80024A0C)
    pub(crate) fn side_band_read_sectors(&self) -> u16 {
        let slot6 = side_band_bank_for_request(self.audio.sound_stream.requested)
            .is_some_and(|bank| bank.slot == 6);
        if slot6 { 0x4B } else { 0x69 }
    }

    /// Vsyncs the side-band bank's read `part` runs on the field's drive
    /// ([`Self::field_read_vsyncs`]). `garmel`'s Zeto scene asks for bank `2018`
    /// with the head in the party's battle files, `24 700` sectors off:
    /// Mednafen reads it from the kick to the pass that finds it done in `70`
    /// vsyncs at step `2`, where PCSX-Redux takes `56`.
    ///
    /// REF: FUN_800243F0 (0x800249E4, 0x80024A0C, 0x80024A50..0x80024A68)
    fn side_band_read_vsyncs(&mut self, part: usize) -> u16 {
        use legaia_engine_system::sound_state::{
            SIDE_BAND_READ_VSYNCS, SIDE_BAND_SLOT6_READS_VSYNCS,
        };
        /// A slot-3 bank's window and a slot-6 bank's two reads, `0x34800`,
        /// `0x25800` and `0xF000` bytes.
        const WHOLE: u16 = 0x69;
        const PARTS: [u16; 2] = [0x4B, 0x1E];
        let bank = side_band_bank_for_request(self.audio.sound_stream.requested);
        let to = bank
            .and_then(|b| self.sound_entry_lba(b.prot_entry))
            .unwrap_or(super::battle_prestage::SIDE_BAND_BLOCK_LBA);
        if bank.is_some_and(|b| b.slot == 6) {
            let part = part.min(1);
            let behind = if part == 1 { u32::from(PARTS[0]) } else { 0 };
            self.field_read_vsyncs(to + behind, PARTS[part], SIDE_BAND_SLOT6_READS_VSYNCS[part])
        } else {
            self.field_read_vsyncs(to, WHOLE, SIDE_BAND_READ_VSYNCS)
        }
    }

    /// The side-band slot's request and acknowledge words (`_DAT_8007BABC`,
    /// `_DAT_8007BAA0`): apart for the whole of a load. The walk film's
    /// column against retail's pair.
    pub fn side_band_pair(&self) -> (i32, i32) {
        let pair = self.audio.sound_stream;
        (pair.requested, pair.acked)
    }

    /// Whether the entry script parked the side-band slot inside the field
    /// init's window ([`AudioState::field_init_side_band_park`]): the init's
    /// poll then reads no side-band bank.
    ///
    /// PORT: FUN_801D6704 (0x801D72D4..0x801D7320, the poll's side-band pair)
    // REF: FUN_800243F0 (0x800244C0..0x800244F0)
    pub fn field_init_side_band_parked(&self) -> bool {
        self.audio.field_init_side_band_park
    }

    /// Whether the entry script's side-band bank streams into slot `6`, whose
    /// two reads the field init's loop waits out one after the other
    /// ([`legaia_engine_system::mode_entry_init::DOOR_FIELD_INIT_SLOT6_READ_VSYNCS`]).
    pub fn field_init_side_band_slot6(&self) -> bool {
        side_band_bank_for_request(self.audio.sound_stream.requested)
            .is_some_and(|bank| bank.slot == 6)
    }

    /// The side-band bank the driver holds for the current request pair.
    ///
    /// The acknowledged id is what the slot holds. An idle pair in a field-family mode reads as the field
    /// overlay's init request ([`FIELD_INIT_SIDE_BAND_REQUEST`]), which retail
    /// settles one frame after field init - the engine's scene entry does not
    /// replay that seed, so it is supplied here. A park leaves `None` (the
    /// host keeps whatever bank it staged).
    pub fn side_band_bank(&self) -> Option<SideBandBank> {
        // A slot-6 load holds the slot until the teardown: later requests
        // are acknowledged and load nothing (`0x800244C0..0x800244F0`).
        if let Some(bank) = self.audio.sfx_forced_bank {
            return Some(bank);
        }
        let pair = self.audio.sound_stream;
        let id = if pair.acked == legaia_engine_system::scus_leaf_kernels::SoundStreamRequest::IDLE
            && pair.requested == legaia_engine_system::scus_leaf_kernels::SoundStreamRequest::IDLE
        {
            if matches!(self.mode, SceneMode::Field | SceneMode::WorldMap) {
                FIELD_INIT_SIDE_BAND_REQUEST
            } else {
                return None;
            }
        } else {
            pair.acked
        };
        side_band_bank_for_request(id)
    }

    /// The VAB slot every drained cue is forced onto (`Some(6)` while
    /// [`AudioState::sfx_forced_bank`]'s latch `_DAT_8007BA88` is up), in the
    /// field family. Retail's latch outlives a fight, where slot 6 is closed
    /// and a forced cue would key nothing; every shipped slot-6 request is
    /// torn down inside the cutscene that raised it, so the port applies the
    /// latch in the field and on the overworld only.
    ///
    /// PORT: FUN_80016B6C (0x80016CB0..0x80016CC8)
    pub fn sfx_forced_slot(&self) -> Option<u8> {
        match self.mode {
            SceneMode::Field | SceneMode::WorldMap => self.audio.sfx_forced_bank.map(|b| b.slot),
            _ => None,
        }
    }

    /// The bank the BGM region's free tail holds this tick, for the hosts'
    /// tail stager: the field family's side-band request
    /// ([`Self::side_band_bank`]), or - in the Muscle Dome - the arena's own
    /// slot-`3` side bank, which its init streams directly rather than through
    /// a request (`legaia_minigame_formats::minigame_sfx::ARENA_SIDE_BANK_PROT_INDEX`).
    /// `None` everywhere else.
    pub fn tail_side_band_bank(&self) -> Option<SideBandBank> {
        match self.mode {
            SceneMode::Field | SceneMode::WorldMap => self.side_band_bank(),
            SceneMode::MuscleDome => Some(SideBandBank::ARENA),
            _ => None,
        }
    }
}

/// The formation's `monster.snd` banks ([`World::battle_monster_sound_banks`]):
/// slot `7` holds the smallest id's bank, and slot `8` the largest's when the
/// formation mixes ids.
// PORT: FUN_800520F0 (`0x80052218..0x80052298` state 0's slot-7 bank, `0x800522B8..0x80052374` state 2's slot-8 bank)
pub fn monster_sound_banks(ids: impl Iterator<Item = u16>) -> Vec<(u8, u16)> {
    let ids: Vec<u16> = ids.collect();
    let (Some(&min), Some(&max)) = (ids.iter().min(), ids.iter().max()) else {
        return Vec::new();
    };
    let mut out = vec![(7u8, min - 1)];
    if min != max {
        out.push((8, max - 1));
    }
    out
}

/// The mixer record a monster's runtime cues key in, the byte the battle loader
/// leaves at render node `+0x80`: `7` on every seated monster
/// (`0x8005225C`, `FUN_800520F0`), then `8` on the seats holding the largest id
/// when the formation mixes ids (`0x8005234C`). Written once at load, so `ids` is
/// the formation as it was seated, the dead included.
// PORT: FUN_800520F0 (`0x80052238..0x80052284`, `0x80052328..0x8005235C`, the node `+0x80` stores)
pub fn monster_sound_category(ids: &[u16], id: u16) -> u8 {
    let max = ids.iter().copied().max().unwrap_or(id);
    let mixed = ids.iter().any(|&x| x != ids[0]);
    if mixed && id == max { 8 } else { 7 }
}

/// [`World::runtime_sfx_descriptor`] over an explicit bundle.
pub fn runtime_sfx_descriptor_in(bundle: &[u8], id: i16) -> Option<[u8; 8]> {
    if id < 0x200 {
        return None;
    }
    let hdr = i16::from_le_bytes([*bundle.get(2)?, *bundle.get(3)?]);
    // `sra 16; srl 31; addu; sra 1; sll 1` - round toward zero to even.
    let rec0 = usize::try_from((hdr / 2) * 2).ok()?;
    let at = rec0.checked_add(usize::from((id - 0x200) as u16) * 8)?;
    bundle.get(at..at + 8)?.try_into().ok()
}

#[cfg(test)]
mod sfx_ring_op_tests {
    use super::monster_sound_category;

    /// `FUN_800520F0`: `7` on every seat, `8` on the largest id of a mixed formation.
    #[test]
    fn a_mixed_formation_keys_its_largest_id_on_the_second_record() {
        assert_eq!(monster_sound_category(&[0x4B], 0x4B), 7);
        assert_eq!(monster_sound_category(&[4, 4, 4], 4), 7);
        let mixed = [0x19, 0x16];
        assert_eq!(monster_sound_category(&mixed, 0x19), 8);
        assert_eq!(monster_sound_category(&mixed, 0x16), 7);
    }

    use super::*;
    use legaia_engine_mode::mode::SceneMode;

    #[test]
    fn side_band_requests_resolve_through_the_vab_01_block() {
        // town01's own request: raw 1074 = extraction 1072, slot 3.
        let b = side_band_bank_for_request(2002).unwrap();
        assert_eq!((b.slot, b.prot_entry), (3, 1072));
        // >= 3000 refills slot 6 from the same block.
        let b = side_band_bank_for_request(3001).unwrap();
        assert_eq!((b.slot, b.prot_entry), (6, 1071));
        // Below 2000 every id streams vab_01 + 2; only the slot varies.
        assert_eq!(side_band_bank_for_request(8).unwrap().prot_entry, 1072);
        assert_eq!(side_band_bank_for_request(8).unwrap().slot, 3);
        assert_eq!(side_band_bank_for_request(1500).unwrap().slot, 6);
        assert_eq!(side_band_bank_for_request(1500).unwrap().prot_entry, 1072);
        // Park and idle load nothing.
        assert!(side_band_bank_for_request(SIDE_BAND_PARK).is_none());
        assert!(side_band_bank_for_request(-1).is_none());
    }

    #[test]
    fn runtime_rows_index_past_record_zero() {
        // [u16 count = 2][u16 offsets = 6, 0x16] then two rows.
        let mut b = vec![2u8, 0, 6, 0, 0x16, 0];
        b.extend_from_slice(&[1, 2, 60, 1, 3, 0, 0, 0]);
        b.extend_from_slice(&[4, 5, 61, 2, 3, 0, 0, 0]);
        assert_eq!(
            runtime_sfx_descriptor_in(&b, 0x201),
            Some([4, 5, 61, 2, 3, 0, 0, 0])
        );
        assert_eq!(runtime_sfx_descriptor_in(&b, 0x200).unwrap()[0], 1);
        assert!(runtime_sfx_descriptor_in(&b, 0x1FF).is_none());
        assert!(runtime_sfx_descriptor_in(&b, 0x202).is_none());
        // An odd header word rounds toward zero, as `sra 1; sll 1` does.
        let mut odd = b.clone();
        odd[2] = 7;
        assert_eq!(runtime_sfx_descriptor_in(&odd, 0x200).unwrap()[0], 1);
    }

    #[test]
    fn the_idle_pair_reads_as_the_field_init_request_only_in_the_field() {
        let mut w = World::new();
        w.mode = SceneMode::Field;
        assert_eq!(w.side_band_bank().unwrap().request, 8);
        w.audio.sound_stream.request(2016);
        w.audio.sound_stream.settle();
        assert_eq!(w.side_band_bank().unwrap().prot_entry, 1070 + 16);
        w.audio.sound_stream =
            legaia_engine_system::scus_leaf_kernels::SoundStreamRequest::IDLE_PAIR;
        w.mode = SceneMode::Battle;
        assert!(w.side_band_bank().is_none());
    }

    /// A slot-6 side-band load raises `_DAT_8007BA88`: every cue keys slot 6
    /// in the field, a later request loads nothing, and only op `0x36` sub
    /// `3` lowers it. `vozz`'s Genesis Tree record requests `3103` and pushes
    /// cue `0x211`, a category-3 row retail keys from slot 6.
    #[test]
    fn a_slot_six_side_band_load_forces_the_cue_channel_until_the_teardown() {
        let mut w = World::new();
        w.mode = SceneMode::Field;
        // 36 01 80 E0 07 (request 2016, slot 3): no latch.
        w.load_field_script_at(vec![0x36, 0x01, 0x80, 0xE0, 0x07, 0x21], 0);
        w.step_field();
        // Long enough for a slot-6 bank's two reads.
        let land = |w: &mut World| (0..100).for_each(|_| w.tick_side_band_load(1));
        land(&mut w);
        assert_eq!(w.sfx_forced_slot(), None);
        // 36 01 80 1F 0C (request 3103, slot 6): the latch rises as the
        // load lands.
        w.load_field_script_at(vec![0x36, 0x01, 0x80, 0x1F, 0x0C, 0x21], 0);
        w.step_field();
        assert_eq!(w.sfx_forced_slot(), None);
        land(&mut w);
        assert_eq!(w.sfx_forced_slot(), Some(6));
        assert_eq!(w.side_band_bank().map(|b| b.request), Some(3103));
        // A request under the latch is acknowledged and loads nothing.
        w.load_field_script_at(vec![0x36, 0x01, 0x80, 0xE0, 0x07, 0x21], 0);
        w.step_field();
        assert_eq!(w.side_band_bank().map(|b| b.request), Some(3103));
        // Out of the field the forcing does not apply.
        w.mode = SceneMode::Battle;
        assert_eq!(w.sfx_forced_slot(), None);
        w.mode = SceneMode::Field;
        // 36 03 80 00 00: the teardown lowers it.
        w.load_field_script_at(vec![0x36, 0x03, 0x80, 0x00, 0x00, 0x21], 0);
        w.step_field();
        assert_eq!(w.sfx_forced_slot(), None);
    }
}

//! The [`legaia_engine_scene_host::scene_host::BgmDirector`] both hosts run: one director
//! generic over the audio output ([`legaia_engine_audio::AudioSink`]) - the
//! native cpal [`legaia_engine_audio::AudioOut`] or the browser's
//! `WebAudioOut`.
//!
//! The director owns the audio output handle plus the active scene's
//! [`legaia_engine_audio::VabBank`] (uploaded into the SPU at scene-load
//! time). On each `start` / `queue` call it parses the SEQ bytes the field
//! VM resolved through the BGM table, builds a [`legaia_engine_audio::Sequencer`],
//! and attaches it to the audio output. `pause` / `resume` toggle the
//! sequencer-feed flag without rebuilding state; `stop` detaches the
//! sequencer entirely.
//!
//! The retail engine routes BGM through SsAPI seq-context callbacks (see
//! `docs/subsystems/audio/sequencer.md` "PsyQ libsnd SsAPI" + the `_DAT_801CE564`
//! seq-context resolver). We don't need that level of indirection in the
//! port - the field VM's BGM events arrive pre-resolved with the right SEQ
//! bytes and the active VAB is staged once per scene. This adapter is the
//! join point.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use legaia_engine_audio::bgm_tail::{BgmTail, TailBorrow};
use legaia_engine_audio::{
    ArtsShoutBank, AudioSink, PendingCue, Sequencer, SfxBank, SfxFireBatch, SfxScheduler, VabBank,
    XaClipBank,
};
use legaia_engine_core::world::SideBandBank;
use legaia_engine_mode::sfx_residency::SharedRegionBank;
use legaia_engine_scene_host::scene_host::BgmDirector;
use legaia_engine_system::sound_state::SfxRingOp;
use psx_seq::Seq;

mod bgm_playback;
pub(crate) mod command_log;
mod pack_audio;
mod scene_switch;
mod sfx_banks;
mod sfx_fire;
mod undrawn;
mod xa_clips;

pub use command_log::{AudioCommand, AudioCommandLog};
#[cfg(test)]
pub use scene_switch::{SCENE_SWITCH_FADE_SAMPLES, SCENE_SWITCH_HOLD_MAX_FRAMES};
pub use xa_clips::{XA_CUE_GAIN, XA_GAIN_UNITY, XaChannelSource, XaLaneStats, XaStageRequest};

/// The pause menu's cursor-step cue, re-exported from the one engine-side
/// table both hosts fire from ([`legaia_engine_menus::menu_cues`], provenance
/// there: `FUN_80032A44`'s ring writes). Category `0`, so the director sounds
/// it out of the slot-0 system bank (PROT 0868).
pub const RETAIL_MENU_CURSOR_CUE: u16 = legaia_engine_menus::menu_cues::MENU_CURSOR_CUE as u16;
/// The enabled-row confirm cue ([`legaia_engine_menus::menu_cues::MENU_CONFIRM_CUE`]).
pub const RETAIL_MENU_CONFIRM_CUE: u16 = legaia_engine_menus::menu_cues::MENU_CONFIRM_CUE as u16;
/// The cancel cue ([`legaia_engine_menus::menu_cues::MENU_CANCEL_CUE`]).
pub const RETAIL_MENU_CANCEL_CUE: u16 = legaia_engine_menus::menu_cues::MENU_CANCEL_CUE as u16;

/// BGM director that routes [`BgmDirector`] events into a live
/// audio output ([`AudioSink`]). The director holds a clone of the audio handle (cpal stream
/// is reference-counted internally via `Arc`) plus the active VAB bank.
pub struct AudioDirector<S: AudioSink> {
    audio: Arc<S>,
    bank: Option<VabBank>,
    /// Master volume forwarded to every freshly-attached sequencer. Engines
    /// bump this when the user adjusts the music slider.
    pub master_vol: u8,
    /// Loop-to event index for newly-started sequencers. `None`, retail's: the
    /// field BGM attach `FUN_80026478` plays with a count of `1`
    /// (`FUN_80062880(seq, 1, 1)`, `+0x20`), so a score ends on its own
    /// end-of-track unless a counted in-stream loop keeps it from getting there.
    /// A retail capture of `2050` runs off its end and its flags go to `0`.
    pub loop_to: Option<usize>,
    /// Last started BGM id, if any. Useful for diagnostics + suppressing
    /// redundant `start(same_id)` calls (the field VM occasionally re-emits
    /// op `0x35` without a state change).
    pub last_started: Option<u16>,
    /// Sound-effect descriptor bank (decoded from the executable's
    /// `DAT_8006F198` table, see `sfx-table.md`). Empty until
    /// [`Self::set_sfx_bank`]; play requests against an empty bank no-op.
    /// The bank is static across scenes (it lives in the executable), so it
    /// is set once at boot; the per-scene VAB it plays through is the same
    /// [`Self::bank`] the BGM sequencer uses.
    sfx_bank: SfxBank,
    /// Cue id -> **VAB slot**, the routing half of the same descriptor table
    /// ([`legaia_game_tables::sfx_table::SfxTable::cue_slots`]): a cue's `+4`
    /// category selects the mixer record whose `+8` is the slot its voices key.
    /// Empty until [`Self::set_sfx_cue_slots`]; an absent id routes to
    /// [`FALLBACK_VAB_SLOT`](legaia_game_tables::sfx_table::FALLBACK_VAB_SLOT),
    /// while a routed id whose slot is closed is silent.
    sfx_cue_slots: BTreeMap<u8, u8>,
    /// Resident SFX program banks keyed by that slot. Slot `0` is the system
    /// bank (extraction PROT 0868) the 16 shared UI cues key, uploaded once at
    /// boot at the bottom of the reserved SFX region. Slots `2` and `6` share
    /// the rest of that region, as they share one SPU base in retail, and hold
    /// whichever bank the current mode's initialiser loads there - PROT 0876
    /// (slot 6) in the field and on the world map, PROT 0869 (slot 2) in
    /// battle, a minigame's own bank in its mode
    /// ([`Self::sync_shared_region`]). Slot `11` (the reward bank) and slot `3`
    /// (a side-band bank) borrow the BGM region's tail. Empty on a disc-free
    /// boot; [`Self::tick_sfx_frame`] then falls back to the scene BGM bank
    /// ([`Self::bank`]).
    sfx_vabs: BTreeMap<u8, VabBank>,
    /// Frame-timed one-shot cue queue. [`Self::enqueue_sfx`] adds a cue at
    /// its strike-relative delay; [`Self::tick_sfx_frame`] advances one frame
    /// and fires matured cues through the SPU.
    sfx_sched: SfxScheduler,
    /// Arts-voice **shout** bank: the per-character CD-XA clips
    /// (`XA2`/`XA4`/`XA6`, demuxed per channel + decoded at boot) and the
    /// SCUS cue tables. `None` on a disc-free / extracted-dir boot (the raw
    /// CD-XA subheaders needed for channel demux only exist on a real disc
    /// image); shout requests then no-op, leaving arts silent - the same
    /// degradation retail applies to an unvoiced art.
    shout_bank: Option<ArtsShoutBank>,
    /// Generic CD-XA **clip** bank keyed on `(clip_slot, channel)` - the
    /// battle's `XA27` attack stings and `XA30` grunts (`FUN_8003D53C`
    /// requests the melee kernel makes). Same staging caveat as the shout
    /// bank: disc image only.
    xa_clip_bank: Option<XaClipBank>,
    /// Where a clip the bank does not hold is staged **from at cast time**:
    /// the disc image and the `XA<n>.XA` files' `(lba, sectors)`, resolved
    /// once at boot ([`Self::set_xa_lazy_source`]). The cast band names
    /// fifteen files (`docs/subsystems/cast-module.md`); none is decoded
    /// until a cast names its channel, and then only the read span the
    /// starter would have covered. `None` on a disc-free boot.
    xa_lazy: Option<Box<dyn XaChannelSource + Send + Sync>>,
    /// Each `XA<n>.XA`'s `(first sector, sector count)` by clip slot
    /// `n - 1`, for a host that slices sectors itself
    /// ([`Self::set_xa_file_extents`]). Empty when lazy staging reads the
    /// disc directly.
    xa_extents: BTreeMap<u8, (u32, u32)>,
    /// Channel spans waiting on the host ([`Self::xa_stage_requests`]).
    xa_pending: Vec<XaStageRequest>,
    /// The XA lane's request counters ([`Self::xa_stats`]).
    xa_stats: XaLaneStats,
    /// The next clip's file is not the one the drive is parked on
    /// ([`Self::set_xa_seeking`]): its start takes the seek.
    xa_seeking: bool,
    /// SPU samples the next clip's start waits on the sled
    /// ([`Self::set_xa_start_lead`]).
    xa_start_lead: u32,
    /// SPU samples from the next clip's request to its file's first sector, in
    /// place of the drive's parked or seeking start
    /// ([`Self::set_xa_start_cycles`]).
    xa_start_base: Option<u32>,
    /// The battle audio duck, in retail's own units: `_DAT_8007B910` is the
    /// live level (seeded `0xD7` = [`DUCK_LEVEL_REF`] by the cold reset
    /// `FUN_8001FFA4`), moved by the action SM's arms a pass at a time - down
    /// to `ref * 75 / 100` under a summon, back to `ref` in the Done band's
    /// `0x51` arm - and applied to the BGM through `SsSeqSetVol`.
    /// `duck_level` mirrors the cell; `duck_target` the last arm's clamp.
    duck_level: u8,
    duck_target: u8,
    /// The level last applied to the BGM - retail's `DAT_8007B6EC`
    /// (`gp+0x3D4`), which the per-frame driver `FUN_8001698C` sets to the
    /// live cell at the top of each frame, before the action SM steps the
    /// cell ([`Self::tick_duck`]).
    duck_applied: u8,
    /// The reference the duck takes its percentage of and rests on - the
    /// configured level `_DAT_8008457C` a save carries
    /// ([`Self::set_duck_reference`]).
    duck_ref: u8,
    /// The passes' stores into the cell waiting for their frame's apply
    /// ([`Self::level_frame`]).
    level_writes: Vec<legaia_engine_audio::duck::LevelRamp>,
    /// A field script's timed level ramp, and whether it was installed this
    /// frame.
    level_script: Option<(legaia_engine_audio::duck::ScriptRamp, bool)>,
    /// The current field scene's prescript bundle - the retail
    /// current-bundle slot `_DAT_8007B8D0` - whose record 0 is the runtime
    /// half (`>= 0x200`) of the SFX descriptor table. Mirrored from the world
    /// by [`Self::sync_field_sfx`].
    runtime_sfx_bundle: Vec<u8>,
    /// The banks borrowing the BGM region's free tail (the reward bank and a
    /// side-band bank), their residency and the side-band retry memo - the
    /// kernel the browser page drives too
    /// ([`legaia_engine_audio::bgm_tail`]).
    tail: BgmTail<SideBandBank>,
    /// Tail borrowers a new track overran while one of their samples was
    /// still sounding: the span the borrower held and each voice reading
    /// from it, with the voice's key-on count then. A re-stage of the slot
    /// moves those voices onto the new copy ([`Self::park_tail_bank`]); any
    /// left when the frame's SFX routing ends are cut
    /// ([`Self::settle_evicted_voices`]).
    tail_evicted: Vec<(TailBorrow, Vec<(usize, u32)>)>,
    /// The bank the SPU region VAB slots `2` and `6` share holds - retail's
    /// per-mode refill of one region (`FUN_800265E8` gives both slots
    /// `0x33010`), driven by
    /// [`legaia_engine_core::world::World::sync_sfx_residency`]. `None` while
    /// neither slot is open.
    shared_region: Option<SharedRegionBank>,
    /// The BGM-tail generation the last failed shared-region stage met, so a
    /// bank that did not fit is retried only once the free tail has moved
    /// ([`Self::sync_shared_region`]).
    shared_retry_gen: Option<u64>,
    /// SPU address the shared region starts at: one past the slot-0 system
    /// bank's samples, inside the reserved SFX region.
    shared_region_base: u32,
    /// The slot-0 system bank's entry bytes (PROT 0868), kept from the boot
    /// staging ([`Self::stage_resident_slot0`]) so the bank can be re-staged
    /// after a track that overran the SFX region lets it go.
    resident_slot0: Option<Vec<u8>>,
    /// A track bank reaches into the SFX region - the ending theme's, laid
    /// across it as retail lays VAB 10 over the resident banks
    /// ([`legaia_engine_audio::spu_layout`]). While set, every resident SFX
    /// bank is dropped, the shared region does not refill and a cue is
    /// silent; the next track that fits the BGM region clears it and
    /// re-stages the resident banks.
    sfx_evicted: bool,
    /// The slot every drained cue keys while the world's forced-channel
    /// latch `_DAT_8007BA88` is up ([`legaia_engine_core::world::World::sfx_forced_slot`]),
    /// read each [`Self::route_world_sfx`].
    sfx_forced_slot: Option<u8>,
    /// Whether the world was in battle at the last
    /// [`Self::route_world_sfx`]: the edge into or out of a battle is a
    /// retail mode init (`FUN_8001DCF8`), which tears down the held
    /// sustained cue run (`FUN_80017910` at `0x8001DDA8`).
    sfx_in_battle: Option<bool>,
    /// The battle ring calls held to their frame's end
    /// ([`Self::route_world_sfx`], `LEGAIA_DIAG_CAST_RING_AT_FRAME_END`): each
    /// tick's batch with the display tick it is released on. Empty unless
    /// the harness asks for it.
    ring_held: Vec<(u64, Vec<SfxRingOp>)>,
    /// A battle ring batch whose pushing pass the census has yet to price
    /// (`World::close_pass_after_census`): the tick it was pushed on, the
    /// frame step it was pushed under and the batch. The next tick's route
    /// reads the pass's own drain and holds it from the pushing tick.
    ring_unpriced: Option<(u64, u64, Vec<SfxRingOp>)>,
    /// The CD input's reverb send last handed the output
    /// ([`Self::set_cd_reverb`]); `SPUCNT` bit 2, clear at boot.
    cd_reverb: bool,
    /// The command record ([`Self::commands`]).
    commands: AudioCommandLog,
    /// Ring cues that came due and keyed no voice ([`Self::silent_ring`]).
    silent_ring: SilentRingLog,
    /// An expansion pack's decoded clips and the deferred faded start
    /// ([`pack_audio`]).
    pack: pack_audio::PackAudioState,
    /// A direct scene entry's fade and the BGM commands it holds
    /// ([`scene_switch`]).
    switch: scene_switch::SceneSwitchHold,
    /// The ticks go undrawn: nothing keys ([`Self::begin_undrawn`]).
    undrawn: bool,
    /// The voice span each positional emitter's key started, by its `(cue,
    /// first voice)`: what its release keys off when the cue's descriptor
    /// no longer resolves ([`Self::drive_sfx_emitters`]).
    emitter_spans: Vec<((i32, i16), std::ops::Range<i32>)>,
    /// The sounding CD-XA line's fade, `(frames left, of)`
    /// ([`Self::fade_out_xa`]).
    xa_fade: Option<(u8, u8)>,
}

/// `_DAT_8007B910`'s reference value (`0xD7`, `FUN_8001FFA4`): the un-ducked
/// level the `0x51` arm ramps back to.
pub const DUCK_LEVEL_REF: u8 = legaia_engine_audio::duck::DUCK_LEVEL_REF;

/// VAB slot the battle-end reward bank (PROT 0889, cue `0x50`) is installed
/// in - retail streams it at results time (`FUN_8004E568` phase 4,
/// `FUN_8001E54C(0xB, ...)`), and the port stages it transiently the same
/// way ([`AudioDirector::stage_transient_sfx_vab`]).
pub const TRANSIENT_REWARD_SLOT: u8 = legaia_engine_audio::bgm_tail::REWARD_SLOT;

/// What one [`AudioDirector::tick_sfx_frame`] / [`AudioDirector::fire_now`]
/// did. `fired` is what keyed a voice; the other two are counted whether or
/// not a bank was staged, so a host can tell a source that produced nothing
/// from one that produced cues nothing could sound.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SfxFrameReport {
    /// `(cue id, first voice)` per cue that keyed on, ring cues first.
    pub fired: Vec<(u16, u8)>,
    /// Retail-ring cues that came due this frame, keyed or not.
    pub ring_due: Vec<i16>,
    /// Queued cues `classify_cue` routed to the CD-XA voice leg and declined.
    pub voice_declined: u32,
}

/// The ring cues that keyed no voice, newest last ([`AudioDirector::silent_ring`]).
#[derive(Debug, Clone, Default)]
pub struct SilentRingLog {
    count: u64,
    recent: std::collections::VecDeque<i16>,
}

impl SilentRingLog {
    const RECENT: usize = 32;

    fn push(&mut self, id: i16) {
        self.count += 1;
        if self.recent.len() == Self::RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back(id);
    }

    /// How many silent ring cues there have been.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// The most recent silent ring cues, oldest first.
    pub fn recent(&self) -> impl Iterator<Item = &i16> {
        self.recent.iter()
    }
}

/// One ring cue resolved to what it keys, for [`AudioDirector::tick_sfx_frame`].
enum RingFire<'a> {
    /// A static-table id (`< 0x200`) and its category's bank.
    Static(u8, &'a VabBank),
    /// A runtime-bank row (`>= 0x200`) and the bank its `+4` names.
    Runtime([u8; 8], &'a VabBank),
}
impl<S: AudioSink> AudioDirector<S> {
    pub fn new(audio: Arc<S>) -> Self {
        Self {
            audio,
            bank: None,
            master_vol: legaia_engine_audio::sequencer::RETAIL_BGM_SEQ_VOL,
            loop_to: None,
            last_started: None,
            sfx_bank: SfxBank::new(),
            sfx_cue_slots: BTreeMap::new(),
            sfx_vabs: BTreeMap::new(),
            sfx_sched: SfxScheduler::new(),
            shout_bank: None,
            xa_clip_bank: None,
            xa_lazy: None,
            xa_extents: BTreeMap::new(),
            xa_pending: Vec::new(),
            xa_stats: XaLaneStats::default(),
            xa_seeking: false,
            xa_start_lead: 0,
            xa_start_base: None,
            duck_level: DUCK_LEVEL_REF,
            duck_target: DUCK_LEVEL_REF,
            duck_applied: DUCK_LEVEL_REF,
            duck_ref: DUCK_LEVEL_REF,
            level_writes: Vec::new(),
            level_script: None,
            runtime_sfx_bundle: Vec::new(),
            tail: BgmTail::default(),
            tail_evicted: Vec::new(),
            shared_region: None,
            shared_retry_gen: None,
            shared_region_base: legaia_engine_audio::spu_layout::SFX_REGION_BASE,
            resident_slot0: None,
            sfx_evicted: false,
            sfx_forced_slot: None,
            sfx_in_battle: None,
            ring_held: Vec::new(),
            ring_unpriced: None,
            cd_reverb: false,
            commands: AudioCommandLog::default(),
            silent_ring: SilentRingLog::default(),
            pack: Default::default(),
            switch: Default::default(),
            undrawn: false,
            emitter_spans: Vec::new(),
            xa_fade: None,
        }
    }

    /// Every command a host's routing handed this director, as issued
    /// ([`AudioCommandLog`]).
    pub fn commands(&self) -> &AudioCommandLog {
        &self.commands
    }

    /// The ring cues that came due and keyed no voice: no bank staged for the
    /// cue's category, no descriptor, no resident program, or no free voice.
    /// Retail's drainer drops such a cue silently too; a cast recorder lists
    /// them so a cue retail sounds and the port does not is visible.
    pub fn silent_ring(&self) -> &SilentRingLog {
        &self.silent_ring
    }

    /// The audio output the director keys into.
    pub fn audio(&self) -> &Arc<S> {
        &self.audio
    }

    /// Route the CD input (every XA stream) into the SPU's reverb send, or
    /// stop - `SPUCNT` bit 2, which retail raises only in the Baka Fighter
    /// duel and the Muscle Dome hub
    /// ([`legaia_engine_core::world::World::cd_input_reverb`]). Acts and
    /// logs on the edge only.
    pub fn set_cd_reverb(&mut self, on: bool) {
        if self.cd_reverb == on {
            return;
        }
        self.cd_reverb = on;
        self.commands.push(AudioCommand::CdReverb(on));
        self.audio.set_cd_reverb(on);
    }

    /// The CD input's reverb send as last set ([`Self::set_cd_reverb`]).
    pub fn cd_reverb(&self) -> bool {
        self.cd_reverb
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_audio::VabBank;
    use legaia_game_tables::sfx_table::{FALLBACK_VAB_SLOT, RingCueKey, resolve_sfx_slot};

    /// A cue keys the bank its `+4` category names when that slot is staged,
    /// and nothing otherwise - a closed slot is silent in retail.
    #[test]
    fn cue_routes_to_its_category_slot_or_is_silent() {
        // Retail categories: 0x21 menu cursor = 0, 0x09 duel hit = 2,
        // 0x2E field script = 6, 0x50 reward jingle = 11.
        let routing = BTreeMap::from([(0x21u8, 0u8), (0x09, 2), (0x2E, 6), (0x50, 11)]);
        // The field: slot 0 + the field bank in slot 6.
        let field: BTreeMap<u8, ()> = BTreeMap::from([(0, ()), (6, ())]);
        assert_eq!(
            resolve_sfx_slot(&routing, &field, None, RingCueKey::Static(0x21)),
            Some(0)
        );
        assert_eq!(
            resolve_sfx_slot(&routing, &field, None, RingCueKey::Static(0x2E)),
            Some(6)
        );
        assert_eq!(
            resolve_sfx_slot(&routing, &field, None, RingCueKey::Static(0x09)),
            None
        );
        assert_eq!(
            resolve_sfx_slot(&routing, &field, None, RingCueKey::Static(0x50)),
            None
        );
        // Battle: slot 0 + the class-2 bank in slot 2.
        let battle: BTreeMap<u8, ()> = BTreeMap::from([(0, ()), (2, ())]);
        assert_eq!(
            resolve_sfx_slot(&routing, &battle, None, RingCueKey::Static(0x09)),
            Some(2)
        );
        assert_eq!(
            resolve_sfx_slot(&routing, &battle, None, RingCueKey::Static(0x2E)),
            None
        );
        // An id the routing does not carry falls back to the class-2 bank.
        assert_eq!(
            resolve_sfx_slot(&routing, &battle, None, RingCueKey::Static(0xFE)),
            Some(FALLBACK_VAB_SLOT)
        );
        assert_eq!(
            resolve_sfx_slot(&routing, &field, None, RingCueKey::Static(0xFE)),
            None
        );
        let none = BTreeMap::new();
        assert_eq!(
            resolve_sfx_slot(&none, &battle, None, RingCueKey::Static(0x21)),
            Some(FALLBACK_VAB_SLOT)
        );
        // A runtime row keys its own category; the forced latch overrides
        // either kind.
        assert_eq!(
            resolve_sfx_slot(&routing, &field, None, RingCueKey::Category(6)),
            Some(6)
        );
        assert_eq!(
            resolve_sfx_slot(&routing, &field, None, RingCueKey::Category(2)),
            None
        );
        assert_eq!(
            resolve_sfx_slot(&routing, &field, Some(6), RingCueKey::Static(0x21)),
            Some(6)
        );
        assert_eq!(
            resolve_sfx_slot(&routing, &battle, Some(6), RingCueKey::Static(0x09)),
            None
        );
    }

    /// A director over the device-free sink - the same director both hosts
    /// run, with the mixing core pulled by the test instead of a device.
    // Single-threaded like both hosts; the director takes its sink by `Arc`.
    #[allow(clippy::arc_with_non_send_sync)]
    fn headless() -> AudioDirector<legaia_engine_audio::TestAudioSink> {
        AudioDirector::new(Arc::new(legaia_engine_audio::TestAudioSink::new(
            legaia_engine_audio::SPU_INTERNAL_RATE,
        )))
    }

    /// A pass of the summon arm lowers the level by its frame step and the
    /// frame driver applies it at the top of the next frame, so the BGM plays
    /// the level one frame back; the vsyncs between two frames move nothing.
    /// These are the first steps of the recorded Clone cast at step `4`.
    #[test]
    fn a_pass_moves_the_level_and_the_next_frame_applies_it() {
        use legaia_engine_audio::duck::LevelRamp;
        let mut d = headless();
        let mut applied = Vec::new();
        for vsync in 0..16 {
            let opens = vsync % 4 == 0;
            if opens {
                d.queue_level_ramp(LevelRamp::Lower { pct: 75, by: 4 });
            }
            d.level_frame(opens.then_some(4));
            applied.push(d.duck_applied());
        }
        assert_eq!(applied[..5], [215, 215, 215, 215, 211]);
        assert_eq!((applied[7], applied[8], applied[12]), (211, 207, 203));
        assert_eq!((d.duck_level(), d.duck_target()), (199, 161));
        // No arm, no ramp: the level holds where the last pass left it.
        d.level_frame(Some(4));
        d.level_frame(Some(4));
        assert_eq!((d.duck_level(), d.duck_applied()), (199, 199));
        for _ in 0..3 {
            d.queue_level_ramp(LevelRamp::Raise { pct: 100, by: 8 });
            d.level_frame(Some(4));
        }
        assert_eq!((d.duck_level(), d.duck_applied()), (215, 215));
    }

    /// An untimed `4C 4D` stores the level outright; a timed one runs over its
    /// own ticks from the frame after the op.
    #[test]
    fn a_script_stores_or_ramps_the_level() {
        let mut d = headless();
        d.script_level(0xBB8, 0);
        assert_eq!(d.duck_level(), 157);
        d.level_frame(Some(2));
        assert_eq!(d.duck_applied(), 157);
        d.script_level(0x1000, 22);
        for frame in 0..=11 {
            assert_eq!(d.duck_level() == 215, frame > 11, "frame {frame}");
            d.level_frame(Some(2));
        }
        assert_eq!(d.duck_level(), 215);
    }

    /// The Continue Load's level stores, as the retail write watch reads them
    /// from the Continue grid: the store at `0x801DFA58` lands `254` on the
    /// first `LaunchFade` frame and the frame driver applies it on the next,
    /// the level holds wherever the screen leaves it, and the scene load rests
    /// it on the configured level.
    #[test]
    fn a_front_end_store_applies_a_frame_later_and_the_scene_load_rests_it() {
        use legaia_engine_audio::duck::DUCK_LEVEL_REF;
        let mut d = headless();
        d.front_end_level_frame(None);
        assert_eq!(d.duck_level(), DUCK_LEVEL_REF);
        d.front_end_level_frame(Some(254));
        assert_eq!(d.duck_level(), 254);
        assert_eq!(d.duck_applied(), DUCK_LEVEL_REF, "stored, not yet applied");
        d.front_end_level_frame(Some(254));
        assert_eq!(d.duck_applied(), 254);
        d.front_end_level_frame(Some(0));
        d.front_end_level_frame(None);
        assert_eq!(d.duck_applied(), 0);
        d.front_end_level_frame(None);
        assert_eq!(d.duck_level(), 0, "no ramp pulls a stored level back");
        d.rest_audio_level();
        d.tick_duck();
        assert_eq!(d.duck_applied(), DUCK_LEVEL_REF);
        assert_eq!(d.duck_target(), DUCK_LEVEL_REF);
    }

    /// A scene change empties the cue queue but keeps the reward bank: it
    /// lives in the BGM region's tail until a track overruns it or the field
    /// init closes it (the shared `BgmTail` rule).
    #[test]
    fn scene_change_clears_the_queue_but_keeps_the_reward_bank() {
        let mut d = headless();
        d.enqueue_sfx(0x21, 3, 0, 0);
        d.enqueue_sfx(0x118, 5, 0, 3);
        d.tail.commit_reward(TailBorrow {
            slot: TRANSIENT_REWARD_SLOT,
            base: 0x8000,
            end: 0x9000,
        });
        assert_eq!(d.sfx_sched.pending_count(), 2);
        d.clear_sfx();
        assert_eq!(d.sfx_sched.pending_count(), 0);
        assert!(d.tail.reward().is_some());
    }

    /// The scheduler steps once per tick wherever the host calls
    /// `tick_sfx_frame` - under a menu-overlay screen too, as retail's
    /// mode-`0x17` handler runs the cue drainer - so a delayed cue matures
    /// on its own frame.
    #[test]
    fn a_delayed_cue_matures_on_its_frame() {
        let mut d = headless();
        d.enqueue_sfx(0x21, 3, 0, 0);
        d.tick_sfx_frame();
        d.tick_sfx_frame();
        assert_eq!(d.sfx_sched.pending_count(), 1, "still delayed");
        d.tick_sfx_frame();
        d.tick_sfx_frame();
        assert_eq!(d.sfx_sched.pending_count(), 0, "matured");
    }

    /// The side-band retry memo is the shared tail's: a scene change neither
    /// clears nor re-arms it (a door stages no bank, so the free tail is what
    /// it was).
    #[test]
    fn a_scene_change_keeps_the_side_band_memo() {
        let mut d = headless();
        let want = SideBandBank {
            request: 2002,
            slot: 3,
            prot_entry: 1070,
        };
        assert!(d.tail.begin_side_band_attempt(want));
        d.clear_sfx();
        assert!(
            !d.tail.begin_side_band_attempt(want),
            "same tail, same request: not retried"
        );
    }

    /// A cast cue (`0x118`, `0x20C`, ...) routes to the CD-XA voice leg and
    /// never keys a descriptor - truncating it to `u8` would key the populated
    /// entries `0x18` / `0x0C`.
    #[test]
    fn a_matured_voice_cue_keys_no_descriptor() {
        let mut d = headless();
        d.set_bank(empty_bank());
        d.enqueue_sfx(0x20C, 0, 3, 0);
        d.enqueue_sfx(0x118, 0, 0, 0);
        let report = d.tick_sfx_frame();
        assert!(report.fired.is_empty());
        assert_eq!(report.voice_declined, 2, "both counted as declined");
        assert_eq!(d.sfx_pending(), 0);
    }

    /// A blip fired now does not tick the scheduler: a delayed cue keeps its
    /// full delay however many blips sound in between.
    #[test]
    fn a_direct_blip_does_not_age_the_queue() {
        let mut d = headless();
        d.enqueue_sfx(0x21, 2, 0, 0);
        for _ in 0..5 {
            let _ = d.fire_now(0x20);
        }
        assert_eq!(d.sfx_pending(), 1);
        // 2 -> 1 -> 0 -> fire: three ticks, none of them spent by a blip.
        let _ = d.tick_sfx_frame();
        let _ = d.tick_sfx_frame();
        assert_eq!(d.sfx_pending(), 1);
        let _ = d.tick_sfx_frame();
        assert_eq!(d.sfx_pending(), 0);
    }

    /// Ring cues that come due are reported even with no bank to key them.
    #[test]
    fn due_ring_cues_are_reported_without_a_bank() {
        let mut d = headless();
        d.apply_sfx_ring_ops(&[SfxRingOp::Push(0x2E)], 1);
        let mut due = Vec::new();
        for _ in 0..4 {
            due.extend(d.tick_sfx_frame().ring_due);
        }
        assert_eq!(due, vec![0x2E]);
    }

    /// The funnels' ring write checks the sustained cue the drainer latched:
    /// a walk clip's cue track re-rings its looping cue every cycle, and retail
    /// drops the repeat while the first is held (`0x8004FF44..0x8004FF50`).
    #[test]
    fn a_funnel_cue_is_dropped_while_its_sustained_cue_is_latched() {
        let mut d = headless();
        d.sfx_bank.latch_sustained_cue(0x253);
        d.apply_sfx_ring_ops(
            &[
                SfxRingOp::PushUnlessSustained {
                    id: 0x253,
                    key: 0x253,
                },
                SfxRingOp::PushUnlessSustained {
                    id: 0x62,
                    key: 0x62,
                },
            ],
            1,
        );
        let mut due = Vec::new();
        for _ in 0..4 {
            due.extend(d.tick_sfx_frame().ring_due);
        }
        assert_eq!(due, vec![0x62]);
    }

    /// Test stub bank - empty programs / samples. Real banks come from
    /// `psx_vab::parse`.
    fn empty_bank() -> VabBank {
        VabBank {
            master_vol: 127,
            samples: Vec::new(),
            programs: Vec::new(),
        }
    }

    /// The director exposes no deferred-start slot at all: field-VM op
    /// `0x35` sub-op 9 is a start behind a load barrier this host never
    /// waits on, so `BgmDirector` carries `start` / `start_owned_vab` and
    /// nothing that stashes a track for a later trigger. Kept as a
    /// compile-time pin: adding a queue back would need a caller, and the
    /// only caller a queue ever had was a scene entry - which is the wrong
    /// trigger for a mid-cutscene music change.
    #[test]
    fn director_has_no_deferred_start_slot() {
        fn assert_director<T: BgmDirector>() {}
        assert_director::<AudioDirector<legaia_engine_audio::AudioOut>>();
        let _ = empty_bank(); // touch path so unused-import lint stays clean
    }
}

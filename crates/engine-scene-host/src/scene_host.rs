//! Scene host: drives the world per tick and routes scene transitions + BGM.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use legaia_engine_scene::scene::*;

/// Per-tick outcome from [`SceneHost::tick`]. Engines route this back into
/// their UI layer (e.g. log scene transitions, update HUD on battle end).
#[derive(Debug, Clone)]
pub enum SceneTickEvent {
    /// World stepped normally - no scene-level events this frame.
    Stepped,
    /// Field VM requested a scene transition that the resolver mapped to
    /// `name`; the host loaded it and reset the field VM.
    SceneEntered { name: String },
    /// `scene_transition(map_id)` was requested but the resolver returned
    /// `None`. The host left the existing scene loaded; the engine can
    /// log / surface the unknown id.
    UnknownMapId { map_id: u8 },
}

/// BGM dispatch hook - implemented by the audio layer (or test stubs) and
/// driven by [`SceneHost::route_bgm_events`]. The default
/// [`NullBgmDirector`] discards every request.
///
/// Sub-op semantics mirror retail field-VM op `0x35` - see
/// [`docs/subsystems/script-vm.md`] for the full table. The hook only
/// receives sub-ops that change playback state (1 and 9 = start, 2 = stop
/// and rewind [`BgmDirector::stop_source`], 3 = key-off pause
/// [`BgmDirector::pause`],
/// 4 = re-attach from the top, 8 = re-attach, `0xA` = unhalt-pause
/// swap-commit);
/// other sub-ops are control words that the host can route without
/// sequencer state.
///
/// **There is no deferred start.** Sub-op 9 - the op a cutscene changes
/// music with mid-scene - is a start behind an asset-load barrier this host
/// never waits on, so it lands on [`BgmDirector::start`] /
/// [`BgmDirector::start_owned_vab`] like sub-op 1. The reasoning, with the
/// retail arm quoted, is on [`SceneHost::route_bgm_events`]; a director that
/// stashes a track for a later trigger silences every cutscene score.
pub trait BgmDirector {
    /// Start playing the given SEQ bytes for `bgm_id`. The bytes have
    /// already been resolved by the host through
    /// [`SceneHost::bgm_seq_bytes`]; the director parses + attaches them.
    fn start(&mut self, bgm_id: u16, seq_bytes: &[u8]) {
        let _ = (bgm_id, seq_bytes);
    }
    /// Op-`0x35` sub-op `3` - set the pause bit (`0x801E015C`). Key off what
    /// is sounding and hold the track where it is.
    fn pause(&mut self) {}
    /// Op-`0x35` sub-op `2` (`0x801E0138`) and a timed release's expiry - set
    /// the pause bit and stop the slot (`FUN_800266E0`), which also puts the
    /// score back at its start, tempo and channels included. A director that
    /// keeps no sequencer state treats it as [`Self::pause`].
    fn stop_source(&mut self) {
        self.pause();
    }
    /// Op-`0x35` sub-op `4` - clear the pause bit and re-attach the slot
    /// (`0x801E0180`, `FUN_80026478`). Retail's re-attach replays the
    /// sequence from its first event (`FUN_800628F0` resets the read cursor
    /// before it sets the play flag) and leaves the pending wait, the tempo
    /// and the sounding notes as they stand.
    fn resume(&mut self) {}
    fn stop(&mut self) {}
    /// Start a **global-pool** track (`bgm_id >= 2000`) that carries its own
    /// VAB: `entry_bytes` is the whole `music_01` bank entry (a chunk-header,
    /// a `pBAV` VAB body, then a `pQES` score - see
    /// [`SceneHost::music_bank_entry_bytes`]). Unlike [`BgmDirector::start`],
    /// which reuses the pre-staged scene VAB, the director must upload this
    /// entry's own VAB before playing its SEQ, because global tracks (every
    /// real music cue - field, battle, minigame) don't live in the scene's
    /// sound bank. The default is a no-op so stub directors that only model
    /// scene-local BGM stay valid.
    fn start_owned_vab(&mut self, bgm_id: u16, entry_bytes: &[u8]) {
        let _ = (bgm_id, entry_bytes);
    }
    /// Sub-op 8 - retail `FUN_80019898` (see [`bgm_reattach_volume`] for
    /// the level arithmetic). It replays the sequence bound to the sound
    /// source at `0x8007057C` - not the field-BGM source `0x8007052C` - and
    /// sets its volume to `level`. In every captured state that record names
    /// a sequence with no stream or is inactive, so retail sounds nothing,
    /// and the default no-op is the faithful behaviour
    /// (`docs/subsystems/audio/bgm-control.md`, "Sub-op 8 replays an empty record").
    fn reattach_volume(&mut self, level: i16) {
        let _ = level;
    }
    /// Sub-op `0xA` - the **swap-commit** of the BGM track-change
    /// handshake (retail arm `0x801E0264` in `FUN_801DE840`): once the
    /// resolver has staged the incoming track (`_DAT_8007B750` bit 3, set
    /// only by `FUN_800243F0`'s load-settle stage), the script tears down
    /// **and closes** the slot's current occupant - the track sub-op 2
    /// paused - via `FUN_800266E0` + `FUN_80026520`, then sets the
    /// release-ack bit 4 and clears the pause bit 1. The resolver stalls
    /// its install on that ack, so a cutscene picks the exact beat the old
    /// score dies on.
    ///
    /// This host resolves BGM synchronously, so by the time the commit
    /// routes, the paired sub-op 9 start (which precedes it in script
    /// order) has already replaced the track. The residual contract for a
    /// director: **if the pause latch is still set** (no start intervened),
    /// release the paused source the way retail does; **always** clear the
    /// pause latch so the slot's occupant sounds. A director that drops
    /// this op leaves the score paused after every cutscene that pairs
    /// sub-op 2 with sub-op `0xA`. Default is a no-op for stub directors
    /// with no pause latch to clear.
    fn unhalt_pause(&mut self) {}

    /// Op-`0x35` sub-op `5`'s fade. Its arm `FUN_800267A8` hands the
    /// field-BGM source's sequence (`lh 0x536` = `0x8007052C + 0xA`), the
    /// live audio level `_DAT_8007B910` halved and `deadline | 1` to the
    /// decrescendo shim `FUN_80062004` (`0x800267D0..0x800267E8`), so the
    /// slot's occupant ramps down over the deadline the release then stops it
    /// on ([`timed_release_fade_args`]). The default is a no-op for stub
    /// directors with no sequence volume.
    fn timed_release_fade(&mut self, deadline: i16) {
        let _ = deadline;
    }

    /// A decrescendo of `amount` units of sequence volume over `ticks`
    /// vsyncs on the sounding track, as `FUN_80062004` arms it (the shim
    /// clamps the amount to the level). The default is a no-op for stub
    /// directors with no sequence volume.
    fn decrescendo(&mut self, amount: i16, ticks: i32) {
        let _ = (amount, ticks);
    }

    /// The field init's close of the field-BGM source (`FUN_801D6704`: the
    /// decrescendo at `0x801D6AC0` while the map reads, then `FUN_800266E0`
    /// and `FUN_80026520` at `0x801D7164`). A director whose load is instant
    /// may run the ramp as a short fade before the next scene's bank lands;
    /// the default is the bare stop.
    fn close_field_source(&mut self) {
        self.stop();
    }
    /// Start an expansion pack's own track (a decoded WAV / Ogg file, not a
    /// SEQ): music id `bgm_id` in the pack-track range, its clip, and the
    /// frames to cross-fade from what plays now (`0` cuts). A director with
    /// no PCM path ignores it.
    fn start_pack_track(
        &mut self,
        bgm_id: u16,
        clip: legaia_engine_expansion::audio::PackClip<'_>,
        fade_frames: u16,
    ) {
        let _ = (bgm_id, clip, fade_frames);
    }
    /// [`BgmDirector::start_owned_vab`] cross-fading over `fade_frames`
    /// (an expansion pack's music zone). The default cuts.
    fn start_owned_vab_faded(&mut self, bgm_id: u16, entry_bytes: &[u8], fade_frames: u16) {
        let _ = fade_frames;
        self.start_owned_vab(bgm_id, entry_bytes);
    }
}

/// PORT: FUN_80019898
///
/// Field-BGM re-attach + volume re-apply - the body of field-VM op `0x35`
/// sub-op `8`. Retail re-attaches the BGM slot's sound source
/// (`FUN_80026478(0x8007057C)` - the activate counterpart of the
/// pause/stop teardown family), then re-applies the field BGM volume
/// global `DAT_8007B6EC` to both channels of the slot's sequencer voice
/// (`lh 0xA(0x8007057C)`) via the `SsSeqSetVol`-shaped setter
/// `FUN_80064890(voice, level, level)`.
///
/// The level arithmetic is `(raw << 15) >> 16` on a 32-bit register
/// (`sll a1,a1,0xf; sra a1,a1,0x10` at `0x800198C0..C4`): bits `[16:1]`
/// of the raw global, sign-extended - i.e. a halving that keeps the
/// 16-bit sign. This helper returns that level; the re-attach + apply
/// side effects live behind [`BgmDirector::reattach_volume`], which
/// [`SceneHost::route_bgm_events`] drives for sub-op `8`.
pub fn bgm_reattach_volume(raw: i32) -> i16 {
    ((raw << 15) >> 16) as i16
}

/// The `(amount, ticks)` sub-op `5` hands the decrescendo for a live audio
/// level `level` (`_DAT_8007B910`) and the op's `s16` deadline: the level
/// halved as `(level << 15) >> 16` (`sll 0xF` / `sra 0x10` at
/// `0x800267E0..0x800267E8`), and the deadline with its low bit raised
/// (`ori a2,a2,0x1` at `0x800267D0`).
///
/// REF: FUN_800267A8, FUN_80062004
pub fn timed_release_fade_args(level: i32, deadline: i16) -> (i16, i32) {
    (((level << 15) >> 16) as i16, i32::from(deadline) | 1)
}

/// First id of the **global BGM pool** - the `music_01` tracks that carry
/// their own VAB ([`BgmDirector::start_owned_vab`]). Ids below it are
/// scene-local SEQs played over the scene's own bank.
pub const GLOBAL_BGM_BASE: u16 = 2000;

/// The global id whose bank a **scene-local** BGM id (`< 2000`) loads in
/// retail.
///
/// `FUN_800243F0` forms two indexes for a scene-local id. The one it stores
/// for change detection (`_DAT_8007BAB8`, `0x80024458`) is the scene's own
/// `*(0x80084540) + 6 + id`; the one it **loads** is not - the arm at
/// `0x800245A4..0x800245BC` overwrites the load index with
/// `*(0x8007BC64) + 2` and parks the id in `gp+0x728`, whose only reader is
/// the `WARNING BGM NO %d` debug print (`0x800164EC`, format string
/// `0x8001010C`). `*(0x8007BC64)` is `music_01`'s raw define `990` in every
/// catalogued state sampled, so the load is raw `992` = extraction `990` =
/// global slot `2`, into VAB slot 1 like every other track (`a1 = 1` at
/// `0x8002466C`). The same shape as the side-band resolver's scene-local
/// arms, which the `vab_01 + 2` overwrite also reduces to a warning.
///
/// So retail has no scene-local bank: it plays this id's track, and no
/// field initialiser stages a scene VAB at scene entry either (the field
/// init's only bank loads are slot 6 and the ending arm). Every op-`0x35`
/// start in the disc-wide census names a global id, so the arm is a
/// fallback no shipped script takes.
pub const SCENE_LOCAL_BGM_FALLBACK_ID: u16 = GLOBAL_BGM_BASE + 2;

/// The `music_01` track whose bytes a start of `bgm_id` loads: the id itself
/// for a global track, [`SCENE_LOCAL_BGM_FALLBACK_ID`] for a scene-local one.
/// Every path that starts a track by id - the op-`0x35` route, a card load's
/// restore, the browser's late start - resolves through this one rule; the
/// director still keys its same-track suppression on `bgm_id`.
pub fn bgm_bank_id(bgm_id: u16) -> u16 {
    if bgm_id < GLOBAL_BGM_BASE {
        SCENE_LOCAL_BGM_FALLBACK_ID
    } else {
        bgm_id
    }
}

use legaia_engine_core::world::{
    BGM_DECRESCENDO_AMOUNT, BGM_SUB_OP_ENGINE_DECRESCENDO, BGM_SUB_OP_ENGINE_FADE,
    BGM_SUB_OP_ENGINE_FIELD_CLOSE, BGM_SUB_OP_ENGINE_LATCH, BGM_SUB_OP_ENGINE_RESTART,
    BGM_SUB_OP_ENGINE_STOP,
};

/// Discards every BGM event. Useful for tests + engines that haven't wired
/// audio yet.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullBgmDirector;
impl BgmDirector for NullBgmDirector {}

/// The clip banks a scene's actors were bound from, for the headless frame
/// tail's cue drain ([`SceneHost::headless_clip_banks`]).
#[derive(Debug, Clone)]
pub struct HeadlessClipBanks {
    /// The scene the banks belong to (`World::active_scene_label`).
    pub scene: String,
    /// The scene's own ANM bundle.
    pub scene_anm: Option<legaia_actor_formats::player_anm::PlayerAnmBundle>,
    /// The party locomotion bundle.
    pub locomotion_anm: Option<legaia_actor_formats::player_anm::PlayerAnmBundle>,
    /// Every catalogued placement slot, with whether it is a global-pool
    /// special (the drain's spawn-bank answer).
    pub targets: std::collections::BTreeMap<u8, bool>,
}

/// Bundles the runtime composite (`World`) with a loaded `Scene`, a frame
/// timer, and a [`MapIdResolver`] for field-VM scene transitions. The host
/// owns the engine-vm world (per-actor data + every VM's `Host` impl) and
/// exposes a single `tick()` that drives the active VMs and processes any
/// transitions the field VM requested.
pub struct SceneHost {
    pub index: Arc<ProtIndex>,
    pub world: legaia_engine_core::world::World,
    pub scene: Option<Scene>,
    /// Typed asset snapshot for the currently loaded scene - refreshed
    /// every time [`SceneHost::load_scene`] or [`SceneHost::enter_field_scene`]
    /// runs. `None` until the first scene loads.
    pub assets: Option<legaia_engine_scene::scene_assets::SceneAssets>,
    /// Runtime resource snapshot built by [`SceneHost::enter_field_scene`] -
    /// holds the populated PSX VRAM, parsed TMD pool, and parsed ANM packs.
    /// `None` until the first `enter_field_scene` call. Use for rendering
    /// and for driving `World::init_scene_animations`.
    pub resources: Option<legaia_engine_scene::scene_resources::SceneResources>,
    /// What the next field entry loads over in place of [`Self::resources`]'
    /// VRAM: the title's image, staged by [`SceneHost::leave_title_vram`] and
    /// spent by the entry, whether or not it succeeds.
    pub(crate) entry_vram: Option<psx_tim::Vram>,
    /// The image a harness staged by [`SceneHost::enter_over_vram`], before
    /// [`Self::entry_vram`] and spent with it.
    pub(crate) left_vram: Option<psx_tim::Vram>,
    /// The loaded scene's **model bank** - the window of the global
    /// registered-TMD pool (`DAT_8007C018`) this scene's loader fills, in
    /// registration order ([`legaia_engine_scene::model_bank::SceneModelBank`]).
    ///
    /// Rebuilt on every field-scene entry, beside [`Self::resources`]. It is
    /// not the same set as `SceneResources::tmds`: that is a magic scan over
    /// the scene's raw entries and is blind to a TMD inside an LZS-compressed
    /// bundle descriptor, which is where two of the four scenes that script a
    /// mesh re-bind keep all of their models. Empty until the first field
    /// entry, and for a scene whose bundle registers nothing.
    pub model_bank: legaia_engine_scene::model_bank::SceneModelBank,
    pub frame_time: legaia_engine_core::FrameTime,
    /// Map-id → scene-name resolver for `scene_transition(map_id)`.
    /// Default is [`NullMapIdResolver`] so transitions are silently
    /// dropped until the engine wires its own table.
    pub map_resolver: Box<dyn MapIdResolver + Send + Sync>,
    /// Lazily-loaded monster stat archive (PROT entry 867, extended
    /// footprint). Cached because it's 15.9 MB and the same global table
    /// serves every scene. Populated on the first field entry that needs
    /// real monster stats. See [`legaia_actor_formats::monster_archive`].
    monster_archive_cache: Option<Arc<Vec<u8>>>,
    /// The battle runtime SFX bank `bse.dat` (PROT 888), read once per host
    /// (`Some(empty)` records a failed read so it is not retried) and copied
    /// onto the world at every battle entry.
    bse_bank_cache: Option<Arc<Vec<u8>>>,
    /// Tracks whether the move-power table install was attempted, so the disc
    /// read (PROT 0898) only happens once per host even when it fails.
    move_power_loaded: bool,
    /// Tracks whether the sparring-tutorial prompt corpus install was
    /// attempted, so the disc read (PROT 0967) only happens once per host.
    battle_tutorial_loaded: bool,
    /// Tracks whether the cast-effect pool install was attempted, so the 64
    /// band reads (PROT 0903..0966) only happen once per host.
    cast_effect_pool_loaded: bool,
    /// The fight in progress's party battle forms, built and installed on
    /// the actors by [`SceneHost::ensure_battle_party_forms`] once per
    /// `legaia_engine_battle_loop::battle_state::BattleState::entry_serial`; kept for the renderers
    /// until the battle ends. `None` outside battle.
    battle_party_forms: Option<legaia_engine_battle::battle_party_form::BattlePartyForms>,
    /// Finished battle-form builds, kept across fights: a pure function of
    /// the disc behind [`Self::index`] and each member's key.
    party_form_memo: legaia_engine_battle::battle_party_form::PartyFormMemo,
    /// The last fight's stage resources ([`Self::battle_stage_resources`]).
    battle_stage_memo: std::sync::Mutex<Option<battle_stage::MemoisedStage>>,
    /// What the kingdom links around the map display's pointer
    /// ([`Self::map_pointer_modes`]).
    pub(crate) map_display_links:
        std::sync::Mutex<Option<crate::draw_mode_walk::map_display::MapDisplayLinks>>,
    /// The fight in progress's census geometry (the stage and each seat's
    /// body), built by [`SceneHost::refresh_battle_link_census`] once per
    /// battle entry serial and per seat identity.
    pub(crate) battle_link: Option<crate::battle_link_census::BattleLinkGeometry>,
    /// The census's reusable projection buffer.
    pub(crate) battle_link_scratch: crate::battle_link_census::LinkScratch,
    /// The frame's textured links, walked while a weapon trail draws
    /// ([`crate::draw_mode_walk`]).
    pub(crate) battle_link_pages: crate::draw_mode_walk::DrawModeWalk,
    /// The stage's second backdrop copy as the battle edge resolved it
    /// (`battle_stage::stage_battle_world` in `legaia-engine-session`), for
    /// the census's stage; the half turn when no edge named one.
    pub(crate) battle_link_second: Option<legaia_scene_formats::battle_backdrop::SecondCopy>,
    /// The summon creature's census body and the slot it is seated in
    /// (`battle_stage::seat_summon_creature` in `legaia-engine-session`).
    pub(crate) battle_link_creature:
        Option<(usize, std::sync::Arc<crate::battle_link_census::LinkMesh>)>,
    /// The last frame's census, by class (`LEGAIA_DIAG_GPU_COST` logs it).
    pub battle_link_last: crate::battle_link_census::LinkCount,
    /// What the last **mode-24 minigame door-warp** drain did, if one has run.
    ///
    /// Deliberately a host field rather than a [`SceneTickEvent`] variant: the
    /// warp is not a scene transition, and every existing consumer of that enum
    /// matches it exhaustively. A host that cares reads this after
    /// [`SceneHost::tick`]; one that does not is unaffected. See
    /// [`legaia_engine_mode::minigame_entry`].
    pub last_minigame_warp: Option<MinigameWarpOutcome>,
    /// The clip banks a headless driver's frame tail drains the clip cues
    /// against ([`Self::step_headless_frame_tail`]), set where the scene's
    /// actors are bound (`scene_actors::bind_scene_actors` in
    /// `legaia-engine-session`) and used only while that scene is active.
    /// `None` drains with no banks: the player's scene picks never resolve
    /// and an NPC re-target binds nothing.
    pub headless_clip_banks: Option<HeadlessClipBanks>,
    /// The **destination-entry operand** the next field entry seats the player
    /// from, in world coordinates - the engine's mirror of retail's
    /// `_DAT_80073EF4` / `_DAT_80073EF8` pair.
    ///
    /// Retail's field initialiser `FUN_801D6704` seats the player from that
    /// pair on **both** its arms (`0x801D6F64` / `0x801D6F7C`, the anchor
    /// `FUN_8003AEB0` filled); the cold arm's other write, the one at
    /// [`legaia_engine_system::mode_entry_init::FIELD_COLD_SPAWN`], is the **ambient
    /// emitter's** spawn, not the player's. A retail scene change always has
    /// an operand, because the door / warp / new-game path that requested it
    /// wrote the pair first.
    ///
    /// The engine's scene picker can enter a scene nobody walked into, and
    /// that is the only case with no operand;
    /// [`legaia_engine_core::world::FIELD_COLD_SPAWN_XZ`] plus
    /// [`legaia_engine_core::world::World::resolve_cold_field_spawn`] is the engine
    /// synthesis for it, not a retail seat. Set by
    /// [`SceneHost::set_entry_seat`]; consumed (and cleared) by the next
    /// [`SceneHost::enter_field_scene`].
    pub(crate) pending_entry_seat: Option<(i16, i16)>,
    /// The field layer of an expansion-pack map, armed by
    /// [`SceneHost::enter_expansion_map`] and seated on the next
    /// [`SceneHost::load_scene`]'s [`Scene`] (taken either way, so a failed
    /// entry cannot hand it to the scene loaded after).
    pub(crate) pending_scene_override:
        Option<Arc<legaia_engine_scene::expansion_map::SceneOverride>>,
    /// The pack map an in-world mode last failed to enter
    /// ([`SceneHost::sync_pack_mode_map`]), so a broken map is tried once
    /// and the mode draws its top-down screen instead.
    pub(crate) failed_pack_mode_map: Option<String>,
    /// The resource build a prepared pack map carries
    /// ([`crate::expansion_preload::PreparedMap::build`]), armed beside
    /// [`Self::pending_scene_override`] and taken by the next
    /// [`SceneHost::enter_field_scene`] in place of its own build when the
    /// scene it loads carries that same override.
    pub(crate) pending_scene_build: Option<(
        Arc<legaia_engine_scene::expansion_map::SceneOverride>,
        Arc<legaia_engine_scene::scene_resources::SceneResources>,
    )>,
    /// The resource build of the pack map the player is on, before the
    /// effect-texture underlay ([`SceneHost::expansion_entry_build`]).
    pub(crate) expansion_entry_build:
        Option<Arc<legaia_engine_scene::scene_resources::SceneResources>>,
    /// Pack maps prepared ahead of their entry, and the background
    /// preparation of the maps the current one's exits lead to
    /// ([`crate::expansion_preload::MapPreloader`]).
    pub expansion_preload: crate::expansion_preload::MapPreloader,
    /// Enter pack maps without their arrival presentation: no place-name
    /// banner, no arrival cutscene, and no entry fade or pad hold
    /// ([`SceneHost::enter_expansion_map`]).
    /// The expansion workbench's 3D preview sets it, so an edit-and-look
    /// entry shows the map rather than its story beat; play leaves it off.
    pub quiet_expansion_arrivals: bool,
    /// The pack map last entered and what its collision grid was built from
    /// past its definition ([`legaia_engine_scene::expansion_map::CollisionInputs`]):
    /// the workbench's 3D preview re-derives the grid from it when it moves
    /// a prop in place.
    pub expansion_collision: Option<(String, legaia_engine_scene::expansion_map::CollisionInputs)>,
    /// The disc's inbound door / warp arrivals keyed by destination
    /// ([`legaia_engine_scene::scene_arrivals::ArrivalCatalog`]), built on the
    /// first scene-picker entry that asks for it and kept for the session.
    arrival_catalog: Option<Arc<legaia_engine_scene::scene_arrivals::ArrivalCatalog>>,
    /// Ranked door arrivals into the scene a picker entry is about to enter,
    /// armed by [`SceneHost::arm_picker_entry_seat`] and consumed (and
    /// cleared) by the next [`SceneHost::enter_field_scene`].
    pub(crate) pending_picker_arrivals:
        Option<Vec<legaia_engine_scene::scene_arrivals::SceneArrival>>,
    /// A [`PICKER_SEAT_OVERRIDES`] seat for the
    /// scene a picker entry is about to enter, armed and consumed beside
    /// [`Self::pending_picker_arrivals`].
    pub(crate) pending_picker_override: Option<scene_entry::PickerOverrideSeat>,
    /// Where the last scene-picker entry seated the party (see
    /// [`SceneHost::picker_seat`]).
    pub(crate) picker_seat: Option<PickerSeat>,
    /// The current scene's disc-sourced **named scene-change destinations**
    /// (`0x3F` ops), decoded from its MAN on entry via
    /// [`legaia_engine_field::man_field_scripts::scene_destinations`]. Empty for scenes with
    /// no MAN / no destination table. Drives [`Self::destination_resolver`].
    scene_destinations: Vec<legaia_engine_field::man_field_scripts::SceneDestination>,
    /// The current scene's `.MAP` kind-1 tile-trigger tables
    /// (`(primary, fallback)` - see
    /// [`legaia_engine_field::field_regions::parse_tile_triggers`]), cached at scene load
    /// for the per-frame walk-on dispatch. Empty for scenes without a field
    /// map.
    field_triggers: (
        Vec<legaia_engine_field::field_regions::TileTrigger>,
        Vec<legaia_engine_field::field_regions::TileTrigger>,
    ),
    /// The current scene's `.MAP` **kind-0** intra-scene-teleport tables
    /// (`(primary, fallback)` - see
    /// [`legaia_engine_field::field_regions::parse_intra_scene_teleports`]), cached at scene
    /// load for the per-frame tile-crossing dispatch. This is the second door
    /// class: a house exit whose destination lives in the `.MAP`, with no MAN
    /// script and no object of its own.
    field_intra_teleports: (
        Vec<legaia_engine_field::field_regions::IntraSceneTeleport>,
        Vec<legaia_engine_field::field_regions::IntraSceneTeleport>,
    ),
    /// The current scene's MAN payload, cached at scene load so a walk-on
    /// trigger hit can resolve its partition-2 record without a disc re-read.
    field_man_cache: Option<Arc<Vec<u8>>>,
    /// The equipment the battle pre-stage's read plan was built on, per
    /// roster id ([`Self::refresh_battle_prestage_plan`]).
    prestage_plan_equipment: [[u8; 5]; 4],
    /// Player collision tile at the previous tick - the engine mirror of the
    /// retail last-tile globals `FUN_801D1EC4` compares to fire the walk-on
    /// tile trigger only on a tile **crossing**. `None` = stale (scene entry
    /// / warp arrival), which fires the trigger at the current tile, matching
    /// retail's stale-globals first-frame dispatch.
    last_trigger_tile: Option<(u8, u8)>,
    /// Retail new-game defaults (starting-party template + starting bag),
    /// installed by hosts that can read `SCUS_942.54` (the native
    /// `BootSession`, the browser runtime's `load_disc`). When present,
    /// [`SceneHost::enter_field_scene`] seeds them on a **cold** boot - a
    /// scene entered with no party / save loaded - so the pause menu always
    /// reads valid party data. `None` (the default) leaves the world's
    /// scaffold party untouched, which is what disc-free tests expect.
    pub new_game_defaults: Option<legaia_engine_menus::new_game::NewGameDefaults>,
    /// Field BGM volume global - mirrors `DAT_8007B6EC`. Boot value `-1`
    /// (set by the game-state initializer `FUN_8001FFA4`). Consumed by
    /// the op `0x35` sub-op `8` route ([`bgm_reattach_volume`]).
    pub bgm_volume_raw: i32,
    /// The track-select word `_DAT_8007BAC8`: the id the last op-`0x35`
    /// start (sub-op `1` or `9`) stored, whether or not it resolved to a
    /// track. The park sentinel `0x1000` lands here like any id - retail's
    /// start arm stores it verbatim and only the resolver (`0x8002454C`)
    /// treats it as "leave the slot parked" - so this, not the director's
    /// last start, is the word to compare against a save state's.
    /// `None` until a script selects a track.
    pub bgm_track_word: Option<u16>,
    /// A sub-op `9` select waiting for its commit: the id and its
    /// `music_01` entry. Retail's poller `FUN_800243F0` keeps the outgoing
    /// track in the slot while sound-flag bit `0` is up and attaches this
    /// one only on the sub-op `0xA` release-ack or once the MAN loader ends
    /// the window ([`SceneHost::route_bgm_events`]).
    pub(crate) pending_bgm_swap: Option<(u16, std::sync::Arc<Vec<u8>>)>,
    /// A mid-scene start the swap poller is still walking toward its
    /// install: the id and its `music_01` entry, attached when the world's
    /// clock reaches stage 6
    /// ([`legaia_engine_core::world::World::take_bgm_install_due`]).
    pub(crate) pending_bgm_install: Option<(u16, std::sync::Arc<Vec<u8>>)>,
    /// A start the swap poller latched without loading
    /// ([`legaia_engine_core::world::BGM_SUB_OP_ENGINE_LATCH`]): retail's
    /// loaded-index barrier `_DAT_8007BA9C` names this id while the slot
    /// still sounds the track it held. A later start of the same id is no
    /// change (`0x80024584`: requested equals loaded); any other id tears
    /// the slot down and loads afresh. `None` once a real load or a stop
    /// replaces the occupant.
    pub(crate) bgm_latched: Option<u16>,
    /// A door's field init holds the frame in the retail-faithful mode and
    /// its close of the field-BGM source is still ahead
    /// ([`scene_entry::DoorBgmClose`]). `None` outside such a hold, where the
    /// close is immediate.
    pub(crate) bgm_door_close: Option<scene_entry::DoorBgmClose>,
    /// Vsyncs of the held door's poll loop that read the scene's track, ahead
    /// of the side-band bank's share (`0` where the door keeps the music).
    pub(crate) door_track_read: u16,
    /// The held door's poll loop on a drive that takes time to seek, until
    /// its track is attached.
    pub(crate) door_seek_poll: Option<scene_entry::DoorSeekPoll>,
    /// A battle's return holds the frame in the retail-faithful mode, and the
    /// close of the battle score and the field track's start wait for the
    /// init's own clock ([`scene_entry::BattleReturnBgm`]). `None` outside such a hold.
    pub(crate) bgm_battle_return: Option<scene_entry::BattleReturnBgm>,
    /// The battle return closes no score: the fight ran on the field's
    /// own source (battle sound set `-1`).
    pub(crate) bgm_return_kept_source: bool,
    /// The director's occupant is the ending theme
    /// ([`legaia_engine_system::mode_entry_init::FIELD_BGM_TWO_PART_ID`]),
    /// which retail installs on sound source 10 (`0x800705BC`), not the
    /// field-BGM source a field init closes.
    pub(crate) bgm_ending_source: bool,
}

mod audio_dialog;
mod battle_intro_inputs;
mod battle_stage;
pub use battle_stage::{
    ARENA_STAGE_SCENE, BackdropHalf, BackdropLinkWalk, BattleStageLayers, BattleStageResources,
    backdrop_copy_nclip, backdrop_ribbon_fade, backdrop_shell_color_mesh, backdrop_shell_mesh,
    backdrop_shell_nclip, backdrop_slot_1_basis, backdrop_slot_1_gte_model,
};
mod effects;
pub mod expansion_cards;
mod expansion_entrance;
mod expansion_map;
pub use expansion_map::ExpansionReloadSeat;
mod lifecycle;
mod minigame_warp;
mod player_rig;
pub use player_rig::PlayerRigMesh;
mod scene_entry;
mod submode_lines;

pub use effects::*;
pub use minigame_warp::{
    DOME_FAVORED_COST, DOME_STANDIN_BUDGET, DOME_STANDIN_COMBATANT, DOME_STANDIN_HP,
    DomeLeadFighter, MinigameWarpOutcome,
};
pub use scene_entry::{
    BeatTrigger, DoorTaken, FmvHandoffOutcome, HeldReason, PICKER_BEATS_THAT_LEAVE,
    PICKER_ENTRY_BEATS, PICKER_ENTRY_BEATS_HELD, PICKER_SEAT_OVERRIDES, PickerEntryBeat,
    PickerEntryBeatHeld, PickerSeat, PickerSeatRule, field_cost_table, field_scene_build,
    main_entry_decode_steps, picker_entry_beat, picker_seat_override, streamed_pack_read_vsyncs,
    streamed_pack_walk_cycles,
};

#[cfg(test)]
mod tests;

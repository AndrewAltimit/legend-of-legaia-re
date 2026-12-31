//! The composite [`World`] struct definition and its core `impl` blocks
//! (`Default` + constructor/dispatch) extracted verbatim from `world.rs`.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// See [`World::effect_walk_noted`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotedWalk {
    /// The walker's running counts, the frame's walk in.
    pub work: vm::effect_vm::WalkWork,
    /// Children the walk's second pass draws.
    pub drawn: u16,
    /// Sweeps the frame's walker made: its step.
    pub sweeps: u8,
    /// Live move-VM parts.
    pub parts: u16,
    /// The parts' work, the fight's running total the frame in.
    pub part_work: legaia_engine_effects::part_cost::PartWork,
    /// A pass has closed its part work on this note
    /// (`World::catch_up_effect_walk`): the next one needs its own.
    pub spent: bool,
}

/// Singleton world / scene held by an engine integration.
///
/// Holds the actor table, the active battle-action ctx (when the scene mode
/// is [`SceneMode::Battle`]), the shared effect-VM pool, and the rotation
/// LUTs / RNG state used by the move-VM ports.
///
/// The `Host` trait impls live on a thin `WorldHost<'_>` borrow to keep
/// borrow-checker complexity manageable - see [`World::with_host`].
pub struct World {
    pub mode: SceneMode,
    pub actors: Vec<Actor>,
    pub battle_ctx: BattleActionCtx,
    pub effect_pool: Box<Pool>,
    /// A blank pool that stands in for [`Self::effect_pool`] while a walk has
    /// it out of the world (`with_effect_pool`).
    pub effect_pool_spare: Option<Box<Pool>>,
    /// [`Pool::work`] as the last priced battle pass left it: the walker's
    /// branches since are the next pass's
    /// (`World::battle_frame_tick_cost`).
    pub effect_walk_priced: vm::effect_vm::WalkWork,
    /// The effect pool and the move-VM parts as the census counted the frame
    /// (`World::note_derived_units`): what the next priced pass reads beside
    /// the census's own units (`WorldToggles::battle_walker_census_frame`).
    pub effect_walk_noted: Option<NotedWalk>,
    /// Script catalog for the effect VM. Populated at battle-enter time
    /// from PROT 873 (`efect.dat`) pack1 data via
    /// [`legaia_engine_vm::effect_vm::EffectCatalog::from_pack1_bytes`].
    /// An empty catalog is safe - `BattleHostImpl::ui_element` spawns
    /// nothing until a real catalog is wired. Set via
    /// [`legaia_engine_scene_host::scene_host::SceneHost::set_effect_catalog`].
    pub effect_catalog: vm::effect_vm::EffectCatalog,
    /// Dev-spawned synthetic effects ([`World::spawn_debug_effect`] /
    /// [`World::spawn_debug_effect_model`]) - engine-side visualization
    /// aids kept outside the retail effect pool, aged by
    /// [`World::tick_effects`] over a fixed budget.
    pub debug_effects: Vec<DebugEffect>,
    /// Field VM execution context. Live in `SceneMode::Field` and
    /// `SceneMode::Cutscene` (cutscenes are field scenes that suppress
    /// player input via context flags).
    pub field_ctx: FieldCtx,
    /// Field VM bytecode buffer. Engines load this from a scene's PROT
    /// asset bundle when entering a field scene; `field_pc` indexes it.
    pub field_bytecode: Vec<u8>,
    /// Current field-VM PC. Updated by `tick()` based on the StepResult.
    pub field_pc: usize,
    /// Move-VM globals: per-actor bytecode and buffer pools, the shared predicate / counter / slot-table words, scratchpad ramp targets and the per-tick outcomes.
    pub move_vm: MoveVmGlobals,
    /// Per-scene field terrain: walkability grid, map-region block, zone table, floor-height LUT, object cells, elevation overrides and the region / tile trackers.
    pub terrain: FieldTerrain,
    /// Player actor slot - when `Some(slot)`, ext sub-ops 0x06 / 0x07 / 0x2A
    /// / 0x36 / 0x39 read `actors[slot].move_state.world_{x,y,z}` as the
    /// player position. `None` falls back to the origin (default impl).
    pub player_actor_slot: Option<u8>,
    /// Player field-locomotion state: run / slow / precise-movement gates, step deltas, ledge hop, vertical settle, wall probes and the per-tick movement cues.
    pub locomotion: FieldLocomotion,
    /// Field NPC state: positions, headings, motions, ambient anims, dialog bindings and the solid / animate toggles.
    pub npcs: FieldNpcState,
    /// Engine behaviour toggles: the live gameplay loop, VM-driven dialogue, damage finish, monster targeting, select-attack option, flashing reduction and the entry pulse gate.
    pub toggles: WorldToggles,
    /// Party + save-game state: roster, active party and leader, money, inventory, ability masks, tactical arts, level-up tracking, banners, per-character save extensions and name entry.
    pub party: PartyState,
    /// Full-screen presentation state: fades, tints, the screen-effect widget host and the cinematic bars.
    pub presentation: ScreenFxState,
    /// DualShock rumble: the two motor words, their script ramps and the
    /// actuator payload this tick produced.
    pub rumble: WorldRumble,
    /// The field ripple's three scene words, their ramps and this frame's
    /// row warp ([`super::FieldRipple`]).
    pub field_ripple: super::FieldRipple,
    /// Story / system flag words: the retail flag arrays and the story-flag bit image the scripts test and set.
    pub flags: StoryFlagState,
    /// The field fog-particle pool (`_DAT_8007B7E0`) the ambient emitter
    /// spawns into and the render pass draws from - see
    /// [`legaia_engine_field::fog_particles`].
    pub fog: legaia_engine_field::fog_particles::FogPool,
    /// The field scene's static frame-cost inputs (`field_frame_cost`),
    /// installed at scene entry; `None` outside a field scene.
    pub field_cost_table: Option<super::field_frame_cost::FieldCostTable>,
    /// What a harness anchored the field frame-cost model by
    /// (`World::anchor_field_frame_cost`); `0` in play.
    pub field_cost_offset: i32,
    /// The outcome pricing's buffers (projected corners, posed vertices, a
    /// clip's bone outputs), reused frame to frame so the pricing allocates
    /// nothing (`field_deco_outcomes`).
    pub field_cost_scratch: std::cell::RefCell<super::field_frame_cost::FieldCostScratch>,
    /// [`Self::tick_field_npc_heights`]' slot list, reused frame to frame.
    pub field_npc_height_scratch: Vec<(u8, (i16, i16))>,
    /// The buffer `walk_battle_node_hits` copies the earlier seats' headings
    /// into, kept so a seat's hit walk allocates nothing. No state: filled
    /// and read inside the one call.
    pub battle_heading_scratch: Vec<u16>,
    /// The re-staged models the frame-cost model has walked, by live model
    /// id (`World::field_live_model_cost`); emptied with the scene's bank and
    /// cost table.
    pub field_cost_live_models: std::cell::RefCell<
        std::collections::BTreeMap<
            i16,
            Option<std::sync::Arc<super::field_frame_cost::LiveModelCost>>,
        >,
    >,
    /// The field frame cost in force is the model's (`World::price_field_frame`),
    /// so a mode it does not price drops it.
    pub field_cost_priced: bool,
    /// The priced frame was priced as a CD-XA read loads it
    /// (`World::field_xa_polled_cost`); a clip the frame's own scripts start
    /// stretches it after the fact (`World::stretch_frame_for_xa_start`).
    pub field_cost_xa_loaded: bool,
    /// The priced frame's work before any CD-XA load
    /// ([`Self::field_cost_xa_loaded`]).
    pub field_cost_work: i32,
    /// The frame in flight was priced as it opened and is owed its re-price
    /// off its own draw (`World::reprice_field_frame_in_flight`).
    pub field_cost_reprice_due: bool,
    /// The CLUT-cell cycler uploads the frame in flight was priced with as
    /// it opened (calls, texels, zero texels, achromatic texels): a count of what the frame's
    /// own tick uploads, which the re-price keeps.
    pub field_cost_open_cyclers: (u32, u32, u32, u32, u32, Option<u32>),
    /// The price being taken is the re-price of a frame whose own tick has
    /// run ([`World::field_frame_price_now`]).
    pub field_cost_repricing: bool,
    /// The CD-XA read's vsyncs left as the field frame in flight opened
    /// (`AudioState::field_xa_busy_frames` at its opening price), and that
    /// count while the frame is re-priced a vsync on
    /// (`World::reprice_field_frame_in_flight`): the stop watch's `Pause`
    /// falls that far into the frame, whichever vsync prices it.
    pub field_cost_open_xa_left: u16,
    /// The ramp pool's walk as the field frame in flight opened, in cycles
    /// (`World::field_ramp_walk_cycles`): a ramp its own scripts install
    /// takes its first visit on the next frame.
    pub field_cost_open_ramp_walk: u32,
    /// See [`Self::field_cost_open_xa_left`]; `Some` only inside a re-price.
    pub field_cost_xa_left_open: Option<u16>,
    /// The cycles of the one-off tick work owed to the frame in flight's
    /// price (`FieldFrameFeatures::event_cycles`): the mid-scene camera
    /// re-centres its scripts ran (`World::note_field_recentre`) and the BGM
    /// swap's install (`World::tick_bgm_swap`).
    pub field_cost_event_cycles: u32,
    /// The GPU's wait over the table the field frame in flight is linking,
    /// and over the one before it, which the frame waits out, in hblanks
    /// ([`WorldToggles::field_console_frame_cost`]).
    pub field_table_built: u16,
    pub field_table_wait: u16,
    /// What the newest field price was made of, for a film to set beside
    /// retail's passes. Nothing in the game reads it.
    pub field_cost_last_priced: Option<super::field_frame_cost::FieldFrameFeatures>,
    /// The frame in flight's scripts closed a sound source
    /// (`World::note_field_frame_vsync_wait`): its `VSync(0)` holds the
    /// frame one vblank longer.
    pub field_cost_vsync_wait: bool,
    /// The host built the field party HUD's panel on the frame in flight
    /// (`World::note_field_hud_drawn`): the readout `FUN_801D0D38` builds
    /// inside the player's tick once its idle countdown runs out.
    pub field_cost_hud_drawn: bool,
    /// The note-ons the score's calc keyed in the vblank that opened the vsync
    /// in progress (`World::score_vsync_note_ons`), taken off
    /// [`Self::score_vsync_pending`] as the tick starts.
    pub score_vsync_note_ons: u8,
    /// The note-ons of the vblank before ([`Self::score_vsync_note_ons`] of
    /// the last tick): their voices are flushed to the SPU in this one's calc
    /// (`FUN_80065BAC`).
    pub score_prev_vsync_note_ons: u8,
    /// The tones the calc keyed past each note-on's first, by the same
    /// three vblanks (`ScoreEvents::extra_layers`): the vsync about to
    /// tick, the one in progress, the one before. The flush writes a voice a
    /// tone, so the vblank before's count joins its note-ons there
    /// (`WorldToggles::field_cost_score_flush_voices`).
    pub score_vsync_layers_pending: u8,
    /// The voices the score's records own (`World::note_score_voices`).
    pub score_voices: u8,
    pub score_vsync_layers: u8,
    pub score_prev_vsync_layers: u8,
    /// What the host's sequencer counted for the vsync about to tick
    /// (`World::note_score_vsync`).
    pub score_vsync_pending: u8,
    /// The world ticks run, the clock [`Self::score_blanks`] is stamped on.
    pub score_tick: u64,
    /// The score calc's cycles over a quiet vblank for the vblank that opens
    /// the vsync about to tick and the three after it
    /// (`World::note_score_blank_cycles`), taken as the tick starts.
    pub score_blanks_pending: Option<super::ScoreBlanks>,
    /// [`Self::score_blanks_pending`] as the tick in progress took it, with
    /// the [`Self::score_tick`] its first entry's vblank opened.
    pub score_blanks: Option<(u64, super::ScoreBlanks)>,
    /// The score calc's cycles for the channel volume / pan changes and
    /// pitch bends of the vblank that opens the next vsync
    /// (`World::note_score_vsync_events`), taken as the tick starts.
    pub score_vsync_events_pending: u32,
    /// [`Self::score_vsync_events_pending`] of the vsync in progress.
    pub score_vsync_event_cycles: u32,
    /// The hblanks the game frame in flight's opening vblank held its start
    /// back by: the score's note-ons that vblank keyed
    /// (`World::delay_frame_for_opening_score`). Its wall length counts
    /// them; its ring sample does not.
    /// In hblanks x 100.
    pub field_cost_open_delay_x100: i64,
    /// The frame in flight's price in hblanks x 100, of which the clock's
    /// `frame_cost` holds the whole part.
    pub field_cost_exact_x100: i64,
    /// The vblanks the frame in flight's time takes the interrupt of.
    pub field_cost_vblanks: u16,
    /// A harness seat, `None` in play. A film running on a recording's own
    /// frames sets it ahead of every tick, in place of the frame-cost
    /// model's wait ([`World::opens_game_frame`]).
    pub seated_frame: Option<SeatedFrame>,
    /// The render dispatcher's scratch block `*(0x8007B85C) + 0x5DC00` as the
    /// last drawn frame's default-arm builds left it
    /// (`World::commit_default_arm_scratch`): a stale-UV texture mode reads
    /// it back.
    pub default_arm_scratch: legaia_engine_effects::effect_default_arm::DefaultArmScratch,
    /// The GPU's wait over the field table the host drew last, in hblanks
    /// (`World::note_drawn_table_cost`), which a field frame's price takes
    /// the larger of while `WorldToggles::field_gpu_cost_step` is up. `None`
    /// before the first such frame of a scene.
    pub field_drawn_table_cost: Option<u16>,
    /// The volumetric ground-fog **enhancement** (not retail): a drifting
    /// mist bank the moving actors part, stepped once per tick while
    /// [`WorldToggles::volumetric_fog`] is raised - see
    /// [`legaia_render_kernels::fog_volume`].
    pub fog_volume: legaia_render_kernels::fog_volume::FogVolume,
    /// Field script actors: op `0x43` scripted arcs and the NPC height
    /// channel they write, and op `0x34` sub-1 attached lights.
    pub script_actors: FieldScriptActorState,

    /// PRNG state consumed by every VM that calls `host.rng()`. Default uses
    /// a deterministic LCG so tests are reproducible.
    pub rng_state: u32,

    /// The word the next New Game starts on: what retail's generator holds
    /// while the title is up. Retail never reseeds it and the title draws
    /// nothing, so it is the power-on word
    /// ([`legaia_engine_system::rand::BIOS_RAND_POWER_ON`]) until a game has
    /// run, and where that game left the stream after it
    /// ([`Self::hold_title_rand`]). `None` while a game runs. Kept apart from
    /// [`Self::rng_state`] because a host may tick a scene behind its title.
    pub title_rand: Option<u32>,
    /// A game ran before the title that is up ([`Self::hold_title_rand`]):
    /// its VRAM is still in the console. Down at a cold title, where whatever
    /// the host runs behind the menu was never on one.
    pub game_behind_title: bool,

    /// The sine view of retail's one SCUS trig table, the table
    /// `_DAT_8007B81C` points at (`0x80070A2C`, installed at boot by
    /// `FUN_80026BE0`): `0x1000` entries of `trunc(sin(i * 2pi / 4096) *
    /// 4096)`. Read by move-VM op `0x03` (the X term) and the world-map
    /// horizon emitter `FUN_801D7EA0`. Filled by [`World::new`] from
    /// [`legaia_engine_system::rotation_lut::retail_rotation_lut`], byte-exact
    /// with the disc table.
    pub sin_lut: Vec<i16>,
    /// The cosine view, `_DAT_8007B7F8` = the same table `+0x400` entries
    /// on. Read by move-VM op `0x03` (the Z term).
    pub cos_lut: Vec<i16>,

    /// The object-effect parameter table at `0x80083FF8` (boot-seeded;
    /// move-VM ext `0x17..0x1A` write it): what a raised `actor[+0x42]`
    /// draws under ([`legaia_engine_effects::object_effect`]).
    pub object_effect: legaia_engine_effects::object_effect::ObjectEffectTable,

    /// Live battle session state: per-seat stat arrays, command / submenu sessions, flow + round state, tutorial, intro transition, escape timer, buffs, hit / effect queues and the end-of-battle latches.
    pub battle: BattleState,

    /// The smooth battle camera's draw-side record ([`BattlePresent`]): the
    /// state the last battle frame closed on beside the live one. Written by
    /// [`World::observe_battle_present`] alone, read by the draw accessors
    /// alone ([`World::battle_draw_pose`], [`World::battle_draw_root`]).
    pub battle_present: BattlePresent,

    /// The smooth field actors' draw-side record ([`FieldPresent`]): the
    /// bodies the last game frame closed on beside the live ones. Written by
    /// [`World::observe_field_present`] alone, read by the draw accessors
    /// alone ([`World::field_draw_root`], [`World::field_npc_drawn_pose`]).
    pub field_present: FieldPresent,

    /// Field camera rig: the saved camera snapshot, scene offset + ease, shake amplitude and the zone-ramp register file.
    pub camera: CameraRig,

    /// Audio-side state: BGM selection and resume, the SFX cue / delay slots, sound-bank handshakes and the battle SFX / XA / shout cue queues.
    pub audio: AudioState,

    /// Disc-parsed static tables installed at boot / scene load (items, spells, arts, monsters, formations, move power, equipment, thresholds, CDNAME map).
    pub tables: DiscTables,

    /// Field-VM execution state beyond the main context: per-record channels, helper contexts, spawn requests, the op-0x49 submode block / screen, eased moves and the entry / free-roam latches.
    pub field_vm: FieldVmState,

    /// Pending field-VM scene transition (`scene_transition(map_id)` was
    /// called this frame). Drained by [`legaia_engine_scene_host::scene_host::SceneHost::tick`]:
    /// when `Some(map_id)`, the host resolves the map id to a scene name,
    /// loads it, and reinitialises the field VM. `None` between transitions.
    pub pending_scene_transition: Option<u8>,

    /// Pending **named** scene transition (field-VM op `0x3F`, the named
    /// scene-change). When `Some`, the op carried the destination scene name
    /// inline (no map-id resolver needed); [`legaia_engine_scene_host::scene_host::SceneHost::tick`]
    /// drains it and loads that scene directly. Fields: `(scene, entry_x,
    /// entry_z)` - the entry-tile bytes are kept for future destination
    /// spawn-point wiring. `None` between transitions.
    pub pending_named_scene_transition: Option<(String, u8, u8, u8)>,

    /// A scene change parked behind the streaming actor's `0x46`-frame
    /// countdown (`FUN_80021934`); the departing scene keeps ticking until
    /// [`legaia_engine_scene_host::scene_host::SceneHost::tick`] commits it. `None` between
    /// transitions.
    pub scene_transition_hold:
        Option<legaia_engine_field::scene_transition_actor::SceneTransitionHold>,

    /// Vsyncs left of a field MAIN INIT hold after a committed scene change:
    /// the scene is loaded, nothing of it runs, and the frame stays black.
    /// Armed under the credits latch
    /// ([`crate::world::AudioState::credits_latch`],
    /// [`legaia_engine_system::mode_entry_init::CREDITS_FIELD_INIT_HOLD_VSYNCS`])
    /// and, with [`crate::world::WorldToggles::skip_load_holds`] off, behind
    /// every door
    /// ([`legaia_engine_system::mode_entry_init::door_field_init_hold_vsyncs`]).
    pub field_init_hold: u16,
    /// The [`Self::field_init_hold`] in force is a door's: the tick after it
    /// runs out opens a game frame at once
    /// ([`Self::open_game_frame_after_field_init`]).
    pub field_init_hold_opens_frame: bool,
    /// Vsyncs of the [`Self::field_init_hold`] in force left once its track is
    /// attached: the side-band bank's read, whose length is the drive's
    /// ([`legaia_engine_system::mode_entry_init::field_init_track_settled`]).
    pub field_init_side_band: u16,
    /// Retail's player pack is not resident: a menu-overlay screen has run
    /// since the last field init, and the next door's reads it again
    /// ([`legaia_engine_system::mode_entry_init::DOOR_FIELD_INIT_PLAYER_PACK_VSYNCS`],
    /// the word `0x8007B9C4` at `0`).
    pub player_pack_dropped: bool,
    /// The title's `LaunchFade` / `LaunchGame` frames a New Game runs before
    /// its field MAIN INIT ([`legaia_engine_system::mode_entry_init::LaunchFade`]):
    /// the opening scene is loaded, nothing of it runs and the frame is black
    /// until it hands over to [`Self::field_init_hold`].
    pub launch_fade: Option<legaia_engine_system::mode_entry_init::LaunchFade>,
    /// The MAN installer's boot latch `DAT_8007B71C`: raised by the boot's
    /// core reset (`FUN_8001DCF8`, retail leg), spent by the next scene load,
    /// which raises flag [`super::narration::MAN_LOAD_FIRST_SCENE_FLAG`]
    /// ([`World::man_load_entry_flags`]). The port raises it where a run
    /// leaves the title: a New Game ([`World::begin_new_game`]) and a card
    /// load.
    pub man_load_boot_latch: bool,
    /// Games begun on this world: one up at a New Game
    /// ([`Self::begin_new_game`]) and at a card load. What a host shows once a
    /// game asks it.
    pub games_begun: u32,
    /// What the last scene load wrote to flag
    /// [`super::narration::MAN_LOAD_FIRST_SCENE_FLAG`], for a card load
    /// that re-applies the save's bank over the landing
    /// ([`World::reapply_man_load_entry_flags`]).
    pub man_load_first_scene: bool,

    /// Cutscene presentation state: narration, timeline, caption / card / balloon overlays, FMV handoff and the opening-chain latches.
    pub cutscene: CutsceneState,

    /// Random / scripted encounter state: the per-scene encounter session, the scripted-encounter arm and the roll gates.
    pub encounters: EncounterState,

    /// Field-VM side-effects emitted this frame. Engines drain after
    /// [`World::tick`] to dispatch BGM, dialog, money, party, camera, etc.
    /// Mirror of the `FieldHost` callbacks - see [`FieldEvent`] for the
    /// per-variant citation.
    ///
    /// [`FieldEvent`]: legaia_engine_field::field_events::FieldEvent
    pub pending_field_events: Vec<FieldEvent>,

    /// Pending actor-spawn requests emitted by field-VM op `0x4C 0x80`
    /// (the actor allocator). Each entry is one child-actor's bytecode
    /// stream, split out of the parent script's `tail` via the retail
    /// `FUN_8003CA38` packet-length walker. Engines drain this through
    /// [`Self::drain_actor_spawns`] after [`Self::tick`] and route each
    /// record into their own actor pool - the retail engine mallocs a
    /// per-actor vertex pool and stores the record pointer at
    /// `actor[+0x90]`; the port leaves that policy to the
    /// engine that consumes the request.
    pub pending_actor_spawns: Vec<Vec<u8>>,

    /// Battle action state machine side-effects emitted this frame.
    /// Engines drain after [`World::tick`] to dispatch poses, UI elements,
    /// damage, screen-shake, etc. See [`BattleEvent`] for the per-variant
    /// citation.
    ///
    /// [`BattleEvent`]: legaia_engine_battle::battle_events::BattleEvent
    pub pending_battle_events: Vec<BattleEvent>,

    /// Field dialogue state: the simplified dialog panel, the inline field-VM dialogue runner and the interact / talk latches.
    pub dialog: DialogState,

    /// Field props + triggers: prop colliders and bank, walk-touch records, the scene's move-VM stager tables, boss stagers, live field effects and the resolved cold spawn.
    pub props: FieldPropState,

    /// Frame counter incremented every [`World::tick`].
    pub frame: u64,

    /// Per-frame pad / stick input snapshot. Hosts call
    /// [`World::set_pad`] (or write directly via `input.set_pad`) before
    /// each [`World::tick`]; subsystems that consume input read it from
    /// here. Default-constructed [`InputState`] = no buttons held.
    ///
    /// Consumed in the world-tick path by: field free-movement locomotion
    /// ([`Self::step_field_locomotion`]), the tile-board walk SM
    /// (`Self::tick_tile_board`), the world-map controller
    /// ([`Self::enter_world_map`]), and the field-VM dialog-advance poll.
    /// Hosts that drive a scripted timeline (`legaia-engine replay`, the
    /// v0.1 playthrough oracle) thread recorded `j-replay-v1` pad events
    /// here via [`Self::set_pad`] before each tick. Menu navigation still
    /// runs through the host-side `play-window` loop.
    pub input: input::InputState,
    /// The retail pad pipeline ([`crate::world::pad_latency`]).
    pub pad_latency: crate::world::pad_latency::PadLatency,

    /// Overworld state: the world-map controller, its entity state machines and the encounter / region trackers.
    pub world_map: WorldMapState,

    /// Tile-board grid-mode state (the op-0x49 puzzle board, not town locomotion).
    pub board: TileBoardState,

    /// Minigame sessions (dance, fishing, slot machine, Baka Fighter, Muscle Dome) plus the casino coin / point-card wallet.
    pub minigames: MinigameState,
    /// The Muscle Dome's saved party window: the arena copies the `0x2000`-byte
    /// SC block out on a contest's first entry (`0x801CEB80`) and back over the
    /// live one at settlement (`0x801D0FDC`). `None` with no contest open.
    pub muscle_saved_party: Option<
        Box<(
            legaia_save::Party,
            legaia_engine_menus::item_bag::ItemBag,
            i32,
        )>,
    >,
    /// The active expansion pack and its runtime state; inert with no pack
    /// loaded. See [`legaia_engine_expansion::ExpansionState`].
    pub expansion: legaia_engine_expansion::ExpansionState,
    /// The run rules the run plays under (retail by default). See
    /// [`crate::world::run_rules`].
    pub run_rules: crate::world::run_rules::RunRulesState,

    /// Seru capture + magic-learning state: the capture log and registry, this battle's captures, shiny rolls and magic level-ups.
    pub seru: SeruState,

    /// Frame clock: the adaptive frame-step factor and its telemetry, the vsync accumulators, the sim-tick / display-frame counters and play time.
    pub clock: FrameClock,

    /// Town shop + prize-exchange session state (the gold shop and the casino / fishing prize counter).
    pub shops: ShopState,

    /// Pause-menu runtime state: disc-parsed text / widget tables and the pending warp / escape requests.
    pub menu: MenuState,

    /// CDNAME label of the active scene, if any. Set by
    /// [`World::set_active_scene_label`] on scene-load and consumed by
    /// engine-side helpers ([`World::install_encounter_for_scene`] reads
    /// this when it's called with the empty string, the encounter HUD
    /// surfaces it for diagnostics, etc.). Empty when no scene is loaded.
    pub active_scene_label: String,

    /// VDF ("set_mime", asset type `0x07`) buffer for the active scene.
    /// Layout `[u32 count][u32 byte_offsets[count]][body...]` mirrors the
    /// retail `DAT_8007B7DC` buffer the asset-dispatcher case 7 builds
    /// (`docs/subsystems/script-vm-menuctrl.md`, "What the `0x4C 0xD8`
    /// spawner builds"). The buffer holds the spawnable actor templates the field
    /// VM's `0x4C 0xD8` opcode resolves via [`World::vdf_record_bytes`].
    ///
    /// `None` when no scene is loaded or the scene carries no VDF chunk
    /// (most utility / cutscene scenes don't). Populated by
    /// [`legaia_engine_scene_host::scene_host::SceneHost::enter_field_scene`] from the first
    /// asset-type-7 chunk found in the scene's streaming entries.
    pub vdf_buffer: Option<Vec<u8>>,

    /// Global TMD-pointer pool indexed by `tmd_idx`. Mirrors retail
    /// `DAT_8007C018` (the 143-entry homogeneous TMD pointer table in
    /// steady-state).
    /// `None` at indices the active loader chain hasn't populated; the
    /// vector grows on demand through [`Self::set_global_tmd`].
    ///
    /// Seeded by [`legaia_engine_scene_host::scene_host::SceneHost::enter_field_scene`] with the
    /// 5 character-mesh TMDs from PROT 0874 section 0 (byte-equal to a
    /// Drake post-warp RAM snapshot). Producers of the
    /// other 138 kingdom-derived entries are not yet pinned; those slots
    /// stay `None` until the full chain lands.
    ///
    /// Read by the tile-board install's allocator. The field-VM `0x4C 0xD8`
    /// hook resolves through [`Self::field_scene_bank`] instead: its operand
    /// is a scene-bank index ([`Self::field_pool_tmd`]).
    pub global_tmd_pool: Vec<Option<Arc<GlobalTmd>>>,

    /// The **player bank** a `model >= 0xF0` field placement resolves
    /// against: the five PROT 0874 §0 meshes (Vahn / Noa / Gala / save
    /// crystal / aux), kept apart from [`Self::global_tmd_pool`] because the
    /// engine keeps the battle effect-model library resident over that
    /// pool's slots `[3..=32]`, which retail only loads at battle init. A
    /// field frame's save crystal (`0xF3`) and aux prop (`0xF4`) are §0
    /// meshes - a retail `conc_field_card_boot` capture draws the 3-object
    /// crystal for its actor's `+0x64 = 3` - so reading them out of the
    /// shared pool drew an effect model (or nothing) in their place.
    /// Seeded with the pool head by the scene host.
    // REF: FUN_8001E890 (the field head registration), FUN_8003A1E4
    pub field_head_pool: Vec<Option<Arc<GlobalTmd>>>,

    /// The current field scene's **model bank**: pool slots
    /// `legaia_engine_scene::model_bank::SCENE_BANK_BASE..` of retail `DAT_8007C018`, in
    /// registration order (index `i` = pool slot `5 + i`). Installed by
    /// [`legaia_engine_scene_host::scene_host::SceneHost::enter_field_scene`] from its
    /// [`legaia_engine_scene::model_bank::SceneModelBank`]; read by
    /// [`Self::field_pool_tmd`]. Distinct from [`Self::global_tmd_pool`],
    /// which the engine seeds with the battle effect-model library - the two
    /// are the same retail table at different times, and a field operand
    /// must not resolve against the battle half.
    pub field_scene_bank: Vec<Option<Arc<GlobalTmd>>>,

    /// Summon / cast-module / move-FX scene-graph state: the active summon scene, the cast stager and phase bytes, and the move-effect spawns and trails.
    pub casting: CastFxState,

    /// The turn the initiative pick made ahead of its dispatch: the round
    /// start's pick and a picked monster's decided action
    /// ([`crate::world::battle::ParkedTurn`]).
    pub parked_turn: crate::world::battle::ParkedTurn,

    /// Field ambient animation state: the CLUT-walk / CLUT-cell cyclers, VDF pulse, script VRAM moves and their vsync accumulators.
    pub ambient: AmbientFxState,

    /// The scene control block `_DAT_801C6EA4` (`0x64` bytes), re-allocated
    /// and reset on every scene load.
    ///
    /// REF: FUN_8003A024
    pub scene_control_block: legaia_engine_system::scus_leaf_kernels::SceneControlBlockReset,

    /// The system flags the active scene's own field-VM records SET on
    /// their way into a `3E FF <row>` scripted battle entry, each paired
    /// with that row ([`legaia_engine_field::man_field_scripts::BattleEntryArm`]), read
    /// off the MAN when the scene's carriers are installed. The disc-side
    /// evidence a direct `--battle <row>` entry consults to replay the arm
    /// the row's own record raises ([`World::replay_scripted_battle_arm`]).
    pub scene_battle_entry_arms: Vec<legaia_engine_field::man_field_scripts::BattleEntryArm>,

    /// The op-`0x35` BGM words the active scene's records run on their way
    /// into a `3E FF <row>` scripted battle entry
    /// ([`legaia_engine_field::man_field_scripts::BattleEntryScore`]), read off the MAN
    /// beside [`Self::scene_battle_entry_arms`]. A direct `--battle <row>`
    /// entry replays them ([`World::replay_scripted_battle_score`]), so the
    /// fight plays the theme its event started.
    pub scene_battle_entry_scores: Vec<legaia_engine_field::man_field_scripts::BattleEntryScore>,

    /// Set when a battle resolves to [`BattleEndCause::PartyWipe`]. Hosts
    /// read it to raise their defeat state (native
    /// `BootUiState::GameOver`, the browser's game-over overlay) and clear it
    /// when the player picks an outcome.
    pub game_over: bool,

    /// Set by [`World::finish_battle`]'s party-wipe arm: the field restore
    /// (actor table, scene mode, step tracking) is deferred so hosts hold the
    /// final battle frame through the game-over hand-off, mirroring retail's
    /// frozen frame while mode 22 CARD INIT streams the menu overlay. Cleared
    /// by [`World::resolve_game_over_hold`], which performs the deferred
    /// restore - hosts call it when their `GameOverSession` resolves.
    pub game_over_hold: bool,

    /// Field state captured at the `Field -> Battle` transition so the live
    /// loop can restore it on victory. The retail engine re-enters the field
    /// scene from scratch; the port's loop snapshots the actor table +
    /// player slot instead. `None` outside battle. Managed by the live loop;
    /// hosts read [`Self::mode`] / [`legaia_engine_battle_loop::battle_state::BattleState::active_formation`] instead.
    pub field_return: Option<FieldReturnState>,

    /// Field-scene carrier entities: the per-entity FUN_801DA51C state machines ticked in field scenes and their battle / engage handoffs.
    pub carriers: FieldCarrierState,
}

/// The story-twin scenes a free-roam picker entry stages at their canonical
/// visit, with the system flags each one seeds
/// ([`World::seed_free_roam_story_baseline`]). A twin is a scene the game
/// only enters once a story event has run - the event's flag is part of what
/// the scene *is*, so a picker visit without it shows a world no playthrough
/// can reach.
///
/// - `town0b`: Rim Elm under attack, entered only through `MV2.STR`'s
///   hand-off (`fmv_id 1`). `town01`'s attack timeline (`P2[25]`) raises
///   `0x147` as its first instruction and ends on the FMV trigger, so the
///   scene always arrives with the flag set and `0x141` still clear. Its
///   entry script (`P1[0]` `+0xC7..+0xFE`) keys the attack presentation on
///   exactly that pair: the subtractive night tint `34 01 30 30 00 14`, the
///   attack theme `35 DA 07 01` (global 2010, replacing the Rim Elm theme the
///   script opened with) - and the same `0x147` seats the gate rubble and
///   parks the intact wall. Every retail `town0b` state carries `0x147` set,
///   `0x141` clear and `0x8007BAC8 = 2010`.
/// - `town0c`: post-Mist Rim Elm - `0x147` seats the blown-gate rubble and
///   `0x141` cuts the doorway open (the gate script tests both).
/// - `bubu1` / `nilboa2`: thawed Buma and its Nilboa twin. `map03`'s doors
///   pick them over `bubu2` / `nilboa` only while `0x378` is set (`P2[2]` /
///   `P2[3]`, `SysFlag.Test 0x378`), and the thaw that leads into them sets
///   `0x51F` (`P2[12]`, its only setter, before its `SceneChange` into
///   `bubu1`) and `0x378` (`P2[15]`, before its `SceneChange` into
///   `nilboa2`). `0x51F` is also the flag the Mist's fog-pool regions in
///   both scenes key on (MAN section 4, `+9..+10`; set = off under op
///   `4C C1`) - every region of `bubu1`, the scene-wide one of `nilboa2` -
///   so a cold entry drew the frozen town's Mist over the thawed one. Every
///   retail card save carries the two flags together.
pub const FREE_ROAM_TWIN_SEEDS: &[(&str, &[u16])] = &[
    ("town0b", &[0x147]),
    ("town0c", &[0x147, 0x141]),
    ("bubu1", &[0x378, 0x51F]),
    ("nilboa2", &[0x378, 0x51F]),
];

/// Rim Elm's two departure flags: `0x147`, the Mist attack (raised by
/// `town01`'s attack timeline `P2[25]`), and `0x141`, the village Genesis
/// Tree revived (raised by the elder's talk `town0b` `P1[55]` as the party
/// leaves for `map01`). No shipped script clears either outside the
/// developer flag-controller records, so every visit past the departure -
/// the whole overworld and every scene beyond Rim Elm - carries both.
///
/// A free-roam pick raises them for every scene but the pre-departure ones
/// ([`PRE_DEPARTURE_PICKS`]). Retail's door back into the village is
/// `map01` `P2[0]`, a `SceneChange` into `town0c` with no flag test, and
/// `town0c`'s tree (`P1[41]`) spawns in the hide box and runs into the
/// plaza (`4C 51 20 5D`) only while `0x141` is set: a pick anywhere else
/// that left the flags clear walked the party into a village with no tree
/// and the south gate sealed behind them.
pub const RIM_ELM_DEPARTURE_FLAGS: [u16; 2] = [0x147, 0x141];

/// The scenes a free-roam pick stages before Rim Elm's departure
/// ([`RIM_ELM_DEPARTURE_FLAGS`] not raised): the opening (`opdeene`,
/// `opstati`), the village before the Mist (`town01`, whose withered tree
/// `P1[50]` runs into the plaza only while `0x141` is clear) and the village
/// under attack (`town0b`, which seeds `0x147` alone through
/// [`FREE_ROAM_TWIN_SEEDS`]).
pub const PRE_DEPARTURE_PICKS: &[&str] = &["opdeene", "opstati", "town01", "town0b"];

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    /// Build a fresh world with `MAX_ACTORS` empty slots.
    pub fn new() -> Self {
        Self {
            mode: SceneMode::default(),
            actors: (0..MAX_ACTORS).map(|_| Actor::new()).collect(),
            battle_ctx: BattleActionCtx::new(),
            effect_pool: Box::new(Pool::new()),
            effect_pool_spare: None,
            effect_walk_priced: vm::effect_vm::WalkWork::default(),
            effect_walk_noted: None,
            effect_catalog: vm::effect_vm::EffectCatalog::default(),
            debug_effects: Vec::new(),
            field_ctx: FieldCtx::default(),
            field_bytecode: Vec::new(),
            field_pc: 0,
            move_vm: MoveVmGlobals::new(),
            terrain: FieldTerrain::new(),
            player_actor_slot: None,
            cutscene: CutsceneState::new(),
            locomotion: FieldLocomotion::new(),
            npcs: FieldNpcState::new(),
            toggles: WorldToggles::new(),
            party: PartyState::new(),
            presentation: ScreenFxState::new(),
            rumble: WorldRumble::default(),
            field_ripple: Default::default(),
            flags: StoryFlagState::new(),
            fog: legaia_engine_field::fog_particles::FogPool::new(),
            field_cost_table: None,
            field_cost_offset: 0,
            field_cost_scratch: Default::default(),
            field_npc_height_scratch: Vec::new(),
            battle_heading_scratch: Vec::new(),
            field_cost_live_models: Default::default(),
            field_drawn_table_cost: None,
            field_cost_priced: false,
            field_cost_xa_loaded: false,
            field_cost_reprice_due: false,
            field_cost_open_cyclers: (0, 0, 0, 0, 0, None),
            field_cost_repricing: false,
            field_cost_open_xa_left: 0,
            field_cost_open_ramp_walk: 0,
            field_cost_xa_left_open: None,
            field_cost_event_cycles: 0,
            field_table_built: 0,
            field_table_wait: 0,
            field_cost_last_priced: None,
            field_cost_vsync_wait: false,
            field_cost_hud_drawn: false,
            score_vsync_note_ons: 0,
            score_prev_vsync_note_ons: 0,
            score_vsync_layers_pending: 0,
            score_voices: 0,
            score_vsync_layers: 0,
            score_prev_vsync_layers: 0,
            score_vsync_pending: 0,
            score_tick: 0,
            score_blanks_pending: None,
            score_blanks: None,
            score_vsync_events_pending: 0,
            score_vsync_event_cycles: 0,
            field_cost_open_delay_x100: 0,
            field_cost_exact_x100: 0,
            field_cost_vblanks: 0,
            seated_frame: None,
            default_arm_scratch: Default::default(),
            field_cost_work: 0,
            fog_volume: legaia_render_kernels::fog_volume::FogVolume::new(),
            script_actors: FieldScriptActorState::default(),
            rng_state: 0x1234_5678,
            title_rand: Some(legaia_engine_system::rand::BIOS_RAND_POWER_ON),
            game_behind_title: false,
            casting: CastFxState::new(),
            parked_turn: Default::default(),
            sin_lut: legaia_engine_system::rotation_lut::retail_rotation_lut()
                .sin_table()
                .to_vec(),
            cos_lut: legaia_engine_system::rotation_lut::retail_rotation_lut()
                .cos_table()
                .to_vec(),
            object_effect: legaia_engine_effects::object_effect::ObjectEffectTable::boot(),
            battle: BattleState::new(),
            battle_present: BattlePresent::default(),
            field_present: FieldPresent::default(),
            camera: CameraRig::new(),
            audio: AudioState::new(),
            field_vm: FieldVmState::new(),
            pending_scene_transition: None,
            pending_named_scene_transition: None,
            scene_transition_hold: None,
            field_init_hold: 0,
            field_init_hold_opens_frame: false,
            field_init_side_band:
                legaia_engine_system::mode_entry_init::DOOR_FIELD_INIT_SIDE_BAND_READ_VSYNCS,
            player_pack_dropped: false,
            launch_fade: None,
            man_load_boot_latch: false,
            games_begun: 0,
            man_load_first_scene: false,
            encounters: EncounterState::new(),
            pending_field_events: Vec::new(),
            pending_actor_spawns: Vec::new(),
            pending_battle_events: Vec::new(),
            dialog: DialogState::new(),
            props: FieldPropState::new(),
            frame: 0,
            input: input::InputState::default(),
            pad_latency: Default::default(),
            world_map: WorldMapState::new(),
            board: TileBoardState::new(),
            minigames: MinigameState::new(),
            muscle_saved_party: None,
            expansion: legaia_engine_expansion::ExpansionState::default(),
            run_rules: Default::default(),
            tables: DiscTables::new(),
            seru: SeruState::new(),
            clock: FrameClock::new(),
            ambient: AmbientFxState::new(),
            scene_control_block: legaia_engine_system::scus_leaf_kernels::SCENE_CONTROL_BLOCK_RESET,
            shops: ShopState::new(),
            menu: MenuState::new(),
            active_scene_label: String::new(),
            vdf_buffer: None,
            global_tmd_pool: Vec::new(),
            field_head_pool: Vec::new(),
            field_scene_bank: Vec::new(),
            scene_battle_entry_arms: Vec::new(),
            scene_battle_entry_scores: Vec::new(),
            game_over: false,
            game_over_hold: false,
            field_return: None,
            carriers: FieldCarrierState::new(),
        }
    }

    /// Establish a fresh-game slate and enter the field per-frame mode.
    ///
    /// This is the engine's analog of the retail title-screen NEW GAME
    /// transition. In retail, confirming NEW GAME writes the master
    /// game-mode word `_DAT_8007B83C = 2` (field INIT, `FUN_80025B64`),
    /// whose per-scene initializer `FUN_801D6704` loads the map and then
    /// hands off to mode 3 (field per-frame) by writing
    /// `_DAT_8007B83C = 3`. See `docs/subsystems/boot.md` ("New Game boot
    /// chain") and `crates/engine-title/src/title_overlay/state_layout.rs`
    /// (`MASTER_GAME_MODE_FIELD_LAUNCH` / `MASTER_GAME_MODE_FIELD_RUN`).
    ///
    /// Here that collapses to: clear the unambiguous new-game-owned state
    /// (story flags, money, inventory, and any pending transitions left
    /// over from a prior session) and set [`SceneMode::Field`] - the
    /// engine's mapping of master mode 3. Distinct from the Continue path,
    /// which instead hydrates the world from a save slot.
    ///
    /// Gold and the story-flag clear mirror the retail new-game data-init
    /// `FUN_80034A6C`: it zeroes the story-flag region and writes party gold
    /// (`_DAT_8008459C`) to a hardcoded [`NEW_GAME_STARTING_GOLD`] = 500. The
    /// starting party stats come from [`World::seed_starting_party`] (the
    /// `FUN_800560B4` template expansion `FUN_80034A6C` calls), which a caller
    /// with the disc's `SCUS_942.54` invokes right after this to drop Vahn into
    /// slot 0. Retail's front-end (`FUN_801DD35C`) goes title-menu -> fade ->
    /// `init_game` -> master-mode 2 (field) directly, with no narration or
    /// name-entry sub-mode; `init_game` sets the opening scene to `opdeene` (the
    /// prologue cutscene), which hands off to `town01` (Rim Elm). The opening
    /// narration and the name-entry screen ("Select your name." character grid)
    /// are downstream field/event/menu-overlay steps after the field launches,
    /// not modeled here yet; this seed just copies the template's default name
    /// (`Vahn`).
    /// Stage the world for a **free-roam picker entry** - the scene-picker /
    /// `--scene` paths that drop into a scene with no story behind them.
    /// Retail has no such entry: every visit arrives with the story state a
    /// playthrough accumulated, and scene scripts assume it. Two consequences
    /// a cold picker entry gets wrong, both repaired here:
    ///
    /// - **Entry-script BGM pauses park forever.** town01's entry script
    ///   starts the town theme then pauses it while flag `0x225` is clear
    ///   (the opening's silent dawn; `P1[0]` `+0x5D..+0x91`); retail's
    ///   opening records repair it with their own sub-9 starts, which a
    ///   picker visit never runs. [`crate::world::FieldVmState::free_roam_staging`] lets the BGM
    ///   host arm drop a pause issued inside the entry window (see
    ///   `op35_bgm` in `vm_hosts`).
    /// - **Story-twin scenes present the wrong world event.** `town0c` is
    ///   post-Mist Rim Elm: flag `0x147` seats the blown-gate rock debris
    ///   and parks the intact wall/doorway pieces (the same records exist in
    ///   `town01` - the flag decides, not the scene). Thawed Buma (`bubu1`)
    ///   drew the frozen town's Mist: its fog-pool regions key on the thaw
    ///   flag. The curated per-scene seeds in [`FREE_ROAM_TWIN_SEEDS`] stage
    ///   each twin at its canonical visit.
    ///
    /// # The south gate takes TWO flags, not one
    ///
    /// Rim Elm's south gate is cut open by the gate object's bind script
    /// (`town01`/`town0c` `P0[20]`, bound to the object at tile `(23, 43)` by
    /// the `.MAP` gate-0 kind-1 trigger and run by the scene-init bind
    /// prologue `FUN_8003A55C`). It makes three unconditional `4C 70` clears
    /// and then branches on **`0x147` (327) and `0x141` (321) together**; only
    /// the both-set arm runs `4C 70 18 2D 19 2E` (cols 24..25, rows 46..47),
    /// which cuts collision-grid row 47 and opens the doorway. Cold = sealed;
    /// `0x147` alone = still blocked, just further north; both = open at cols
    /// 24/25 with col 26 correctly still walled.
    ///
    /// So `town0c` seeds both. Seeding `0x147` on its own produced a staged
    /// world no playthrough can reach - the rubble of a blown gate in front of
    /// a doorway you cannot walk through.
    ///
    /// `town01` deliberately seeds **neither**. `0x147` is the same flag that
    /// seats the rock debris, and pre-Mist Rim Elm's authored appearance is
    /// rocks hidden / doorway intact / gate shut - which is exactly what the
    /// cold-entry oracles pin (`field_object_visibility_disc.rs` asserts
    /// `P0[18..21]` are story-hidden while `0x147` is clear, and
    /// `free_roam_staging_disc.rs` asserts picking `town01` after `town0c`
    /// re-hides them). A "usable" pre-Mist south gate would have to come from
    /// somewhere other than this flag pair.
    ///
    /// Managed flags reset first, so picking scenes in any order never leaks
    /// one scene's staging into the next. The new-game / opening chain must
    /// NOT call this - the opening's authored silence and pre-event
    /// presentation are the point there.
    pub fn seed_free_roam_story_baseline(&mut self, scene: &str) {
        self.field_vm.free_roam_staging = true;
        self.field_vm.free_roam_entry_frame = self.clock.display_frames;
        // The previous pick's beat flags go first, as the twins' do.
        for f in std::mem::take(&mut self.field_vm.picker_beat_flags) {
            self.system_flag_clear(f);
        }
        self.seed_picker_story_flags(scene);
    }

    /// The managed story-event flags of a picker visit to `scene`
    /// (reset-then-seed): every flag any twin seeds is cleared first, then
    /// Rim Elm's departure flags are raised for a scene past it
    /// ([`RIM_ELM_DEPARTURE_FLAGS`]) and the picked scene's own twin set
    /// ([`FREE_ROAM_TWIN_SEEDS`]). The flag half of
    /// [`Self::seed_free_roam_story_baseline`], and all an overworld pick
    /// stages ([`Self::stage_picker_entry`]).
    pub fn seed_picker_story_flags(&mut self, scene: &str) {
        for &(_, flags) in FREE_ROAM_TWIN_SEEDS {
            for &f in flags {
                self.system_flag_clear(f);
            }
        }
        if !PRE_DEPARTURE_PICKS.contains(&scene) {
            for f in RIM_ELM_DEPARTURE_FLAGS {
                self.system_flag_set(f);
            }
        }
        if let Some((_, flags)) = FREE_ROAM_TWIN_SEEDS.iter().find(|(s, _)| *s == scene) {
            for &f in *flags {
                self.system_flag_set(f);
            }
        }
    }

    /// Whether a host's direct scene entry to `scene` is a **free-roam picker
    /// visit**, i.e. whether it should run
    /// [`Self::seed_free_roam_story_baseline`] first. The one rule every host
    /// asks, so the native `--scene` entry and the browser page's
    /// `enter_field` cannot stage the same entry differently.
    ///
    /// Not a picker visit, so no staging:
    ///
    /// - a card / LGSF **resume** (`resuming_save`) - the save's own story
    ///   flags are the state, and the baseline would clear `0x141` / `0x147`;
    /// - any entry while the **opening chain** runs, or while a cutscene
    ///   timeline owns the scene - the authored presentation is the point;
    /// - the **prologue skip**'s `town01` entry. The skip tears the opening
    ///   down (`take_prologue_handoff` -> `abandon_opening_chain` clears the
    ///   chain flag and the timeline) *before* the host enters `town01`, so
    ///   the two tests above no longer see it; `entering_town01_opening` is
    ///   the marker it leaves. Staging it would drop town01's scripted
    ///   entry-window BGM pause (the opening's silent dawn);
    /// - an **overworld** label - the native entry never staged one, and the
    ///   baseline's managed flags are town-scene state.
    pub fn picker_entry_stages_free_roam(&self, scene: &str, resuming_save: bool) -> bool {
        !resuming_save
            && !legaia_engine_scene::scene::is_world_map_scene(scene)
            && !self.cutscene.opening_chain_active
            && !self.cutscene.entering_town01_opening
            && !self.cutscene_timeline_active()
    }

    /// Raise the story flags a scene-selector entry beat needs (the
    /// arriving door's hand-off flags and the beat record's C2 list), as the
    /// door and the story before it would have. Each flag that was clear is
    /// remembered and cleared again by the next picker staging
    /// ([`Self::seed_free_roam_story_baseline`]), so a session's own flags
    /// are never dropped and one pick's flags never outlive the next pick.
    pub fn seed_picker_beat_flags(&mut self, flags: &[u16]) {
        for &f in flags {
            if !self.system_flag_test(f) {
                self.system_flag_set(f);
                self.field_vm.picker_beat_flags.push(f);
            }
        }
    }

    /// Stage `scene` as a free-roam picker visit when
    /// [`Self::picker_entry_stages_free_roam`] says it is one. Returns whether
    /// it staged.
    ///
    /// An overworld pick is not staged, but it still takes the managed story
    /// flags ([`Self::seed_picker_story_flags`]) under the same stand-downs:
    /// the overworld is past Rim Elm's departure, and its first door back
    /// into the village reads them.
    pub fn stage_picker_entry(&mut self, scene: &str, resuming_save: bool) -> bool {
        // A second pick in one session keeps the party and moves its Ra-Seru
        // to the new scene's point in the story.
        if !resuming_save {
            self.fit_picker_ra_seru(scene);
        }
        let stage = self.picker_entry_stages_free_roam(scene, resuming_save);
        if stage {
            self.seed_free_roam_story_baseline(scene);
        } else if !resuming_save
            && legaia_engine_scene::scene::is_world_map_scene(scene)
            && !self.cutscene.opening_chain_active
            && !self.cutscene.entering_town01_opening
            && !self.cutscene_timeline_active()
        {
            self.seed_picker_story_flags(scene);
        }
        stage
    }

    /// The title came up: hold the stream where the game behind it left it,
    /// as the original's one kernel word stays there. A title put back up
    /// with no game between (the attract movie's end, a cancelled rules
    /// screen) keeps the word it already holds.
    pub fn hold_title_rand(&mut self) {
        if self.title_rand.is_none() {
            self.title_rand = Some(self.rng_state);
            self.game_behind_title = true;
        }
    }

    /// The title that is up is a cold one: no game ran since power-on.
    pub fn title_is_cold(&self) -> bool {
        self.title_rand.is_some() && !self.game_behind_title
    }

    /// A New Game leaves the title: the stream goes on from the word the title
    /// held, and the pacer starts with no frame in flight. Not part of
    /// [`Self::begin_new_game`], which a host also runs over a loaded scene
    /// to seed its party (`play-window --seed-party`).
    pub fn leave_title_for_new_game(&mut self) {
        if let Some(word) = self.title_rand.take() {
            self.rng_state = word;
        }
        self.game_behind_title = false;
        self.reset_frame_pacing();
    }

    /// Start the stream on `seed`, a New Game included: a replay's or a
    /// harness's own deal in place of the original's word.
    pub fn seed_rand(&mut self, seed: u32) {
        self.rng_state = seed;
        self.title_rand = Some(seed);
    }

    // REF: FUN_80025B64
    // REF: FUN_801D6704
    // REF: FUN_801DD35C
    // REF: FUN_80034A6C
    // REF: FUN_800560B4
    // REF: FUN_8004F0E8
    pub fn begin_new_game(&mut self) {
        // A New Game started over a live battle leaves that battle first, and
        // a minigame, whose coins and story flags are the old game's.
        self.abandon_live_battle();
        self.abandon_live_minigame();
        // The credits latch goes with the executable reload a new game
        // follows.
        self.audio.credits_latch = false;
        self.field_init_hold = 0;
        self.field_init_hold_opens_frame = false;
        self.player_pack_dropped = false;
        self.launch_fade = None;
        // A New Game leaves the title: its first scene load is the first
        // since boot.
        self.man_load_boot_latch = true;
        self.games_begun = self.games_begun.wrapping_add(1);
        // The staged run's rules take over (retail when nothing is staged).
        self.begin_run_new_game();
        self.flags.story_flags = 0;
        self.flags.story_flag_bits.clear();
        // A NEW GAME is the opening chain, not a free-roam picker visit: the
        // authored entry pauses / pre-event scenery are the point. Any flags
        // an earlier picker staging seeded reset with the bank.
        self.field_vm.free_roam_staging = false;
        self.field_vm.picker_beat_flags.clear();
        self.flags.system_flags.clear();
        self.party.money = NEW_GAME_STARTING_GOLD;
        // A New Game is no retail block's continuation: its saves compose
        // from zero, as retail's own first save of a New Game does from a
        // freshly reset window.
        self.party.retail_window = None;
        self.party.previous_scene = None;
        // The records tallies live in the window the New Game slate zeroes
        // (`FUN_8001DCF8`).
        self.party.record_tally = Default::default();
        // Not reset: the Incense window `locomotion.walk_regen_window`.
        // Retail's lives at `0x8007B600`, outside the saved window, and
        // `FUN_8001DCF8`'s reset list leaves it, so the steps left carry into
        // the new file (the "Incense file transfer"); only a console reset
        // clears it. Pinned in `engine-save-state/tests/incense_window.rs`.
        // Retail's New Game party is Vahn alone (`0x80084594 = 1`, member
        // list `[0]`). A composition left by an earlier session - the scene
        // picker seats Vahn / Noa / Gala before the title's New Game on both
        // hosts - would outlive the one-member roster: the save composer
        // writes `active_party` as the card's count and member list, and the
        // reload came back a three-member party.
        self.party.active_party.clear();
        self.party.party_leader_slot = None;
        self.party.party_actor_slots.clear();
        self.party.field_list_emptied = false;
        self.party.picker_party = false;
        // The purses and records live in the same zeroed window: coins, points,
        // the pond's words and the dance's (`FUN_8001DCF8`,
        // `0x8001DE70..0x8001DE98`).
        self.minigames.clear_saved_words();
        self.party.inventory.clear();
        self.pending_scene_transition = None;
        self.pending_named_scene_transition = None;
        self.scene_transition_hold = None;
        self.cutscene.pending_fmv_trigger = None;
        self.encounters.scripted_formation_pending = false;
        // Reset the encounter session rather than dropping it. Dropping it
        // left the per-region trackers installed with their sink gone: a
        // region roll is destructive (it draws RNG, latches the pick and
        // re-seeds the counter *before* returning), so every roll after a New
        // Game was a fight that happened and was discarded, and
        // `scene_can_roll_encounters` still answered `true` off the stale
        // cache. The runtime self-heals now (`World::on_field_step` installs a
        // bracket), but a live session must survive the reset for the scene's
        // own table to keep driving it.
        if let Some(session) = self.encounters.session.as_mut() {
            session.reset();
        }
        if let Some(t) = self.terrain.region_tracker.as_mut() {
            t.reset();
        }
        if let Some(t) = self.world_map.region_tracker.as_mut() {
            t.reset();
        }
        self.battle.end = None;
        // The records' ailment words are in that window too.
        self.battle.status_effects = Default::default();
        self.game_over = false;
        self.game_over_hold = false;
        self.clock.play_time_seconds = 0;
        self.clock.play_tick_phase = 0;
        self.cutscene.timeline = None;
        self.field_vm.helper_contexts.clear();
        self.drop_field_submode_screen_for_title();
        self.cutscene.narration = None;
        self.cutscene.card = None;
        self.cutscene.text_balloon = None;
        // Camera-register zone ramps are scene content: retail's MAN loader
        // retire sweep (`FUN_8003AEB0` at `0x8003B414`) is keyed on the ramp
        // actor's own handler VA, and the zone-miss defaults are reinstalled
        // by `FUN_801DBE9C`. Both happen on scene entry.
        self.camera.register_ramps.clear();
        self.camera.registers = Default::default();
        // The three frame-delta timer templates are scene content too: the
        // MAN loader's retire sweep drops every pool actor, and a bar
        // envelope or a floor-rung bob left running across a scene change
        // would keep writing into the new scene's ladder.
        self.presentation.cinematic_bars = None;
        self.presentation.cinematic_bar = 0;
        self.presentation.screen_frames.clear();
        self.field_vm.eased_moves.clear();
        self.terrain.floor_tier_bobs.clear();
        self.terrain.floor_ladder_ramps.reset_pool();
        self.camera.offset_ramps.reset_pool();
        self.cutscene.prologue_naming_pending = false;
        self.cutscene.prologue_naming_armed = false;
        self.cutscene.naming_owner = None;
        self.cutscene.entering_town01_opening = false;
        self.field_vm.pending_record_spawns.clear();
        self.field_vm.late_record_spawns.clear();
        self.field_vm.load_record_spawns.clear();
        self.cutscene.opening_chain_active = false;
        // The seed's entry operand (`0x80073EF4` / `0x80073EF8`): the prologue
        // scene's entry seats the player here, and its region selector reads
        // the seat before the opening record moves him.
        self.cutscene.new_game_entry_seat = Some(legaia_game_tables::new_game::NEW_GAME_ENTRY_SEAT);
        // Arm the arrival side of the scene-transition fade handshake
        // (`0x52F`/`0x530`/`0x531`, the shared `P1[0]` idiom): with `0x52F`
        // set, the destination entry script's arrival arm fires `4C 12 00 00
        // 00 00 00` (instant black) + `4C 12 80 80 80 44 00` (ramp to neutral
        // over 68 frames) - the fade-in from black the retail cold-boot
        // capture shows opening the prologue. In retail the flag is staged by
        // the departing side / New-Game boot before the field launches; the
        // engine's New Game is that boot.
        self.system_flag_set(0x52F);
        self.mode = SceneMode::Field;
        // An active expansion pack starts over with the new game.
        self.expansion_begin_new_game();
    }

    /// Does the party hold the **Point Card** (item
    /// [`legaia_engine_menus::shop::POINT_CARD_ITEM_ID`])?
    ///
    /// Retail asks the bag-slot scan `FUN_80042F4C(0xFE)` and tests the
    /// returned count's low halfword (`sll 16` / `beq`), so a slot present
    /// with count `0` reads as not held - which the `> 0` here matches. The
    /// gate guards both the accrual and the toast beat: the buy commit
    /// (`FUN_801DB7F4` case 3) returns straight to the buy list when it is
    /// closed.
    ///
    /// REF: FUN_80042F4C
    pub fn point_card_held(&self) -> bool {
        self.party
            .inventory
            .get(&legaia_engine_menus::shop::POINT_CARD_ITEM_ID)
            .is_some_and(|c| *c > 0)
    }

    /// Credit one buy commit's Point Card accrual and return what was
    /// added, or `None` when the party does not hold the card.
    ///
    /// `(price / 20) * qty`, clamped into [`legaia_engine_menus::shop::POINT_CARD_CAP`] -
    /// the arithmetic the Point Card's own on-disc description states as
    /// "5% of the price". Retail runs this **before** the gold debit; the
    /// engine's caller does the same.
    ///
    /// PORT: FUN_801DB7F4 (the case-2 accrual arm at
    /// `0x801dbac8..0x801dbb4c`: the `0xCCCCCCCD` reciprocal divide, the
    /// `mult` by the quantity, and the `0x0098967F` clamp)
    ///
    /// Wired: `legaia_engine_menu_runtime::menu_runtime`'s `ShopConfirm` buy commit and the
    /// buy-recipient picker's two purchase arms both call it, and each then
    /// arms the window-31 toast when it returns `Some`.
    pub fn credit_point_card(&mut self, price: u16, qty: i32) -> Option<i32> {
        if !self.point_card_held() {
            return None;
        }
        let credit = legaia_engine_menus::shop::point_card_credit(price, qty);
        self.minigames.point_card =
            legaia_engine_menus::shop::apply_point_card(self.minigames.point_card, credit);
        Some(credit)
    }
}

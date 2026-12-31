//! The engine side of a comparison: seed a booted session from a
//! [`RetailObs`], settle it, and sample the [`EngineObs`] the scorers read.

use super::*;
use legaia_engine_save_state::WorldSaveState;

/// What the engine shows after seeding.
pub struct EngineObs {
    pub scene: Option<String>,
    pub mode: SceneMode,
    pub player: Option<[i16; 3]>,
    /// The engine's floor sample under retail's own `(X, Z)`.
    pub floor_at_retail: Option<i32>,
    /// The camera composer's floor (`World::sample_field_floor_height_static`)
    /// under a walking capture's player now and on the previous pass
    /// ([`super::walk_rewind::WalkHistory::floors`]).
    pub walk_floors: Option<[i32; 2]>,
    /// The older walk step of a walking capture, off the engine's wall-slide
    /// resolver ([`super::walk_rewind::WalkHistory::older_step`]).
    pub walk_older_step: Option<[i16; 2]>,
    pub camera: CameraObs,
    /// The engine's track-select word after the settle window
    /// ([`legaia_engine_scene_host::scene_host::SceneHost::bgm_track_word`]), else the
    /// last track the director started.
    pub bgm_id: Option<u16>,
    /// A control op stopped or paused the track after its last start.
    pub bgm_held: bool,
    /// The engine's fog-pool gate (`World::fog.gate`).
    pub fog_gate: bool,
    /// The zone camera's visible-tile window (`ZoneFollow::view_window`).
    pub view_window: [i8; 4],
    /// The same window as the decoration pass holds it between its clamp and
    /// its epilogue (`field_view_window::view_cells`, `FUN_801F7088` steps
    /// 1-2): clipped against the walk-region box around the focus. `None`
    /// before the camera has published a cull view.
    pub view_window_in_pass: Option<[i8; 4]>,
    pub save: legaia_save::SaveFile,
    /// On a menu-class seed: the sub-screen the engine's pause menu reached
    /// (the open row's retail id, `0x01` on the root list, `0x13` for the
    /// Equip candidate step), `None` when no menu opened.
    pub menu_subscreen: Option<u8>,
    /// On a capture inside a running script: the phase gate's outcome.
    pub script: Option<ScriptPhase>,
    /// The player's heading in retail space (`render_26 - 0x800`).
    pub player_facing: Option<i16>,
    /// Each partition-1 placement's heading (retail space) and position,
    /// keyed by its retail flat MAN index (`N0 + slot`).
    pub npc_facings: BTreeMap<u16, (i16, i16, i16)>,
    /// The same for a placement with no surfaced position: where it stands
    /// by its MAN seat. `LEGAIA_RC_FACING_DUMP` lists these; no channel scores them.
    pub npc_seated_facings: BTreeMap<u16, (i16, i16, i16)>,
    /// Every placement with the words the NPC census compares.
    pub npc_rows: Vec<super::npc_census::NpcRow>,
    /// The same on the vsyncs around the one a running script was met on.
    pub npc_around: super::npc_census::Around,
}

/// Records which track the field VM starts.
#[derive(Default)]
pub(crate) struct RecordingDirector {
    pub(crate) last: Option<u16>,
    /// A control op has stopped or paused the track since the last start.
    pub(crate) held: bool,
}

impl BgmDirector for RecordingDirector {
    fn start(&mut self, bgm_id: u16, _seq: &[u8]) {
        self.last = Some(bgm_id);
        self.held = false;
    }
    fn start_owned_vab(&mut self, bgm_id: u16, _entry: &[u8]) {
        self.last = Some(bgm_id);
        self.held = false;
    }
    // An expansion pack's starts select a track like any other (a retail
    // state never raises them).
    fn start_owned_vab_faded(&mut self, bgm_id: u16, _entry: &[u8], _fade_frames: u16) {
        self.last = Some(bgm_id);
        self.held = false;
    }
    fn start_pack_track(
        &mut self,
        bgm_id: u16,
        _clip: legaia_engine_expansion::audio::PackClip<'_>,
        _fade_frames: u16,
    ) {
        self.last = Some(bgm_id);
        self.held = false;
    }
    // The comparand is the id the scripts selected (retail's track-select
    // word is written by the op-0x35 start arms). A control op starts no
    // track, so it keeps `last` and only moves `held`.
    fn pause(&mut self) {
        self.held = true;
    }
    fn stop_source(&mut self) {
        self.held = true;
    }
    fn resume(&mut self) {
        self.held = false;
    }
    fn stop(&mut self) {
        self.held = true;
    }
    fn unhalt_pause(&mut self) {
        self.held = false;
    }
    // The field init's close stops the field-BGM source like a stop op; the
    // ramp ahead of it is a level, not a track, so it leaves `last` alone.
    fn close_field_source(&mut self) {
        self.held = true;
    }
    // Sub-op 5's decrescendo ramps the occupant's volume; the release that
    // follows is what stops it, so the fade moves neither field.
    fn timed_release_fade(&mut self, _deadline: i16) {}
    // A decrescendo (`FUN_80062004`) is a level ramp on the sounding track:
    // it neither selects a track nor holds one.
    fn decrescendo(&mut self, _amount: i16, _ticks: i32) {}
}

/// The settle tick an audio seed spawns retail's missing emitters on
/// ([`super::retail_obs::seat_missing_emitters`]): past the entry's
/// installs, inside the first half of the settle window, so the emitter has
/// keyed by the half the listener counts.
const EMITTER_SEAT_TICK: u64 = 20;

/// Seed the engine from a retail state and sample it after [`SETTLE_TICKS`].
/// How the retail save is applied around the scene entry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SeedOrder {
    /// The engine's own card-load path ([`NativeSession::resume_save`]): seed
    /// the story flags, land the scene, then hydrate the whole save. The
    /// entry scripts see the saved flags but not the saved party, bag or
    /// gold.
    #[default]
    Resume,
    /// Hydrate the whole save, enter through `enter_scene_live` (no resume
    /// landing, no saved seat), hydrate again. A diagnostic arm - the
    /// difference between the two orders is what the landing and the rest
    /// of the save (party, bag, gold) contribute ahead of the entry.
    FlagsFirst,
}

/// A step run on the seated session after the settle window.
pub type AfterSettle<'a> = &'a mut dyn FnMut(&mut NativeSession) -> Result<()>;

/// Seed through the engine's own card-load order ([`SeedOrder::Resume`]).
pub fn run_engine(extracted: &Path, retail: &RetailObs) -> Result<EngineObs> {
    run_engine_with(extracted, retail, SeedOrder::Resume)
}

/// The track the engine plays where `retail` was entered as it was in play:
/// through the door its scenario names, or by the entry alone. What a door's
/// record did to the music is no part of a card load.
pub fn arrival_bgm(
    extracted: &Path,
    retail: &RetailObs,
    door: &psx_ram_image::scenarios::ScenarioArrival,
) -> Result<(Option<u16>, bool)> {
    let (obs, _) = run_engine_listening_through_door(extracted, retail, door)?;
    Ok((obs.bgm_id, obs.bgm_held))
}

/// Seed the engine from a retail state in the given order and sample it
/// after [`SETTLE_TICKS`].
pub fn run_engine_with(
    extracted: &Path,
    retail: &RetailObs,
    order: SeedOrder,
) -> Result<EngineObs> {
    seed_and_settle(extracted, retail, order, None, None, None)
}

/// [`run_engine`] with `after` run on the seated session once the settle
/// window has passed, before the final sample.
pub fn run_engine_then(
    extracted: &Path,
    retail: &RetailObs,
    after: AfterSettle<'_>,
) -> Result<EngineObs> {
    seed_and_settle(
        extracted,
        retail,
        SeedOrder::Resume,
        None,
        None,
        Some(after),
    )
}

/// [`run_engine`] with the audio director attached (over a device-less
/// output, [`NativeSession::open_extracted_detached_audio`]) and every settle
/// tick running the play hosts' audio frame and pulling one video frame of
/// samples: what the music and the sound effects were doing at the sample
/// ([`crate::audio_sweep`]).
pub fn run_engine_listening(
    extracted: &Path,
    retail: &RetailObs,
) -> Result<(EngineObs, crate::audio_sweep::EngineAudio)> {
    let mut audio = crate::audio_sweep::EngineAudio::default();
    let obs = seed_and_settle(
        extracted,
        retail,
        SeedOrder::Resume,
        None,
        Some(&mut audio),
        None,
    )?;
    Ok((obs, audio))
}

/// [`run_engine_listening`] with cues to key once the seed has settled.
pub fn run_engine_listening_with(
    extracted: &Path,
    retail: &RetailObs,
    probe: Option<crate::cue_differential::CueProbe>,
) -> Result<(EngineObs, crate::audio_sweep::EngineAudio)> {
    let mut audio = crate::audio_sweep::EngineAudio::default();
    audio.cue_probe = probe;
    let obs = seed_and_settle(
        extracted,
        retail,
        SeedOrder::Resume,
        None,
        Some(&mut audio),
        None,
    )?;
    Ok((obs, audio))
}

/// [`run_engine_listening`] for a state reached through a door
/// ([`psx_ram_image::scenarios::ScenarioArrival`]): the card load lands
/// in the door's scene instead, the door is taken
/// ([`legaia_engine_scene_host::scene_host::SceneHost::take_door_to`]) and
/// the session ticks until the captured scene is entered, so whatever the
/// door does to the audio (sub-op 6 keeping the music it brought) is the
/// engine's own door logic rather than seeded history. The settle window
/// then runs as for any other seed.
pub fn run_engine_listening_through_door(
    extracted: &Path,
    retail: &RetailObs,
    door: &psx_ram_image::scenarios::ScenarioArrival,
) -> Result<(EngineObs, crate::audio_sweep::EngineAudio)> {
    let mut audio = crate::audio_sweep::EngineAudio::default();
    let obs = seed_and_settle(
        extracted,
        retail,
        SeedOrder::Resume,
        Some(door),
        Some(&mut audio),
        None,
    )?;
    Ok((obs, audio))
}

/// The front end heard (the audio sweep's title half): a state no scene has
/// written a track word in stands in the title, the continue grid or the card
/// check behind them, which play the title theme the hosts start on the title
/// card ([`legaia_engine_session::BootSession::start_title_bgm`]). Nothing
/// ticks the world; the audio frame alone runs, over the field sample's span.
///
/// A state inside a Continue's Load (`launch`, retail's `LaunchFade` hold and
/// ramp words) is heard under the port's own Load: the save-select session
/// is driven through a Load to the frame of its result line that matches
/// the state's, and each frame stores the level the hosts take from it
/// (`ContinueScreen::music_level`, `AudioDirector::front_end_level_frame`),
/// so the score reads the port's level and not a seat's.
pub fn run_front_end_listening(
    extracted: &Path,
    retail: &RetailObs,
    launch: Option<(i32, i32)>,
) -> Result<crate::audio_sweep::EngineAudio> {
    let cfg = BootConfig {
        scene: retail.scene.clone(),
        enable_audio: true,
    };
    let mut session = NativeSession::open_extracted_detached_audio(extracted, &cfg)
        .context("open boot session")?;
    anyhow::ensure!(session.start_title_bgm(), "the title theme did not start");
    let mut audio = crate::audio_sweep::EngineAudio::default();
    let Some((hold, ramp)) = launch else {
        for _ in 0..crate::audio_sweep::LISTEN_SPAN {
            crate::audio_sweep::listen_frame(&mut session, &mut audio);
        }
        crate::audio_sweep::finish_listen(&session, &mut audio);
        return Ok(audio);
    };
    let (mut select, to_result) = load_commit_session()?;
    // The state's frame of the line, counted from its first: the hold's
    // `hold - 1`, or the whole hold and `ramp >> 8` ramp frames.
    let into_line = if ramp > 0 {
        usize::from(legaia_engine_menus::save_select::COMMIT_RESULT_FRAMES - 1)
            + usize::try_from(ramp >> 8)?
    } else {
        usize::try_from(hold.max(1) - 1)?
    };
    let total = to_result + into_line;
    let listen_from = total.saturating_sub(crate::audio_sweep::LISTEN_SPAN);
    for t in 0..total {
        if t >= listen_from {
            crate::audio_sweep::listen_frame(&mut session, &mut audio);
        }
        select.tick(legaia_engine_menus::save_select::SelectInput::default());
        if let (Some(r), Some(d)) = (select.load_launch_ramp(), session.bgm.as_mut()) {
            d.store_audio_level(legaia_engine_menus::save_select::launch_fade_music_level(r));
        }
    }
    // The state's own frame: the driver applies the last store.
    crate::audio_sweep::listen_frame(&mut session, &mut audio);
    crate::audio_sweep::finish_listen(&session, &mut audio);
    Ok(audio)
}

/// A title Continue's save-select (one readable block) taken through the
/// block, its confirm and the Yes onto the Load's commit, and the ticks from
/// there to the result line's first frame.
fn load_commit_session() -> Result<(legaia_engine_menus::save_select::SaveSelectSession, usize)> {
    use legaia_engine_menus::save_select::{
        SaveSelectMode, SaveSelectSession, SelectInput, SlotContent, SlotSnapshot,
    };
    let mut slot = SlotSnapshot::empty(0);
    slot.present = true;
    slot.content = SlotContent::LegaiaSave;
    let mut select = SaveSelectSession::new(SaveSelectMode::Load, vec![slot]);
    select.set_card_slots_mode(true);
    select.set_now_checking_frames(0);
    let cross = SelectInput {
        cross: true,
        ..Default::default()
    };
    let left = SelectInput {
        left: true,
        ..Default::default()
    };
    for input in [cross, SelectInput::default(), cross] {
        select.tick(input);
    }
    // The Yes / No box reads no pad until its slide is over.
    while select.confirm_sliding() {
        select.tick(SelectInput::default());
    }
    for input in [left, cross] {
        select.tick(input);
    }
    anyhow::ensure!(
        select.committing_work() == Some(true),
        "the Load did not reach its read beat"
    );
    let mut probe = select.clone();
    let mut to_result = 0;
    while probe.load_launch_ramp().is_none() {
        probe.tick(SelectInput::default());
        to_result += 1;
        anyhow::ensure!(to_result < 1000, "the Load's result line never came up");
    }
    Ok((select, to_result))
}

/// Ticks a door replay may take to land in the captured scene: a walk-on
/// door's fade and load, or a cutscene record run to its scene change.
/// `concend`'s `P2[0]` into `town0d` waits `3293` frames on its own
/// `WaitFrames` ops before its forty-odd boxes are paged.
const DOOR_REPLAY_DEADLINE: u64 = 8_000;

/// Land the card load in the door's scene, take the door into
/// `retail.scene` and tick until the session holds it.
fn seed_through_door(
    session: &mut NativeSession,
    save: legaia_save::SaveFile,
    door: &psx_ram_image::scenarios::ScenarioArrival,
    retail: &RetailObs,
    director: &mut RecordingDirector,
    mut listen: Option<&mut crate::audio_sweep::EngineAudio>,
    sweep: bool,
) -> Result<()> {
    use legaia_engine_field::scene_transition_actor::HeldTransition;
    use legaia_engine_system::input::PadButton;
    super::save_flags::resume_state(session, save, &door.from, &FieldLiveOpts::default());
    let here = session.host.scene.as_ref().map(|s| s.name.clone());
    anyhow::ensure!(
        here.as_deref() == Some(door.from.as_str()),
        "door replay: the card load landed in {here:?}, not {}",
        door.from
    );
    // An entry into the captured scene ran on the state's own operand.
    if door.from == retail.scene {
        let (x, z) = retail.entry_operand;
        session.host.debug_seat_standing(x, z);
    }
    // The source scene's own entry runs first, as it did before the walk.
    for _ in 0..SETTLE_TICKS {
        session.tick()?;
        session.field_vram_tick();
        route_bgm(session, director)?;
        if let Some(audio) = listen.as_deref_mut() {
            crate::audio_sweep::listen_frame(session, audio);
        }
    }
    for &flag in &door.flags {
        session.host.world.system_flag_set(flag);
    }
    if door.from == retail.scene {
        let tile = door
            .tile
            .context("an arrival inside a scene names its tile")?;
        return cross_scene_tile(session, tile, retail, director, listen);
    }
    // A door the capture rewrote runs as the disc has it, and its scene
    // change is given the captured scene's name on the way.
    let written = door.via.as_deref().unwrap_or(&retail.scene);
    let taken = session
        .host
        .take_door_to(written, door.door.map(usize::from))?;
    log::info!("door replay {} -> {}: {taken:?}", door.from, retail.scene);
    for t in 0..DOOR_REPLAY_DEADLINE {
        // A door record that talks waits on the pad: page it on.
        let pad = if session.host.world.dialogue_owns_input() && t % 2 == 0 {
            PadButton::Cross.mask()
        } else {
            0
        };
        session.host.world.input.set_pad(pad);
        session.tick()?;
        session.field_vram_tick();
        route_bgm(session, director)?;
        if let Some(audio) = listen.as_deref_mut() {
            crate::audio_sweep::listen_frame(session, audio);
        }
        if let Some(via) = &door.via
            && let Some(hold) = session.host.world.scene_transition_hold.as_mut()
            && let HeldTransition::Named(name, ..) = &mut hold.request
            && name == via
        {
            name.clone_from(&retail.scene);
        }
        if session.host.scene.as_ref().map(|s| s.name.as_str()) == Some(retail.scene.as_str()) {
            session.host.world.input.set_pad(0);
            // The scene is swapped in while its field init still holds the
            // screen. Its entry script, which names the track, runs behind
            // that hold: a sweep that sampled inside it would read the scene
            // the door left. A state inside a running record is timed by its
            // script gate instead.
            if sweep || door.tile.is_some() {
                let mut waited = 0;
                while session.host.world.field_init_hold > 0 {
                    anyhow::ensure!(
                        waited < DOOR_REPLAY_DEADLINE,
                        "door replay: {} never ended its load",
                        retail.scene
                    );
                    session.tick()?;
                    session.field_vram_tick();
                    route_bgm(session, director)?;
                    if let Some(audio) = listen.as_deref_mut() {
                        crate::audio_sweep::listen_frame(session, audio);
                    }
                    waited += 1;
                }
            }
            let Some(tile) = door.tile else {
                return Ok(());
            };
            // The scene's own entry runs before the walk to its tile.
            for _ in 0..SETTLE_TICKS {
                session.tick()?;
                session.field_vram_tick();
                route_bgm(session, director)?;
                if let Some(audio) = listen.as_deref_mut() {
                    crate::audio_sweep::listen_frame(session, audio);
                }
            }
            return cross_scene_tile(session, tile, retail, director, listen);
        }
    }
    session.host.world.input.set_pad(0);
    anyhow::bail!(
        "door replay: {} never reached {} in {DOOR_REPLAY_DEADLINE} ticks (taken {taken:?})",
        door.from,
        retail.scene
    )
}

/// Ticks a door inside a scene may take from the push that opens it to its
/// landing, and the ticks behind the landing for the track its record
/// committed: two frames and the fade back in.
const TILE_REPLAY_DEADLINE: u64 = 600;
const TILE_REPLAY_TAIL: u64 = 60;
/// Ticks a side of the tile is pushed from, on each pad line, with a press
/// half way: `autorun_room_sweep.lua`'s own approach.
const TILE_REPLAY_PUSH: u64 = 24;

/// Take the door that stands on `tile` of the captured scene, as the room
/// sweep took it: the player is put on each side of the tile in turn and
/// walked into it, with a press, until its record carries him to the state's
/// own position. The record runs as the disc has it, its track change
/// included.
fn cross_scene_tile(
    session: &mut NativeSession,
    tile: [u8; 2],
    retail: &RetailObs,
    director: &mut RecordingDirector,
    mut listen: Option<&mut crate::audio_sweep::EngineAudio>,
) -> Result<()> {
    use legaia_engine_system::input::PadButton;
    /// World units from the landing to the state's player, either axis.
    const REACH: i32 = 0x180;
    const SIDES: [(i16, i16); 4] = [(128, 0), (-128, 0), (0, 128), (0, -128)];
    const LINES: [PadButton; 4] = [
        PadButton::Up,
        PadButton::Right,
        PadButton::Down,
        PadButton::Left,
    ];
    let [x, _, z] = retail.player.context("the state holds no player")?;
    let centre = |t: u8| (i16::from(t) << 7) + 0x40;
    let landed = |session: &NativeSession| {
        session
            .host
            .world
            .player_field_position()
            .is_some_and(|(px, pz)| {
                (i32::from(px) - i32::from(x)).abs() <= REACH
                    && (i32::from(pz) - i32::from(z)).abs() <= REACH
            })
    };
    let mut tick = |session: &mut NativeSession, pad: u16| -> Result<()> {
        session.host.world.input.set_pad(pad);
        session.tick()?;
        session.field_vram_tick();
        route_bgm(session, director)?;
        if let Some(audio) = listen.as_deref_mut() {
            crate::audio_sweep::listen_frame(session, audio);
        }
        Ok(())
    };
    for (dx, dz) in SIDES {
        for line in LINES {
            if !session
                .host
                .debug_seat_standing(centre(tile[0]) + dx, centre(tile[1]) + dz)
            {
                continue;
            }
            for t in 0..TILE_REPLAY_PUSH {
                let press = if (12..16).contains(&t) {
                    PadButton::Cross.mask()
                } else {
                    0
                };
                tick(session, line.mask() | press)?;
            }
            // The record holds the player from its first frame to its last.
            let mut waited = 0;
            while !landed(session)
                && session.host.world.script_context_engages_player()
                && waited < TILE_REPLAY_DEADLINE
            {
                tick(session, 0)?;
                waited += 1;
            }
            if landed(session) {
                for _ in 0..TILE_REPLAY_TAIL {
                    tick(session, 0)?;
                }
                return Ok(());
            }
        }
    }
    session.host.world.input.set_pad(0);
    anyhow::bail!("the tile {tile:?} never carried the player to ({x}, {z})")
}

/// Hand the tick's op-`0x35` events to the session's own director when it
/// has one (it routed the tick's own events already), else to the
/// recording director.
/// A track a door kept sounding into the scene (op-`0x35` sub-op `6`), which
/// a card load does not replay ([`RetailObs::kept_bgm`]): started over the
/// entry's, and once it sounds the entry's word latches onto it
/// ([`latch_bgm_word`]), so the slot sounds the kept track under the scene's
/// own word as behind retail's keep (`BGM_SUB_OP_ENGINE_LATCH`,
/// `World::release_field_init_voices`). `map01_tree_revival_cutscene` sounds
/// `2035`, the track `vozz` `P1[7]` kept into `map01`, under the word `2000`.
/// Returns `(track, word)` while the word is still to latch.
fn start_kept_bgm(
    session: &mut NativeSession,
    director: &mut RecordingDirector,
    retail: &RetailObs,
) -> Result<Option<(u16, u16)>> {
    let Some(track) = retail.kept_bgm else {
        return Ok(None);
    };
    let word = session.host.bgm_track_word;
    session.host.world.replay_field_bgm_words(&[(track, 1)]);
    route_bgm(session, director)?;
    Ok(word.filter(|&w| w != track).map(|w| (track, w)))
}

/// Latch `word` onto the sounding track ([`start_kept_bgm`]).
fn latch_bgm_word(
    session: &mut NativeSession,
    director: &mut RecordingDirector,
    word: u16,
) -> Result<()> {
    session.host.world.pending_field_events.push(
        legaia_engine_field::field_events::FieldEvent::Bgm {
            text_id: word,
            sub_op: legaia_engine_core::world::BGM_SUB_OP_ENGINE_LATCH,
        },
    );
    route_bgm(session, director)
}

pub(super) fn route_bgm(
    session: &mut NativeSession,
    director: &mut RecordingDirector,
) -> Result<()> {
    match session.bgm.as_mut() {
        Some(bgm) => session.host.route_bgm_events(bgm)?,
        None => session.host.route_bgm_events(director)?,
    };
    Ok(())
}

/// The passes of the entry script that run with the player on the tile the
/// scene was entered at.
const ENTRY_TICKS: u64 = 8;

/// Ticks past the seat before the view window is judged: the follow camera has
/// snapped to the seated player and published its cull view.
const ENTRY_WINDOW_TICKS: u64 = ENTRY_TICKS + 4;

/// Clear the system flags the entry's passes raised that the state shows
/// lowered since; `bank` is the bank ahead of them. A latch the entry lowered
/// stays lowered, so the region the player is seated in runs its arm.
fn drop_superseded_flags(session: &mut NativeSession, retail: &RetailObs, bank: &[u8]) {
    let Some(save) = &retail.save else {
        return;
    };
    let held = |i: usize| {
        let first = (i * 8) as u16;
        (0..8).fold(0u8, |bits, b| {
            bits | (u8::from(super::system_flag_held(save, first + b)) << (7 - b))
        })
    };
    let flags = &mut session.host.world.flags.system_flags;
    for (i, byte) in flags.iter_mut().enumerate() {
        *byte &= bank.get(i).copied().unwrap_or(0) | held(i);
    }
}

/// Put the view window back to the field default where the seat still has the
/// one the entry left (`entry`) and the state has another, for
/// `CameraState::seat_unset_view_window` to set. The decoration pass steps the
/// window's edges inward while it draws, so a state saved inside it has each
/// edge between the stored window's and the finished pass's (`stepped`).
/// Returns whether it did: the camera snapped inside the entry's window then,
/// and is seated again.
fn drop_superseded_window(session: &mut NativeSession, retail: &RetailObs, entry: [i8; 4]) -> bool {
    let stepped = in_pass_window(session).unwrap_or(entry);
    let window = &mut session.camera.zone.view_window;
    let Some(w) = retail.view_window else {
        return false;
    };
    if *window != entry || window_between(w, entry, stepped) {
        return false;
    }
    let (x0, z0, x1, z1) = legaia_engine_system::mode_entry_init::field_draw_context().view_window;
    *window = [x0, z0, x1, z1];
    true
}

/// Whether every edge of `w` lies from `stored`'s to `stepped`'s.
pub(super) fn window_between(w: [i8; 4], stored: [i8; 4], stepped: [i8; 4]) -> bool {
    (0..4).all(|k| (stored[k].min(stepped[k])..=stored[k].max(stepped[k])).contains(&w[k]))
}

/// The window as the decoration pass leaves it on this tick's view.
fn in_pass_window(session: &NativeSession) -> Option<[i8; 4]> {
    let view = session.host.world.npcs.cull_view.as_ref()?;
    Some(legaia_engine_scene::field_view_window::view_cells(view).window)
}

/// Stand the settled seed's player at `seat` with the heading and the camera
/// zone the state holds; `arriving` leaves the seat's own walk-on tile to
/// fire. A cast (`cast`) keeps the heading its entry gave it.
fn seat_player(
    session: &mut NativeSession,
    retail: &RetailObs,
    [x, _, z]: [i16; 3],
    arriving: bool,
    cast: bool,
) {
    let seated = if arriving {
        session.host.debug_seat_arriving(x, z)
    } else {
        session.host.debug_seat_standing(x, z)
    };
    if !seated {
        return;
    }
    // A heading the pad turned is walk history exactly as the position
    // is: stand the player in retail's, as the arrival facing so an
    // entry script's `4C 3A` in the settle window hands over the same
    // heading. One still on retail's arrival facing is left to the
    // engine's own entry, which the facing channel scores.
    if let Some(h) = retail.seat_heading().filter(|_| !cast) {
        session.host.world.locomotion.arrival_facing = h;
        session.host.world.apply_arrival_facing();
    }
    match retail.camera_block {
        Some(block) => session.camera.zone.arm_arrival_over(block),
        None => session.camera.zone.arm_arrival(),
    }
    if let Some(block) = retail.camera_block_after_snap {
        session.camera.zone.seat_block_after_snap(block);
    }
    // A focus retail left behind (a poked or script-carried player the
    // follow ease never ran for) is walk history like the block: the
    // snap lands it, as the image child's `LEGAIA_SEAT_FOCUS` does, and
    // the engine's own ease leaves it until the player moves.
    if let Some(focus) = retail.seat_focus {
        session.camera.zone.seat_focus_after_snap(focus);
    }
}

fn seed_and_settle(
    extracted: &Path,
    retail: &RetailObs,
    order: SeedOrder,
    door: Option<&psx_ram_image::scenarios::ScenarioArrival>,
    listen: Option<&mut crate::audio_sweep::EngineAudio>,
    after: Option<AfterSettle<'_>>,
) -> Result<EngineObs> {
    seed_and_settle_cut(extracted, retail, order, door, listen, after, false)
}

/// [`seed_and_settle`]; `film_from_settle` ends a script gate at the settle
/// window, where a walk film behind it then starts (the retry a
/// pending-scene gate the engine never met takes).
fn seed_and_settle_cut(
    extracted: &Path,
    retail: &RetailObs,
    order: SeedOrder,
    door: Option<&psx_ram_image::scenarios::ScenarioArrival>,
    listen: Option<&mut crate::audio_sweep::EngineAudio>,
    after: Option<AfterSettle<'_>>,
    film_from_settle: bool,
) -> Result<EngineObs> {
    // A walk film asked to listen (`LEGAIA_RC_WALK_AUDIO`) runs on a session
    // with the hosts' director behind a detached output, settled as the
    // audio sweep settles one, so its rows carry the score and the cue
    // voices ([`super::walk_film`]).
    let caller_listens = listen.is_some();
    let mut film_audio = (!caller_listens && super::walk_film::WalkFilm::listens())
        .then(crate::audio_sweep::EngineAudio::default);
    let mut listen = listen.or(film_audio.as_mut());
    let cfg = BootConfig {
        scene: retail.scene.clone(),
        enable_audio: listen.is_some(),
    };
    let mut session = if listen.is_some() {
        NativeSession::open_extracted_detached_audio(extracted, &cfg)
    } else {
        NativeSession::open(extracted, &cfg)
    }
    .context("open boot session")?;
    session.host.world.casting.capture_seek_recorded = true;
    // The image child's `--retail` mode (`pin_seed_retail`). No field-side
    // switch draws differently under a resident patch.
    crate::retail_compare::pin_seed_retail(&mut session.host.world.toggles, false);
    // Field talk runs on the inline field-VM runner, as it does in both play
    // hosts (`play-window`'s default and the browser page) and in the image
    // child: without it an engaged placement opens the plain typewriter panel
    // and its record never advances, so a capture inside a conversation
    // could not be reached headlessly while the child reached it.
    session.host.world.toggles.use_vm_dialogue = true;
    // A still stands on the state's measured step (`seed_frame_step` below)
    // for its whole seed and settle: the field frame-cost model is play's
    // estimate where no capture says what a frame costs
    // (`World::price_field_frame`), and the seed's own entry is no load of
    // the state's. A harness seat, the image child's too
    // (`LEGAIA_FIELD_FRAME_COST=0`); a walk film raises the model again,
    // anchored on the state's ring (`walk_film`).
    // A cast has just been entered, so no step is measured for its frames and
    // they are priced as play's are.
    let cast = retail.entry_flags.is_some();
    let field_cost_model = session.host.world.toggles.field_frame_cost;
    session.host.world.toggles.field_frame_cost = field_cost_model && cast;
    let opts = FieldLiveOpts::default();
    let mut director = RecordingDirector::default();
    let mut save = retail
        .seed_save()
        .context("retail state has no liftable save window")?;
    for (i, byte) in retail.entry_flags.iter().flatten().enumerate() {
        for bit in 0..8 {
            let on = byte & (0x80 >> bit) != 0;
            super::save_flags::set_system_flag(&mut save, (i * 8 + bit) as u16, on);
        }
    }
    // The seed's card load raises the loader's "first scene since boot"
    // flag (`World::man_load_entry_flags`); a state is no such scene unless
    // its own bank says so, so it keeps the state's bit.
    let first_scene = super::save_flags::system_flag_held(
        &save,
        legaia_engine_core::world::MAN_LOAD_FIRST_SCENE_FLAG,
    );
    // A capture inside a running script is compared at the script's phase,
    // not after a fixed window ([`legaia_engine_capture::script_gate::ScriptGate`]):
    // the session runs until its own context for the record holds retail's
    // PC and wait, up to a deadline. The settle-window sample is kept as the
    // fallback for a gate the engine never meets.
    let gate = (retail.menu.is_none()
        && matches!(retail.class, StateClass::Field | StateClass::WorldMap))
    .then(|| crate::retail_compare_script::script_gate_from_retail(&retail.scripts))
    .flatten();
    // The words the scenes before left in VRAM, which the scene's cyclers read.
    if door.is_none()
        && let Some(vram) = retail.entered_over()
    {
        session.host.enter_over_vram(vram);
    }
    match order {
        // The engine's own card-load path: flags, landing, whole save.
        SeedOrder::Resume => match door {
            None if retail.entry_flags.is_some() => {
                super::save_flags::resume_entry(&mut session, save, &retail.scene, &opts);
            }
            None => {
                super::save_flags::resume_state(&mut session, save, &retail.scene, &opts);
            }
            Some(door) => seed_through_door(
                &mut session,
                save,
                door,
                retail,
                &mut director,
                listen.as_deref_mut(),
                caller_listens && gate.is_none(),
            )?,
        },
        SeedOrder::FlagsFirst => {
            session.host.world.load_full(save.clone());
            session.enter_scene_live(&retail.scene, &opts)?;
            session.host.world.load_full(save);
        }
    }
    session.host.world.man_load_first_scene = first_scene;
    session.host.world.reapply_man_load_entry_flags();
    // Retail's measured frame step is load history (`World::seed_frame_step`,
    // `RetailObs::seat_step`).
    if !cast {
        session.host.world.seed_frame_step(retail.seat_step());
    }
    // The NPC census reads the clips the port's own scripts pick, so its
    // placements bind theirs as a play host's do, on the entry.
    if super::npc_census::enabled() {
        legaia_engine_session::scene_actors::bind_scene_actors(&mut session.host);
    }

    // The entry itself may already have queued a start.
    route_bgm(&mut session, &mut director)?;
    // A non-zero arrival facing is a door's (the card load the seed takes
    // zeroes it): history the seed cannot replay, so it is seated like the
    // position, and the player stands as the state's entry stood it.
    if retail.arrival_facing != 0 {
        session.host.world.locomotion.arrival_facing = retail.arrival_facing;
        session.host.world.apply_arrival_facing();
    }
    // A cast has a clock of its own: the sweep saves it `CAST_STAND_TICKS`
    // vsyncs into the entered scene. A record the entry itself started is
    // compared there, with whatever walks beside it as far along; one the
    // entry did not start (the walk-on tile it landed on is the seat's here)
    // is resumed and met at its phase, as a still's is.
    let stand = retail
        .entry_flags
        .is_some()
        .then_some(super::npc_census::CAST_STAND_TICKS);
    // Nothing but the scene's own scripts has moved a cast's player, so it
    // stands where the scene was entered and they move it again; the trigger
    // under the arrival has fired by the save, and fires here. A film that
    // starts from a cast (`LEGAIA_DIAG_CAST_ARRIVAL`) keeps the player's own
    // seat and takes the arrival's trigger with it.
    let arriving = stand.is_some() || std::env::var_os("LEGAIA_DIAG_CAST_ARRIVAL").is_some();
    let seat = match retail.entry_flags {
        Some(_) => Some([retail.entry_operand.0, 0, retail.entry_operand.1]),
        None => retail.player,
    };
    // A scene's entry script ran where the scene was entered, not where the
    // state's player has walked to since: `koin1`'s and `doman`'s pick their
    // track by a box test on the player, `balden2`'s retires the chests of the
    // half he did not come in by, and `retona`'s region arm there installs the
    // camera its rooms keep. The player stands on the state's own entry
    // operand for the entry's first passes and takes his seat behind them. A
    // state inside a running record is timed by its gate instead.
    let entry_at = (door.is_none()
        && stand.is_none()
        && gate.is_none()
        && matches!(retail.class, StateClass::Field)
        && retail.entry_operand != (0, 0))
        .then_some(retail.entry_operand)
        .filter(|&(x, z)| session.host.debug_seat_standing(x, z));
    let entry_bank = session.host.world.flags.system_flags.clone();
    let mut entry_window = None;
    if let Some(seat) = seat.filter(|_| entry_at.is_none()) {
        seat_player(&mut session, retail, seat, arriving, stand.is_some());
    }
    // A placement a finished cutscene beat stood on a script-literal tile is
    // history the card load does not replay ([`scripted_seats`]).
    for w in &retail.scripted_seats {
        session
            .host
            .world
            .seed_placement_seat(w.flat, w.x, w.z, w.heading);
    }
    // A beat's last turn on a seat the card load reproduces is the same
    // history ([`scripted_heading_seats`]).
    for w in &retail.scripted_headings {
        session
            .host
            .world
            .seed_placement_heading(w.flat, w.x, w.z, w.heading);
    }
    // The menu lock a finished record raised (`2E 1B`) lives in the
    // scratchpad story word, which the save does not carry
    // ([`super::RetailObs::menu_lock`]).
    if retail.menu_lock {
        session.host.world.flags.story_flags |= legaia_engine_core::world::FIELD_MENU_LOCK_BIT;
    }
    // A state taken with a scene change in flight (`pending_scene`) holds the
    // outgoing scene's records, which the engine leaves with the change the
    // gate's resume replays: `doman_arrival_from_korb2` holds map03's flat 49
    // on its idle `26` at `+0x2E` 60 vsyncs before doman loads. Waiting on
    // that record ran the seed to the deadline and returned the settle
    // sample, so no walk film ever started behind it. Under a walk film such
    // a gate the engine never meets is run again, keeping its resume and
    // ending at the settle window, where the film starts (`film_from_settle`,
    // below the loop). One the engine meets films from its gate's run as
    // any other (`s2_rimelm_town01` meets map01 `P1[59]` 1540 ticks in,
    // `son_arrival_from_doman` map03 `P1[58]` 1179 ticks in, both on the
    // outgoing scene before the change): a settle cut starts those films
    // inside the cutscene, 1480 and 1119 ticks early.
    let mut met_on_the_way = false;
    let deadline = if gate.is_some() && !film_from_settle {
        legaia_engine_capture::script_gate::SCRIPT_GATE_DEADLINE
    } else {
        stand.unwrap_or(SETTLE_TICKS)
    };
    let mut at_settle = None;
    let mut audio_at_settle = None;
    let mut met_at = None;
    let mut resumed = false;
    if let Some(g) = &gate
        && std::env::var_os("LEGAIA_RC_SCRIPT_TRACE").is_some()
    {
        eprintln!(
            "script gate {}: flat index {} pc {} op {:#04x} wait {} glide left {:?}",
            retail.scene, g.flat_index, g.pc, g.op, g.wait, g.glide_left
        );
    }
    // The warm-up re-asserts retail's seed before each tick
    // ([`hold_rand_seed`]); the wanderers run on their own stream meanwhile,
    // so their picks are not one value repeated for the whole window.
    session.host.world.npcs.ambient_rng_detour = retail.rand_seed.map(|s| s ^ 0x5A5A_5A5A);
    let mut kept_word: Option<(u16, u16)> = None;
    let mut seated_emitters: Vec<usize> = Vec::new();
    let mut npc_around = super::npc_census::Around::default();
    for t in 1..=deadline {
        if gate.is_some() {
            npc_around.before(&session);
        }
        if let Some(g) = &gate {
            let pad = g.advance_pad(&session.host.world, t);
            session.host.world.input.set_pad(pad);
        }
        hold_slot_table(&mut session, retail);
        hold_rand_seed(&mut session, retail);
        session.tick()?;
        // The scripted VRAM effects, as both hosts drain them each tick
        // (`BootSession::field_vram_tick`): a cross-context CLUT fade left
        // unstepped keeps its context halted for the whole run.
        session.field_vram_tick();
        route_bgm(&mut session, &mut director)?;
        if t == ENTRY_TICKS
            && let (Some(_), Some(seat)) = (entry_at, seat)
        {
            drop_superseded_flags(&mut session, retail, &entry_bank);
            entry_window = Some(session.camera.zone.view_window);
            seat_player(&mut session, retail, seat, arriving, stand.is_some());
        }
        if t == ENTRY_WINDOW_TICKS
            && let (Some(w), Some(seat)) = (entry_window, seat)
            && drop_superseded_window(&mut session, retail, w)
        {
            seat_player(&mut session, retail, seat, arriving, stand.is_some());
        }
        // The entry's first slice has started the scene's own track by now.
        if t == 1 {
            kept_word = start_kept_bgm(&mut session, &mut director, retail)?;
        }
        // Once the swap has loaded the kept track, the scene's word latches
        // onto it.
        if let Some((track, word)) = kept_word {
            let started = session
                .bgm
                .as_ref()
                .map_or(director.last, |b| b.last_started);
            if started == Some(track) {
                latch_bgm_word(&mut session, &mut director, word)?;
                kept_word = None;
            }
        }
        // A placement whose own record walks a compass leg onto the beat's
        // tile takes the leg on the entry's first passes, from the seat it
        // was stood on, and ends past it: `town0b` flat `76`
        // (`4C 51 11 1D 06 21`, `41 06 01`) half a tile on.
        if gate.is_none() && t == super::scripted_seats::SPAWN_SETTLE_TICKS as u64 {
            for w in &retail.scripted_seats {
                session
                    .host
                    .world
                    .seed_placement_seat(w.flat, w.x, w.z, w.heading);
            }
        }
        // The emitters retail holds that the card load's history never
        // spawned, once the entry has installed the scene's own tree; one
        // the seed's own replay spawns again is the replay's from then on.
        if listen.is_some() && t == EMITTER_SEAT_TICK {
            seated_emitters = super::retail_obs::seat_missing_emitters(&mut session, retail);
        }
        if !seated_emitters.is_empty() {
            session
                .host
                .world
                .retire_seated_emitter_duplicates(&mut seated_emitters);
        }
        if let Some(audio) = listen.as_deref_mut() {
            crate::audio_sweep::listen_frame(&mut session, audio);
        }
        if let Some(g) = &gate {
            if std::env::var_os("LEGAIA_RC_SCRIPT_TRACE").is_some()
                && (t % 25 == 0
                    || t < 5
                    || std::env::var_os("LEGAIA_RC_SCRIPT_TRACE_ALL").is_some())
            {
                eprintln!(
                    "script gate t={t}: sys pc {} (retail {:?}) step {} cost {:?} {}",
                    session.host.world.field_pc,
                    retail.scripts.system_pc,
                    session.host.world.clock.frame_step,
                    session.host.world.clock.frame_cost,
                    g.trace(&session.host.world)
                );
            }
            met_on_the_way |= g.met(&session.host.world);
            let due = match stand.filter(|_| !resumed) {
                Some(n) => t >= n && met_on_the_way,
                None => g.met(&session.host.world),
            };
            if due {
                if std::env::var_os("LEGAIA_RC_SCRIPT_TRACE").is_some() {
                    eprintln!("script gate met t={t}: {}", g.trace(&session.host.world));
                }
                met_at = Some(t);
                // The wait as far along as retail's, not past it
                // (`ScriptGate::seat_wait`); `LEGAIA_RC_NO_WAIT_SEAT=1` keeps
                // the engine's count.
                if stand.is_none_or(|_| resumed)
                    && std::env::var_os("LEGAIA_RC_NO_WAIT_SEAT").is_none()
                {
                    g.seat_wait(&mut session.host.world);
                }
                // The timed release the replay re-armed, as far along as
                // retail's: a release retail has spent stops its track now.
                super::retail_obs::seat_timed_release(&mut session.host.world, retail);
                route_bgm(&mut session, &mut director)?;
                // The glide in flight, as far along as retail's and set out
                // from retail's pose, where its endpoint is the engine's:
                // the channel then scores the shot, not the history that
                // started it.
                if let (Some(pairs), Some(left)) =
                    (&retail.scripts.glide_pairs, retail.scripts.glide_left)
                    && session.camera.seat_glide_pairs(pairs)
                {
                    session.camera.align_glide_frames_left(left);
                }
                break;
            }
            if t == legaia_engine_capture::script_gate::SCRIPT_RESUME_TICK && !g.resumed_early.get()
            {
                // The record's own latches, held back from the entry, are
                // retail's state again once the entry has run - the
                // settle-window sample included; a resume takes them back
                // before it replays the record.
                for idx in retail.seed_latches() {
                    session.host.world.system_flag_set(idx);
                }
                // So is the region-selector band: the settle's passes ran at
                // the seat, where the record holds the player, not where
                // retail's last pass stood ([`hold_selector_bands`]).
                // The arm's op `0x46` window goes with its bit
                // ([`held_selector_window`]).
                if let Some(save) = retail.save.as_ref() {
                    let before = raised_band_bits(&session.host.world);
                    if let Some(w) = held_selector_window(&session.host.world, save, &before) {
                        session.camera.zone.view_window = w;
                    }
                    hold_selector_bands(&mut session.host.world, save);
                    // And so is a flag the loop's player box test writes
                    // as its arm ([`hold_box_arm_flags`]).
                    if let Some(scene) = session.host.scene.as_ref()
                        && let Ok(Some((bytecode, pc0))) =
                            scene.field_man_entry_script(&session.host.index)
                    {
                        hold_box_arm_flags(&mut session.host.world, &bytecode, pc0, save);
                    }
                }
            }
            if t == SETTLE_TICKS {
                at_settle = Some(sample_engine(&mut session, retail, &director, None));
                // The listener's sample sits on the same tick.
                audio_at_settle = listen.as_deref().map(|a| {
                    let mut a = a.clone();
                    crate::audio_sweep::finish_listen(&session, &mut a);
                    a
                });
            }
            // The walkers stand where retail's left them before a talk is
            // engaged: the talk snap turns a placement to the bearing from
            // its seat, and a wanderer's seat is `rand()` history
            // (`town01_npc16_dialogue_first_page`'s `P1[16]` wandered off
            // its `4C 51` tile before the press).
            if t == legaia_engine_capture::script_gate::SCRIPT_RESUME_TICK {
                for w in &retail.walkers {
                    session
                        .host
                        .world
                        .seed_ambient_walker(w.flat, w.x, w.z, w.heading);
                }
            }
            if g.drive_resume(&mut session.host, t) {
                resumed = true;
                super::retail_obs::seat_side_band(&mut session.host.world, retail);
                // The resume replays the spawning arm's track words between
                // two ticks. With no director of its own the session leaves
                // them queued, behind a mark the route above has already
                // shortened the queue under, and the next tick would drop
                // them as stale: route them now.
                route_bgm(&mut session, &mut director)?;
            }
        }
    }
    session.host.world.npcs.ambient_rng_detour = None;
    session.host.world.input.set_pad(0);
    // What the entry head raised on the seed's load and a later beat of
    // retail's visit lowered is history the card load cannot replay
    // ([`hold_undone_entry_raises`]).
    if matches!(retail.class, StateClass::Field)
        && let (Some(save), Some(scene)) = (retail.save.as_ref(), session.host.scene.as_ref())
        && let Ok(Some((bytecode, pc0))) = scene.field_man_entry_script(&session.host.index)
    {
        hold_undone_entry_raises(
            &mut session.host.world,
            &bytecode,
            pc0,
            save,
            retail.fog_gate,
        );
    }
    let script = gate.as_ref().map(|g| ScriptPhase {
        pc: g.pc,
        wait: g.wait,
        met_at,
        resumed,
    });
    // A walk film behind a pending-scene gate the engine never met runs on
    // from the settle tick of a second seed.
    if gate.is_some()
        && met_at.is_none()
        && !film_from_settle
        && !caller_listens
        && retail.pending_scene.is_some()
        && std::env::var_os("LEGAIA_RC_WALK_OUT").is_some()
    {
        drop(session);
        return seed_and_settle_cut(extracted, retail, order, door, None, after, true);
    }
    if let (Some(_), None, Some(mut obs), false) = (&gate, met_at, at_settle, film_from_settle) {
        obs.script = script;
        if let (Some(audio), Some(a)) = (listen, audio_at_settle) {
            *audio = a;
            crate::cue_differential::probe(&mut session, audio);
        }
        return Ok(obs);
    }
    // A menu state is heard on its screen: the listener's sample waits for
    // the drive below.
    let menu_listen = retail.class == StateClass::Menu;
    if let Some(audio) = listen.as_deref_mut()
        && !menu_listen
    {
        crate::audio_sweep::finish_listen(&session, audio);
        crate::cue_differential::probe(&mut session, audio);
    }
    // The menu-overlay runtime a play host keeps (shop, prize counter): the
    // menu drive opens a shop state's screen on it and a walk film steps it.
    let mut overlay = legaia_engine_menu_runtime::menu_runtime::MenuRuntime::new("");
    let menu_subscreen = match &retail.menu {
        Some(Ok(menu)) => {
            // The menu samples the scene's save-allow bit at open; land
            // retail's (`LEGAIA_SEAT_SAVE_ALLOWED` is the image child's form).
            if retail.save_allowed {
                session.host.world.party.scene_save_allowed = true;
            }
            // A card screen's grid reads the capture's card, in port 1 as
            // the image child mounts it.
            if menu.card_grid
                && let Some(path) = &retail.memory_card
            {
                use legaia_engine_session::title_continue::{card_port_blocks, card_port_rack};
                let card = legaia_save::emu::MountedCard::open(path)
                    .with_context(|| format!("mount memory card {}", path.display()))?;
                let ports = [Some(&card), None];
                session.set_save_rack(
                    card_port_rack(ports),
                    vec![card_port_blocks(ports, 0), card_port_blocks(ports, 1)],
                );
            }
            let sub = drive_pause_menu(&mut session, menu, &mut overlay)?;
            // A shop state's merchant holds its talk parked on the op the
            // shop opened from; seated behind the arm, the record resumes
            // past it when the shop closes (`World::seed_engaged_talk`).
            if menu.shop_instr.is_some()
                && let Some((flat, cursor, saved)) = retail.engaged_talk
            {
                session.host.world.seed_engaged_talk(flat, cursor, saved);
            }
            sub
        }
        _ => None,
    };
    if let Some(audio) = listen
        && menu_listen
    {
        // The field is frozen under the screen, as retail's mode `0x17`
        // swaps the field overlay out: the audio frame alone runs on, for
        // the span the field sample listens over.
        for _ in 0..crate::audio_sweep::LISTEN_SPAN {
            crate::audio_sweep::listen_frame(&mut session, audio);
        }
        crate::audio_sweep::finish_listen(&session, audio);
        crate::cue_differential::probe(&mut session, audio);
    }
    if let Some(film) = super::walk_film::WalkFilm::from_env() {
        // A shop state's film opens on the settled screen, as retail's does.
        if let Some(Ok(menu)) = &retail.menu {
            settle_overlay_screen(&mut session, menu, &mut overlay);
        }
        session.host.world.toggles.field_frame_cost = field_cost_model;
        // The play window's film trades its own session for this one.
        if !super::film_window::hand_over_walk(&mut session, &film, retail, &mut overlay) {
            film.run(&mut session, retail, &mut overlay)?;
        }
    }
    if let Some(after) = after {
        after(&mut session)?;
    }
    let mut obs = sample_engine(&mut session, retail, &director, menu_subscreen);
    obs.script = script;
    if met_at.is_some() {
        npc_around.after(&mut session, &mut director)?;
        obs.npc_around = npc_around;
    }
    Ok(obs)
}

/// How a script-gated seed went: retail's phase and the tick the engine
/// reached it (`None`: not within the deadline, so the settle-window sample
/// stands).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptPhase {
    pub pc: usize,
    pub wait: i16,
    pub met_at: Option<u64>,
    /// The record was not running in the engine and was started from its
    /// first opcode ([`legaia_engine_capture::script_gate::resume_record`]).
    pub resumed: bool,
}

pub(super) fn sample_engine(
    session: &mut NativeSession,
    retail: &RetailObs,
    director: &RecordingDirector,
    menu_subscreen: Option<u8>,
) -> EngineObs {
    if let Some(w) = retail.view_window {
        let views = session.host.world.npcs.published_views_mut();
        session.camera.seat_unset_view_window(views, w);
    }
    let view_window_in_pass = in_pass_window(session);
    let world = &mut session.host.world;
    // The ladder a region's record left installed (`4C 9E`), which a seed that
    // enters by the scene's own door never runs.
    if let Some(ladder) = retail.floor_ladder {
        world.seed_floor_rungs(ladder);
    }
    // The rungs at the state's own instant ([`retail_floor_bobs`]): the floor
    // reading below measures the model, not how long the seed ran.
    if !retail.floor_bobs.is_empty() {
        let bobs: Vec<_> = retail
            .floor_bobs
            .iter()
            .map(|b| (b.rung, b.pos, b.vel, b.accel, b.target))
            .collect();
        world.seed_floor_ladder(&bobs);
    }
    let player = world.player_actor_slot.and_then(|s| {
        world.actors.get(s as usize).map(|a| {
            [
                a.move_state.world_x,
                a.move_state.world_y,
                a.move_state.world_z,
            ]
        })
    });
    let floor_at_retail = retail
        .player
        .map(|[x, _, z]| world.sample_field_floor_height(i32::from(x), i32::from(z)));
    let walk_floors = retail.walk.map(|w| {
        let at =
            |p: [i16; 3]| world.sample_field_floor_height_static(i32::from(p[0]), i32::from(p[2]));
        [at(w.cur), at(w.prev)]
    });
    let walk_older_step = retail
        .walk
        .and_then(|w| w.older_step(|m, x, z| world.resolve_field_slide(m, x, z)));
    let g = &session.camera.globals.0;
    let camera = CameraObs {
        pitch: g[0] as i16,
        yaw: g[1] as i16,
        h: g[9] as i16,
        eye: [g[3], g[4], g[5]],
        focus: [g[6], g[8]],
    };
    let mode = world.mode;
    let fog_gate = world.fog.gate;
    let save = world.save_full();
    let scene = session.host.scene.as_ref().map(|s| s.name.clone());
    // The engine's `_DAT_8007BAC8`: a park-sentinel start (`0x1000`, the
    // ending scenes') reaches no director, but it is the word retail holds.
    let bgm_id = session.host.bgm_track_word.or(director.last);
    let player_facing = world.player_actor_slot.and_then(|s| {
        world
            .actors
            .get(s as usize)
            .map(|a| a.move_state.render_26.wrapping_sub(0x800))
    });
    let man = session
        .host
        .scene
        .as_ref()
        .and_then(|s| s.field_man_payload(&session.host.index).ok().flatten());
    let man_file = man
        .as_ref()
        .and_then(|man| legaia_scene_formats::man_section::parse(man).ok());
    let n0 = man_file
        .as_ref()
        .map(|mf| mf.header.partition_counts[0].max(0) as u16);
    // Placements no script or walk has given a live position: they stand on
    // their MAN seat with the spawn heading.
    let spawn_placements: Vec<(u8, i16, i16)> = match (&man_file, &man) {
        (Some(mf), Some(man)) => mf
            .actor_placements(man)
            .into_iter()
            .filter_map(|p| Some((u8::try_from(p.index).ok()?, p.world_x, p.world_z)))
            .collect(),
        _ => Vec::new(),
    };
    let world = &session.host.world;
    if std::env::var_os("LEGAIA_RC_NPC_Y").is_some()
        && let Some(n0) = n0
    {
        // `+0x10 & 2` is the visibility cull: the height arm holds, nothing draws.
        for a in retail
            .actor_facings
            .iter()
            .filter(|a| !npc_parked(a.x, a.z) && a.flags & 2 == 0)
        {
            let Some(slot) = a.flat.checked_sub(n0).and_then(|s| u8::try_from(s).ok()) else {
                continue;
            };
            let y = world.field_npc_render_y(slot, a.x, a.z);
            if (y - i32::from(a.y)).abs() > 8 {
                eprintln!(
                    "[npc-y] {} flat {} at ({}, {}) +0x10={:08X}: retail {} engine {y}",
                    retail.scene, a.flat, a.x, a.z, a.flags, a.y
                );
            }
        }
    }
    if std::env::var_os("LEGAIA_RC_NPC_EXTRA").is_some()
        && let Some(n0) = n0
    {
        // A placement the engine stands on the map with no retail node for
        // its flat index: the `npcs` channel walks retail's nodes, so an
        // extra is scored nowhere.
        for (&slot, &(x, z)) in &world.npcs.positions {
            let flat = n0 + u16::from(slot);
            if npc_parked(x, z) || retail.actor_facings.iter().any(|a| a.flat == flat) {
                continue;
            }
            let flags = world
                .field_vm
                .channels
                .iter()
                .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                .map_or(0, |c| c.ctx.flags);
            eprintln!(
                "[npc-extra] {} slot {slot} flat {flat} at ({x}, {z}) engine +0x10={flags:08X}",
                retail.scene
            );
        }
    }
    let npc_facings = n0
        .map(|n0| {
            world
                .npcs
                .positions
                .iter()
                .map(|(&slot, &(x, z))| {
                    let h = world.npcs.heading(slot);
                    (n0 + u16::from(slot), (h.wrapping_sub(0x800), x, z))
                })
                .collect()
        })
        .unwrap_or_default();
    // Placements no script or walk has surfaced a position for: the facing
    // dump's rows, not scored.
    let npc_seated_facings = n0
        .map(|n0| {
            spawn_placements
                .iter()
                .filter(|(slot, _, _)| !world.npcs.positions.contains_key(slot))
                .map(|&(slot, x, z)| {
                    let h = world.npcs.heading(slot);
                    (n0 + u16::from(slot), (h.wrapping_sub(0x800), x, z))
                })
                .collect()
        })
        .unwrap_or_default();
    let npc_rows = n0
        .map(|n0| super::npc_census::engine_npc_rows(&session.host.world, n0))
        .unwrap_or_default();
    EngineObs {
        scene,
        mode,
        player,
        floor_at_retail,
        walk_floors,
        walk_older_step,
        camera,
        bgm_id,
        bgm_held: director.held,
        fog_gate,
        view_window: session.camera.zone.view_window,
        view_window_in_pass,
        save,
        menu_subscreen,
        script: None,
        player_facing,
        npc_facings,
        npc_seated_facings,
        npc_rows,
        npc_around: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Continue's presses take the Load to its read beat, the question's
    /// slide waited out, and the result line comes up behind it.
    #[test]
    fn a_continue_reaches_the_loads_read_beat() {
        let (select, to_result) = load_commit_session().expect("the Load commits");
        assert_eq!(select.committing_work(), Some(true));
        assert!(to_result > 0);
    }
}

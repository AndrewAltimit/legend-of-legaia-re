//! The `play-window` engine-runner entry points (`cmd_play_window` /
//! `cmd_play_window_with_record`) and the launch stages they run in order:
//! the intro movie, the session open and its scene entry, the debug seeds,
//! the UI asset decode, the window assembly and the event loop.

use super::*;

#[path = "run/app_assembly.rs"]
mod app_assembly;
#[path = "run/scene_resources.rs"]
mod scene_resources;
#[path = "run/session_seeding.rs"]
mod session_seeding;
#[path = "run/ui_assets.rs"]
mod ui_assets;

use app_assembly::WindowParts;
pub(super) use scene_resources::*;
pub(super) use session_seeding::*;
use ui_assets::*;

#[allow(clippy::too_many_arguments)]
pub fn cmd_play_window(
    scene: &str,
    extracted_root: &Path,
    disc: Option<&Path>,
    enable_audio: bool,
    world_map: bool,
    str_file: Option<&Path>,
    boot_ui: bool,
    save_dir: &Path,
    card: Option<&Path>,
    cutscene_map_path: Option<&Path>,
    cheat_file: Option<&Path>,
    cheat_strict: bool,
    live_loop: bool,
    player_battle: bool,
    party: Option<&str>,
    vm_dialogue: bool,
    terrain_y: bool,
    edge_collision: bool,
    solid_npcs: bool,
    live_npcs: bool,
    damage_finish: bool,
    battle_bgm: Option<u16>,
    screenshot: Option<super::ScreenshotConfig>,
    seed_party: bool,
    battle: Option<&str>,
    fidelity: super::LaunchFidelity,
    debug_seeds: super::DebugSeeds,
) -> Result<()> {
    #[cfg(feature = "test-control")]
    crate::control::start();
    cmd_play_window_with_record(
        scene,
        extracted_root,
        disc,
        enable_audio,
        world_map,
        str_file,
        boot_ui,
        save_dir,
        card,
        cutscene_map_path,
        cheat_file,
        cheat_strict,
        live_loop,
        player_battle,
        party,
        vm_dialogue,
        terrain_y,
        edge_collision,
        solid_npcs,
        live_npcs,
        damage_finish,
        battle_bgm,
        screenshot,
        seed_party,
        battle,
        fidelity,
        debug_seeds,
        None,
    )
}

/// Phase 1: if a STR file is provided (or auto-resolved), play the
/// video in a window first. The user closes (or ESC) the STR window,
/// then the scene window opens.
///
/// When booting from a disc image we can resolve the scene's movie inside
/// the ISO and play it with its interleaved XA audio (read raw 2352-byte
/// sectors). Otherwise we fall back to the filesystem (video only).
///
/// winit allows one event loop per process, so the movie and the scene
/// share this one: the movie runs on it on demand and hands it back, then
/// the scene window runs on it to the end.
///
/// Screenshot mode skips the *auto-resolved* STR (an explicit `--str-file`
/// is still honoured) so a capture is not held behind a movie. The real
/// boot flow enters the prologue 3D scene with no FMV anyway; the
/// prepended STR is a preview-harness convenience.
fn play_intro_movie(
    event_loop: &mut EventLoop<()>,
    scene: &str,
    disc: Option<&Path>,
    str_file: Option<&Path>,
    cutscene_map: &legaia_engine_scene::scene::CutsceneMap,
    screenshot: bool,
    sound: bool,
) -> Result<()> {
    if screenshot && str_file.is_none() {
        // No phase-1 window; fall through to the scene window.
    } else if let Some(str_path) = str_file {
        play_str_in(event_loop, str_path, None, !screenshot, sound)?;
    } else if let (Some(disc_path), None) = (disc, str_file) {
        // Disc mode, no explicit file: resolve the scene's MV*.STR via the
        // cutscene map / heuristic and play it from the disc with audio.
        if let Some(rel) = cutscene_map.resolve(scene) {
            let iso_path = Path::new(&rel);
            match play_str_in(event_loop, iso_path, Some(disc_path), !screenshot, sound) {
                Ok(()) => {}
                Err(e) => {
                    eprintln!("info: scene '{scene}' STR '{rel}' not played from disc ({e:#})")
                }
            }
        }
    }
    Ok(())
}

/// The per-launch world switches a play window sets before its scene is
/// entered.
struct LaunchToggles {
    entry_pulse: bool,
    smart_monsters: bool,
    arts_saved_list: bool,
    tweaks: legaia_engine_session::session_switches::GameplayTweaks,
    pacing: legaia_engine_session::session_switches::Pacing,
    retail: bool,
    vm_dialogue: bool,
    terrain_y: bool,
    edge_collision: bool,
    solid_npcs: bool,
    live_npcs: bool,
    damage_finish: bool,
}

/// Set the host policy and the world switches of a freshly opened session.
fn apply_launch_toggles(
    session: &mut NativeSession,
    toggles: LaunchToggles,
) -> legaia_engine_session::session_switches::SessionSwitches {
    let LaunchToggles {
        entry_pulse,
        smart_monsters,
        arts_saved_list,
        tweaks,
        pacing,
        retail,
        vm_dialogue,
        terrain_y,
        edge_collision,
        solid_npcs,
        live_npcs,
        damage_finish,
    } = toggles;
    // The window drains every per-tick world queue itself, right after each
    // session tick (`drain_and_log_battle_events` / `drain_and_route_field_events`).
    session.set_host_drains_queues(true);
    // The window opens and drives the pause menu itself (`claim_tick` on the
    // tick's Start edge, the boot-UI arm after the wipe), as the play page
    // does. Left to the session, `tick`'s own open path fired as well, off
    // the world's pad edge, which the menu's ticks never advance: Start held
    // across the tick that closed the menu read as a fresh press on the next
    // field tick and opened it again.
    session.set_host_owns_pause_menu(true);
    // The scene-entry VDF pulse (enhancement) gate is written by the shared
    // switch set below - it must land before the first `enter_field_scene`,
    // which is where the installer runs.
    // Drive field dialogue through the inline-script field-VM runner so branch
    // handlers execute (flag-sets / scene-changes / GIVE_ITEM). On by default;
    // `--simple-dialogue` clears it to fall back to the plain typewriter panel.
    session.host.world.toggles.use_vm_dialogue = vm_dialogue;
    // The window lands its drawn frame for a framebuffer-reading `43 12`
    // copy (the ending vignettes' photo grab) - see the redraw's grab.
    session.host.world.enable_frame_grab(true);
    // Terrain follow: the player's Y rides the per-scene floor height,
    // through retail's per-frame footing glide (`FUN_801D1BA0`, 12 units a
    // vsync) rather than the step snap. `--flat-y` keeps flat Y.
    session.host.world.locomotion.follow_terrain_height = terrain_y;
    session.host.world.locomotion.vertical_settle = terrain_y;
    // Retail's three-probe leading-edge wall footprint (the `DAT_801f2214`
    // standoff), solid NPCs (the `DAT_801f21b4` actor probes) and the
    // villagers' ambient tail-section-1 wander are all retail
    // behaviour and default ON - the same three the browser play page sets
    // unconditionally. `--no-edge-collision` / `--no-solid-npcs` /
    // `--no-live-npcs` clear them (candidate-centre test, walk-through NPCs,
    // NPCs parked at their placement anchors).
    session.host.world.locomotion.leading_edge_wall_probes = edge_collision;
    session.host.world.npcs.solid = solid_npcs;
    session.host.world.npcs.animate = live_npcs;
    // Retail always runs the damage finisher (`FUN_801ddb30`) after the
    // melee roll, so it is the default; `--no-damage-finish` keeps the flat
    // pre-finisher path for comparison.
    session.host.world.toggles.use_damage_finish = damage_finish;
    // `LEGAIA_SMART_MONSTERS` is raised with the other environment switches
    // at session open (`legaia_engine_session::native::apply_env_world_toggles`);
    // `--smart-monsters` (the launcher's Smarter monsters row) raises it too.
    // `--retail` then holds every port-only switch off, whichever source
    // raised it - the play page's retail mode does the same through
    // `legaia_engine_session::session_switches`.
    let switches = legaia_engine_session::session_switches::SessionSwitches {
        smart_monsters: smart_monsters || session.host.world.toggles.smarter_monster_targeting,
        world_map_markers: session.host.world.toggles.overworld_marker_overlay,
        entry_pulse,
        battle_frame_cadence: session.host.world.toggles.battle_sm_frame_cadence,
        arts_saved_list: arts_saved_list || session.host.world.toggles.arts_saved_list,
        tweaks,
        pacing,
        retail,
    };
    switches.apply(&mut session.host.world.toggles);
    // A voiced cutscene and a voiced battle frame play at a console's CD
    // pace, as on the play page; `LEGAIA_FIELD_CD_TIMING=pcsx-redux` /
    // `LEGAIA_BATTLE_CD_TIMING=pcsx-redux` keep PCSX-Redux's, which every
    // comparison child sets (`legaia_engine_core::world::play_cd_timing`).
    legaia_engine_session::native::play_cd_timing().apply(&mut session.host.world.toggles);
    // `LEGAIA_DIAG_IMMEDIATE_PAD=1`: the pad reaches the game on the tick it
    // is pressed even under `--retail` (`WorldToggles::immediate_pad`), for a
    // harness whose press script is authored in one-tick edges.
    if std::env::var_os("LEGAIA_DIAG_IMMEDIATE_PAD").is_some() {
        session.host.world.toggles.immediate_pad = true;
    }
    switches
}

/// `LEGAIA_DIAG_CAST_PACE=1`: a `--screenshot` run takes the cast speed
/// controls, for filming them off a `--pad-script`. Without it a scripted
/// run ticks once a redraw whatever is pressed.
pub(super) fn diag_cast_pace() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LEGAIA_DIAG_CAST_PACE").is_some())
}

/// Enter the launch scene: a `--resume-save` landing through the card-load
/// path, an overworld through the world-map entry, anything else through the
/// live field entry.
fn enter_launch_scene(
    session: &mut NativeSession,
    scene: &str,
    world_map: bool,
    debug_seeds: &super::DebugSeeds,
    field_live_opts: &legaia_engine_session::session::FieldLiveOpts,
) -> Result<()> {
    // The direct `--scene` entry is this window's scene picker: a cold entry
    // (no save, no New Game) seeds the full Vahn / Noa / Gala party through
    // the engine's one picker seed (`World::seed_picker_party`), the same one
    // the browser play page's picker reaches. The boot-UI NEW GAME still
    // reseeds retail's Vahn-alone roster; `--seed-party` does too.
    if let Some(defaults) = session.host.new_game_defaults.as_mut() {
        defaults.picker_party = true;
    }
    // `--expansion`: the pack goes in through the one activation path before
    // any entry, so the title's New Game and Continue, and a `--resume-save`
    // below, play with it (a save made on one of its maps returns to that
    // map). Without a save, `--map` is the launch scene: its base scene
    // loads under it, so the render build draws it like any field scene.
    // A pack map's exits prepare the maps they lead to on a worker thread,
    // so stepping through one swaps in a ready map
    // (`legaia_engine_scene_host::expansion_preload`).
    session.host.set_expansion_preload(true);
    if let Some(launch) = debug_seeds.expansion.as_ref() {
        let pack = launch.load()?;
        log::info!(
            "play-window: expansion pack '{}' {} ({})",
            pack.manifest.name,
            pack.manifest.version,
            launch.pack.display()
        );
        session
            .host
            .activate_expansion_pack(std::sync::Arc::new(pack))?;
        if let Some(map) = launch.map.as_deref()
            && debug_seeds.resume_save.is_none()
        {
            let mode = session.enter_expansion_map_live(map, &launch.spawn, field_live_opts)?;
            log::info!("play-window: entered expansion map '{map}' (mode={mode:?})");
            return Ok(());
        }
    }
    // Which entry a scene takes is the scene's own property, decided by the
    // one engine predicate every host asks (`is_world_map_scene`) - the
    // browser play page's `enter_field` and the in-world door transition both
    // route an overworld label through the world-map entry by name. Without
    // it `--scene map01` entered the overworld as a plain field scene here
    // unless `--world-map` was also passed. The flag still forces the
    // world-map entry for any other label.
    let world_map = world_map || legaia_engine_scene::scene::is_world_map_scene(scene);
    // `--resume-save`: land an LGSF file through the card-load path instead
    // of the door entry below - the order the retail comparison corpus's
    // headless channels seed with, so its image channel frames the same
    // entry. The save's resume scene wins; `--scene` covers a file without.
    let resumed = match debug_seeds.resume_save.as_deref() {
        None => None,
        Some(path) => {
            let bytes = std::fs::read(path)
                .with_context(|| format!("--resume-save: read {}", path.display()))?;
            let (sf, resume) = legaia_save::SaveFile::parse_with_resume(&bytes)
                .with_context(|| format!("--resume-save: parse {}", path.display()))?;
            let target = if resume.scene.is_empty() {
                scene.to_string()
            } else {
                resume.scene.clone()
            };
            let state = std::env::var_os("LEGAIA_SEAT_STATE_PHASE").map(|_| sf.clone());
            let landing = session.resume_save(sf, &target, field_live_opts);
            // The harness lands a save state this way
            // (`retail_compare::resume_state`): taken between two frames, its
            // next one opens a whole step later, not on the first tick, and
            // its flag bank is the visit's own.
            if let Some(sf) = state {
                use legaia_engine_save_state::WorldSaveState;
                let scratch = session.host.world.flags.story_flags;
                session.host.world.load_story_flags(&sf);
                session.host.world.flags.story_flags = scratch;
                session.host.world.reapply_man_load_entry_flags();
                session.host.world.clock.actor_vsync_accum = 0;
                session.host.world.ambient.clut_vsync_accum = 0;
            }
            log::info!(
                "play-window: --resume-save landed {} ({:?})",
                landing.kind(),
                landing.scene()
            );
            Some(session.host.world.mode)
        }
    };
    let world_map = match resumed {
        Some(mode) => mode == legaia_engine_mode::mode::SceneMode::WorldMap,
        None => world_map,
    };
    // A resumed overworld leaves the developer band off: a Load is not a
    // picker entry (`World::arm_picker_world_map_debug`).
    if world_map && resumed.is_none() {
        // Load the scene's resources, route its region-keyed encounter table
        // onto the overworld, install the player, and enter world-map mode
        // (camera controller included). World::tick drives locomotion + the
        // per-tile encounter roll from the pad routed via world.set_pad.
        // A picked overworld takes the picker's story flags (it is past Rim
        // Elm's departure; `World::stage_picker_entry`) and seats the party
        // where a town exit lands them (`SceneHost::arm_picker_entry_seat`),
        // the page picker's rules too.
        session.host.world.stage_picker_entry(scene, false);
        session.host.arm_picker_entry_seat(scene);
        match session.enter_world_map_live(scene, field_live_opts) {
            Ok(mode) => {
                log::info!("play-window: entered world-map scene '{scene}' (mode={mode:?})")
            }
            Err(e) => log::warn!("play-window: enter_world_map_live('{scene}') failed: {e:#}"),
        }
        // Start in walk mode so the d-pad walks the overworld player (and the
        // per-tile encounter roll fires). The top-view debug camera (orbit /
        // zoom / pan) stays reachable via the toggle combo - the engine's
        // picker rule, which the page's scene picker asks too.
        session.host.world.arm_picker_world_map_debug();
    }
    if !world_map && resumed.is_none() {
        // Free-roam story staging: the `--scene` direct entry is the native
        // picker - stage the scene at its canonical free-roam visit (entry
        // BGM pause dropped, story-twin event flags seeded). The boot-UI
        // NEW GAME handler clears the staging again via `begin_new_game`.
        // The engine's one picker rule (`World::stage_picker_entry`), which
        // the browser page's `enter_field` asks too.
        session.host.world.stage_picker_entry(scene, false);
        // ...and seats the party where the disc's doors land them in it, on
        // the story arrival whose entry beat plays there when the scene has
        // one (`SceneHost::arm_picker_story_entry`), as the page picker does.
        session.host.arm_picker_story_entry(scene);
        // Drop into the live field scene (run record 0, install the encounter
        // table, arm the live loop). Shared with the v0.1 oracle + headless
        // drivers via `NativeSession::enter_field_live`.
        let opts = field_live_opts.clone();
        match session.enter_field_live(scene, &opts) {
            Ok(mode) => log::info!("play-window: entered field scene '{scene}' (mode={mode:?})"),
            Err(e) => log::warn!("play-window: enter_field_live('{scene}') failed: {e:#}"),
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn cmd_play_window_with_record(
    scene: &str,
    extracted_root: &Path,
    disc: Option<&Path>,
    enable_audio: bool,
    world_map: bool,
    str_file: Option<&Path>,
    boot_ui: bool,
    save_dir: &Path,
    card: Option<&Path>,
    cutscene_map_path: Option<&Path>,
    cheat_file: Option<&Path>,
    cheat_strict: bool,
    live_loop: bool,
    player_battle: bool,
    party: Option<&str>,
    vm_dialogue: bool,
    terrain_y: bool,
    edge_collision: bool,
    solid_npcs: bool,
    live_npcs: bool,
    damage_finish: bool,
    battle_bgm: Option<u16>,
    screenshot: Option<super::ScreenshotConfig>,
    seed_party: bool,
    battle: Option<&str>,
    fidelity: super::LaunchFidelity,
    debug_seeds: super::DebugSeeds,
    record_to: Option<RecordTarget>,
) -> Result<()> {
    // Resolve the cutscene map (explicit `--cutscene-map` override or the
    // heuristic default) and, when neither `--str-file` nor `--disc` was
    // given, the auto-resolved `op*` / `ed*` MV*.STR on disk. `cutscene_map`
    // is reused below for disc-mode STR lookup. Shared with `cmd_play`.
    let (cutscene_map, auto_str) = crate::host_setup::resolve_cutscene_map_and_str(
        cutscene_map_path,
        scene,
        extracted_root,
        str_file,
        disc,
    )?;
    // winit allows one event loop per process, so the movie and the scene
    // share this one: the movie runs on it on demand and hands it back, then
    // the scene window runs on it to the end.
    let mut event_loop = crate::platform::LoopLease::take()?;
    // A capture driver reads this line as "past the X11 startup race": a
    // child that dies of SIGSEGV without it died inside `EventLoop::new`
    // (libXi's first-use race) and is retried once
    // (`legaia_parity::window_child`). Written to stderr whatever the log
    // level: the retail-compare driver runs its children under
    // `RUST_LOG=error`, where a logged marker never reached it and every
    // later crash read as this one.
    eprintln!("{}", legaia_engine_capture::EVENT_LOOP_OPEN_MARKER);
    let audio_detached = std::env::var_os("LEGAIA_AUDIO_DETACHED").is_some_and(|v| v != "0");
    play_intro_movie(
        &mut event_loop,
        scene,
        disc,
        if screenshot.is_some() {
            str_file
        } else {
            str_file.or(auto_str.as_deref())
        },
        &cutscene_map,
        screenshot.is_some(),
        enable_audio && !audio_detached,
    )?;

    let resumed_file = debug_seeds.resume_save.clone();
    let mut app = assemble_play_window(PlayWindowLaunch {
        scene,
        extracted_root,
        disc,
        enable_audio,
        // `LEGAIA_AUDIO_DETACHED=1`: the director over a device-less output,
        // so a capture child (the cast-sequence recorder's `sfx.csv`) routes
        // every cue on a machine whose sound device it must not hold.
        // `LEGAIA_CAPTURE_AUDIO_WAV` records the mix the same way, pulled a
        // tick at a time instead of by a device.
        audio_detached: audio_detached
            || std::env::var_os("LEGAIA_CAPTURE_AUDIO_WAV").is_some_and(|v| !v.is_empty()),
        world_map,
        boot_ui,
        save_dir,
        card,
        cheat_file,
        cheat_strict,
        live_loop,
        player_battle,
        party,
        vm_dialogue,
        terrain_y,
        edge_collision,
        solid_npcs,
        live_npcs,
        damage_finish,
        battle_bgm,
        screenshot,
        seed_party,
        battle,
        fidelity,
        debug_seeds,
        record_to,
    })?;

    if let Some(copy) = resumed_file.and_then(|p| std::fs::read(p).ok()) {
        app.resumes_copy(&copy);
    }

    // A player's window reads controllers; a scripted capture's pad word
    // belongs to its script.
    // Its window chrome too: the start-up key hint is for a player, and a
    // capture must not draw it.
    // `--screenshot-chrome` keeps the hint in a capture on purpose.
    if app.screenshot.is_none() {
        app.gamepad = super::gamepad::GamepadHost::open();
    }
    if app.screenshot.as_ref().is_none_or(|s| s.chrome) {
        app.startup_hint.arm();
    }

    // On demand, not `run_app`: only `run_app_on_demand` clears the exit
    // request a phase-1 movie left on this loop. Through `run_app` the game
    // would see that stale exit and quit on its first iteration.
    crate::platform::run_app(&mut event_loop, &mut app)?;
    // A window that never opened ends the loop with nothing on screen. Exit
    // as a failure, so a launcher or Explorer that started the game says why
    // rather than taking it for a game the player closed.
    if let Some(why) = app.win.open_error.take() {
        log::error!("window: {why}");
        if why.contains(legaia_engine_render::WINDOW_REFUSED) {
            anyhow::bail!("could not open the game window: computer too busy, please try again");
        }
        anyhow::bail!("could not open the game window: update your graphics driver");
    }
    // After the event loop returns, flush any pending record log. The
    // Escape / CloseRequested handlers also flush proactively so a
    // mid-run crash still produces a partial replay file - the trailing
    // flush is the safety net.
    if let Some(log) = app.record_log.as_mut()
        && let Err(e) = log.flush()
    {
        log::error!("record: flush on exit failed: {e:#}");
    }
    if crate::platform::get().is_some() {
        // The launcher is this process's other window; it opens next.
        app.leave_platform_game();
        return Ok(());
    }
    if app.from_launcher {
        app.leave_game();
    }
    if app.to_launcher {
        drop(app);
        crate::window::exit_process(legaia_app_theme::game_exit::BACK_TO_LAUNCHER_EXIT);
    }
    Ok(())
}

/// Everything a launch decides before the window exists: the `play-window`
/// command-line surface minus the intro movie, which needs the event loop.
/// [`assemble_play_window`] turns it into the app the loop runs; the
/// headless driver (`window::headless`) builds one with the CLI defaults.
pub(super) struct PlayWindowLaunch<'a> {
    pub(super) scene: &'a str,
    pub(super) extracted_root: &'a Path,
    pub(super) disc: Option<&'a Path>,
    pub(super) enable_audio: bool,
    /// Open the audio director over a device-less output
    /// (`AudioOut::detached`) rather than the machine's device: the headless
    /// driver's audio, which routes every command and sounds nothing.
    pub(super) audio_detached: bool,
    pub(super) world_map: bool,
    pub(super) boot_ui: bool,
    pub(super) save_dir: &'a Path,
    pub(super) card: Option<&'a Path>,
    pub(super) cheat_file: Option<&'a Path>,
    pub(super) cheat_strict: bool,
    pub(super) live_loop: bool,
    pub(super) player_battle: bool,
    pub(super) party: Option<&'a str>,
    pub(super) vm_dialogue: bool,
    pub(super) terrain_y: bool,
    pub(super) edge_collision: bool,
    pub(super) solid_npcs: bool,
    pub(super) live_npcs: bool,
    pub(super) damage_finish: bool,
    pub(super) battle_bgm: Option<u16>,
    pub(super) screenshot: Option<super::ScreenshotConfig>,
    pub(super) seed_party: bool,
    pub(super) battle: Option<&'a str>,
    pub(super) fidelity: super::LaunchFidelity,
    pub(super) debug_seeds: super::DebugSeeds,
    pub(super) record_to: Option<RecordTarget>,
}

/// The launch stages after the intro movie: the session, its launch switches
/// and its scene, the debug seeds, the UI asset decode and the window state.
/// Creates no window and no renderer.
pub(super) fn assemble_play_window(launch: PlayWindowLaunch<'_>) -> Result<PlayWindowApp> {
    legaia_engine_render::profile::startup("process up");
    let PlayWindowLaunch {
        scene,
        extracted_root,
        disc,
        enable_audio,
        audio_detached,
        world_map,
        boot_ui,
        save_dir,
        card,
        cheat_file,
        cheat_strict,
        live_loop,
        player_battle,
        party,
        vm_dialogue,
        terrain_y,
        edge_collision,
        solid_npcs,
        live_npcs,
        damage_finish,
        battle_bgm,
        screenshot,
        seed_party,
        battle,
        fidelity,
        debug_seeds,
        record_to,
    } = launch;
    // The session, its launch switches and its scene. A pack with a
    // `party.toml` rewrites the boot files before anything loads
    // (`legaia_engine_session::party_override`), so it boots through its own
    // constructor; the pack itself still activates below.
    let pack_party = debug_seeds
        .expansion
        .as_ref()
        .and_then(|l| l.load().ok())
        .map(|p| p.party)
        .filter(legaia_expansion_format::party::PartySection::is_active);
    let mut session = match (disc, pack_party.as_ref()) {
        (Some(disc), Some(pack_party)) => NativeSession::open_disc_with_party(
            disc,
            &legaia_engine_session::BootConfig {
                scene: scene.to_string(),
                enable_audio,
            },
            pack_party,
            audio_detached,
            crate::launcher::data_dir()
                .map(|d| legaia_engine_session::party_override::cache_dir_in(&d))
                .as_deref(),
        )?,
        (disc, _) => match disc {
            Some(disc) if audio_detached => NativeSession::open_disc_detached_audio(
                disc,
                &legaia_engine_session::BootConfig {
                    scene: scene.to_string(),
                    enable_audio,
                },
            )?,
            None if audio_detached && extracted_root.join("PROT.DAT").exists() => {
                NativeSession::open_extracted_detached_audio(
                    extracted_root,
                    &legaia_engine_session::BootConfig {
                        scene: scene.to_string(),
                        enable_audio,
                    },
                )?
            }
            _ => crate::host_setup::open_boot_session(scene, enable_audio, extracted_root, disc)?,
        },
    };
    // A capture child replays a recorded fight whose seeds stand on the
    // recording drive's short capture-band hold
    // (`CastFxState::capture_seek_recorded`), from its first tick: a seed can
    // cross `0x6F` before the first frame is prepared.
    // A sweep films the play path, as the host pair's page plays it, and
    // seats nothing.
    session.host.world.casting.capture_seek_recorded =
        screenshot.as_ref().is_some_and(|s| s.sweep.is_none());
    let launch_switches = apply_launch_toggles(
        &mut session,
        LaunchToggles {
            entry_pulse: fidelity.entry_pulse,
            smart_monsters: fidelity.smart_monsters,
            arts_saved_list: fidelity.arts_saved_list,
            tweaks: fidelity.tweaks,
            pacing: fidelity.pacing,
            retail: fidelity.retail,
            vm_dialogue,
            terrain_y,
            edge_collision,
            solid_npcs,
            live_npcs,
            damage_finish,
        },
    );
    // Field-live arming, built once and reused: at startup for the direct path
    // and later by the boot-UI NEW GAME handler when it enters `opdeene`.
    let field_live_opts = legaia_engine_session::session::FieldLiveOpts {
        live_loop,
        player_battle,
        battle_bgm,
    };
    // `--set-flag`: raise the named system-flag bits BEFORE the scene is
    // entered, so a MAN entry script that branches on one takes the raised
    // arm. They are raised a second time after `--seed-party` below, because
    // `begin_new_game` resets the bank - dropping them there would make the
    // two flags silently exclusive.
    seed_debug_story_flags(&mut session, &debug_seeds);
    // `LEGAIA_RNG_SEED` goes in ahead of the entry as well as after it: a
    // scene's entry draws (its props' start phases) then take the seeded
    // stream, which is what a host pair needs from a page that entered
    // another scene first.
    apply_rng_seed_env(&mut session);
    enter_launch_scene(
        &mut session,
        scene,
        world_map,
        &debug_seeds,
        &field_live_opts,
    )?;

    // Debug seeds, in dependency order: the roster, the flags it resets, the
    // seat, then what reads the settled party.
    if seed_party {
        seed_new_game_party(&mut session);
    }

    // `--seed-party` calls `begin_new_game`, which clears the flag bank, so
    // the `--set-flag` bits are raised again here. The dome reads them at
    // arena entry, long after this, so this is the pass that matters for a
    // seeded ban.
    seed_debug_story_flags(&mut session, &debug_seeds);
    apply_debug_seat_env(&mut session);
    apply_capture_palette_seeds(&mut session);
    apply_capture_player_rig(&mut session);
    session.host.world.audio.replay_xa_spent = std::env::var_os("LEGAIA_SEAT_XA_SPENT").is_some();
    teach_debug_spells(&mut session, &debug_seeds);
    apply_rng_seed_env(&mut session);
    apply_start_tile_env(&mut session);
    log_battle_ui_labels(&session);
    if player_battle {
        apply_battle_tutorial_env(&mut session);
    }
    seed_demo_battle(&mut session, player_battle);
    install_debug_play_record(&mut session, &debug_seeds);
    install_debug_play_cutscene(&mut session, &debug_seeds);
    enter_debug_pack_mode(&mut session, &debug_seeds);

    // Apply the cheat file (if any) to the live World before building
    // scene resources. The applier mutates `world.party.roster` /
    // `world.party.money` / `world.clock.play_time_seconds` etc. through the
    // ram_map registry.
    if let Some(path) = cheat_file {
        apply_cheat_file(&mut session.host.world, path, cheat_strict)?;
    }

    if let Some(spec) = party {
        install_party_spec(&mut session, spec)?;
    }
    apply_debug_cheats(&mut session, &debug_seeds);
    if let Some(spec) = battle {
        arm_launch_battle(&mut session, spec, boot_ui, party);
    } else {
        apply_retail_track_env(&mut session.host.world);
    }

    // The scene's render resources and the UI assets, decoded before the
    // renderer exists.
    #[cfg(feature = "oracles")]
    let film_window = if std::env::var_os("LEGAIA_DIAG_FILM_WINDOW").is_some() {
        // The film's session replaces the launch's; the spare one stands in
        // for it while the seed finishes.
        let spare = crate::host_setup::open_boot_session(scene, false, extracted_root, disc)?;
        legaia_parity::retail_compare::film_window::FilmWindow::seat(&mut session, spare)?
    } else {
        None
    };
    let mut scene_res = build_window_scene_resources(&session)?;
    // The first scene since power-on loads over the title's VRAM, as the
    // scene host's own build of it did.
    if session.host.world.toggles.field_vram_carry
        && let Some(title) = legaia_engine_scene::scene::title_vram(&session.host.index)
    {
        let rects = &scene_res.scene_tim_rects;
        scene_res.vram.carry_unwritten(&title, rects);
    }
    // A walk film opens behind the seat's settle, whose palette edits and
    // VRAM copies stand in the session's own image. A minigame builds its
    // venue over the scene's.
    #[cfg(feature = "oracles")]
    if let Some(res) = session
        .host
        .resources
        .as_ref()
        .filter(|_| film_window.as_ref().is_some_and(|f| f.walks()))
    {
        scene_res.vram = res.vram.clone();
    }
    apply_entry_vram_seed(&mut session, &mut scene_res);
    log::info!(
        "play-window: scene '{}', {} TMDs, {} TIMs",
        scene,
        scene_res.tmds.len(),
        scene_res.tim_count
    );

    let font = load_dialog_font(&session, extracted_root);

    let mapping = legaia_engine_system::input::Mapping::load_or_default(&std::path::PathBuf::from(
        "legaia-input.toml",
    ));
    let publisher_logos_atlas_data = build_publisher_logos_atlas(&session);
    let title_screen_atlas_data = build_title_screen_atlas(&session);
    let menu_glyph_atlas_data = build_menu_glyph_atlas(&session);
    let menu_glyph_tim_bytes = read_menu_glyph_tim(&session);
    let font = attach_menu_font_cells(&session, font, &menu_glyph_tim_bytes);
    let save_menu_atlas_data = build_save_menu_atlas(&session, &menu_glyph_tim_bytes);
    let menu_window_table = read_menu_window_table(&mut session);
    let mounted_card =
        mount_card(card).map(|c| super::save_rack_disk::named_for(c, Some(&session.host.index)));
    let port1_card = Some(open_port_one_card(save_dir, Some(&session.host.index)));
    let initial_boot_ui = initial_boot_ui(
        boot_ui,
        publisher_logos_atlas_data.is_some(),
        &session.mode_seat,
    );
    #[cfg(feature = "oracles")]
    let initial_boot_ui = match film_window
        .as_ref()
        .and_then(|f| f.front_end(&mut session.mode_seat))
    {
        Some(title) => BootUiState::FrontEnd(title),
        None => initial_boot_ui,
    };

    // The window, then the loop.
    let mut app = PlayWindowApp::assemble(WindowParts {
        session,
        font,
        scene_res,
        publisher_logos_atlas_data,
        title_screen_atlas_data,
        menu_glyph_atlas_data,
        save_menu_atlas_data,
        menu_window_table,
        mapping,
        initial_boot_ui,
        mounted_card,
        port1_card,
        screenshot,
        record_to,
        field_live_opts,
        save_dir,
        extracted_root,
        disc,
    });
    #[cfg(feature = "oracles")]
    {
        if let Some(film) = &film_window {
            film.seat_overlay(&mut app.menu_runtime);
        }
        app.film_window = film_window.map(std::cell::RefCell::new);
    }
    app.apply_launch_options(fidelity);
    app.launch_switches = Some(launch_switches);
    // Which fidelity toggles this session runs off retail, once the launch
    // switches and the (possibly pinned) options have both landed: empty
    // under `--retail`.
    log::info!(
        "world: toggles off their retail value: {:?}",
        app.session.host.world.toggles.retail_deviations()
    );
    // The spell / seru display names off the boot SCUS, for the shop's Trade
    // row: read once here, as the browser play page reads them at disc load.
    app.ensure_seru_names();
    app.boot_party = pack_party;
    app.pack_reload = debug_seeds
        .expansion
        .clone()
        .map(super::pack_reload::PackReload::new);
    app.netplay = super::netplay::start_netplay(&debug_seeds.netplay, &app.session.host.world)?;
    if app.netplay.is_none() && debug_seeds.netplay.menu {
        app.netplay_menu = Some(
            super::netplay::NetMenu::new(
                debug_seeds.netplay.name.as_deref(),
                &app.remembered_room(),
            )
            .after_the_opening(),
        );
    }
    app.cheat_file = cheat_file.map(Path::to_path_buf);
    Ok(app)
}

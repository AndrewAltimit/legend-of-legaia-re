//! Top-level engine driver. The "single command" that turns extracted-disc
//! bytes into a runtime view of any CDNAME scene.
//!
//! With no subcommand it runs the first-run launcher (`launcher_window`):
//! ask for the disc image once, remember it, then boot `play-window`.
//!
//! Subcommands:
//!
//! - `info` - headless one-line summary of a scene's resolved asset chain.
//! - `list-scenes` - every CDNAME scene name with its PROT range.
//! - `play` - headless engine tick: world + camera + audio, no window.
//! - `play-window` - windowed engine: opens a wgpu surface, renders scene
//!   TMDs against the software PSX VRAM each frame. Input: arrows = D-pad,
//!   Z = Cross, Esc = quit.

#[path = "app/cli.rs"]
mod cli;
#[path = "app/commands.rs"]
mod commands;
#[path = "app/fatal_panic.rs"]
mod fatal_panic;
#[path = "app/launcher_window.rs"]
mod launcher_window;

use crate::window::{self, cmd_play_str, cmd_play_window, cmd_record};
use anyhow::Result;
use clap::Parser;
use cli::{Cli, Cmd};
#[cfg(feature = "oracles")]
use commands::{cmd_audio_trace, cmd_mode_trace, cmd_pcm_trace, cmd_sim_trace, cmd_vram_oracle};
use commands::{
    cmd_chain_editor, cmd_clut_trace, cmd_config, cmd_encounter, cmd_equip, cmd_export_glb,
    cmd_gte_replay, cmd_info, cmd_inventory, cmd_list_scenes, cmd_load, cmd_man_scripts,
    cmd_mesh_catalog, cmd_play, cmd_replay, cmd_replay_compact, cmd_save, cmd_save_select,
    cmd_scenarios, cmd_seru_capture, cmd_target_pick, cmd_title,
};
use legaia_app_theme::crash_report;
use std::path::{Path, PathBuf};

/// The subcommands behind the `oracles` feature, named so a build without it
/// says what to rebuild instead of clap's bare "unrecognized subcommand".
#[cfg(not(feature = "oracles"))]
const ORACLE_SUBCOMMANDS: &[&str] = &[
    "vram-oracle",
    "mode-trace",
    "sim-trace",
    "audio-trace",
    "pcm-trace",
    "retail-compare",
    "cast-sequence-score",
    "audio-sweep",
    "pcm-retail",
    "seq-differential",
    "cue-differential",
];

/// Restore the default SIGPIPE disposition so piping stdout (JSONL traces,
/// scene listings) into `head` terminates quietly instead of panicking with
/// "failed printing to stdout: Broken pipe".
fn reset_sigpipe() {
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

/// A `play-window` a script drives (a screenshot, a pad or key script): the
/// capture children of retail-compare, the gate and the tests. Nobody types
/// into it, so it needs no input method.
fn scripted_window(
    screenshot: bool,
    pad_script: &Option<String>,
    key_script: &Option<String>,
) -> bool {
    screenshot || pad_script.is_some() || key_script.is_some()
}

/// Open the window without an X input method. winit's X11 backend opens an
/// XIM context at startup and waits on the input-method server's replies, so
/// a wedged server (an ibus that stopped answering) leaves every new window
/// blocked at 0 CPU before it maps - a capture child, and the CI job or gate
/// waiting on it, hangs until its timeout. `@im=none` is X11's "no input
/// method"; Wayland, Windows and macOS read nothing from it.
fn no_input_method() {
    // SAFETY: called from `main` before any thread is spawned (the launcher,
    // audio and render threads all start later), so nothing reads the
    // environment concurrently.
    unsafe {
        std::env::set_var("XMODIFIERS", "@im=none");
    }
}

/// The game icon (`legaia_app_theme::icons::GAME_PNG`) on every window this
/// process opens: the launcher, the play window, the minigames window.
fn set_window_icon() {
    let decoded = (|| -> Result<(Vec<u8>, u32, u32)> {
        let mut reader = png::Decoder::new(std::io::Cursor::new(legaia_app_theme::icons::GAME_PNG))
            .read_info()?;
        let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
        let info = reader.next_frame(&mut buf)?;
        anyhow::ensure!(
            info.color_type == png::ColorType::Rgba && info.bit_depth == png::BitDepth::Eight,
            "not 8-bit RGBA"
        );
        buf.truncate(info.buffer_size());
        Ok((buf, info.width, info.height))
    })();
    match decoded {
        Ok((rgba, w, h)) => legaia_engine_render::window::set_app_icon(rgba, w, h),
        Err(e) => log::warn!("window icon: {e:#}"),
    }
}

/// The program: reads the process's command line and runs it.
pub fn main() -> Result<()> {
    reset_sigpipe();
    let mut logger =
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"));
    #[cfg(not(feature = "test-control"))]
    logger.init();
    #[cfg(feature = "test-control")]
    {
        let logger = logger.build();
        log::set_max_level(logger.filter());
        let _ = log::set_boxed_logger(Box::new(crate::control::Tee(logger)));
    }
    set_window_icon();
    #[cfg(not(feature = "oracles"))]
    if let Some(name) = std::env::args()
        .nth(1)
        .filter(|a| ORACLE_SUBCOMMANDS.contains(&a.as_str()))
    {
        anyhow::bail!(
            "`{name}` is a parity-oracle subcommand, built only with the `oracles` feature: \
             cargo build -p legaia-engine-shell --features oracles"
        );
    }
    let cli = Cli::parse();
    if let Some(Cmd::PlayWindow {
        screenshot,
        screenshot_every,
        pad_script,
        key_script,
        ..
    }) = &cli.cmd
        && scripted_window(
            screenshot.is_some() || screenshot_every.is_some(),
            pad_script,
            key_script,
        )
    {
        no_input_method();
    }
    // The windowed runs leave a file when they crash.
    if matches!(
        cli.cmd,
        None | Some(Cmd::Launch { .. } | Cmd::PlayWindow { .. } | Cmd::Play { .. })
    ) && let Some(dir) = crate::launcher::data_dir()
    {
        crash_report::install(
            crate::launcher::CRASH_PROGRAM,
            legaia_release_version::VERSION,
            &dir,
        );
    }
    // No subcommand (a double-click): the first-run launcher picks the disc,
    // then boots `play-window` on it - in this process when no picker window
    // was needed, otherwise in a child it already ran.
    let cmd = match cli.cmd {
        Some(Cmd::Launch { disc }) => Cli::parse_from(launcher_window::launch_args(&disc)?)
            .cmd
            .expect("launcher play args name a subcommand"),
        Some(cmd) => cmd,
        None => match launcher_window::run(cli.open)? {
            Some(args) => Cli::parse_from(args)
                .cmd
                .expect("launcher play args name a subcommand"),
            None => return Ok(()),
        },
    };
    // A running game ends on a panic on any of its threads, so the launcher
    // sees the crash (`fatal_panic`); the tool subcommands keep the default.
    if matches!(cmd, Cmd::PlayWindow { .. } | Cmd::Play { .. }) {
        fatal_panic::install();
    }
    run_command(cmd)
}

/// The program where a [`platform`](crate::platform) is installed, which has
/// no command line and one process: the launcher, the game it starts, and the
/// launcher again, for as long as the app lives.
pub fn run_on_platform() -> Result<()> {
    set_window_icon();
    fatal_panic::install();
    let mut failure = None;
    loop {
        let Some(args) = launcher_window::run_after(None, failure.take())? else {
            return Ok(());
        };
        let cmd = Cli::try_parse_from(args)?
            .cmd
            .expect("launcher play args name a subcommand");
        crate::launcher::begin_run();
        if let Err(e) = run_command(cmd) {
            log::error!("the game ended with an error: {e:#}");
            failure = Some(format!("The game could not run: {e:#}"));
        }
        crate::launcher::end_run();
    }
}

fn run_command(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::Launch { .. } => unreachable!("expanded into play-window above"),
        Cmd::PrepareGraphics { needs } => launcher_window::prepare::run(needs.as_deref()),
        #[cfg(feature = "oracles")]
        Cmd::RetailCompare(args) => legaia_parity::retail_compare_cli::run(args),
        #[cfg(feature = "oracles")]
        Cmd::CastSequenceScore(args) => legaia_parity::cast_sequence::run(args),
        #[cfg(feature = "oracles")]
        Cmd::CastSequenceRandTrack(args) => {
            legaia_parity::cast_sequence_strict::run_rand_track(args)
        }
        #[cfg(feature = "oracles")]
        Cmd::AudioSweep(args) => legaia_parity::audio_sweep::run(args),
        #[cfg(feature = "oracles")]
        Cmd::PcmRetail(args) => legaia_parity::pcm_retail::run(args),
        #[cfg(feature = "oracles")]
        Cmd::SeqDifferential(args) => legaia_parity::seq_differential::run(args),
        #[cfg(feature = "oracles")]
        Cmd::CueDifferential(args) => legaia_parity::cue_differential::run(args),
        Cmd::Info {
            scene,
            extracted_root,
            disc,
            vram_png,
            vram_bin,
            runtime_vram,
            vram_diff_png,
            tmd_stats,
            no_targeted,
        } => cmd_info(
            &scene,
            &extracted_root,
            disc.as_deref(),
            vram_png.as_deref(),
            vram_bin.as_deref(),
            runtime_vram.as_deref(),
            vram_diff_png.as_deref(),
            tmd_stats,
            !no_targeted,
        ),
        Cmd::ListScenes {
            extracted_root,
            disc,
        } => cmd_list_scenes(&extracted_root, disc.as_deref()),
        Cmd::ExportGlb {
            scene,
            all_scenes,
            out,
            scale,
            include_sky,
            no_npcs,
            no_props,
            items,
            party,
            extracted_root,
            disc,
        } => cmd_export_glb(
            &scene,
            all_scenes,
            &out,
            scale,
            include_sky,
            no_npcs,
            no_props,
            items,
            party,
            &extracted_root,
            disc.as_deref(),
        ),
        Cmd::MeshCatalog {
            scene,
            catalog,
            sheet_dir,
            cell,
            singles,
            extracted_root,
            disc,
        } => cmd_mesh_catalog(
            &scene,
            catalog.as_deref(),
            sheet_dir.as_deref(),
            cell,
            singles,
            &extracted_root,
            disc.as_deref(),
        ),
        Cmd::ClutTrace {
            scene,
            extracted_root,
            disc,
            runtime_vram,
            max_sources,
        } => cmd_clut_trace(
            &scene,
            &extracted_root,
            disc.as_deref(),
            runtime_vram.as_deref(),
            max_sources,
        ),
        Cmd::ManScripts {
            scene,
            extracted_root,
            disc,
            all,
            disasm_record,
            disasm_partition,
            dump_man,
            variant,
            gflag_partition,
            narration,
            system_flag_census,
            motion_flag_census,
            op49_window_census,
            p2_gates,
        } => cmd_man_scripts(
            &scene,
            &extracted_root,
            disc.as_deref(),
            all,
            disasm_record,
            disasm_partition,
            dump_man.as_deref(),
            variant,
            gflag_partition,
            narration,
            system_flag_census,
            motion_flag_census,
            op49_window_census,
            p2_gates,
        ),
        #[cfg(feature = "oracles")]
        Cmd::VramOracle {
            scene,
            extracted_root,
            disc,
            runtime_vram,
            scenario,
            manifest,
            frames,
            strict,
            diff_png,
            tiles,
            rows_csv,
            clut_regions,
        } => cmd_vram_oracle(VramOracleArgs {
            scene: scene.as_deref(),
            extracted_root: &extracted_root,
            disc: disc.as_deref(),
            runtime_vram: runtime_vram.as_deref(),
            scenario: scenario.as_deref(),
            manifest: &manifest,
            frames,
            strict,
            diff_png: diff_png.as_deref(),
            tiles,
            rows_csv: rows_csv.as_deref(),
            clut_regions,
        }),
        #[cfg(feature = "oracles")]
        Cmd::ModeTrace {
            scene,
            extracted_root,
            disc,
            scenario,
            manifest,
            frames,
            out,
            strict,
        } => cmd_mode_trace(ModeTraceArgs {
            scene: scene.as_deref(),
            extracted_root: &extracted_root,
            disc: disc.as_deref(),
            scenario: scenario.as_deref(),
            manifest: &manifest,
            frames,
            out: &out,
            strict,
        }),
        #[cfg(feature = "oracles")]
        Cmd::SimTrace {
            scene,
            extracted_root,
            disc,
            frames,
            no_field_live,
            out,
        } => cmd_sim_trace(
            &scene,
            &extracted_root,
            disc.as_deref(),
            frames,
            !no_field_live,
            &out,
        ),
        #[cfg(feature = "oracles")]
        Cmd::AudioTrace {
            scene,
            extracted_root,
            disc,
            scenario,
            manifest,
            frames,
            bgm_id,
            out,
            retail_jsonl,
            strict,
            per_voice,
            retail_keyon_csv,
            pin_bgm,
            retail_keyon_owner,
        } => cmd_audio_trace(AudioTraceArgs {
            scene: scene.as_deref(),
            extracted_root: &extracted_root,
            disc: disc.as_deref(),
            scenario: scenario.as_deref(),
            manifest: &manifest,
            frames,
            bgm_id,
            out: &out,
            retail_jsonl: retail_jsonl.as_deref(),
            strict,
            per_voice,
            retail_keyon_csv: retail_keyon_csv.as_deref(),
            pin_bgm,
            retail_keyon_owner,
        }),
        #[cfg(feature = "oracles")]
        Cmd::PcmTrace {
            scene,
            extracted_root,
            disc,
            scenario,
            manifest,
            frames,
            bgm_id,
            retail_save,
            engine_wav,
            retail_wav,
            strict,
        } => cmd_pcm_trace(PcmTraceArgs {
            scene: scene.as_deref(),
            extracted_root: &extracted_root,
            disc: disc.as_deref(),
            scenario: scenario.as_deref(),
            manifest: &manifest,
            frames,
            bgm_id,
            retail_save: retail_save.as_deref(),
            engine_wav: engine_wav.as_deref(),
            retail_wav: retail_wav.as_deref(),
            strict,
        }),
        Cmd::Replay {
            input,
            out,
            strict,
            packs,
        } => cmd_replay(&input, &out, strict, &packs),
        Cmd::ReplayCompact { files, check } => cmd_replay_compact(&files, check),
        Cmd::Record {
            out,
            scene,
            extracted_root,
            disc,
            no_audio,
            world_map,
            save_dir,
            scenario,
            rng_seed,
        } => cmd_record(
            &out,
            &scene,
            &extracted_root,
            disc.as_deref(),
            !no_audio,
            world_map,
            &save_dir,
            scenario.as_deref(),
            rng_seed,
        ),
        Cmd::Play {
            scene,
            extracted_root,
            disc,
            frames,
            no_audio,
            frame_ms,
            str_file,
            cutscene_map,
        } => cmd_play(
            &scene,
            &extracted_root,
            disc.as_deref(),
            frames,
            !no_audio,
            frame_ms,
            str_file.as_deref(),
            cutscene_map.as_deref(),
        ),
        Cmd::PlayWindow {
            scene,
            extracted_root,
            disc,
            no_audio,
            world_map,
            str_file,
            boot_ui,
            save_dir,
            card,
            cutscene_map,
            cheat_file,
            cheat_strict,
            no_live_loop,
            no_player_battle,
            party,
            simple_dialogue,
            flat_y,
            no_edge_collision,
            no_solid_npcs,
            no_live_npcs,
            no_damage_finish,
            battle_bgm,
            screenshot,
            screenshot_tick,
            screenshot_chrome,
            screenshot_every,
            screenshot_dir,
            screenshot_last_tick,
            screenshot_aspects,
            screenshot_looks,
            pad_script,
            key_script,
            seed_party,
            battle,
            dynamic_lighting,
            no_dynamic_lighting,
            no_dyn_shadows,
            no_entry_pulse,
            smart_monsters,
            arts_saved_list,
            no_smooth_motion,
            load_pauses,
            no_instant_controls,
            no_shiny_seru,
            flee_exp,
            exp_rate,
            gold_rate,
            no_fortress_encounter_fix,
            no_tetsu_spar_fix,
            no_enemy_item_cursor_fix,
            jewel_fix,
            no_hp_readout_guard,
            heal_numerals,
            // The retired opt-out: the default it asks for is the default.
            no_heal_numerals: _,
            no_stone_scale_fix,
            no_bio_castle_approach,
            spirit_ap,
            damage_ap,
            seru_catch_rate,
            enemy_attack_count,
            enemy_stat_scale,
            carry_tweaks,
            equipment_drops,
            save_anywhere,
            action_movement,
            no_occlusion_fade,
            no_script_walk,
            pal_50hz,
            no_ssao,
            spatial_aa,
            sharpen,
            color_grade,
            texture_filter,
            no_volumetric_fog,
            psx_render,
            fullscreen,
            windowed,
            window_scale,
            aspect,
            no_widescreen,
            render_scale,
            temporal_aa,
            temporal_aa_quality,
            low_latency,
            frame_limit,
            pillarbox_cutscenes,
            ui_layout,
            ui_layout_file,
            display_filter,
            retail,
            learn_spell,
            set_flag,
            play_record,
            play_cutscene,
            expansion,
            expansion_watch,
            map,
            spawn,
            pack_mode,
            host,
            join,
            room,
            name,
            multiplayer,
            resume_save,
            cheat_level,
            cheat_gold,
            cheat_coins,
            cheat_fishing,
            cheat_item,
            cheat_max_ap,
            cheat_restore,
            cheat_seru,
            cheat_arts,
            cheat_max_items,
            cheat_noclip,
            cheat_travel,
        } => cmd_play_window(
            &{
                // The session's layout file, installed before the window
                // opens (`ui_layout::install_layout_file`).
                if let Some(path) = ui_layout_file.as_deref() {
                    let text = std::fs::read_to_string(path)
                        .map_err(|e| anyhow::anyhow!("read {}: {e}", path.display()))?;
                    let file = legaia_engine_ui::ui_layout::LayoutFile::from_toml(&text)
                        .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
                    for w in legaia_engine_ui::ui_layout::LayoutFile::ignored_keys(&text) {
                        log::warn!("{}: {w}", path.display());
                    }
                    legaia_engine_ui::ui_layout::install_layout_file(Some(file));
                } else if screenshot.is_none() && pad_script.is_none() && key_script.is_none() {
                    // The launcher's and the `F12` page's saved file
                    // (`OptionsState::ui_layout_file`); a scripted run reads
                    // no player choice it was not handed.
                    let opts = legaia_engine_menus::options::OptionsState::load_or_default(
                        std::path::Path::new(window::OPTIONS_CONFIG_FILE),
                    );
                    if let Err(e) = crate::launcher::install_saved_ui_layout_file(
                        opts.ui_layout_file.as_deref(),
                    ) {
                        log::warn!("UI layout file: {e}; the built-in layouts stand");
                    }
                }
                scene
            },
            &extracted_root,
            disc.as_deref(),
            !no_audio,
            world_map,
            str_file.as_deref(),
            boot_ui,
            &save_dir,
            card.as_deref(),
            cutscene_map.as_deref(),
            cheat_file.as_deref(),
            cheat_strict,
            !no_live_loop,
            !no_player_battle,
            party.as_deref(),
            !simple_dialogue,
            !flat_y,
            !no_edge_collision,
            !no_solid_npcs,
            !no_live_npcs,
            !no_damage_finish,
            battle_bgm,
            window::ScreenshotConfig::from_args(
                screenshot,
                screenshot_tick,
                screenshot_every,
                screenshot_dir,
                screenshot_last_tick,
                pad_script.as_deref(),
                key_script.as_deref(),
            )?
            .map(|s| {
                s.with_chrome(screenshot_chrome)
                    .with_sweep_aspects(screenshot_aspects)
                    .with_sweep_looks(screenshot_looks)
            }),
            seed_party,
            battle.as_deref(),
            if retail {
                window::LaunchFidelity {
                    // `--dynamic-lighting` beside `--retail` keeps enhanced
                    // lighting on over the pinned session: the retail-compare
                    // corpus's enhanced smoke tier.
                    dynamic_lighting: Some(dynamic_lighting),
                    psx_render,
                    window: window::WindowLaunch::from_flags(fullscreen, windowed, window_scale)
                        .with_view(
                            if no_widescreen {
                                Some(legaia_engine_camera::widescreen::ViewAspect::Original)
                            } else {
                                aspect
                            },
                            render_scale,
                        )
                        .with_pillarbox(pillarbox_cutscenes)
                        .with_ui_layout(ui_layout)
                        .with_temporal_aa(temporal_aa, temporal_aa_quality)
                        .with_pacing(low_latency, frame_limit),
                    pal_clock: pal_50hz,
                    // Held off with the rest, and known: a save made
                    // meanwhile must still say it was not taken over.
                    tweaks: legaia_engine_session::session_switches::GameplayTweaks {
                        carried: carry_tweaks,
                        ..legaia_engine_session::session_switches::GameplayTweaks::retail()
                    },
                    ..window::LaunchFidelity::retail()
                }
            } else {
                window::LaunchFidelity {
                    dynamic_lighting: if no_dynamic_lighting {
                        Some(false)
                    } else if dynamic_lighting {
                        Some(true)
                    } else {
                        None
                    },
                    dyn_shadows: !no_dyn_shadows,
                    entry_pulse: !no_entry_pulse,
                    smart_monsters,
                    arts_saved_list,
                    tweaks: legaia_engine_session::session_switches::GameplayTweaks {
                        shiny_seru: !no_shiny_seru,
                        flee_exp,
                        exp_rate_permille: exp_rate.unwrap_or(
                            legaia_engine_session::session_switches::GameplayTweaks::default()
                                .exp_rate_permille,
                        ),
                        gold_rate_permille: gold_rate
                            .unwrap_or(legaia_engine_core::world::GOLD_RATE_RETAIL),
                        fortress_encounter_fix: !no_fortress_encounter_fix,
                        tetsu_spar_fix: !no_tetsu_spar_fix,
                        enemy_item_cursor_fix: !no_enemy_item_cursor_fix,
                        jewel_fix,
                        hp_readout_guard: !no_hp_readout_guard,
                        heal_numerals,
                        stone_scale_fix: !no_stone_scale_fix,
                        bio_castle_approach: !no_bio_castle_approach,
                        spirit_ap: spirit_ap.unwrap_or(legaia_engine_core::world::SPIRIT_AP_RETAIL),
                        damage_ap: damage_ap.unwrap_or(legaia_engine_core::world::DAMAGE_AP_RETAIL),
                        seru_catch_pct: seru_catch_rate,
                        enemy_attack_permille: enemy_attack_count
                            .unwrap_or(legaia_engine_core::world::SCALE_RETAIL),
                        enemy_stat_permille: enemy_stat_scale
                            .unwrap_or(legaia_engine_core::world::SCALE_RETAIL),
                        bonus_drop: equipment_drops,
                        save_anywhere,
                        action_movement,
                        carried: carry_tweaks,
                    },
                    pacing: legaia_engine_session::session_switches::Pacing {
                        smooth_motion: !no_smooth_motion,
                        skip_load_pauses: !load_pauses,
                        instant_controls: !no_instant_controls,
                    },
                    occlusion_fade: !no_occlusion_fade,
                    script_walk: !no_script_walk,
                    pal_clock: pal_50hz,
                    ssao: !no_ssao,
                    post_fx: window::PostFxLaunch {
                        spatial_aa,
                        sharpen,
                        color_grade,
                    },
                    volumetric_fog: !no_volumetric_fog,
                    retail: false,
                    psx_render,
                    window: window::WindowLaunch::from_flags(fullscreen, windowed, window_scale)
                        .with_view(
                            if no_widescreen {
                                Some(legaia_engine_camera::widescreen::ViewAspect::Original)
                            } else {
                                aspect
                            },
                            render_scale,
                        )
                        .with_pillarbox(pillarbox_cutscenes)
                        .with_ui_layout(ui_layout)
                        .with_temporal_aa(temporal_aa, temporal_aa_quality)
                        .with_pacing(low_latency, frame_limit)
                        .with_display_filter(display_filter)
                        .with_texture_filter(texture_filter),
                }
            },
            window::DebugSeeds::from_args(&learn_spell, &set_flag, resume_save)?
                .with_play_record(play_record.as_deref())?
                .with_play_cutscene(play_cutscene)
                .with_expansion(expansion, map, spawn)?
                .with_expansion_watch(expansion_watch)?
                .with_pack_mode(pack_mode)
                .with_netplay(window::NetLaunch {
                    host,
                    join,
                    room,
                    name,
                    menu: multiplayer,
                })
                .with_cheats(window::PlayCheats {
                    level: cheat_level,
                    gold: cheat_gold,
                    coins: cheat_coins,
                    fishing: cheat_fishing,
                    items: cheat_item,
                    max_ap: cheat_max_ap,
                    restore: cheat_restore,
                    seru_level: cheat_seru,
                    arts: cheat_arts,
                    max_items: cheat_max_items,
                    noclip: cheat_noclip,
                    travel: cheat_travel,
                }),
        ),
        Cmd::Save {
            extracted_root,
            disc,
            save_dir,
            slot,
            party_size,
        } => cmd_save(
            &extracted_root,
            disc.as_deref(),
            &save_dir,
            slot,
            party_size,
        ),
        Cmd::Load {
            save_dir,
            slot,
            card,
            block,
        } => cmd_load(&save_dir, slot, card.as_deref(), block),
        Cmd::XaCue { ids, len, xa_dir } => {
            let parse = |t: &String| -> u32 {
                let t = t.trim();
                t.strip_prefix("0x")
                    .or_else(|| t.strip_prefix("0X"))
                    .and_then(|h| u32::from_str_radix(h, 16).ok())
                    .or_else(|| t.parse().ok())
                    .unwrap_or(0)
            };
            let ids: Vec<u32> = if ids.is_empty() {
                (0..8).map(|i| crate::xa_clip::XA_CUE_BASE + i).collect()
            } else {
                ids.iter().map(parse).collect()
            };
            print!(
                "{}",
                crate::xa_clip::report_cues(&ids, len, xa_dir.as_deref())
            );
            Ok(())
        }
        Cmd::PlayStr {
            str_file,
            disc,
            width,
            height,
        } => cmd_play_str(&str_file, disc.as_deref(), width, height),
        Cmd::Config { cmd } => cmd_config(cmd),
        Cmd::Packs { dir, json } => cmd_packs(dir.as_deref(), json),
        Cmd::Inventory {
            item,
            party_size,
            script,
        } => cmd_inventory(item, party_size, &script),
        Cmd::Equip { slot, item } => cmd_equip(slot, item),
        Cmd::GteReplay { trace, verbose } => cmd_gte_replay(&trace, verbose),
        Cmd::EntryBench {
            extracted_root,
            scenes,
            repeat,
        } => {
            let scenes: Vec<String> = scenes.split(',').map(str::to_string).collect();
            crate::window::cmd_entry_bench(&extracted_root, &scenes, repeat)
        }
        Cmd::Title { script, no_save } => cmd_title(&script, no_save),
        Cmd::SaveSelect {
            mode,
            slots,
            script,
        } => cmd_save_select(&mode, &slots, &script),
        Cmd::Encounter { rate, steps, seed } => cmd_encounter(rate, steps, seed),
        Cmd::TargetPick {
            kind,
            actor,
            script,
        } => cmd_target_pick(&kind, actor, &script),
        Cmd::ChainEditor { char_slot, script } => cmd_chain_editor(char_slot, &script),
        Cmd::SeruCapture { seru, count, party } => cmd_seru_capture(seru, count, &party),
        Cmd::Scenarios {
            manifest,
            extracted_root,
            bless,
        } => cmd_scenarios(manifest.as_deref(), &extracted_root, bless),
    }
}

/// Side-by-side compare of engine VRAM (built via the scene's targeted
/// upload) against a runtime VRAM blob from a save state. Reports the
/// per-band overlap and per-tile (64x64) diff if `tiles` is set; writes
/// the colour-coded diff PNG when `diff_png` is provided.
#[allow(clippy::too_many_arguments)]
#[cfg(feature = "oracles")]
struct VramOracleArgs<'a> {
    scene: Option<&'a str>,
    extracted_root: &'a Path,
    disc: Option<&'a Path>,
    runtime_vram: Option<&'a Path>,
    scenario: Option<&'a str>,
    manifest: &'a Path,
    frames: u64,
    strict: bool,
    diff_png: Option<&'a Path>,
    tiles: bool,
    rows_csv: Option<&'a Path>,
    clut_regions: bool,
}

/// Phase-E3 mode-trace oracle - args struct for `cmd_mode_trace`.
#[cfg(feature = "oracles")]
struct ModeTraceArgs<'a> {
    scene: Option<&'a str>,
    extracted_root: &'a Path,
    disc: Option<&'a Path>,
    scenario: Option<&'a str>,
    manifest: &'a Path,
    frames: u64,
    out: &'a Path,
    strict: bool,
}

/// Audio-trace oracle - args struct for `cmd_audio_trace`.
#[cfg(feature = "oracles")]
struct AudioTraceArgs<'a> {
    scene: Option<&'a str>,
    extracted_root: &'a Path,
    disc: Option<&'a Path>,
    scenario: Option<&'a str>,
    manifest: &'a Path,
    frames: u64,
    bgm_id: Option<u16>,
    out: &'a Path,
    retail_jsonl: Option<&'a Path>,
    strict: bool,
    per_voice: bool,
    retail_keyon_csv: Option<&'a Path>,
    pin_bgm: bool,
    retail_keyon_owner: Option<u16>,
}

#[cfg(feature = "oracles")]
struct PcmTraceArgs<'a> {
    scene: Option<&'a str>,
    extracted_root: &'a Path,
    disc: Option<&'a Path>,
    scenario: Option<&'a str>,
    manifest: &'a Path,
    frames: u64,
    bgm_id: Option<u16>,
    retail_save: Option<&'a Path>,
    engine_wav: Option<&'a Path>,
    retail_wav: Option<&'a Path>,
    strict: bool,
}

/// Decode a raw PSX STR file (2048-byte sectors) headlessly and return the
/// number of MDEC video frames that decode cleanly. Shared by the `play`
/// pre-decode pass and the in-flow cutscene driver.
fn decode_str_frame_count(str_path: &Path) -> Result<usize> {
    use psx_mdec::{MdecDecoder, str_sector::StrFrameAssembler};
    let data = std::fs::read(str_path)?;
    let n_sectors = data.len() / 2048;
    let mut asm = StrFrameAssembler::new();
    let mut decoded = 0usize;
    for i in 0..n_sectors {
        let sector = &data[i * 2048..(i + 1) * 2048];
        if let Some((hdr, bs)) = asm.push_sector(sector)? {
            let dec = MdecDecoder::new(hdr.width as u32, hdr.height as u32);
            if dec.decode_frame(&bs).is_ok() {
                decoded += 1;
            }
        }
    }
    Ok(decoded)
}

/// `legaia-engine packs`: the installed and bundled expansion packs with
/// their metadata.
fn cmd_packs(dir: Option<&Path>, json: bool) -> Result<()> {
    use crate::launcher;
    let dirs: Vec<PathBuf> = match dir {
        Some(d) => vec![d.to_path_buf()],
        None => launcher::pack_dirs(),
    };
    anyhow::ensure!(
        !dirs.is_empty(),
        "no data directory is known and no bundled packs folder was found; pass --dir"
    );
    let list = launcher::discover_packs(&dirs);
    if json {
        let rows: Vec<serde_json::Value> = list
            .iter()
            .map(|r| match r {
                Ok(i) => serde_json::json!({
                    "path": i.path, "id": i.id, "name": i.name, "version": i.version,
                    "authors": i.authors, "description": i.description,
                    "schema": i.schema, "min_engine": i.min_engine, "cover": i.cover,
                    "playable": i.playable(), "errors": i.errors, "warnings": i.warnings,
                }),
                Err((p, e)) => serde_json::json!({ "path": p, "playable": false, "errors": [e] }),
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "dir": dirs[0],
                "dirs": dirs,
                "engine": legaia_expansion_format::manifest::ENGINE_VERSION,
                "packs": rows,
            }))?
        );
        return Ok(());
    }
    let shown: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
    println!(
        "Expansion packs in {} (engine {}):",
        shown.join(" and "),
        legaia_expansion_format::manifest::ENGINE_VERSION
    );
    if list.is_empty() {
        println!("  (none - copy an .lxpack or a pack folder here)");
    }
    for r in &list {
        match r {
            Ok(i) => {
                let state = if i.playable() {
                    "playable".to_string()
                } else {
                    format!("not playable: {}", i.errors.join("; "))
                };
                println!("  {:<20} {}  [{state}]", i.id, i.summary());
                let mut facts = vec![format!("format {}", i.schema)];
                if let Some(m) = &i.min_engine {
                    facts.push(format!("needs engine {m}"));
                }
                if i.cover.is_some() {
                    facts.push("cover".into());
                }
                println!("  {:<20} {}  {}", "", facts.join(", "), i.path.display());
            }
            Err((p, e)) => println!("  {:<20} cannot be read: {e}", p.display()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::scripted_window;

    #[test]
    fn a_scripted_window_drops_the_input_method_and_a_players_keeps_it() {
        let script = Some("40:Cross".to_string());
        assert!(scripted_window(true, &None, &None));
        assert!(scripted_window(false, &script, &None));
        assert!(scripted_window(false, &None, &script));
        assert!(!scripted_window(false, &None, &None));
    }
}

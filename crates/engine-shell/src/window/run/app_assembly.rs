//! Assembling the [`PlayWindowApp`] a launch runs: the session, the decoded
//! UI assets and the launch flags in, every other field at its start value.

use super::*;

/// What a launch hands [`PlayWindowApp::assemble`].
pub(super) struct WindowParts<'a> {
    pub(super) session: NativeSession,
    pub(super) font: Font,
    pub(super) scene_res: SceneResources,
    pub(super) publisher_logos_atlas_data: Option<legaia_engine_title::publisher_logos::LogosAtlas>,
    pub(super) title_screen_atlas_data:
        Option<legaia_engine_title::title_screen_atlas::TitleScreenAtlas>,
    pub(super) menu_glyph_atlas_data: Option<legaia_engine_menus::menu_glyph_atlas::MenuGlyphAtlas>,
    pub(super) save_menu_atlas_data: Option<legaia_engine_menus::save_menu_atlas::SaveMenuAtlas>,
    pub(super) menu_window_table: Option<legaia_game_tables::menu_windows::MenuWindowTable>,
    pub(super) mapping: legaia_engine_system::input::Mapping,
    pub(super) initial_boot_ui: BootUiState,
    pub(super) mounted_card: Option<MountedCard>,
    pub(super) port1_card: Option<MountedCard>,
    pub(super) screenshot: Option<ScreenshotConfig>,
    pub(super) record_to: Option<RecordTarget>,
    pub(super) field_live_opts: legaia_engine_session::session::FieldLiveOpts,
    pub(super) save_dir: &'a Path,
    pub(super) extracted_root: &'a Path,
    pub(super) disc: Option<&'a Path>,
}

impl PlayWindowApp {
    /// The window state a launch starts from.
    pub(super) fn assemble(parts: WindowParts<'_>) -> Self {
        let WindowParts {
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
        } = parts;
        PlayWindowApp {
            session,
            font,
            scene_res: Some(scene_res),
            win: EngineWindow::new(),
            font_atlas: None,
            text_without_atlas: false,
            chrome_atlas: None,
            stall_trace: super::super::stall_trace::StallTrace::from_env(),
            pipelines_ready: false,
            resized: None,
            screen_gate: Default::default(),
            gates_when_scripted: false,
            loading_shown: false,
            load: Default::default(),
            touch_layout: std::cell::Cell::new(None),
            publisher_logos: None,
            pending_publisher_logos_atlas: publisher_logos_atlas_data,
            title_screen: None,
            pending_title_screen_atlas: title_screen_atlas_data,
            menu_glyphs: None,
            pending_menu_glyph_atlas: menu_glyph_atlas_data,
            save_menu: None,
            pending_save_menu_atlas: save_menu_atlas_data,
            menu_window_table,
            hud_present: Default::default(),
            pause_text_carry: Default::default(),
            pause_sprite_carry: Default::default(),
            uploaded_vram: None,
            meshes: Vec::new(),
            scene_tmd_data: Vec::new(),
            field_placement_draws: Vec::new(),
            field_sky_shells: Default::default(),
            field_ground_sheets: Default::default(),
            field_posed_props: Vec::new(),
            field_posed_tmds: Vec::new(),
            field_pack_tmds: Vec::new(),
            field_stager_tmds: Vec::new(),
            field_pack_mesh_idx: Vec::new(),
            field_morph_live: std::collections::HashMap::new(),
            field_morph_color_live: std::collections::HashMap::new(),
            field_morph_obj: std::collections::HashMap::new(),
            field_morph_color_obj: std::collections::HashMap::new(),
            field_morph_restage: false,
            field_morph_sig: std::collections::HashMap::new(),
            field_morph_color_sig: std::collections::HashMap::new(),
            pending_object_morphs: Vec::new(),
            color_meshes: Vec::new(),
            field_placement_color_draws: Vec::new(),
            field_placement_window_keys: Vec::new(),
            field_placement_records: Vec::new(),
            field_placement_color_records: Vec::new(),
            field_draw_lifts: Default::default(),
            field_pack_meshes: Vec::new(),
            field_pack_color_meshes: Vec::new(),
            field_placement_color_window_keys: Vec::new(),
            field_placement_cell_keys: Vec::new(),
            field_placement_color_cell_keys: Vec::new(),
            field_terrain_draws: Vec::new(),
            field_lit: Default::default(),
            draw_census: std::env::var_os("LEGAIA_DIAG_DRAWS").map(|_| Default::default()),
            field_floor_wave: Default::default(),
            coplanar_env_offsets: std::collections::HashMap::new(),
            field_terrain_color_draws: Vec::new(),
            world_map_terrain_draws: Vec::new(),
            world_map_terrain_far: Vec::new(),
            world_map_terrain_color_far: Vec::new(),
            world_map_terrain_lifts: Vec::new(),
            world_map_terrain_color_lifts: Vec::new(),
            world_map_terrain_cells: Vec::new(),
            world_map_terrain_color_cells: Vec::new(),
            world_map_terrain_color_draws: Vec::new(),
            world_map_terrain_records: Vec::new(),
            world_map_terrain_color_records: Vec::new(),
            world_map_terrain_keys: Vec::new(),
            world_map_terrain_color_keys: Vec::new(),
            world_map_deco_start: (0, 0),
            ground_heightfield: None,
            ground_src: None,
            ground_crop: None,
            field_terrain_cell_keys: Vec::new(),
            field_terrain_color_cell_keys: Vec::new(),
            field_terrain_facing: Vec::new(),
            field_terrain_color_facing: Vec::new(),
            // Headless capture harnesses can't press `F3`; let them start on the
            // wide debug vantage via the env switch.
            field_debug_camera: std::env::var_os("LEGAIA_FIELD_DEBUG_CAM").is_some(),
            pillarbox_blend: 0.0,
            menu_from_title: false,
            world_map_slot4_lines: None,
            ocean_anim: None,
            cpu_vram_base: None,
            dance_vram_restore: None,
            battle_vram: None,
            battle_intro: None,
            last_frame_field_view: None,
            frame_cutscene_view: None,
            battle_intro_vram: None,
            intro_held: None,
            intro_held_covered: false,
            battle_vram_generation: None,
            battle_faces: Vec::new(),
            battle_face_tables: Default::default(),
            dev_menu: None,
            dev_menu_draws: Vec::new(),
            dev_menu_records: false,
            fishing_banners: Default::default(),
            fishing_banner_draws: Vec::new(),
            baka_decided_logged: false,
            baka_hud_widgets: None,
            baka_chrome_frame: Vec::new(),
            baka_surface: Default::default(),
            baka_gpu: None,
            muscle_surface: Default::default(),
            muscle_gpu: None,
            muscle_mesh_key: None,
            fishing_surface: Default::default(),
            fishing_gpu: None,
            slot_cabinet_assets: None,
            slot_gpu: None,
            boot_logo_gpu: None,
            netplay: None,
            pack_reload: None,
            boot_party: None,
            netplay_menu: None,
            slot_marquee_clock: Default::default(),
            slot_dots: Vec::new(),
            dance_venue_gpu: None,
            dance_venue_failed: None,
            dance_cast_surface: Default::default(),
            dance_cast_gpu: None,
            muscle_hub: None,
            summon_actor_slot: None,
            battle_stage_mesh: None,
            battle_stage_spun_mesh: None,
            battle_stage_ribbon: None,
            battle_stage_spun_color_mesh: None,
            battle_stage_color_mesh: None,
            battle_stage_shell: None,
            battle_ground_mesh: None,
            battle_ground_cue_far: None,
            battle_ground_rgbc: legaia_engine_battle_vm::battle_ground_grid::GRID_RGBC_SETTLED,
            battle_ground_mask: Vec::new(),
            battle_ground_diag: 0,
            battle_ground_built: None,
            battle_stage_outdoor: false,
            prev_scene_mode: None,
            monster_archive: None,
            battle_mesh_base: 0,
            battle_rest_vmesh: std::collections::HashMap::new(),
            battle_color_mesh_base: 0,
            scene_aabb: ([f32::NEG_INFINITY; 3], [f32::INFINITY; 3]),
            pad: 0,
            mapping,
            keys_down: std::collections::HashSet::new(),
            persist_disabled: false,
            #[cfg(feature = "test-control")]
            control: Default::default(),
            run_rules_screen: true,
            persist_cards: false,
            pending_key_name: None,
            menu_runtime: MenuRuntime::new(save_dir.to_path_buf()),
            prev_pad: 0,
            pad_taps: Default::default(),
            gamepad: None,
            last_pad: None,
            pad_identified: None,
            panel_pad_repeat: Default::default(),
            started_at: std::time::Instant::now(),
            gamepad_held: 0,
            picker_swallow: 0,
            tick_no: 0,
            screenshot,
            sweep_next_tick: 0,
            sweep_view: None,
            battle_event_log: std::collections::VecDeque::new(),
            encounter_banner: None,
            battle_hud: legaia_engine_battle::battle_hud_state::BattleHud::new(),
            pending_dynamic_mesh_slots: Vec::new(),
            drained_spawn_slots: std::collections::HashSet::new(),
            tile_slots_queued: std::collections::HashSet::new(),
            player_color_draw: None,
            field_npc_draws: Vec::new(),
            npc_anim_srcs: std::collections::HashMap::new(),
            npc_rest_srcs: std::collections::HashMap::new(),
            npc_morph_static: std::collections::HashMap::new(),
            npc_exact: std::collections::HashMap::new(),
            npc_exact_place: std::collections::HashMap::new(),
            clone_bodies: Default::default(),
            object_turns: Default::default(),
            exact_scratch: Default::default(),
            masked_tmds: Default::default(),
            morph_tmd_scratch: Default::default(),
            npc_pose_cache: std::collections::HashMap::new(),
            npc_pose_verify: std::collections::HashMap::new(),
            npc_anim_bundles: (None, None),
            npc_bundle_special: std::collections::HashMap::new(),
            scene_actors_pending: true,
            boot_ui: initial_boot_ui,
            pause_menu_handover: false,
            card: mounted_card,
            port1_card,
            save_flow: legaia_engine_menus::save_screen::SaveScreenFlow::new(),
            options_pins: Default::default(),
            options_state: legaia_engine_menus::options::OptionsState::load_or_default(
                &std::path::PathBuf::from(OPTIONS_CONFIG_FILE),
            ),
            record_log: record_to.map(RecordLog::from_target),
            field_live_opts,
            // In-flow cutscene STR resolves from the extracted root (video only)
            // or, when booting from a disc image, straight from the ISO with its
            // interleaved XA audio. Exactly one of these is set.
            extracted_root: disc.map_or_else(|| Some(extracted_root.to_path_buf()), |_| None),
            disc_path: disc.map(|d| d.to_path_buf()),
            cutscene: None,
            movie_score: legaia_engine_system::movie::movie_audio::MovieScore::new(),
            sim_stepper: legaia_engine_field::frame_step::SimStepper::new(),
            pacing: Default::default(),
            active_dialog: None,
            seru_names: None,
            // Resolved against the persisted option right below, once the
            // options file has loaded.
            dynamic_lighting: false,
            psx_render: std::env::var_os("LEGAIA_PSX_RENDER").is_some(),
            scene_meshes_psx: false,
            env_mesh_slots: Default::default(),
            window_launch: Default::default(),
            alt_held: false,
            ctrl_held: false,
            scripted_key: false,
            shift_held: false,
            fullscreen_key_held: false,
            field_occluders: Default::default(),
            occl_fade: std::cell::RefCell::new(Default::default()),
            scene_point_lights: Vec::new(),
            scene_prop_lights: Vec::new(),
            orbit_drag_last_x: None,
            orbit_drag_last_y: None,
            last_left_press: None,
            // `atan(0.85)`: the angle the window's long-standing eye-height
            // ratio encoded, so an untouched debug vantage is unchanged.
            debug_orbit_pitch: 0.85f32.atan(),
            debug_orbit_zoom: 1.0,
            cursor_x: 0.0,
            idle_cursor: Default::default(),
            cursor_y: 0.0,
            field_party_hud: Default::default(),
            #[cfg(feature = "oracles")]
            film_window: None,
            field_party_hud_scene: None,
            diag_rows: legaia_engine_ui::diag_hud_enabled(),
            quit_prompt: None,
            from_launcher: std::env::var_os(crate::launcher::FROM_LAUNCHER_ENV).is_some(),
            to_launcher: false,
            mobile: Default::default(),
            close_prompt: None,
            notice: None,
            auto_quality: Default::default(),
            low_latency: Default::default(),
            frame_pace: Default::default(),
            player_shot_pending: false,
            player_shot_key_down: false,
            focus_paused: false,
            hotkey_help: false,
            panel_value_w: Default::default(),
            panel_wheel_rest: 0.0,
            panel_page: Default::default(),
            settings_cursor: 0,
            settings_scroll: 0,
            launch_switches: None,
            cheats_page: Default::default(),
            scenes_page: Default::default(),
            tools_page: Default::default(),
            keys_reset: Default::default(),
            settings_reset: Default::default(),
            chrome_dark: true,
            fx_outline: std::env::var_os("LEGAIA_DIAG_FX").is_some(),
            cheat_file: None,
            dev_menu_on: std::env::var_os("LEGAIA_DEV_MENU").is_some(),
            options_save_error: Default::default(),
            // Armed by `cmd_play_window_with_record` for an interactive
            // window only.
            startup_hint: Default::default(),
            walk_hint: Default::default(),
            help_key_held: None,
            caption_title: crate::window::minigames::WINDOW_TITLE.to_string(),
        }
    }

    /// Retail-shaped equipment buy: this window draws the recipient picker
    /// (window 36) and the two stat-compare windows (25 / 41) over the parked
    /// buy list (`legaia_engine_screens`), so opt into the flow and install
    /// the disc restrictions the buy-list kind dispatch reads. Same arming
    /// the browser play page performs at `load_disc`; without the table the
    /// route falls back to the quantity picker, so the opt-in is gated on it.
    ///
    /// Then the launch's option overrides and the persisted options pushed
    /// into their live consumers, before the loop starts.
    pub(super) fn apply_launch_options(&mut self, fidelity: crate::window::LaunchFidelity) {
        let crate::window::LaunchFidelity {
            volumetric_fog,
            dynamic_lighting,
            ..
        } = fidelity;
        // `--retail` pins the persisted engine-only options for this session
        // only, the way the fog override below does: nothing is written back.
        if fidelity.retail {
            self.run_rules_screen = false;
            self.options_pins.pin_retail(&mut self.options_state);
        }
        self.psx_render |= fidelity.psx_render;
        self.window_launch = fidelity.window;
        // `--display-filter`: the session's filter, pinned so the options
        // file keeps the player's own. `--retail` has pinned it off above
        // and the flag conflicts with it.
        if let Some(f) = fidelity.window.display_filter
            && !fidelity.retail
        {
            self.options_pins.pin(
                &self.options_state,
                legaia_engine_menus::options::options_pin::DISPLAY_FILTER,
            );
            self.options_state.display_filter = f;
        }
        if let Some(info) = self.session.equip_restrictions.clone() {
            self.menu_runtime.install_equip_info(info);
            self.menu_runtime.retail_equipment_buy = true;
        }

        // `--no-volumetric-fog` (and a recording, which stays on the faithful
        // render) lowers the volumetric ground-fog option for this session
        // only: the knob is pinned, so a save writes the stored value back
        // (it used to write the override into the options file on the next
        // options close or hotkey).
        if !volumetric_fog {
            self.options_pins.pin(
                &self.options_state,
                legaia_engine_menus::options::options_pin::VOLUMETRIC_FOG,
            );
            self.options_state.volumetric_fog = false;
        }
        // A recording keeps the retail movement decode the same way: the
        // replay format carries the pad stream only and replays run with the
        // `World` default (precise movement off), so a session recorded under
        // the free-angle default would not replay where it walked.
        if self.record_log.is_some() {
            self.options_pins.pin(
                &self.options_state,
                legaia_engine_menus::options::options_pin::PRECISE_MOVEMENT,
            );
            self.options_state.precise_movement = false;
        }
        // `--no-dyn-shadows` / `--no-occlusion-fade`: the same session-only
        // pin over the persisted render options the `Y` / `F4` keys and the
        // page's boxes edit.
        if !fidelity.dyn_shadows {
            self.options_pins.pin(
                &self.options_state,
                legaia_engine_menus::options::options_pin::LIGHT_SHADOWS,
            );
            self.options_state.light_shadows = false;
        }
        // The PAL console's clock (`OptionsState::pal_clock`, the PAL speed
        // row), on a PAL disc only; `--pal-50hz` pins it on for the session.
        // The sequencer rate is process-wide, so it is set here, before the
        // first score starts.
        crate::launcher::set_pal_disc(
            self.session
                .host
                .index
                .disc_version()
                .is_some_and(|v| v.is_pal()),
        );
        if fidelity.pal_clock {
            self.options_pins.pin(
                &self.options_state,
                legaia_engine_menus::options::options_pin::PAL_CLOCK,
            );
            self.options_state.pal_clock = true;
        }
        self.apply_pal_clock();
        if !fidelity.occlusion_fade {
            self.options_pins.pin(
                &self.options_state,
                legaia_engine_menus::options::options_pin::OCCLUSION_FADE,
            );
            self.options_state.occlusion_fade = false;
        }
        if !fidelity.script_walk {
            self.options_pins.pin(
                &self.options_state,
                legaia_engine_menus::options::options_pin::SCRIPT_WALK,
            );
            self.options_state.script_walk = false;
        }
        if !fidelity.ssao {
            self.options_pins.pin(
                &self.options_state,
                legaia_engine_menus::options::options_pin::SSAO,
            );
            self.options_state.ssao = false;
        }
        // `--temporal-aa` holds the temporal backend for this session; a
        // scripted run (a capture) draws without it unless the flag names
        // one. Pinned, so `Insert` still cycles it live and the stored value
        // is what persists. `--retail` pinned it off above.
        let temporal = match self.window_launch.temporal_aa {
            Some(t) => Some(t),
            None if self.scripted_run() => Some(legaia_engine_camera::temporal_aa::TemporalAa::Off),
            None => None,
        };
        if let Some(t) = temporal
            && !fidelity.retail
        {
            self.options_pins.pin(
                &self.options_state,
                legaia_engine_menus::options::options_pin::TEMPORAL_AA,
            );
            self.options_state.temporal_aa = t;
        }
        // `--spatial-aa` / `--sharpen` / `--color-grade`: the same
        // session-only pin, set to the given value. A scripted run (a
        // capture) draws without anti-aliasing unless the flag names a mode,
        // whatever the saved setting, as with temporal AA; `--retail` pinned
        // it off above.
        {
            use legaia_engine_menus::options::options_pin;
            let p = fidelity.post_fx;
            let spatial_aa = match p.spatial_aa {
                Some(v) => Some(v),
                None if self.scripted_run() && !fidelity.retail => {
                    Some(legaia_engine_camera::post_fx::SpatialAa::Off)
                }
                None => None,
            };
            if let Some(v) = spatial_aa {
                self.options_pins
                    .pin(&self.options_state, options_pin::SPATIAL_AA);
                self.options_state.spatial_aa = v;
            }
            if let Some(v) = p.sharpen {
                self.options_pins
                    .pin(&self.options_state, options_pin::SHARPEN);
                self.options_state.sharpen = v;
            }
            if let Some(v) = p.color_grade {
                self.options_pins
                    .pin(&self.options_state, options_pin::COLOR_GRADE);
                self.options_state.color_grade = v;
            }
        }
        // `LEGAIA_BATTLE_CAMERA_OPTION=<0|1|2>`: the retail-compare image
        // child plays the capture's own Battle Camera word (`0x800846C0`).
        // Pinned like the fog: a session override, which neither a loaded
        // save's word nor the options file moves.
        if let Some(v) = std::env::var("LEGAIA_BATTLE_CAMERA_OPTION")
            .ok()
            .and_then(|v| v.trim().parse::<u8>().ok())
        {
            self.options_pins.pin(
                &self.options_state,
                legaia_engine_menus::options::OptionsSetting::BattleCamera.pin_bit(),
            );
            self.options_state.battle_camera =
                legaia_engine_system::option_values::BattleCameraOpt::from_word(v);
        }
        // `LEGAIA_SOUND_OPTION=<0|1>`: the capture's own Sound word
        // (`0x800846BC`, Stereo / Monaural), pinned the same way. A state
        // saved in Monaural keys every voice at its larger side, which the
        // cast channel's recording has to as well.
        if let Some(v) = std::env::var("LEGAIA_SOUND_OPTION")
            .ok()
            .and_then(|v| v.trim().parse::<u8>().ok())
        {
            self.options_pins.pin(
                &self.options_state,
                legaia_engine_menus::options::OptionsSetting::Sound.pin_bit(),
            );
            self.options_state.audio = if v != 0 {
                legaia_engine_system::option_values::AudioMode::Mono
            } else {
                legaia_engine_system::option_values::AudioMode::Stereo
            };
        }
        // Push the loaded options into their live consumers (audio downmix)
        // before the loop starts.
        self.apply_options_side_effects();

        // Enhanced lighting: the persisted option (default on) unless the
        // command line forced it (`--dynamic-lighting` / `--no-dynamic-lighting`;
        // replays force it off).
        self.dynamic_lighting = dynamic_lighting.unwrap_or(self.options_state.enhanced_lighting);

        // Camera framing + movement toggles from the persisted options file:
        // the distance preset (default `far` - a bit more on screen than
        // retail; `T` cycles) and the precise-movement toggle (`R`). The
        // compass bias tells the engine-core camera what fixed yaw this
        // window's follow camera renders at (compass sense = the negated PSX
        // render yaw), so `NativeSession::tick`'s d-pad remap feed tracks the
        // on-screen view exactly - including after a left-mouse drag-orbit.
        self.session.camera.render_yaw_bias =
            legaia_engine_field::camera_frame::retail_field_render_yaw_bias();
        // The options' simulation knobs (precise movement, Field Move - pause
        // menu Walk / Run, retail config word 0x800846CC, which the run BUTTON
        // inverts per frame, see `World::field_run_active` - reduce flashing,
        // the battle options, the tile windows, the ground fog) and the
        // distance preset, through the session step the page also runs at
        // disc load, so the world holds them from the launch on rather than
        // from the first tick's re-assert.
        self.session.apply_option_knobs(&self.options_state, None);
        log::info!(
            "camera: distance = {} (T cycles); precise movement {} (R toggles); drag to orbit",
            self.options_state.camera_distance.label(),
            if self.options_state.precise_movement {
                "ON"
            } else {
                "off"
            }
        );
        log::info!(
            "field move: {} by default (hold the run button to invert)",
            if self.session.host.world.locomotion.run_default {
                "RUN"
            } else {
                "walk"
            }
        );
    }
}

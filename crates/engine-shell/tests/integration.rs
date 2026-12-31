//! The crate's integration tests as one test binary.
//!
//! Each `tests/<name>.rs` is a module here rather than its own binary
//! (`autotests = false` in Cargo.toml): one compile and one link instead of
//! one per file. Run a single file's tests with
//! `cargo test -p legaia-engine-shell --test integration <name>::`.

mod arts_swing_ladder;
mod attract_skip;
mod av_decode_oracle;
mod battle_banner_wide_layout_native;
mod battle_depth_replay;
mod battle_spell_plate_disc;
mod boss_approach_disc;
mod boss_rush_disc;
mod camera_settings_step_disc;
mod casino_floor_softlock;
mod cast_pace_native;
mod chapter1_boss_spine_oracle;
mod chapter1_hub_breadth_oracle;
mod chapter1_hub_depth_oracle;
mod chapter1_hub_sweep_oracle;
mod chapter1_spine_oracle;
mod contact_light_disc;
mod controller_input;
mod critical_path_replay;
mod determinism_j2;
mod dome_cast_band_ladder;
mod door_far_camera_disc;
mod door_return_audit_disc;
mod expansion_replay;
mod field_hud_battle_return;
mod field_walk_host_parity;
mod frame_pacing_disc;
mod full_game_ladder;
mod gte_sin_lut_real;
mod host_frame_parity;
mod host_screen_sfx_host_parity;
mod host_vram_parity;
mod kept_games_disc;
mod key_config_repeat_host_parity;
mod load_window_input_disc;
mod map_display_wide_layout_native;
mod menu_replay;
mod menu_window_dispatch_real;
mod minigame_replay;
mod minigame_winnings_kept;
mod mode_seat_host_parity;
mod movie_play_clock_host_parity;
mod native_card_import;
mod native_front_end;
mod native_minigame_ladder;
mod native_new_game_save_continue;
mod native_tools_page_parity;
mod netplay_room_frame_movie_host_parity;
mod netplay_two_windows;
mod new_game_title_vram_hosts;
mod occlusion_fade_sweep_disc;
mod ocean_anim_real;
mod odd_input_disc;
mod opening_hand_on_head;
mod pack_map_host_vram;
mod pal_retail_card_disc;
mod pal_saves_disc;
mod pause_blip_timing_host_parity;
mod pause_learned_content_ladder;
mod pause_menu_foot_line_native;
mod pause_save_enter_wide_layout_native;
mod pause_slide_wide_layout_native;
mod precise_wall_slide_disc;
mod preset_room_disc;
mod rebound_controls_disc;
mod repress_within_a_frame;
mod retail_compare_corpus;
mod rim_elm_opening_issues;
mod ropeway_gondola_walk_off_disc;
mod rules_screen_input_disc;
mod run_rules_random_live_disc;
mod scenarios;
mod scenes_page_windows_disc;
mod shop_slide_wide_layout_native;
mod soak_harness;
mod station_lift_gate_disc;
mod tower_lift_arrival_disc;
mod v0_1_playthrough;
mod water_gate_issues;
mod window_close_confirm;
mod window_integrity_disc;
mod world_map_camera_remap;
// --- lane K ---
mod casino_seat_round_trip;
mod dome_return_scene;
// --- lane H ---
mod baka_seat_duel_hud;
mod battle_ui_sfx_disc;
mod load_mid_script_disc;

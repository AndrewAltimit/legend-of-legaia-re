//! The crate's public-API tests, mounted into the library's unit-test target.
//!
//! Each `tests/<name>.rs` is a module here rather than its own binary
//! (`autotests = false` in Cargo.toml), and `src/lib.rs` mounts this file as
//! `#[cfg(test)] mod integration`, so the library compiles once in test mode
//! and never a second time as a plain library to link a test binary against.
//! Run a single file's tests with
//! `cargo test -p legaia-web-play --lib integration::<name>::`.

mod attached_light_page_prims;
mod battle_body_color_parity;
mod battle_hud_badges;
mod battle_overlay_parity;
mod battle_render_ladder;
mod battle_render_scene;
mod battle_table_clip_page;
mod battle_tutorial_page;
mod battle_vram_channel;
mod boot_logos_ladder;
mod cast_pace_page;
mod commit_log_all_target_page;
mod cutscene_shadow_view_page;
mod dev_menu_equip_ladder;
mod door_entry_vram_page;
mod dream_mother_light_page_prims;
mod dream_yaw_part_page_ladder;
mod element_rule_page;
mod expansion_map_over_scene;
mod expansion_map_page;
mod expansion_party_page;
mod fishing_banner_ladder;
mod fishing_line_hosts;
mod fog_page_prims;
mod front_end_audio_parity;
mod ghost_shatter_page;
mod ground_shadow_link_page;
mod jou_object_morph_page;
mod map03_conkram_shell_page;
mod map_display_pointer_page;
mod menu_depth_ladder;
mod menu_parity;
mod morph_page_ladder;
mod new_game_flow_parity;
mod occlusion_fade_page;
mod overworld_placed_actors_page;
mod page_compose_ladder;
mod page_smooth_normals;
mod passive_badge_page;
mod pause_blip_timing_page;
mod pause_slide_wide_layout;
mod pause_window_slide;
mod play_actor_tints_disc;
mod play_audio_parity;
mod play_baka_ladder_host;
mod play_boot_tables_parity;
mod play_camera_parity_disc;
mod play_cave01_naming_disc;
mod play_compass_disc;
mod play_compose_ladder;
mod play_fishing_host;
mod play_fmv_real;
mod play_minigames_host;
mod play_npc_tilt_parity;
mod play_object_moves_disc;
mod play_page_host_parity_ladder;
mod play_page_presentation_parity;
mod play_parity;
mod play_render_state;
mod play_ringside_still_disc;
mod play_scene_select_bgm;
mod play_screen_parity_disc;
mod play_sfx_channel;
mod point_card_toast_page;
mod prize_confirm_page;
mod raseru_cross_out_page;
mod resume_over_running_scene;
mod rikuroa_rockfall_rock_page;
mod rikuroa_summit_page;
mod rim_elm_variety_store_page;
mod scene_select_cutscene_page;
mod screen_effect_page_prims;
mod shop_overlay_parity;
mod showcase_bgm_switches;
mod showcase_skip_disc;
mod smooth_actors_page;
mod soft_reset_records_page;
mod spar_windows_page;
mod status_marks_page;
mod status_pager_bob_page;
mod summon_channel_object_page;
mod summon_end_target_drawn;
mod title_backdrop_parity;
mod ui_layout_page;
mod vell_bridge_grass_page;
mod view_window_crop_page;
mod water_gate_menu_wipe;
mod world_map_entrance_crossing_page;
mod world_map_sublist_sfx_page;

//! The crate's public-API tests, mounted into the library's unit-test target.
//!
//! Each `tests/<name>.rs` is a module here rather than its own binary
//! (`autotests = false` in Cargo.toml), and `src/lib.rs` mounts this file as
//! `#[cfg(test)] mod integration`, so the library compiles once in test mode
//! and never a second time as a plain library to link a test binary against.
//! Run a single file's tests with
//! `cargo test -p legaia-parity --lib integration::<name>::`.
//!
//! These are the engine-versus-capture oracles: each compares what an engine
//! or format crate derives against a retail save state, so it needs both
//! sides and lives above both.

mod ambient_rand_stream_disc;
mod arts_randomizer_runtime_e2e;
mod arts_voice_retail_capture_disc;
mod attached_light_cave01_retail_capture_disc;
mod attached_light_retail_capture_disc;
mod audio_sweep_looping_cues_disc;
mod audio_trace;
mod audio_trace_multi;
mod battle_actor_tint_retail_capture;
mod battle_anim_real;
mod battle_char_texture_live;
mod battle_clip_ladder_disc;
mod battle_face_stamp_live;
mod battle_loss_window_disc;
mod battle_monster_tags_disc;
mod battle_music_timeline_disc;
mod battle_party_palette_retail_capture;
mod battle_party_pose_live;
mod battle_stage_live;
mod bonus_drop_pool_disc;
mod camera_relative_rays_retail_capture;
mod cast_sequence_pairing;
mod cd_input_parity;
mod chapter1_frontier_ladder;
mod chest_randomizer_runtime_e2e;
mod delilas_reward_settle_real;
mod door_randomizer_runtime_e2e;
mod drop_shadow_retail_capture_disc;
mod effect_default_arm_retail_capture;
mod encounter_randomizer_runtime_e2e;
mod enemy_agl_budget_disc;
mod enemy_stager_binding;
mod evolved_summon_binding;
mod field_camera_zone_oracle;
mod field_collision_discriminator;
mod field_map_object_grid_live;
mod field_npc_entry_positions_disc;
mod field_npc_state_parity_disc;
mod field_prop_colliders_live;
mod firetail_movefx_liveness;
mod fmv_table_roundtrip;
mod fog_sheet_colour_retail_capture_disc;
mod fog_table_passes_capture_disc;
mod fortress_encounter_fix_runtime_e2e;
mod house_door_randomizer_runtime_e2e;
mod live_npc_resume_idle;
mod map_door_randomizer_runtime_e2e;
mod mednafen_cue_voice_parity;
mod mednafen_voice_parity;
mod mode_seat_boot_chain;
mod mode_trace_e3;
mod monster_drop_randomizer_runtime_e2e;
mod opening_progression_oracle;
mod overworld_draw_order_retail_capture_disc;
mod pal_tables_disc;
mod pal_walk_disc;
mod pcm_oracle;
mod point_card_strike_real;
mod prologue_sepia_retail_capture;
mod ra_seru_home_library;
mod real_saves;
mod retail_frame_oracles;
mod run_rules_patcher_parity;
mod s4_warp_endstate_oracle;
mod scene_entry_bgm;
mod scene_prescript_consumer_census_disc;
mod screen_widgets_live;
mod seq_differential_disc;
mod seru_trade_randomizer_runtime_e2e;
mod sfx_table_live;
mod sfx_vab_bank;
mod shop_randomizer_runtime_e2e;
mod sparring_exit_retail_capture;
mod spu_global_registers;
mod starting_items_randomizer_runtime_e2e;
mod steal_randomizer_runtime_e2e;
mod summon_binding_base_high;
mod summon_camera_locked_retail_capture;
mod summon_render_mode_node;
mod super_art_queue_replace;
mod town0b_battle_softlock;
mod unused_enemy_randomizer_runtime_e2e;
mod unused_item_randomizer_runtime_e2e;
mod vram_oracle_e1;
mod world_map_ocean_clut_live;
mod world_map_vram_alignment;
mod world_map_zone_camera_oracle;

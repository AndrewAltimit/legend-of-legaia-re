//! The crate's public-API tests, mounted into the library's unit-test target.
//!
//! Each `tests/<name>.rs` is a module here rather than its own binary
//! (`autotests = false` in Cargo.toml), and `src/lib.rs` mounts this file as
//! `#[cfg(test)] mod integration`, so the library compiles once in test mode
//! and never a second time as a plain library to link a test binary against.
//! Run a single file's tests with
//! `cargo test -p legaia-engine-scene --lib integration::<name>::`.

mod actor_crawl_narration_disc;
mod ambient_motion_op_census_disc;
mod battle_hud_subdraw_disc;
mod battle_stage_boss_transition;
mod cd_dma_real_prot;
mod cell_first_object_disc;
mod coplanar_residual_disc;
mod dance_marker_floor_disc;
mod effect_catalog_real;
mod env_clut_coverage_disc;
mod env_mesh_lighting_disc;
mod env_mesh_prims_disc;
mod equip_modifiers_disc;
mod field_actor_placements_disc;
mod field_dialog_boxpack_disc;
mod field_dialog_pickers_disc;
mod field_floor_layer_disc;
mod field_ground_far_bucket_disc;
mod field_ground_surface_disc;
mod field_ground_texture_pages_disc;
mod field_npc_model_source_disc;
mod field_npc_placements_disc;
mod field_object_binds_disc;
mod field_object_flat_record_binds_disc;
mod field_object_low_record_ids_disc;
mod field_occlusion_gate_disc;
mod field_prop_pose_sampler_disc;
mod field_text_free_spawn_touch_disc;
mod field_view_window_disc;
mod floor_ladder_op_census_disc;
mod fog_ground_disc;
mod goods_candidates_disc;
mod ground_sheet_disc;
mod growth_curve_disc;
mod height_tween_target_census_disc;
mod horizon_gate_op_census_disc;
mod item_effect_flags_disc;
mod man_carrier_sets_disc;
mod man_midvisit_rearrangement_disc;
mod man_variant_carrier_census_disc;
mod minigame_entry_census_disc;
mod minigame_polar_trig_tables_disc;
mod model_bank_disc;
mod motion_flag_census_disc;
mod move_vm_ext_size_uru2_disc;
mod npc_dialog_tree_disc;
mod object_record_placement_ops_disc;
mod op49_sub_op_census;
mod op49_window_census_disc;
mod opdeene_narration;
mod opening_scene_anm_bundle;
mod pal_disc_real;
mod prop_record_actor_ops_disc;
mod record_stop_marker_disc;
mod rim_elm_sparring_carrier;
mod scene_bundle_smoke;
mod sky_panels_disc;
mod spell_catalog_disc;
mod stager_lba_footprint_disc;
mod stream_file_real;
mod system_flag_census_disc;
mod system_script_halted_object_targets_disc;
mod talk_face_acquire_bind_disc;
mod town01_entry_script;
mod town01_p1_arm_sites;
mod v12_bundle_man_disc;
mod walk_field_map;
mod world_map_pack_untextured_real;

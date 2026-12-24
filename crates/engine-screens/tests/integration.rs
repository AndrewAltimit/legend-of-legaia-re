//! The crate's integration tests as one test binary.
//!
//! Each `tests/<name>.rs` is a module here rather than its own binary
//! (`autotests = false` in Cargo.toml): one compile and one link instead of
//! one per file. Run a single file's tests with
//! `cargo test -p legaia-engine-screens --test integration <name>::`.

mod balloon_fit;
mod battle_prompt_labels;
mod battle_readout_ink;
mod countdown_clock_disc;
mod dialog_box_register_disc;
mod dialog_speaker_ink_disc;
mod field_hud_menu_lock_disc;
mod field_occlusion_fade;
mod map_display_disc;
mod rules_help_fit;

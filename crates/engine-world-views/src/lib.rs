//! The play hosts' reads of a running `World` for everything but the battle
//! HUD (the field, the world map, menus, minigames and the battle bodies'
//! draws): a live
//! [`legaia_engine_core::world::World`] projected into the view models the
//! kernel crates define.
//!
//! Each module is named for the kernel module whose types it fills in: the
//! rules, layouts and view structs live in that crate (`engine-menus`,
//! `engine-minigames`, `engine-field`, `engine-scene`, `render-kernels`), and
//! the function here is the one read of live `World` state that produces
//! them. Both play hosts and `engine-screens` call these rather than reading
//! the world's fields.
//!
//! Two reads are methods rather than functions, in the style of
//! `legaia-engine-save-state`: [`passive_hud::WorldPassiveHud`] (the field's
//! passive-ability badge column) and [`minigame_caption::WorldMinigameCaption`]
//! (the line above a live minigame). Bring the trait into scope to call them.
//!
//! It sits directly above `legaia-engine-core` and nothing in the simulation
//! names it, so a change to a view rebuilds the hosts but not `World`. The
//! battle HUD's reads are the sibling crate `legaia-engine-battle-hud`.

pub mod battle_draws;
pub mod camera_view;
pub mod effect_draws;
pub mod field_view_window;
pub mod minigame_caption;
pub mod muscle_dome;
pub mod pack_mode_world;
pub mod passive_hud;
pub mod pause_screens;
pub mod preset_room;
pub mod scene_staging;
pub mod shop;
pub mod tile_board;
pub mod timed_fight;
pub mod world_map_markers;
pub mod world_map_panel_host;
pub mod world_map_sky;
// --- lane D ---
pub mod screen_passes;

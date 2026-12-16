use super::*;
use crate::renderer::letterbox_scale;
use crate::shaders::*;
// These UI helpers live in `legaia-engine-ui`.
use glam::Mat4;
use legaia_engine_ui::{apply_alpha, hp_bar_color_index, mp_bar_color_index};

mod battle_hud;
mod battle_intro_emitter;
mod blend;
mod color_space;
mod menu_overlays;
mod overworld_flat_depth_gpu;
mod pipes;
mod screen_overlay_gpu;
mod sprite_blend;
mod text_overlay;
mod title_save_screen;
mod vram_capture_gpu;
// --- lane B ---
mod fog_volume_parity;
mod page_glsl;
mod psx_spans;
mod shader_eval;
mod shading_law_parity;
mod stage_links_parity;
mod texture_filter_parity;
mod vertex_law_parity;
// The field ground's free-vantage drop, swept over a disc scene.
mod field_ground_drop_sweep_disc;
// --- end lane B ---
// --- lane L ---
mod bloom_parity;
mod display_filter_gpu;
mod display_filter_parity;
mod post_fx_gpu;
mod post_fx_parity;
mod ssao_parity;
mod taa_parity;

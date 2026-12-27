//! Browser seat of a battle body's **untextured half**: the `F*` / `G*`
//! prims its TMD carries, which the textured actor upload skips and retail's
//! body draw `FUN_80048A08` hands to the prim dispatcher's untextured leaves
//! (kernel `legaia_engine_world_views::battle_draws::battle_body_color_mesh`).
//!
//! The page uploads the half as a second scene mesh beside the body - every
//! vertex untextured (`a_flat_rgba` alpha `0`) - poses it each frame with the
//! body's pose, morph and hidden objects through its own object ids, and
//! re-sends its colour and blend streams on the body's limb and blend keys.
//! Each blend word carries the ABR the body's textured packets leave in the
//! GPU's texpage register, with the colour word's ABE and ABR ORed over it
//! (`BattleActorDrawPlan::apply_body_blend_color`), as the native window's
//! `build_battle_body_color_meshes` does per frame. Empty streams for a body
//! with no untextured prim.

use crate::runtime::LegaiaRuntime;
use wasm_bindgen::prelude::*;

impl LegaiaRuntime {
    /// Battle mesh `i`'s untextured half at rest, its object ids, and the
    /// world slot it draws for.
    fn body_color_rest(&self, i: u32) -> Option<(usize, legaia_tmd::mesh::ColorMesh, Vec<u32>)> {
        let (actor_idx, src) = self.battle_render.as_ref()?.actor_color_src(i as usize)?;
        let (mesh, ids) =
            legaia_engine_world_views::battle_draws::battle_body_color_mesh(&src.0, &src.1)?;
        Some((actor_idx, mesh, ids))
    }

    /// [`Self::body_color_rest`]'s mesh under the after-image ghost word, each
    /// primitive of ghost `g` in the draw mode it finds in the GPU's register
    /// this frame.
    fn ghost_color_rest(&self, i: u32, g: Option<u8>) -> Option<legaia_tmd::mesh::ColorMesh> {
        let (actor_idx, mut mesh, _) = self.body_color_rest(i)?;
        legaia_engine_world_views::battle_draws::ghost_color_words(&mut mesh);
        if let (Some(g), Some((_, src)), Some(host)) = (
            g,
            self.battle_render
                .as_ref()
                .and_then(|r| r.actor_color_src(i as usize)),
            self.scene_host.host(),
        ) {
            legaia_engine_world_views::battle_draws::carry_body_draw_modes(
                &host.world,
                actor_idx,
                Some(g),
                &src.0,
                &src.1,
                &mut mesh,
            );
        }
        Some(mesh)
    }

    /// [`Self::body_color_rest`] with the body's draw plan applied: the
    /// colour word's blend onto the words, bank 2's flat colours, and the Rot
    /// limb dimming.
    fn body_color_drawn(&self, i: u32) -> Option<legaia_tmd::mesh::ColorMesh> {
        self.body_color_drawn_skips(i).map(|(m, _)| m)
    }

    /// [`Self::body_color_drawn`] with its Rot-dimmed corners
    /// (`LimbDimPlan::dimmed_vertices`; empty when nothing dims).
    fn body_color_drawn_skips(&self, i: u32) -> Option<(legaia_tmd::mesh::ColorMesh, Vec<bool>)> {
        let (actor_idx, mut mesh, ids) = self.body_color_rest(i)?;
        let host = self.scene_host.host()?;
        let objects = ids.iter().copied().max().map_or(0, |m| m as usize + 1);
        let mut skip = Vec::new();
        if let Some(plan) = host.world.battle_limb_dim_plan(actor_idx, objects) {
            let ch = legaia_engine_world_views::battle_draws::battle_live_object_channels(
                &host.world,
                actor_idx,
            );
            let ids: Vec<u32> = match ch {
                Some(ch) => ids
                    .iter()
                    .map(|&o| ch.get(o as usize).copied().unwrap_or(o))
                    .collect(),
                None => ids,
            };
            plan.apply_rgb(&mut mesh.colors, &ids);
            skip = plan.dimmed_vertices(&ids);
        }
        if let Some(plan) = self.battle_draw_plan(actor_idx) {
            // A raised `+0x42` draws through the table renderer, which sets
            // each page's rule from the word and has no handler banks
            // (`battle_draws::battle_actor_table_rendered`).
            let table = legaia_engine_world_views::battle_draws::battle_actor_table_rendered(
                &host.world,
                actor_idx,
            );
            plan.apply_body_blend_color_on(&mut mesh, table);
            if !table
                && let Some((_, src)) = self
                    .battle_render
                    .as_ref()
                    .and_then(|r| r.actor_color_src(i as usize))
            {
                legaia_engine_world_views::battle_draws::carry_body_draw_modes(
                    &host.world,
                    actor_idx,
                    None,
                    &src.0,
                    &src.1,
                    &mut mesh,
                );
            }
        }
        Some((mesh, skip))
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Battle mesh `i`'s untextured half: object-local positions, `xyz` per
    /// vertex. Empty for a body with none.
    pub fn play_battle_actor_color_positions(&self, i: u32) -> Vec<f32> {
        self.body_color_rest(i)
            .map(|(_, m, _)| m.positions.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    /// The untextured half's triangle list.
    pub fn play_battle_actor_color_indices(&self, i: u32) -> Vec<u32> {
        self.body_color_rest(i)
            .map(|(_, m, _)| m.indices)
            .unwrap_or_default()
    }

    /// The untextured half's per-vertex TMD object ids (its pose rig).
    pub fn play_battle_actor_color_object_ids(&self, i: u32) -> Vec<u32> {
        self.body_color_rest(i)
            .map(|(_, _, ids)| ids)
            .unwrap_or_default()
    }

    /// The untextured half's `[cba, tsb]` stream: CBA `0`, the TSB slot its
    /// blend word, under the body's colour word this frame.
    pub fn play_battle_actor_color_cba_tsb(&self, i: u32) -> Vec<u16> {
        self.body_color_drawn(i)
            .map(|m| m.blend.iter().flat_map(|&b| [0, b]).collect())
            .unwrap_or_default()
    }

    /// A key for the draw modes the untextured half of battle mesh `i`, or of
    /// its after-image `g`, carries this frame
    /// (`BattleState::body_draw_modes`): `0` for none, and otherwise one that
    /// changes with them, so the page re-sends the blend words.
    pub fn play_battle_actor_color_mode_key(&self, i: u32, g: Option<u32>) -> u32 {
        let Some((actor_idx, _)) = self
            .battle_render
            .as_ref()
            .and_then(|r| r.actor_color_src(i as usize))
        else {
            return 0;
        };
        self.scene_host
            .host()
            .and_then(|h| {
                h.world
                    .battle
                    .body_draw_modes
                    .iter()
                    .find(|m| usize::from(m.slot) == actor_idx && m.ghost == g.map(|g| g as u8))
            })
            .map_or(0, |m| {
                m.prims.iter().fold(0x811C_9DC5, |h, &(_, mode)| {
                    (h ^ mode.map_or(4, u32::from)).wrapping_mul(0x0100_0193)
                }) | 1
            })
    }

    /// The untextured half's `[r, g, b, 0]` fill stream (alpha `0`: every
    /// vertex is an untextured prim's), dimmed and flattened as the body's.
    /// A Rot-dimmed corner carries the cue-skip alpha
    /// (`play_battle_limb_dim::mark_cue_skip`).
    pub fn play_battle_actor_color_rgba(&self, i: u32) -> Vec<u8> {
        self.body_color_drawn_skips(i)
            .map(|(m, skip)| {
                let mut out: Vec<u8> = m
                    .colors
                    .iter()
                    .flat_map(|c| [c[0], c[1], c[2], 0])
                    .collect();
                crate::play_battle_limb_dim::mark_cue_skip(&mut out, &skip);
                out
            })
            .unwrap_or_default()
    }

    /// The untextured half's `[cba, tsb]` stream as the body's after-image
    /// ghosts draw it (`battle_draws::ghost_color_words`, the native window's
    /// `build_battle_ghost_uploads`): additive, whatever word the body itself
    /// draws under. With `g`, in the modes that ghost's primitives carry this
    /// frame ([`Self::play_battle_actor_color_mode_key`]).
    pub fn play_battle_actor_ghost_color_cba_tsb(&self, i: u32, g: Option<u32>) -> Vec<u16> {
        self.ghost_color_rest(i, g.map(|g| g as u8))
            .map(|m| m.blend.iter().flat_map(|&b| [0, b]).collect())
            .unwrap_or_default()
    }

    /// The fill stream beside [`Self::play_battle_actor_ghost_color_cba_tsb`],
    /// flat per primitive. The ghost's full-weight cue replaces the colour.
    pub fn play_battle_actor_ghost_color_rgba(&self, i: u32) -> Vec<u8> {
        self.ghost_color_rest(i, None)
            .map(|m| {
                m.colors
                    .iter()
                    .flat_map(|c| [c[0], c[1], c[2], 0])
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The untextured half's object-local positions with ghost `g`'s own clip
    /// morph blended in, as `play_battle_actor_ghost_morph` gives the textured
    /// half's. Empty when the ghost's frame held no active lane.
    pub fn play_battle_actor_ghost_color_morph(&self, i: u32, g: u32) -> Vec<f32> {
        let Some((actor_idx, src)) = self
            .battle_render
            .as_ref()
            .and_then(|b| b.actor_color_src(i as usize))
        else {
            return Vec::new();
        };
        let Some(host) = self.scene_host.host() else {
            return Vec::new();
        };
        legaia_engine_world_views::battle_draws::battle_ghost_draws(&host.world)
            .iter()
            .filter(|d| d.actor_slot as usize == actor_idx)
            .nth(g as usize)
            .and_then(|d| {
                host.world
                    .battle_ghost_morphed_tmd(actor_idx, &d.morphs, &src.0)
            })
            .map(|tmd| {
                legaia_tmd::mesh::tmd_to_color_mesh(&tmd, &src.1)
                    .positions
                    .iter()
                    .flatten()
                    .copied()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The untextured half's object-local positions with the playing clip's
    /// morph lanes blended in (`World::battle_morphed_tmd`), index-aligned
    /// with [`Self::play_battle_actor_color_positions`]. Empty while no lane
    /// is active.
    pub fn play_battle_actor_color_morph(&self, i: u32) -> Vec<f32> {
        let Some((actor_idx, src)) = self
            .battle_render
            .as_ref()
            .and_then(|b| b.actor_color_src(i as usize))
        else {
            return Vec::new();
        };
        let Some(host) = self.scene_host.host() else {
            return Vec::new();
        };
        let Some(tmd) = host.world.battle_morphed_tmd(actor_idx, &src.0) else {
            return Vec::new();
        };
        legaia_tmd::mesh::tmd_to_color_mesh(&tmd, &src.1)
            .positions
            .iter()
            .flatten()
            .copied()
            .collect()
    }
}

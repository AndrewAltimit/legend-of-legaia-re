//! Browser seat of the battle draw's **Rot limb dimming** - the one
//! per-object colour rule of the battle per-actor draw `FUN_80048A08`
//! (kernel [`legaia_engine_battle_vm::battle_actor_draw`], resolved against the
//! world by `World::battle_limb_dim_plan`).
//!
//! A party member carrying a Rot limb bit draws that limb's object range
//! darkened toward a blue-black far colour. The page uploads each actor's
//! packet-colour stream once per battle, so the dimming rides a re-upload:
//! the page polls [`LegaiaRuntime::play_battle_actor_limb_key`] each frame
//! and, when it changes, re-sends [`LegaiaRuntime::play_battle_actor_limb_rgba`]
//! into the mesh's colour buffer. The native window applies the same plan
//! to its per-frame posed mesh.

use crate::runtime::LegaiaRuntime;
use wasm_bindgen::prelude::*;

/// The key bit a bank-2 body's flattened colour stream rides
/// ([`LegaiaRuntime::play_battle_actor_limb_key`]).
const FLAT_BANK_KEY: f64 = (1u64 << 52) as f64;

impl LegaiaRuntime {
    fn limb_dim_plan(
        &self,
        i: u32,
    ) -> Option<legaia_engine_battle_vm::battle_actor_draw::LimbDimPlan> {
        let br = self.battle_render.as_ref()?;
        let host = self.scene_host.host()?;
        let (actor_idx, _, ids) = br.actor_colour_stream(i as usize)?;
        let objects = ids.iter().copied().max().map_or(0, |m| m as usize + 1);
        host.world.battle_limb_dim_plan(actor_idx, objects)
    }

    /// Battle mesh `i`'s object -> draw-channel map
    /// (`legaia_engine_world_views::battle_draws::battle_live_object_channels`); `None` = identity.
    fn object_channels(&self, i: u32) -> Option<Vec<u32>> {
        let br = self.battle_render.as_ref()?;
        let host = self.scene_host.host()?;
        let (actor_idx, _, _) = br.actor_colour_stream(i as usize)?;
        legaia_engine_world_views::battle_draws::battle_live_object_channels(&host.world, actor_idx)
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// A key for battle mesh `i`'s current limb dimming: `0` when nothing
    /// dims, otherwise a hash that changes whenever the dimmed stream does.
    /// Returned as `f64` so the full 53-bit value survives the JS boundary.
    pub fn play_battle_actor_limb_key(&self, i: u32) -> f64 {
        // A body on handler bank 2 (the near-camera ghost) draws flat
        // packets, so its colour stream moves with the bank too - unless
        // the table renderer draws it, which has no handler banks.
        let flat =
            self.body_blend_plan(i).is_some_and(|p| p.flat_bank()) && !self.body_blend_table(i);
        let Some(plan) = self.limb_dim_plan(i) else {
            return if flat { FLAT_BANK_KEY } else { 0.0 };
        };
        // The channel map rides the key: a variant swapped into a dimmed
        // channel changes the stream without changing the plan.
        let mut key = plan.key();
        if let Some(ch) = self.object_channels(i) {
            for (o, &c) in ch.iter().enumerate() {
                if c as usize != o {
                    key = key.rotate_left(7) ^ ((o as u64) << 32 | u64::from(c));
                }
            }
        }
        if flat {
            key = key.rotate_left(11) ^ FLAT_BANK_KEY as u64;
        }
        (key & ((1u64 << 53) - 1)).max(1) as f64
    }

    /// Battle mesh `i`'s packet-colour stream with the limb dimming applied
    /// (the rest stream when nothing dims), then flattened to each
    /// primitive's first corner when the body draws on handler bank 2
    /// (`BattleActorDrawPlan::apply_flat_bank_colours`, as the native window
    /// does; a body the table renderer draws keeps its corners) - same layout as `play_battle_actor_flat_rgba`. Empty when the
    /// mesh has no stream.
    pub fn play_battle_actor_limb_rgba(&self, i: u32) -> Vec<u8> {
        let Some((_, flat, ids)) = self
            .battle_render
            .as_ref()
            .and_then(|b| b.actor_colour_stream(i as usize))
        else {
            return Vec::new();
        };
        let mut out = flat.to_vec();
        if let Some(plan) = self.limb_dim_plan(i) {
            match self.object_channels(i) {
                Some(ch) => {
                    let ids: Vec<u32> = ids
                        .iter()
                        .map(|&o| ch.get(o as usize).copied().unwrap_or(o))
                        .collect();
                    plan.apply_rgba(&mut out, &ids);
                }
                None => plan.apply_rgba(&mut out, ids),
            }
        }
        if let Some(blend) = self.body_blend_plan(i)
            && !self.body_blend_table(i)
            && let Some(indices) = self
                .battle_render
                .as_ref()
                .and_then(|b| b.actor_indices(i as usize))
        {
            blend.apply_flat_bank_colours(out.as_chunks_mut::<4>().0, indices);
        }
        out
    }
}

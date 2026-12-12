//! Browser seat of a battle body's **whole-mesh semi-transparency** - the
//! colour word's ABE + ABR applied to every prim the body draws
//! ([`legaia_engine_battle::battle_body_blend`]): the near-camera ghost pass
//! `FUN_8004DC68` (`B + F/4`) and the capture / defeat fade (`B + F`).
//!
//! The page uploads each actor's `[cba, tsb]` stream once per battle, and
//! its blend pass builds the per-ABR semi tail from that stream, so the
//! blend rides a re-upload: the page polls
//! [`LegaiaRuntime::play_battle_actor_blend_key`] each frame and, when it
//! changes, re-sends [`LegaiaRuntime::play_battle_actor_blend_cba_tsb`]
//! (`TmdRenderer::updateSceneMeshCbaTsb` rebuilds the tail). The native
//! window applies the same call (`BattleActorDrawPlan::apply_body_blend`) to
//! its per-frame posed mesh and to a blended body's rest mesh.

use crate::runtime::LegaiaRuntime;
use wasm_bindgen::prelude::*;

impl LegaiaRuntime {
    /// Battle mesh `i`'s draw plan this frame (`None` off a battle body).
    pub(crate) fn body_blend_plan(
        &self,
        i: u32,
    ) -> Option<legaia_engine_core::world::BattleActorDrawPlan> {
        let (actor_idx, _, _) = self
            .battle_render
            .as_ref()?
            .actor_colour_stream(i as usize)?;
        self.battle_draw_plan(actor_idx)
    }

    /// Whether battle mesh `i`'s body draws through the table renderer this
    /// frame (`battle_draws::battle_actor_table_rendered`), which sets each
    /// page's rule from the colour word rather than ORing it.
    pub(crate) fn body_blend_table(&self, i: u32) -> bool {
        let (Some(br), Some(host)) = (self.battle_render.as_ref(), self.scene_host.host()) else {
            return false;
        };
        br.actor_colour_stream(i as usize)
            .is_some_and(|(actor_idx, _, _)| {
                legaia_engine_world_views::battle_draws::battle_actor_table_rendered(
                    &host.world,
                    actor_idx,
                )
            })
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// A key for battle mesh `i`'s blend: `0` for an opaque body on the
    /// dispatcher, `1 + abr` for one whose colour word raises
    /// semi-transparency, with `8` added while the body draws through the
    /// table renderer (whose page rule differs even for an opaque word).
    pub fn play_battle_actor_blend_key(&self, i: u32) -> u32 {
        let semi = self
            .body_blend_plan(i)
            .and_then(|p| p.semi_mode())
            .map_or(0, |m| 1 + u32::from(m));
        semi + if self.body_blend_table(i) { 8 } else { 0 }
    }

    /// Battle mesh `i`'s `[cba, tsb]` stream with the body's blend applied
    /// (the rest stream for an opaque body) - same layout as
    /// `play_battle_actor_cba_tsb`. Empty when the mesh has none.
    pub fn play_battle_actor_blend_cba_tsb(&self, i: u32) -> Vec<u16> {
        let flat = self.play_battle_actor_cba_tsb(i);
        let mut pairs: Vec<[u16; 2]> = flat.as_chunks::<2>().0.to_vec();
        if let Some(plan) = self.body_blend_plan(i) {
            plan.apply_body_blend_on(&mut pairs, self.body_blend_table(i));
        }
        pairs.into_iter().flatten().collect()
    }
}

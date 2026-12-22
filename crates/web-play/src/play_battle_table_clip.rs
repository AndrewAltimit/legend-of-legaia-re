//! Browser seat of the **table renderer's slab clip** (kernel
//! `legaia_engine_world_views::battle_draws::table_clip_vram_mesh`, the port
//! of `FUN_80027F00` / `FUN_80029724`): under PSX mode a battle body whose
//! node's `+0x42` is raised draws corners the clip writes, not a fragment
//! discard against the plane.
//!
//! The clipped mesh has another corner count on every frame, so it is no
//! position stream for the mesh the page holds: the page asks for one half at
//! a time with its own rig of this frame ([`LegaiaRuntime::play_battle_clip_build`])
//! and uploads the answer as the body's companion mesh, placed already and
//! drawn without the shader clip. The native window clips its posed meshes
//! in `build_posed_actor_overrides` / `build_battle_body_color_meshes`.

use crate::runtime::LegaiaRuntime;
use legaia_engine_world_views::battle_draws as bd;
use wasm_bindgen::prelude::*;

/// The half [`LegaiaRuntime::play_battle_clip_build`] clipped last, as the
/// page's mesh streams.
#[derive(Debug, Default)]
pub(crate) struct ClipStreams {
    positions: Vec<f32>,
    uvs: Vec<u8>,
    cba_tsb: Vec<u16>,
    flat_rgba: Vec<u8>,
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Clip battle actor `i`'s textured half (`color` false) or untextured
    /// half as the table renderer does, from the page's object-local rig of
    /// this frame: `base` / `object_ids` as
    /// [`Self::play_battle_actor_exact_positions`] takes them, less the
    /// objects `hidden` names. Returns the clipped corner count, three a
    /// triangle (`0` when the slab keeps nothing), for the
    /// `play_battle_clip_*` streams; `-1` for a body this clip does not
    /// draw - its `+0x42` is down, or the placement leaves it on the `f32`
    /// skin - which the page draws as before.
    pub fn play_battle_clip_build(
        &mut self,
        i: u32,
        color: bool,
        base: &[f32],
        object_ids: &[u32],
        hidden: &[u32],
    ) -> i32 {
        match self.clip_half(i, color, base, object_ids, hidden) {
            Some(s) => {
                let n = (s.positions.len() / 3) as i32;
                self.table_clip = s;
                n
            }
            None => -1,
        }
    }

    /// The clipped corners in the world-scaled render frame, `xyz` each.
    pub fn play_battle_clip_positions(&self) -> Vec<f32> {
        self.table_clip.positions.clone()
    }

    /// The clipped corners' `[u, v]` (zero on the untextured half).
    pub fn play_battle_clip_uvs(&self) -> Vec<u8> {
        self.table_clip.uvs.clone()
    }

    /// The clipped corners' `[cba, tsb]`.
    pub fn play_battle_clip_cba_tsb(&self) -> Vec<u16> {
        self.table_clip.cba_tsb.clone()
    }

    /// The clipped corners' `[r, g, b, a]`, the alpha their source
    /// vertex's (textured, untextured or cue-skipping).
    pub fn play_battle_clip_flat_rgba(&self) -> Vec<u8> {
        self.table_clip.flat_rgba.clone()
    }

    /// The triangle list: the corners in order.
    pub fn play_battle_clip_indices(&self) -> Vec<u32> {
        (0..(self.table_clip.positions.len() / 3) as u32).collect()
    }
}

impl LegaiaRuntime {
    fn clip_half(
        &self,
        i: u32,
        color: bool,
        base: &[f32],
        object_ids: &[u32],
        hidden: &[u32],
    ) -> Option<ClipStreams> {
        let (actor_idx, _, _) = self
            .battle_render
            .as_ref()?
            .actor_colour_stream(i as usize)?;
        let world = &self.scene_host.host()?.world;
        let clip = bd::battle_actor_table_clip(world, actor_idx)?.cued_by(
            self.body_blend_plan(i).as_ref(),
            world.actors.get(actor_idx)?.battle.render_flag,
        );
        let (pose, pos, angles, scale, bones) = self.battle_actor_exact_inputs(i)?;
        let verts = base.len() / 3;
        let (mut indices, uvs, cba_tsb, rgba) = if color {
            (
                self.play_battle_actor_color_indices(i),
                vec![0; verts * 2],
                self.play_battle_actor_color_cba_tsb(i),
                self.play_battle_actor_color_rgba(i),
            )
        } else {
            (
                self.play_battle_actor_indices(i),
                self.play_battle_actor_uvs(i),
                self.play_battle_actor_blend_cba_tsb(i),
                self.play_battle_actor_limb_rgba(i),
            )
        };
        if object_ids.len() != verts
            || uvs.len() != verts * 2
            || cba_tsb.len() != verts * 2
            || rgba.len() != verts * 4
            || indices.iter().any(|&v| v as usize >= verts)
        {
            return None;
        }
        if !hidden.is_empty() {
            let mut kept = Vec::with_capacity(indices.len());
            for t in indices.as_chunks::<3>().0 {
                if !hidden.contains(&object_ids[t[0] as usize]) {
                    kept.extend_from_slice(t);
                }
            }
            indices = kept;
        }
        let corners: Vec<(usize, [i16; 3])> = base
            .as_chunks::<3>()
            .0
            .iter()
            .zip(object_ids)
            .map(|(p, &o)| (o as usize, p.map(|c| c.round() as i16)))
            .collect();
        let effect: Vec<_> = bones.iter().map(|&k| clip.object(k)).collect();
        let place = legaia_render_kernels::gte::ActorGtePlace::battle(&pose);
        let gte = place.bones_at(pos, angles, scale, bones);
        let at = bd::TableClipPlace {
            world: &|o, v| place.world(gte.get(o), v),
            screen: &|o, v| {
                gte.get(o)
                    .map_or([0; 2], |b| place.battle_screen_point(b.eye_point(v)))
            },
        };
        let colors: Vec<[u8; 3]> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| [c[0], c[1], c[2]])
            .collect();
        let cba_tsb = cba_tsb.as_chunks::<2>().0.to_vec();
        let (positions, uvs, cba_tsb, colors, from) = if color {
            let mut m = legaia_tmd::mesh::ColorMesh {
                positions: vec![[0.0; 3]; verts],
                colors,
                indices,
                blend: cba_tsb.iter().map(|c| c[1]).collect(),
            };
            let from = bd::table_clip_color_mesh(&mut m, &corners, &effect, &clip, &at);
            let ct: Vec<[u16; 2]> = m.blend.iter().map(|&b| [0, b]).collect();
            (m.positions, vec![[0; 2]; from.len()], ct, m.colors, from)
        } else {
            let mut m = legaia_tmd::mesh::VramMesh {
                positions: vec![[0.0; 3]; verts],
                uvs: uvs.as_chunks::<2>().0.to_vec(),
                cba_tsb,
                indices,
                normals: Vec::new(),
                colors,
            };
            let from = bd::table_clip_vram_mesh(&mut m, &corners, &effect, &clip, &at);
            (m.positions, m.uvs, m.cba_tsb, m.colors, from)
        };
        Some(ClipStreams {
            positions: positions.into_iter().flatten().collect(),
            uvs: uvs.into_iter().flatten().collect(),
            cba_tsb: cba_tsb.into_iter().flatten().collect(),
            flat_rgba: colors
                .iter()
                .zip(&from)
                .flat_map(|(c, &v)| [c[0], c[1], c[2], rgba[v as usize * 4 + 3]])
                .collect(),
        })
    }
}

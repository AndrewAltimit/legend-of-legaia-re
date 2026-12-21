//! A place as the game puts it together: every placed object, terrain tile
//! and the walk ground of one scene in one model, under the scene's own VRAM.
//!
//! The assembly is the one the site's full-map viewer and the `.glb` world
//! export draw (`legaia_engine_scene::scene_assembly`, with the objects the
//! story hides at a free-roam visit left out); this module only packs it into
//! the orbit view's [`Model`]. The people are not in it: they are moved by the
//! scene's scripts, not by its map.

use anyhow::{Context, Result, anyhow};
use legaia_actor_formats::player_anm::PlayerAnmBundle;
use legaia_engine_export::glb_export::{GlbExportOptions, export_world_glb};
use legaia_engine_scene::field_env::{EnvDraw, PropPoseKey, prop_bone_offsets};
use legaia_engine_scene::npc_catalog::scene_anm_bundle;
use legaia_engine_scene::scene::{ProtIndex, Scene};
use legaia_engine_scene::scene_assembly::{self, AssembledScene};
use legaia_engine_world_views::scene_staging::assemble_field_scene;

use crate::raster::Model;

/// One walk tile (128 units) comes out two glTF metres wide.
const GLB_SCALE: f32 = 1.0 / 64.0;

/// A place ready to draw.
pub struct Place {
    pub model: Model,
    pub vram: psx_tim::Vram,
    /// Objects and tiles standing in it.
    pub pieces: usize,
}

/// One vertex stream every piece is appended to.
#[derive(Default)]
struct Merged {
    mesh: legaia_tmd::mesh::VramMesh,
    /// `[r, g, b, 255 textured / 0 filled]` a vertex.
    flat: Vec<u8>,
}

impl Merged {
    fn append(
        &mut self,
        mesh: &legaia_tmd::mesh::VramMesh,
        flat: &[u8],
        place: impl Fn([f32; 3]) -> [f32; 3],
    ) {
        let base = self.mesh.positions.len() as u32;
        let n = mesh.positions.len();
        self.mesh
            .positions
            .extend(mesh.positions.iter().map(|&p| place(p)));
        self.mesh.uvs.extend_from_slice(&mesh.uvs);
        self.mesh.cba_tsb.extend_from_slice(&mesh.cba_tsb);
        self.flat.extend_from_slice(&flat[..n * 4]);
        self.mesh
            .indices
            .extend(mesh.indices.iter().map(|i| i + base));
    }
}

fn load(index: &ProtIndex, name: &str) -> Result<(Scene, AssembledScene)> {
    let scene = Scene::load(index, name).with_context(|| format!("loading scene {name}"))?;
    let a = assemble_field_scene(index, name).map_err(|e| anyhow!(e))?;
    Ok((scene, a))
}

/// Whether `anim_id` names a clip with one bone to each of `parts` objects:
/// retail poses nothing else (`FUN_8001B964`).
fn has_clip(clips: &PlayerAnmBundle, anim_id: u8, parts: usize) -> bool {
    (anim_id as usize)
        .checked_sub(1)
        .and_then(|rec| clips.record(rec).ok())
        .is_some_and(|r| r.bone_count as usize == parts)
}

/// Assemble the place whose CDNAME block is `name`.
pub fn build(index: &ProtIndex, name: &str) -> Result<Place> {
    let (scene, a) = load(index, name)?;
    let clips = scene_anm_bundle(&scene);
    let mut out = Merged::default();
    let mut pieces = 0;
    let draws: Vec<&EnvDraw> = a.terrain.iter().chain(&a.placements).collect();
    for d in draws {
        let Some(rtmd) = a.res.tmds.get(d.res_tmd) else {
            continue;
        };
        let parts = rtmd.tmd.objects.len();
        let pose = clips
            .as_ref()
            .filter(|b| has_clip(b, d.anim_id, parts))
            .and_then(|b| prop_bone_offsets(b, d.anim_id, PropPoseKey::default(), parts));
        let (mesh, flat) = match &pose {
            Some(o) => scene_assembly::build_hybrid_env_mesh_posed(rtmd, o),
            None => scene_assembly::build_hybrid_env_mesh(rtmd, &a.res.vram),
        };
        // The sky's shell would stand between the eye and the map.
        if mesh.indices.is_empty() || scene_assembly::is_sky_mesh(&mesh) {
            continue;
        }
        let lift = a.coplanar_offsets.get(d).copied().unwrap_or([0.0; 3]);
        out.append(&mesh, &flat, |p| d.place_point(p, lift));
        pieces += 1;
    }
    if let Some(hf) = &a.ground {
        let mesh = legaia_tmd::mesh::VramMesh {
            positions: legaia_engine_scene::field_ground::render_positions(hf),
            uvs: hf.uvs.clone(),
            cba_tsb: hf.cba_tsb.clone(),
            indices: hf.indices.clone(),
            ..Default::default()
        };
        let flat: Vec<u8> = hf
            .colors
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect();
        out.append(&mesh, &flat, |p| p);
    }
    let colors: Vec<[u8; 3]> = out
        .flat
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| [c[0], c[1], c[2]])
        .collect();
    let textured = out
        .flat
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u8::from(c[3] >= 128))
        .collect();
    out.mesh.colors = colors.clone();
    let model = Model::from_mesh(
        out.mesh,
        Vec::new(),
        Some(legaia_tmd::mesh::VertexShading { colors, textured }),
    )
    .context("this scene has no map of its own")?;
    Ok(Place {
        model,
        vram: a.res.vram,
        pieces,
    })
}

/// The place as a textured glTF binary, two metres to a walk tile.
pub fn glb(index: &ProtIndex, name: &str) -> Result<Vec<u8>> {
    let (scene, a) = load(index, name)?;
    let opts = GlbExportOptions {
        scale: GLB_SCALE,
        ..Default::default()
    };
    Ok(export_world_glb(index, &scene, &a, &opts)
        .map_err(|e| anyhow!(e))?
        .glb)
}

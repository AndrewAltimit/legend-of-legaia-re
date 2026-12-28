//! A pack map's static draw products derived before the map is entered.
//!
//! Past the entry itself, a play host spends the longest part of a first
//! visit on what it derives from the map's static draws: the occlusion
//! fade's occluders, the coplanar pass's plane summaries and lifts, and the
//! fog bank's surfaces. Each is memoised by content ([`crate::mesh_memo`]),
//! so the preload can derive them, off the frame or between frames, ahead of the entry and the
//! host's own build finds them made. Nothing here is handed over: a host
//! whose draws or VRAM differ simply misses the memo and derives its own.

use crate::coplanar_draws;
use crate::field_env::{self, EnvDraw, ObjectBind};
use crate::mesh_memo;
use crate::scene::{ProtIndex, Scene};
use crate::scene_resources::SceneResources;

/// A scene's object binds by anchor tile.
pub type Binds = std::collections::HashMap<(u8, u8), ObjectBind>;

/// Bytes of mesh a step of [`WarmJob::step`] derives from: a few
/// milliseconds' worth in the browser, where the steps run between frames. A
/// larger mesh takes a step of its own.
const STEP_MESH_BYTES: usize = 24 * 1024;

/// The derivation of one prepared map's products, a few meshes at a time.
pub struct WarmJob {
    res: SceneResources,
    /// One draw per distinct mesh, for each of its derivations: the memos
    /// hold a mesh's product, so where its other draws stand is nothing to
    /// them.
    meshes: Vec<(Product, EnvDraw)>,
    /// Every draw, in emission order, until the lifts take them.
    draws: Vec<EnvDraw>,
    planes: std::collections::HashMap<usize, coplanar_draws::MeshPlanes>,
    lifts: Option<Box<coplanar_draws::LiftJob>>,
}

/// What a mesh is derived into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Product {
    Occluders,
    Fog,
    Planes,
}

impl WarmJob {
    /// The job for `scene` (a pack map's: its override seated) over the
    /// entry's resource build `res`. The field texture pool is laid under it
    /// as the hosts lay it.
    pub fn new(index: &ProtIndex, scene: &Scene, mut res: SceneResources) -> Self {
        let _ = crate::scene::underlay_field_texture_pool(index, &mut res.vram);
        let (terrain, placed, _) = static_draws(index, scene, &res);
        let draws = coplanar_draws::emission_order(&terrain, &placed);
        let fog = !crate::scene::is_world_map_scene(&scene.name);
        let mut meshes = Vec::new();
        // The steps come off the end: a mesh's products one after another.
        for product in [Product::Planes, Product::Fog, Product::Occluders] {
            let mut seen = std::collections::HashSet::new();
            meshes.extend(
                (draws.iter())
                    // The fog bank leaves an animated draw out.
                    .filter(|d| product != Product::Fog || (fog && d.anim_id == 0))
                    .filter(|d| seen.insert(d.res_tmd))
                    .map(|d| (product, *d)),
            );
        }
        Self {
            res,
            meshes,
            draws,
            planes: Default::default(),
            lifts: None,
        }
    }

    /// The meshes the static draws use, each once, as indices into
    /// [`Self::resources`].
    pub fn meshes(&self) -> Vec<usize> {
        let mut seen = std::collections::HashSet::new();
        (self.draws.iter())
            .map(|d| d.res_tmd)
            .filter(|t| seen.insert(*t))
            .collect()
    }

    /// The resource build the products are derived from.
    pub fn resources(&self) -> &SceneResources {
        &self.res
    }

    /// Derive the next few meshes' products, or a part of the lifts. `true`
    /// while more is left.
    pub fn step(&mut self) -> bool {
        mesh_memo::warming(|| self.step_warming())
    }

    fn step_warming(&mut self) -> bool {
        if !self.meshes.is_empty() {
            let mut bytes = 0;
            while bytes < STEP_MESH_BYTES
                && let Some((product, d)) = self.meshes.pop()
            {
                bytes += self.res.tmds.get(d.res_tmd).map_or(0, |t| t.raw.len());
                self.derive(product, d);
            }
            return true;
        }
        if let Some(job) = self.lifts.as_mut() {
            return job.step();
        }
        let draws = std::mem::take(&mut self.draws);
        self.lifts = coplanar_draws::LiftJob::new(draws, &self.planes).map(Box::new);
        self.lifts.is_some()
    }

    fn derive(&mut self, product: Product, d: EnvDraw) {
        match product {
            Product::Occluders => {
                if let Some(rt) = self.res.tmds.get(d.res_tmd) {
                    crate::field_occlusion::occluder_mesh(rt, &self.res);
                }
            }
            Product::Fog => {
                if let Some(rt) = self.res.tmds.get(d.res_tmd) {
                    crate::fog_ground::kept_split(rt, &self.res);
                }
            }
            Product::Planes => {
                (self.planes).extend(coplanar_draws::draw_plane_summaries(&[d], &self.res));
            }
        }
    }
}

/// The map's terrain and placed draws, resolved as both play hosts resolve
/// them.
pub fn static_draws(
    index: &ProtIndex,
    scene: &Scene,
    res: &SceneResources,
) -> (Vec<EnvDraw>, Vec<EnvDraw>, Option<Binds>) {
    let env_tmds = field_env::env_pack_tmd_indices(scene, res);
    let floor_lut = scene.field_floor_height_lut(index).ok().flatten();
    let tiles: Vec<_> = scene
        .field_terrain_tiles(index)
        .ok()
        .flatten()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.flags & legaia_scene_formats::field_objects::FLAG_PLACED == 0)
        .collect();
    let (mut terrain, _) = field_env::resolve_env_draws(&env_tmds, &tiles, floor_lut);
    field_env::draw_first_objects(&mut terrain, res);
    let binds = scene.field_object_binds(index).ok().flatten();
    let placements = scene
        .field_object_placements(index)
        .ok()
        .flatten()
        .unwrap_or_default();
    let (placed, _) =
        field_env::resolve_placed_env_draws(&env_tmds, &placements, floor_lut, binds.as_ref());
    (terrain, placed, binds)
}

//! A pack map's static draw products derived before the map is entered.
//!
//! Past the entry itself, a play host spends the longest part of a first
//! visit on what it derives from the map's static draws: the occlusion
//! fade's occluders, the coplanar pass's plane summaries and lifts, and the
//! fog bank's surfaces. Each is memoised by content ([`crate::mesh_memo`]),
//! so the preload can derive them on its worker ahead of the entry and the
//! host's own build finds them made. Nothing here is handed over: a host
//! whose draws or VRAM differ simply misses the memo and derives its own.

use crate::coplanar_draws;
use crate::field_env::{self, EnvDraw, ObjectBind};
use crate::mesh_memo;
use crate::scene::{ProtIndex, Scene};
use crate::scene_resources::SceneResources;

/// A scene's object binds by anchor tile.
type Binds = std::collections::HashMap<(u8, u8), ObjectBind>;

/// The steps of [`WarmJob::step`], each about a frame's worth on a small map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Occluders,
    Fog,
    Planes,
    Lifts,
}

/// The derivation of one prepared map's products, a product at a time.
pub struct WarmJob {
    scene: Scene,
    res: SceneResources,
    terrain: Vec<EnvDraw>,
    placed: Vec<EnvDraw>,
    binds: Option<Binds>,
    planes: std::collections::HashMap<usize, coplanar_draws::MeshPlanes>,
    next: Option<Step>,
}

impl WarmJob {
    /// The job for `scene` (a pack map's: its override seated) over the
    /// entry's resource build `res`. The field texture pool is laid under it
    /// as the hosts lay it.
    pub fn new(index: &ProtIndex, scene: Scene, mut res: SceneResources) -> Self {
        let _ = crate::scene::underlay_field_texture_pool(index, &mut res.vram);
        let (terrain, placed, binds) = static_draws(index, &scene, &res);
        Self {
            scene,
            res,
            terrain,
            placed,
            binds,
            planes: Default::default(),
            next: Some(Step::Occluders),
        }
    }

    /// Derive the next product. `true` while one is left.
    pub fn step(&mut self, index: &ProtIndex) -> bool {
        let Some(step) = self.next else {
            return false;
        };
        mesh_memo::warming(|| match step {
            Step::Occluders => {
                crate::field_occlusion::FieldOccluders::build_with_binds(
                    &[&self.terrain, &self.placed],
                    &self.res,
                    self.binds.as_ref(),
                );
            }
            Step::Fog => {
                crate::fog_ground::source_for_scene(
                    &self.terrain,
                    &self.placed,
                    &[],
                    &self.res,
                    &self.scene,
                    index,
                );
            }
            Step::Planes => {
                let draws = coplanar_draws::emission_order(&self.terrain, &self.placed);
                self.planes = coplanar_draws::draw_plane_summaries(&draws, &self.res);
            }
            Step::Lifts => {
                let draws = coplanar_draws::emission_order(&self.terrain, &self.placed);
                coplanar_draws::coplanar_draw_offsets(&draws, &self.planes);
            }
        });
        self.next = match step {
            Step::Occluders => Some(Step::Fog),
            Step::Fog => Some(Step::Planes),
            Step::Planes => Some(Step::Lifts),
            Step::Lifts => None,
        };
        self.next.is_some()
    }
}

/// The map's terrain and placed draws, resolved as both play hosts resolve
/// them.
fn static_draws(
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

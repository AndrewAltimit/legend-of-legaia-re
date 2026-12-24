//! The **landed fish's body**: the models the catch shows, posed for the
//! frame the session and the venue camera are on.
//!
//! Retail draws the catch twice over (`docs/subsystems/minigame-fishing.md`,
//! "The landed fish"):
//!
//! - through the close-up, the hooked-fish actor (`FUN_801D4948` sub-state
//!   `4`) clears its skip bit and the render dispatcher draws its body at the
//!   lifted world point, flung up out of the water under the orbiting camera;
//! - on the result plate, the result actor (`FUN_801D5298`) draws the same
//!   body itself (`FUN_801D67BC`), locked to the camera, hanging from a line
//!   in the middle of the frame, and rising into place from below.
//!
//! The pose and place are the `engine-fishing` kernel's
//! ([`legaia_engine_fishing::fishing_actors::catch_fish`]); this module holds
//! the venue's ten bodies (scene models `0x1C..=0x25` with their swim clips)
//! and turns a [`CatchFish`] into raw world vertices every host draws under
//! the venue camera - a camera-locked body is placed through the inverse of
//! the frame's view, so it lands where retail's lock puts it.

//! REF: FUN_801d4948, FUN_801d5298

use legaia_actor_formats::player_anm::PlayerAnmBundle;
use legaia_engine_camera::psx_camera::FieldCameraView;
use legaia_engine_fishing::fishing_actors::{CatchFish, CatchFishPlace};
use legaia_minigame_formats::fishing_species::{CatchPose, SPECIES_COUNT};
use legaia_tmd::mesh::VramMesh;

/// Each species' `(first vertex, count)` in a combined catch mesh, `None`
/// for a body that did not resolve.
pub type CatchSpans = Vec<Option<(usize, usize)>>;

/// One species' body.
#[derive(Debug, Clone)]
pub struct CatchBody {
    /// The model in rest pose, per-vertex object ids alongside.
    pub mesh: VramMesh,
    /// Per-vertex `[r, g, b, textured]` packet colour stream.
    pub flat: Vec<u8>,
    /// Per-vertex object (bone) index.
    pub oids: Vec<u32>,
    /// The swim clip, `frames[frame][bone] = [tx, ty, tz, rx, ry, rz]`.
    pub frames: Vec<Vec<[i32; 6]>>,
    /// Object 0's vertex list, model space - the line ties to one of them
    /// ([`CatchPose::tie_vertex`]).
    pub obj0: Vec<[f32; 3]>,
    /// The body's morph lane at full weight ([`MORPH_SPECIES`]'s only).
    pub morph: Option<CatchMorph>,
}

/// A body's one morph lane: the vertex deltas at weight `0x1000`.
#[derive(Debug, Clone)]
pub struct CatchMorph {
    /// Per vertex of [`CatchBody::mesh`].
    mesh: Vec<[f32; 3]>,
    /// Per vertex of [`CatchBody::obj0`].
    obj0: Vec<[f32; 3]>,
}

/// The species whose body carries a morph lane: both spawns compare the id
/// with `8` (`0x801D21A0`, `0x801D36D0`).
pub const MORPH_SPECIES: usize = 8;
/// The VDF sub-entry the lane drives (`+0xB0 = 1`).
const MORPH_VDF_ENTRY: u8 = 1;
/// The lane's rise and fall a vsync (`+0xB8 = +0xC8 = 0x88`).
const MORPH_VELOCITY: i16 = 0x88;
/// Vsyncs the lane takes to rise, fall and stand at rest again.
const MORPH_PERIOD: usize = 61;

/// The lane's weight on the body's `frame`th vsync. The spawn seats the lane
/// at `0` with `+0x62 |= 0x1000`, so the ramp envelope (`FUN_80020740`, run by
/// the clip step `FUN_800204F8`) carries it up to `0x1000` and back down for as
/// long as the body lives.
///
/// PORT: FUN_801d2050 (`0x801D21A4..0x801D21D0`, the plate body's lane)
/// PORT: FUN_801d26cc (`0x801D36CC..0x801D3704`, the lifted body's lane)
pub fn morph_weight(frame: usize) -> i16 {
    use legaia_engine_vm::move_buffer::{MoveBufferState, env_flag, envelope_tick};
    let mut lane = MoveBufferState {
        bone_count: 1,
        env_flags: env_flag::LANE0_SNAP_DOWN,
        ..Default::default()
    };
    lane.set_uniform_up_velocity(MORPH_VELOCITY);
    lane.set_uniform_down_velocity(MORPH_VELOCITY);
    for _ in 0..frame % MORPH_PERIOD {
        envelope_tick(&mut lane, 1);
    }
    lane.lanes[0] as i16
}

/// `rest` moved by its lane: `FUN_8005B038` adds `(delta * weight) >> 12`.
fn morphed(rest: &[[f32; 3]], delta: &[[f32; 3]], weight: i16) -> Vec<[f32; 3]> {
    rest.iter()
        .zip(delta)
        .map(|(v, d)| {
            std::array::from_fn(|k| v[k] + ((d[k] as i32 * i32::from(weight)) >> 12) as f32)
        })
        .collect()
}

/// How long the landed fish's current body has lived. The lifted body and
/// the plate's are two spawns, so the clip and the morph lane start over when
/// the plate's takes the first one's place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CatchClock {
    /// Vsyncs since the body's spawn, `0` with no fish out.
    pub frame: usize,
    on_plate: bool,
}

impl CatchClock {
    /// One vsync with `fish` out.
    pub fn tick(&mut self, fish: Option<&CatchFish>) {
        let Some(fish) = fish else {
            *self = Self::default();
            return;
        };
        let on_plate = matches!(fish.place, CatchFishPlace::CameraLocked { .. });
        if on_plate != self.on_plate {
            self.frame = 0;
        }
        self.on_plate = on_plate;
        self.frame = self.frame.wrapping_add(1);
    }
}

/// The venue's ten catch bodies.
#[derive(Debug, Clone, Default)]
pub struct CatchBodies {
    /// Per species; `None` where the model does not resolve.
    pub bodies: Vec<Option<CatchBody>>,
}

impl CatchBodies {
    /// Lift the bodies out of the loaded venue scene. A body whose clip rig
    /// does not match plays no clip (its rest pose).
    pub fn load(scene: &legaia_engine_scene::scene::Scene, anm: Option<&PlayerAnmBundle>) -> Self {
        let bank = legaia_engine_scene::model_bank::SceneModelBank::build(scene);
        let vdf = legaia_engine_scene::scene_bundle::find_vdf_buffer(scene);
        let lane = vdf
            .as_deref()
            .and_then(|b| legaia_engine_scene::scene_bundle::vdf_entry(b, MORPH_VDF_ENTRY));
        let bodies = (0..SPECIES_COUNT)
            .map(|s| {
                let model = legaia_engine_fishing::fishing_actors::CATCH_FISH_MODEL_BASE + s as i16;
                let bytes = bank.tmd_bytes(scene, model)?;
                let tmd = legaia_tmd::parse(&bytes).ok()?;
                let (mut mesh, oids, shading) =
                    legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&tmd, &bytes);
                crate::venue_link::mark_twins(&mut mesh);
                let flat = legaia_engine_field::packet_color::hybrid(&mesh, &shading);
                let frames = anm
                    .and_then(|a| crate::fishing_scene::clip_frames(a, s, tmd.objects.len()))
                    .unwrap_or_default();
                let obj0 = tmd
                    .objects
                    .first()
                    .map(|o| {
                        o.vertices
                            .iter()
                            .map(|v| [f32::from(v.x), f32::from(v.y), f32::from(v.z)])
                            .collect()
                    })
                    .unwrap_or_default();
                let morph = lane
                    .filter(|_| s == MORPH_SPECIES)
                    .map(|lane| catch_morph(&tmd, &bytes, lane));
                Some(CatchBody {
                    morph,
                    mesh,
                    flat,
                    oids,
                    frames,
                    obj0,
                })
            })
            .collect();
        Self { bodies }
    }

    /// The body for `species`.
    pub fn body(&self, species: usize) -> Option<&CatchBody> {
        self.bodies.get(species)?.as_ref()
    }
}

/// The full-weight deltas of `lane` over the body `tmd`, laid out as its mesh
/// and as its object 0: the mesh built over a model whose vertices are the
/// deltas.
fn catch_morph(tmd: &legaia_tmd::Tmd, bytes: &[u8], lane: &[u8]) -> CatchMorph {
    let mut deltas = tmd.clone();
    for (group, o) in deltas.objects.iter_mut().enumerate() {
        let sums = legaia_scene_formats::vdf_morph::sum_group_deltas(
            o.vertices.len(),
            group as u32,
            &[(lane, 0x1000)],
        );
        for (v, d) in o.vertices.iter_mut().zip(sums) {
            [v.x, v.y, v.z] = d;
        }
    }
    let obj0 = deltas.objects.first().map_or_else(Vec::new, |o| {
        o.vertices
            .iter()
            .map(|v| [f32::from(v.x), f32::from(v.y), f32::from(v.z)])
            .collect()
    });
    CatchMorph {
        mesh: legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&deltas, bytes)
            .0
            .positions,
        obj0,
    }
}

/// An eye-space point (world units) back to raw world under `view`: the
/// inverse of `R (p - focus) + tr`.
pub fn eye_to_world(view: &FieldCameraView, e: [f32; 3]) -> [f32; 3] {
    let d = [
        e[0] - view.tr_eye[0],
        e[1] - view.tr_eye[1],
        e[2] - view.tr_eye[2],
    ];
    let inv =
        legaia_engine_camera::psx_camera::camera_rotation_inverse(view.pitch, view.yaw, view.roll);
    std::array::from_fn(|i| view.focus[i] + (0..3).map(|j| inv[i][j] * d[j]).sum::<f32>())
}

/// Place one model-space point of `fish` (already posed on its clip) into
/// raw world under `view`.
pub fn place_point(fish: &CatchFish, view: &FieldCameraView, v: [f32; 3]) -> [f32; 3] {
    let m = fish.linear();
    let o = fish.origin();
    let p: [f32; 3] =
        std::array::from_fn(|r| o[r] + m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2]);
    match fish.place {
        CatchFishPlace::World(_) => p,
        CatchFishPlace::CameraLocked { .. } => eye_to_world(view, p),
    }
}

/// `body`'s vertices for `fish` at clip frame `frame`, raw world under
/// `view`, written into `out` (one per mesh vertex).
pub fn pose_body(
    out: &mut [[f32; 3]],
    body: &CatchBody,
    fish: &CatchFish,
    frame: usize,
    view: &FieldCameraView,
) {
    let keys = (!body.frames.is_empty()).then(|| &body.frames[frame % body.frames.len()]);
    let staged = body
        .morph
        .as_ref()
        .map(|m| morphed(&body.mesh.positions, &m.mesh, morph_weight(frame)));
    let rest = staged.as_deref().unwrap_or(&body.mesh.positions);
    crate::fishing_scene::pose_into(out, rest, &body.oids, keys, [0.0; 3], 0);
    for p in out.iter_mut() {
        *p = place_point(fish, view, *p);
    }
}

/// The tie vertex `pose` names, posed on `frame` (object 0's bone), raw
/// world under `view`.
pub fn tie_point(
    body: &CatchBody,
    pose: &CatchPose,
    fish: &CatchFish,
    frame: usize,
    view: &FieldCameraView,
) -> Option<[f32; 3]> {
    let tie = pose.tie_vertex as usize;
    let mut tie_at = *body.obj0.get(tie)?;
    if let Some(d) = body.morph.as_ref().and_then(|m| m.obj0.get(tie)) {
        tie_at = morphed(&[tie_at], &[*d], morph_weight(frame))[0];
    }
    let keys = (!body.frames.is_empty()).then(|| &body.frames[frame % body.frames.len()]);
    let mut out = [[0.0f32; 3]];
    crate::fishing_scene::pose_into(&mut out, &[tie_at], &[0], keys, [0.0; 3], 0);
    Some(place_point(fish, view, out[0]))
}

/// The plate's line this frame on the 320x240 retail screen: from the top of
/// the frame straight down to the projected tie vertex (`DAT_801D9154`), as
/// `(top, tie)`; `None` unless the fish hangs on the plate.
///
/// PORT: FUN_801d67bc (the tie vertex's projection into `DAT_801D9154`)
pub fn plate_line(
    body: &CatchBody,
    pose: &CatchPose,
    fish: &CatchFish,
    frame: usize,
    view: &FieldCameraView,
) -> Option<((i16, i16), (i16, i16))> {
    if !matches!(fish.place, CatchFishPlace::CameraLocked { .. }) {
        return None;
    }
    let p = tie_point(body, pose, fish, frame, view)?;
    let e = view.eye_space(p);
    if e[2] <= 1.0 {
        return None;
    }
    let sx = (160.0 + view.h * e[0] / e[2]).round() as i16;
    let sy = (legaia_engine_camera::projection::GTE_OFY + view.h * e[1] / e[2]).round() as i16;
    Some(((sx, 0), (sx, sy)))
}

impl CatchBodies {
    /// The ten bodies as one mesh, in species order, with each body's
    /// `(first vertex, count)` - `None` for a body that did not resolve.
    /// Hosts append it to their pond buffer and move it through
    /// [`Self::pose_span`] every frame.
    pub fn combined(&self) -> (VramMesh, Vec<u8>, CatchSpans) {
        let mut m = VramMesh {
            positions: Vec::new(),
            uvs: Vec::new(),
            cba_tsb: Vec::new(),
            normals: Vec::new(),
            colors: Vec::new(),
            indices: Vec::new(),
        };
        let mut flat = Vec::new();
        let spans = self
            .bodies
            .iter()
            .map(|b| {
                b.as_ref().map(|b| {
                    let base = m.positions.len();
                    m.positions.extend_from_slice(&b.mesh.positions);
                    m.uvs.extend_from_slice(&b.mesh.uvs);
                    m.cba_tsb.extend_from_slice(&b.mesh.cba_tsb);
                    m.normals.extend_from_slice(&b.mesh.normals);
                    m.colors.extend_from_slice(&b.mesh.colors);
                    m.indices
                        .extend(b.mesh.indices.iter().map(|i| i + base as u32));
                    flat.extend_from_slice(&b.flat);
                    (base, b.mesh.positions.len())
                })
            })
            .collect();
        (m, flat, spans)
    }

    /// Pose this frame's bodies into `out` (laid out as [`Self::combined`]
    /// lays them, `spans` offsets into `out`): the landed species' body for
    /// `fish` at clip frame `frame`, every other body collapsed onto one
    /// point (the camera's focus), so it rasterises nothing. Returns the plate's line
    /// ([`plate_line`]) when the fish hangs on the plate.
    pub fn pose_spans(
        &self,
        out: &mut [[f32; 3]],
        spans: &[Option<(usize, usize)>],
        fish: Option<&CatchFish>,
        poses: &[CatchPose],
        frame: usize,
        view: &FieldCameraView,
    ) -> Option<((i16, i16), (i16, i16))> {
        let mut line = None;
        for (s, span) in spans.iter().enumerate() {
            let (Some((base, n)), Some(body)) = (*span, self.body(s)) else {
                continue;
            };
            let Some(dst) = out.get_mut(base..base + n) else {
                continue;
            };
            match fish.filter(|f| f.species == s) {
                Some(f) => {
                    pose_body(dst, body, f, frame, view);
                    line = poses
                        .get(s)
                        .and_then(|p| plate_line(body, p, f, frame, view));
                }
                None => dst.fill(view.focus),
            }
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lane is a triangle that returns to rest every [`MORPH_PERIOD`]
    /// vsyncs.
    #[test]
    fn the_morph_lane_rises_falls_and_starts_over() {
        assert_eq!(morph_weight(0), 0);
        assert_eq!(morph_weight(1), 0x88);
        assert_eq!(morph_weight(30), 30 * 0x88);
        // The pass that reaches the peak also takes the first step down.
        assert_eq!(morph_weight(31), 0x1000 - 0x88);
        assert_eq!(morph_weight(60), 0x1000 - 30 * 0x88);
        assert_eq!(morph_weight(61), 0);
        use legaia_engine_vm::move_buffer::{MoveBufferState, env_flag, envelope_tick};
        let mut lane = MoveBufferState {
            bone_count: 1,
            env_flags: env_flag::LANE0_SNAP_DOWN,
            ..Default::default()
        };
        lane.set_uniform_up_velocity(MORPH_VELOCITY);
        lane.set_uniform_down_velocity(MORPH_VELOCITY);
        for f in 0..200 {
            assert_eq!(morph_weight(f), lane.lanes[0] as i16, "vsync {f}");
            envelope_tick(&mut lane, 1);
        }
    }

    #[test]
    fn the_plates_body_starts_its_own_clock() {
        let at = |place| CatchFish {
            species: MORPH_SPECIES,
            scale: 0x1000,
            place,
        };
        let lifted = at(CatchFishPlace::World([0; 3]));
        let plate = at(CatchFishPlace::CameraLocked { y: 0, rot: [0; 3] });
        let mut clock = CatchClock::default();
        for f in 1..=5 {
            clock.tick(Some(&lifted));
            assert_eq!(clock.frame, f);
        }
        clock.tick(Some(&plate));
        assert_eq!(clock.frame, 1);
        clock.tick(Some(&plate));
        assert_eq!(clock.frame, 2);
        clock.tick(None);
        assert_eq!(clock, CatchClock::default());
    }
}

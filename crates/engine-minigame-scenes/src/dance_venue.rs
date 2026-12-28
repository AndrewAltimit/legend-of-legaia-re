//! The dance **venue**: what the dance overlay's own init `FUN_801CEF54`
//! stages around the beat clock, and what its teardown `FUN_801D414C` puts
//! back.
//!
//! Retail's dance *is* a scene: the mode-24 init switch `FUN_80025980` hands
//! arm 6 to `FUN_801CEF54`, which saves the caller's scene-name buffer and
//! PROT block base, loads the venue's field file (the `other7` block at raw
//! TOC index `0x4CC`), seats the camera on the floor and pre-stamps the four
//! dancer face rigs into VRAM. The port keeps the walked-in scene resident
//! underneath (its actors, VM and field state are not torn down), so the
//! save / restore pair becomes two halves here:
//!
//! * [`sync_dance_venue`] - the **globals**: on the first frame the world is
//!   in [`SceneMode::Dance`](legaia_engine_mode::mode::SceneMode::Dance) it writes the record's block base into the
//!   `_DAT_80084540` mirror, the view window into the camera's visible-tile
//!   window, and publishes the record's camera pose; on the first frame it is
//!   not, it restores the saved block base and window. One call per host
//!   frame, on both play hosts.
//! * [`DanceVenue::build`] - the **venue itself**: the scene the record's
//!   stream id names, its resources, its placed / terrain draw list, the HUD
//!   page and the five entry face stamps, already applied to the venue VRAM.
//!   The native window builds it on the staging edge and draws it in place of
//!   the walked-in scene; the browser pages build it once per disc through
//!   the same call.
//!
//! See `docs/subsystems/minigame-dance.md` § Entering and leaving the hall.

mod sync;
pub use sync::sync_dance_venue;

use legaia_actor_formats::player_anm::PlayerAnmBundle;
use legaia_engine_camera::psx_camera::FieldCameraView;
use legaia_engine_minigames::dance::{
    DanceGame, DanceMode, DanceSceneEntry, dance_face_rig, dance_scene_entry,
};
use legaia_engine_scene::field_env::{self, EnvDraw};
use legaia_engine_scene::scene::{ProtIndex, Scene};
use legaia_engine_scene::scene_resources::{BuildOptions, SceneLoadKind, SceneResources};
use legaia_minigame_formats::dance_art::{self, FaceRig};
use psx_tim::Vram;

/// The world scale retail folds into the camera rotation under game mode 24:
/// the mode initialiser `FUN_8001DCF8` loads `0x6000` into the diagonal of
/// `_DAT_8007BF10` for mode `2` **and** mode `0x18`
/// (`0x8001DF4C..0x8001DF70`), the same 6x the field frames through.
const VENUE_WORLD_SCALE: f32 = legaia_engine_field::camera::CUTSCENE_WORLD_SCALE;

fn angle_rad(units: u16) -> f32 {
    f32::from(units as i16) / 4096.0 * std::f32::consts::TAU
}

/// The dance camera the entry stages, as the port's field-frame pose.
///
/// Angles, `H` and the eye-space translation are the record's stores
/// ([`DanceSceneEntry::camera_angles`], [`DanceSceneEntry::gte_h`],
/// [`DanceSceneEntry::camera_pair`] with `+0x0` cleared). The focus is the
/// beat-clock actor's position: its tick writes the negated `+0x14` / `+0x18`
/// into the focus trio every frame, and the Y global keeps the `0` the mode
/// initialiser cleared it to (`0x8001E154`). The eye trio is reduced by the
/// 6x world scale the way every field pose is.
pub fn venue_camera(e: &DanceSceneEntry) -> FieldCameraView {
    let (sx, _, sz) = e.dancer_spawn;
    FieldCameraView {
        focus: [f32::from(sx), 0.0, f32::from(sz)],
        pitch: angle_rad(e.camera_angles.0),
        yaw: angle_rad(e.camera_angles.1),
        roll: angle_rad(e.camera_angles.2),
        h: f32::from(e.gte_h),
        tr_eye: [
            0.0,
            e.camera_pair.0 as f32 / VENUE_WORLD_SCALE,
            e.camera_pair.1 as f32 / VENUE_WORLD_SCALE,
        ],
    }
}

// --- the camera keyframe track (FUN_801CF470, 0x801CF51C..0x801CF7D8) ----
// Lives in the minigame crate (`dance::camera_track`).
use legaia_engine_minigames::dance::DanceCameraPose;

/// A track pose as the port's field-frame camera: the entry's `H` and the
/// beat-clock actor's focus ([`venue_camera`]), with this pose's angles and
/// its eye trio reduced by the 6x world scale.
pub fn venue_camera_at(e: &DanceSceneEntry, pose: DanceCameraPose) -> FieldCameraView {
    FieldCameraView {
        pitch: angle_rad(pose.angles[0] as u16),
        yaw: angle_rad(pose.angles[1] as u16),
        roll: angle_rad(pose.angles[2] as u16),
        tr_eye: pose.eye.map(|c| c as f32 / VENUE_WORLD_SCALE),
        ..venue_camera(e)
    }
}

// --- what the GPU refuses to draw (the hall under the far poses) ---------

/// The GTE screen offset (`OFX`, `OFY`) a projected corner is centred on:
/// retail's `(160, 114)` ([`legaia_engine_camera::projection::GTE_OFY`]),
/// the origin the hosts' PSX projection draws from. The span verdict reads it
/// only through the SXY saturation, but the corners
/// [`psx_screen_points`] reports are screen pixels, set beside a retail
/// table's packet corners.
const GTE_SCREEN_OFFSET: [i64; 2] = [
    legaia_engine_camera::projection::GTE_OFX as i64,
    legaia_engine_camera::projection::GTE_OFY as i64,
];

/// The widest polygon the PSX GPU rasterises: a primitive whose vertices lie
/// more than `1023` pixels apart horizontally or `511` vertically is skipped
/// by the GPU whole, before a pixel is drawn. Retail's prim leaves hand the
/// GPU the SXY FIFO as it stands, with no clip of their own (the field quad
/// handler `FUN_80043768` tests only NCLIP and the near `OTZ` cutoff), so a
/// large polygon close to the eye is simply not drawn.
pub const PSX_GPU_MAX_SPAN: [i64; 2] = [1023, 511];

/// Project one world point as the GTE does under `view`: `RTPS` in the 6x
/// world scale the dance frames through ([`VENUE_WORLD_SCALE`]), the UNR
/// divide with its near-camera saturation, then the SXY FIFO's signed
/// 11-bit clamp. A point behind the eye is not special - `SZ3` clamps to `0`,
/// the quotient saturates, and the corner smears to the screen edge exactly
/// as retail's does.
pub fn psx_screen_xy(view: &FieldCameraView, p: [f32; 3]) -> [i64; 2] {
    screen_xy_of(view.h, view.eye_space(p))
}

fn screen_xy_of(h: f32, eye: [f32; 3]) -> [i64; 2] {
    let g = eye.map(|c| (c * VENUE_WORLD_SCALE) as i64);
    let sz3 = g[2].clamp(0, 0xFFFF) as u16;
    let (q, _) = legaia_render_kernels::gte::divide::gte_divide(h as u16, sz3);
    let ir = [g[0].clamp(-0x8000, 0x7FFF), g[1].clamp(-0x8000, 0x7FFF)];
    std::array::from_fn(|i| (GTE_SCREEN_OFFSET[i] + ((ir[i] * q) >> 16)).clamp(-0x400, 0x3FF))
}

/// Whether the GPU draws a triangle with these three screen corners
/// ([`PSX_GPU_MAX_SPAN`]).
pub fn psx_gpu_draws_triangle(sxy: [[i64; 2]; 3]) -> bool {
    (0..2).all(|axis| {
        let lo = sxy.iter().map(|c| c[axis]).min().unwrap_or(0);
        let hi = sxy.iter().map(|c| c[axis]).max().unwrap_or(0);
        hi - lo <= PSX_GPU_MAX_SPAN[axis]
    })
}

/// Whether PCSX-Redux's software GPU draws a triangle with these corners
/// (`SoftRenderer::checkCoord3`): it measures a pair only from a corner on the
/// negative side of the screen origin.
fn pcsx_draws_triangle(p: [[i64; 2]; 3]) -> bool {
    let limit = [1024, 512];
    (0..2).all(|k| {
        p.iter()
            .all(|a| a[k] >= 0 || p.iter().all(|b| b[k] - a[k] <= limit[k]))
    })
}

/// [`pcsx_draws_triangle`] for a quad, corners in packet order
/// (`SoftRenderer::checkCoord4`): one pair past the limit drops all of it.
/// The outer corners are never measured against each other, and across the
/// screen both must fail.
fn pcsx_draws_quad(p: [[i64; 2]; 4]) -> bool {
    let limit = [1024, 512];
    let past = |a: usize, b: usize, k: usize| p[a][k] < 0 && p[b][k] - p[a][k] > limit[k];
    let outer = |a: usize, k: usize| past(a, 1, k) || past(a, 2, k);
    let inner = |a: usize, b: usize, k: usize| past(a, 0, k) || past(a, b, k) || past(a, 3, k);
    let sides = (0..2).any(|k| inner(1, 2, k) || inner(2, 1, k));
    !(sides || (outer(0, 0) && outer(3, 0)) || outer(0, 1) || outer(3, 1))
}

/// [`psx_gpu_visible_indices`] under PCSX-Redux's polygon limit, for scoring a
/// frame against that emulator's capture. Two neighbouring triangles on a
/// shared edge are one quad's halves.
pub fn pcsx_gpu_visible_indices(
    view: &FieldCameraView,
    positions: &[[f32; 3]],
    origin: [f32; 3],
    indices: &[u32],
) -> Vec<u32> {
    let sxy = psx_screen_points(view, positions, origin);
    let at = |i: u32| sxy.get(i as usize).copied().unwrap_or([0, 0]);
    let tris = indices.as_chunks::<3>().0;
    let mut out = Vec::with_capacity(indices.len());
    let mut n = 0;
    while let Some(t) = tris.get(n) {
        let quad = tris.get(n + 1).and_then(|u| {
            let far = u.iter().find(|i| !t.contains(i))?;
            let near = t.iter().find(|i| !u.contains(i))?;
            let mut shared = t.iter().filter(|i| u.contains(i));
            Some([*near, *shared.next()?, *shared.next()?, *far])
        });
        let (drawn, len) = match quad {
            Some(q) => (pcsx_draws_quad(q.map(at)), 2),
            None => (pcsx_draws_triangle(t.map(at)), 1),
        };
        if drawn {
            out.extend(tris[n..n + len].iter().flatten());
        }
        n += len;
    }
    out
}

/// The triangles of a world-space triangle list the GPU would draw under
/// `view`: `indices` filtered to the triples [`psx_gpu_draws_triangle`]
/// keeps, in their original order. `origin` is added to every position first,
/// for a host that bakes its buffer in a re-based frame.
///
/// This is what keeps the hall's near props out of the frame on the camera
/// track's far poses: keys that ease the eye back to `z = 0x1810` carry it
/// through the stage-entrance curtain (placement record `117`, the two-panel
/// prop at `(0x1800, 0, 0x2F60)`), and from behind, the curtain's quads span
/// more than a thousand pixels - retail's GPU drops them, and retail's frame
/// shows the stage clear through the pull-back.
pub fn psx_gpu_visible_indices(
    view: &FieldCameraView,
    positions: &[[f32; 3]],
    origin: [f32; 3],
    indices: &[u32],
) -> Vec<u32> {
    let sxy = psx_screen_points(view, positions, origin);
    let mut out = Vec::with_capacity(indices.len());
    for t in indices.as_chunks::<3>().0 {
        let corner = |i: u32| sxy.get(i as usize).copied();
        if let (Some(a), Some(b), Some(c)) = (corner(t[0]), corner(t[1]), corner(t[2]))
            && psx_gpu_draws_triangle([a, b, c])
        {
            out.extend_from_slice(t);
        }
    }
    out
}

/// The far colour the hall's draws cue toward: a placed floor actor's colour
/// word is born `0x00808080` (`FUN_80020DE0` at `0x80020F3C`), and the
/// decoration sweep hands the dispatcher the word at `0x8007BB48`
/// (`lw a1,-0x44B8(a1)` at `0x801F78A0`), which reads `0x808080` in a retail
/// dance capture.
pub const VENUE_CUE_FAR: u8 = 0x80;

/// Whether a hall draw goes through the dispatcher with a bit in its colour
/// word's top byte: a record with a cull radius `+0x1E` (`0x40000000`) or the
/// farthest-corner flag (`0x10000000`), ORed in by the decoration sweep
/// (`0x801F7898..0x801F78C8`) and the floor pass alike. The dispatcher then
/// raises the low bit of the cue weight (`ori a2,a2,0x1` at `0x800433CC` in
/// `FUN_80043390`): every baked channel above [`VENUE_CUE_FAR`] draws one
/// unit lower ([`venue_cue_colour`]).
pub fn venue_draw_cue_raised(d: &legaia_engine_scene::field_env::EnvDraw) -> bool {
    d.cull_radius != 0 || d.far_corner_order
}

/// One colour through the raised cue: `DPCS` at weight `1` toward
/// [`VENUE_CUE_FAR`] (`c + ((far - c) * 1 >> 12)`, the shift flooring), so
/// a channel above `0x80` loses one and any other stays: `0x90` draws
/// `0x8F`, as `minigame_dance_retail_go_out`'s stage panel does.
pub fn venue_cue_colour(c: [u8; 3]) -> [u8; 3] {
    raised_cue_colour(c, VENUE_CUE_FAR)
}

/// [`venue_cue_colour`] toward a grey of `far`.
pub fn raised_cue_colour(c: [u8; 3], far: u8) -> [u8; 3] {
    c.map(|v| {
        let v = i32::from(v);
        (v + ((i32::from(far) - v) >> 12)).clamp(0, 255) as u8
    })
}

/// The light matrix one hall draw's light-source rows shade under: folded
/// as a placed object's (`L * Rot`) or a cell's (`L * Rz * Ry * Rx`), per
/// [`VenueDraw::placed`] (`legaia_engine_field::field_lit_mesh`).
pub fn venue_light_matrix(
    vd: &VenueDraw,
    light: &legaia_render_kernels::field_light::FieldLight,
) -> [[i32; 3]; 3] {
    use legaia_engine_field::field_lit_mesh as flm;
    let d = &vd.draw;
    if vd.placed {
        flm::placed_light_matrix(light, &flm::draw_rotation(d.rot_x, d.rot_y, d.rot_z))
    } else {
        flm::cell_light_matrix(light, [d.rot_x, d.rot_y, d.rot_z])
    }
}

/// The packet colours of one hall draw as retail stages them: each
/// light-source row vertex (`lit`, index-aligned with the leading `colors`)
/// through `NCCS` under `light` ([`venue_light_matrix`]), then, where
/// `raised_cue` and the record raises its colour word
/// ([`venue_draw_cue_raised`]), every colour through the weight-1 cue
/// ([`venue_cue_colour`]). An untextured half passes an empty `lit`.
pub fn venue_draw_colours(
    colors: &mut [[u8; 3]],
    lit: &[Option<legaia_tmd::mesh::LitVertex>],
    vd: &VenueDraw,
    light: &legaia_render_kernels::field_light::FieldLight,
    raised_cue: bool,
) {
    if lit.iter().any(Option::is_some) {
        legaia_engine_field::field_lit_mesh::shade_lit_rows_folded(
            colors,
            lit,
            light,
            &venue_light_matrix(vd, light),
        );
    }
    if raised_cue && venue_draw_cue_raised(&vd.draw) {
        for c in colors.iter_mut() {
            *c = venue_cue_colour(*c);
        }
    }
}

/// [`venue_draw_colours`] over a page's `[r, g, b, a]` stream, as the
/// browser pages bake the hall.
pub fn venue_draw_flat_rgba(
    flat: &mut [u8],
    lit: &[Option<legaia_tmd::mesh::LitVertex>],
    vd: &VenueDraw,
    light: &legaia_render_kernels::field_light::FieldLight,
    raised_cue: bool,
) {
    let mut colors: Vec<[u8; 3]> = flat
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| [c[0], c[1], c[2]])
        .collect();
    venue_draw_colours(&mut colors, lit, vd, light, raised_cue);
    for (px, c) in flat.as_chunks_mut::<4>().0.iter_mut().zip(&colors) {
        px[..3].copy_from_slice(c);
    }
}

/// Each world-space point's GTE screen corner under `view` (the projection
/// [`psx_gpu_visible_indices`] filters on), `origin` added first.
pub fn psx_screen_points(
    view: &FieldCameraView,
    positions: &[[f32; 3]],
    origin: [f32; 3],
) -> Vec<[i64; 2]> {
    let r = legaia_engine_camera::psx_camera::camera_rotation(view.pitch, view.yaw, view.roll);
    positions
        .iter()
        .map(|p| {
            let d = std::array::from_fn::<f32, 3, _>(|i| p[i] + origin[i] - view.focus[i]);
            let mut e = view.tr_eye;
            for (row, o) in e.iter_mut().enumerate() {
                for (c, &dc) in d.iter().enumerate() {
                    *o += r[c * 4 + row] * dc;
                }
            }
            screen_xy_of(view.h, e)
        })
        .collect()
}

/// One of the entry's resolved face stamps: which rig the selector picked
/// and which pose it stamped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryFaceStamp {
    /// The call's dancer slot (`a0`).
    pub dancer: u8,
    /// The pose (`a1`).
    pub pose: u8,
    /// The mode global in force for the call.
    pub mode: DanceMode,
    /// The rig [`dance_face_rig`] resolves - the strip the blit reads.
    pub rig: usize,
}

/// Replay the entry's five `FUN_801D03C4` calls through the selector's own
/// gates: a dancer past `3` stamps nothing, a pose equal to the dancer's
/// latched pose stamps nothing, and the three-word latch is cleared to `-1`
/// each time the entry rewrites the mode global. The retail result is rigs
/// `0`, `1`, `2`, `2`, `3` - every rig the floor can show, stamped once
/// before the first frame draws.
pub fn entry_face_stamps(e: &DanceSceneEntry) -> Vec<EntryFaceStamp> {
    let mut latch = [-1i32; 4];
    let mut mode_prev: Option<u32> = None;
    let mut out = Vec::new();
    for (&(dancer, pose), &mode) in e.face_stamps.iter().zip(e.face_stamp_mode.iter()) {
        if mode_prev != Some(mode) {
            latch = [-1; 4];
            mode_prev = Some(mode);
        }
        let d = usize::from(dancer);
        if d >= latch.len() || latch[d] == i32::from(pose) {
            continue;
        }
        latch[d] = i32::from(pose);
        let mode = if mode == 0 {
            DanceMode::Qualifier
        } else {
            DanceMode::Finals
        };
        if let Some(rig) = dance_face_rig(mode, d) {
            out.push(EntryFaceStamp {
                dancer,
                pose,
                mode,
                rig,
            });
        }
    }
    out
}

/// One `MoveImage` of a face stamp: the source rect's origin and size and
/// the destination, in halfword framebuffer coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceMove {
    pub src: (u16, u16),
    pub size: (u16, u16),
    pub dst: (u16, u16),
}

/// The selector's two `MoveImage` blits for `pose` of `rig`, eye cell then
/// mouth cell: each from `base + (u >> 2, v)` of the pose's frame-table row
/// to the rig's fixed destination. `None` when the table has no such row.
// PORT: FUN_801d03c4 (`0x801D04F4..0x801D0614`)
pub fn face_moves(rig: &FaceRig, frames: &[[u8; 4]], pose: usize) -> Option<[FaceMove; 2]> {
    let frame = frames.get(pose)?;
    let cell = |u: u8, v: u8, blit: &legaia_minigame_formats::dance_art::FaceBlit| FaceMove {
        src: (rig.base.0 + u16::from(u >> 2), rig.base.1 + u16::from(v)),
        size: (blit.w_hw, blit.h),
        dst: blit.dst,
    };
    Some([
        cell(frame[0], frame[1], &rig.eyes),
        cell(frame[2], frame[3], &rig.mouth),
    ])
}

/// Stamp `pose` of `rig` into `vram` ([`face_moves`]; a pose past the table
/// takes its last row). Returns `false` when the frame table is empty.
///
// REF: FUN_80058490 (`MoveImage`)
pub fn stamp_face(vram: &mut Vram, rig: &FaceRig, frames: &[[u8; 4]], pose: usize) -> bool {
    let Some(moves) = face_moves(rig, frames, pose.min(frames.len().saturating_sub(1))) else {
        return false;
    };
    for m in moves {
        vram.move_image(m.src.0, m.src.1, m.size.0, m.size.1, m.dst.0, m.dst.1);
    }
    true
}

/// Stamp the faces `game`'s ticks re-stamped since the last call into
/// `vram`, a venue VRAM the entry's stamps built
/// ([`DanceGame::take_face_restamps`]: a rig whose pose changed gets its two
/// `MoveImage`s, [`stamp_face`]). Both play hosts call it once a frame through
/// `World::step_dance_ambient`, the minigames page through its own run.
/// Returns `true` when it wrote.
// PORT: FUN_801d03c4 (the per-frame stamps of the dancer tick and the award)
pub fn apply_face_restamps(game: &mut DanceGame, vram: &mut Vram) -> bool {
    let mut wrote = false;
    for (rig, pose) in game.take_face_restamps() {
        let Some(r) = dance_art::FACE_RIGS.get(rig) else {
            continue;
        };
        wrote |= stamp_face(vram, r, game.face_frames(rig), usize::from(pose));
    }
    wrote
}

/// The extraction-frame PROT entry of the entry's audio bank - raw
/// [`DanceSceneEntry::stream_ids`]`.1` less the CDNAME frame shift.
pub fn venue_sfx_vab_index(e: &DanceSceneEntry) -> u32 {
    e.stream_ids.1 - legaia_prot::cdname::RAW_TOC_INDEX_OFFSET
}

/// A two-define CDNAME map framing only the venue block, for a host that
/// holds the PROT bytes but not `CDNAME.TXT`: the block starts at the
/// record's raw block base and ends at its audio bank, the first entry past
/// the venue's scene data. Bounding the block there also keeps it off the
/// TOC's zeroed tail.
pub fn venue_cdname_stub(e: &DanceSceneEntry) -> String {
    let name = legaia_minigame_formats::dance_cast::DANCE_SCENE_NAME;
    format!(
        "#define {name} {} \n#define {name}_end {} \n",
        e.scene_block_base, e.stream_ids.1
    )
}

/// The venue scene's CDNAME name: the block whose `#define` is exactly the
/// record's raw block base.
pub fn venue_scene_name(index: &ProtIndex, e: &DanceSceneEntry) -> Option<String> {
    index.cdname_map()?.get(&e.stream_ids.0).cloned()
}

/// The dance hall's choreography bank - the venue scene's MOVE ANM bundle
/// (PROT 1229), which every descriptor clip indexes - for
/// [`legaia_engine_minigames::dance::DanceGame::attach_clip_bank`]. `None` when the venue block
/// or its bundle does not resolve.
pub fn dance_clip_bank(index: &ProtIndex) -> Option<PlayerAnmBundle> {
    let name = venue_scene_name(index, &dance_scene_entry())?;
    let scene = Scene::load(index, &name).ok()?;
    legaia_engine_scene::npc_catalog::scene_anm_bundle(&scene)
}

/// The venue block's stager bundle, which the dance's setup state spawns the
/// hall's ambient tree from (`World::stage_dance_ambient`).
pub fn venue_stager_bytes(index: &ProtIndex) -> Option<Vec<u8>> {
    let name = venue_scene_name(index, &dance_scene_entry())?;
    let scene = Scene::load(index, &name).ok()?;
    scene.find_event_scripts().map(|s| s.bytes.to_vec())
}

/// One of the venue's static draws with its cross-draw coplanar lift.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VenueDraw {
    pub draw: EnvDraw,
    pub lift: [f32; 3],
    /// A placed object (the floor walks' actors) rather than a terrain /
    /// decoration cell: its light-source rows fold the light matrix as a
    /// placed object's do (`L * Rot`) where a cell's take the per-cell
    /// prep's `L * Rz * Ry * Rx` ([`venue_draw_colours`]).
    pub placed: bool,
}

/// Where one venue draw stands as both hosts draw it: the model matrix its
/// object-local corners take and how it links.
///
/// Retail draws each record through its own GTE registers: a decoration
/// cell's `RT` is the camera matrix times the record's q3.12 rotation and its
/// `TR` the record's place less the focus under the eye words
/// (`FUN_801F7088`), a placed object's `TR` its place under the camera's own
/// `TR` (`FUN_8001ADA4`), both floored by `MulMatrix` / `MVMVA`. Drawn under
/// [`Self::psx`], a host's PSX vertex stage rebuilds those registers whole
/// (`legaia_render_kernels::gte::GteDrawCamera::draw_registers`), where a
/// bake in world space folds the floors into one `f32` point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VenuePlacement {
    /// The record's whole-unit place times its rotation (`FUN_80026988`,
    /// `Rx * Ry * Rz`), column-major.
    pub psx: [f32; 16],
    /// [`Self::psx`] with the cross-draw coplanar lift, for the clean
    /// frame's per-pixel depth (a frame drawn by link sorts coplanar draws
    /// by their links instead, as the console does).
    pub clean: [f32; 16],
    /// Record flag `0x800`: the draw links at its farthest corner
    /// (`FUN_80045194`).
    pub far_corner: bool,
    /// A terrain or decoration cell rather than a placed object: its `TR`
    /// floors under the eye words.
    pub cell: bool,
    /// The view depth the actor walk draws this object from
    /// ([`Self::near_culled`]); `None` for a cell, which that walk never sees.
    pub near_depth: Option<i32>,
}

impl VenuePlacement {
    /// Whether retail drops this object whole for standing at the eye.
    ///
    /// The hall's props, marker tiles and other floor actors go through the
    /// field's actor draw walk, which skips one whose origin is nearer than a
    /// fixed view depth or behind the eye: `0xA0` on the static arm (draw
    /// kind `5`, `0x8001B1A8..0x8001B1DC`), `0xA1` on the posed one (kind
    /// `1`, `0x8001AE94..0x8001AEB8`). The camera track flies through the
    /// smoke columns and the beams, and their quads fill the frame there.
    ///
    /// REF: FUN_8001ADA4
    pub fn near_culled(&self, view: &FieldCameraView) -> bool {
        let at = [self.psx[12], self.psx[13], self.psx[14]];
        self.near_depth
            .is_some_and(|near| ((view.eye_space(at)[2] * VENUE_WORLD_SCALE).floor() as i32) < near)
    }
}

impl VenueDraw {
    /// Where this draw stands ([`VenuePlacement`]).
    pub fn placement(&self) -> VenuePlacement {
        let d = &self.draw;
        let rot =
            legaia_render_kernels::battle_intro::placement_rotation(d.rot_x, d.rot_y, d.rot_z)
                .to_cols_array();
        let at = [d.world_x as f32, d.world_y as f32, d.world_z as f32];
        let mut psx = rot;
        let mut clean = rot;
        for i in 0..3 {
            psx[12 + i] = at[i];
            clean[12 + i] = at[i] + self.lift[i];
        }
        // A bound clip draws posed, a marker tile's (`6..=9`) aside.
        let posed = (1..6).contains(&d.anim_id);
        VenuePlacement {
            psx,
            clean,
            far_corner: d.far_corner_order,
            cell: !self.placed,
            near_depth: (self.placed && !d.near_reject_exempt).then_some(if posed {
                0xA1
            } else {
                0xA0
            }),
        }
    }
}

impl VenueDraw {
    /// [`Self::placement`] under the frame's camera: a record whose flags
    /// turn it to the camera ([`EnvDraw::view_skip`]) keeps its place and
    /// takes the camera's angle on the flagged axes. The hall's four smoke
    /// columns are such placed objects (`0x100`, the yaw left out).
    ///
    /// REF: FUN_8001ADA4, FUN_801F7088
    pub fn placement_from(&self, view: &FieldCameraView) -> VenuePlacement {
        use legaia_render_kernels::gte;
        let mut p = self.placement();
        let skip = self.draw.view_skip;
        if skip == 0 {
            return p;
        }
        let cam = gte::PartCameraPose {
            pitch: view.pitch,
            yaw: view.yaw,
            roll: view.roll,
            focus: view.focus,
            tr_unit: view.tr_eye,
            base_scale: gte::FIELD_BASE_SCALE,
        };
        let turned = if self.placed {
            gte::placed_object_facing_model(skip, &p.psx, Some(&cam))
        } else {
            gte::decoration_cell_basis(skip, Some(&cam)).map(|b| {
                let mut m = p.psx;
                for c in 0..3 {
                    for r in 0..3 {
                        m[c * 4 + r] = (0..3).map(|k| b[r][k] * p.psx[c * 4 + k]).sum();
                    }
                }
                m
            })
        };
        if let Some(m) = turned {
            for c in [0, 4, 8] {
                p.clean[c..c + 3].copy_from_slice(&m[c..c + 3]);
            }
            p.psx = m;
        }
        p
    }

    /// The GTE state of each object of this draw posed by `bones`, as the
    /// posed actor draw loads it: the camera matrix times the record's, then
    /// the object's, each floored where retail floors it. A corner composed
    /// in floating point stands up to a pixel off, which on the hall's light
    /// beams (corners hundreds of pixels past the screen's edge) moves the
    /// texels across the whole quad. `None` for a placement off the GTE's
    /// grid.
    ///
    /// REF: FUN_8001ADA4
    pub fn posed_gte(
        &self,
        place: &legaia_render_kernels::gte::ActorGtePlace,
        view: &FieldCameraView,
        bones: &[([i16; 3], [i16; 3])],
    ) -> Option<Vec<legaia_render_kernels::gte::ActorGteBone>> {
        let model = glam::Mat4::from_cols_array(&self.placement_from(view).psx);
        let mut out = Vec::new();
        place
            .bones_of_model_into(&model, bones, &mut out)
            .then_some(out)
    }
}

impl VenuePlacement {
    /// An object-local corner in world space, as the clean frame places it.
    pub fn world(&self, v: [f32; 3]) -> [f32; 3] {
        let m = &self.clean;
        std::array::from_fn(|r| m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2] + m[12 + r])
    }
}

/// A step-marker tile as the venue places it: the actor retail's floor pass
/// spawns on a cell whose kind-1 `.MAP` record resolves to clip `6..=9`
/// (`FUN_801D2A10`), whose handler `FUN_801D0640` flips its mesh through its
/// class's row of the script table.
///
/// The hall's wall panels and stage screens are these tiles, so the art they
/// show changes as the row steps. The record's own mesh, which
/// [`VenueDraw::draw`] names, is what a tile draws before its first step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VenueMarker {
    /// The row of the script table (`clip - 6`).
    pub class: u16,
    /// The cell's draw: its place, turn and lift.
    pub venue_draw: VenueDraw,
}

/// The loaded venue: the scene [`DanceSceneEntry::stream_ids`] names, with
/// the VRAM the entry leaves resident.
pub struct DanceVenue {
    /// The venue scene (`other7`).
    pub scene: Scene,
    /// Its resources. `resources.vram` also carries the human dancer's field
    /// atlas (the rig-0 face strip), the HUD page and the five entry face
    /// stamps.
    pub resources: SceneResources,
    /// Terrain tiles then placed objects - the order the coplanar ranking
    /// needs - each with its lift.
    pub draws: Vec<VenueDraw>,
    /// The cells of [`Self::draws`] that are step-marker tiles, taken out of
    /// it; empty without the overlay, whose table runs them.
    pub markers: Vec<VenueMarker>,
    /// The overlay's flipbook rows (`0x801D44CC`), which name [`Self::markers`]'
    /// meshes.
    pub marker_script: legaia_engine_field::dance_marker::MarkerScript,
    /// The draws of [`Self::draws`] that bind a clip, taken out of it: the
    /// plain floor actors whose clip runs every pass (the spotlight beams and
    /// their fixtures), posed on the run's clock
    /// ([`legaia_engine_minigames::dance::HallProps`], [`Self::prop_offsets`]).
    pub props: Vec<VenueDraw>,
    /// The scene's ANM bundle, the rest-pose source for bound props and the
    /// dancers' choreography bank.
    pub anm: Option<PlayerAnmBundle>,
    /// The entry's face stamps, in call order.
    pub face_stamps: Vec<EntryFaceStamp>,
    /// How many of [`Self::face_stamps`] found their frame table and blitted.
    pub faces_stamped: usize,
    /// Whether the HUD page reached [`Self::resources`]' VRAM.
    pub hud_staged: bool,
    /// The record's camera ([`venue_camera`]).
    pub camera: FieldCameraView,
}

impl DanceVenue {
    /// Load the venue the entry record names. `overlay` is the dance overlay
    /// (PROT 0980) in its loaded form - the face frame tables and the HUD
    /// widget table live in its rodata; without it the venue still loads but
    /// stamps no faces and stages no HUD page.
    ///
    /// `index` must carry a CDNAME map naming the record's block base (the
    /// full map, or [`venue_cdname_stub`]).
    pub fn build(index: &ProtIndex, overlay: Option<&[u8]>) -> Option<Self> {
        let e = dance_scene_entry();
        let name = venue_scene_name(index, &e)?;
        let scene = Scene::load(index, &name).ok()?;
        // The boot-resident system UI atlas (raw entry 0), under the venue's
        // own uploads: retail never evicts it, so it is in the hall's VRAM as
        // in every scene's - the fishing venue and every field scene lay it
        // the same way.
        let system_ui = index.system_ui_bundle().ok();
        let (mut resources, _) = SceneResources::build_targeted_with_options(
            &scene,
            &[],
            BuildOptions {
                kind: SceneLoadKind::Field,
                // The venue's field file is uploaded whole: the dancer atlases
                // and their CLUT rows must all be resident.
                upload_all_tims: true,
                system_ui: system_ui.as_deref(),
            },
        )
        .ok()?;
        // The human dancer's field atlas (PROT 0874 §2) - resident from the
        // field in retail, and the strip rig 0 stamps into.
        if let Ok(raw) =
            index.entry_bytes(legaia_actor_formats::field_char_textures::PROT_ENTRY_INDEX)
            && let Ok(pack) = legaia_actor_formats::field_char_textures::parse(&raw)
        {
            pack.upload_to_vram(&mut resources.vram, false);
        }
        let mut hud_staged = false;
        let mut faces_stamped = 0;
        let face_stamps = entry_face_stamps(&e);
        if let Some(overlay) = overlay {
            let mut rects: Vec<legaia_engine_minigames::dance::DanceHudRect> = Vec::new();
            for (w, _) in legaia_engine_minigames::dance::dance_widgets_with_abr(overlay) {
                let r = (
                    w.tpage_xy(),
                    (((w.clut & 0x3F) * 16), (w.clut >> 6) & 0x1FF),
                );
                if !rects.contains(&r) {
                    rects.push(r);
                }
            }
            hud_staged =
                crate::dance_hud_art::stage_dance_hud_vram(index, &rects, &mut resources.vram) > 0;
            for s in &face_stamps {
                let Some(rig) = dance_art::FACE_RIGS.get(s.rig) else {
                    continue;
                };
                let frames = dance_art::parse_face_frames(overlay, rig).unwrap_or_default();
                if stamp_face(&mut resources.vram, rig, &frames, usize::from(s.pose)) {
                    faces_stamped += 1;
                }
            }
        }
        let mut draws = venue_draws(index, &scene, &resources);
        let floor = overlay.and_then(|o| marker_floor(index, &scene, o));
        let mut markers = Vec::new();
        let mut marker_script = legaia_engine_field::dance_marker::MarkerScript::default();
        if let Some((floor, script)) = floor {
            markers = split_marker_draws(&mut draws, &floor);
            marker_script = script;
        }
        let anm = legaia_engine_scene::npc_catalog::scene_anm_bundle(&scene);
        let props = split_prop_draws(&mut draws, anm.as_ref(), &resources);
        Some(Self {
            scene,
            resources,
            draws,
            markers,
            marker_script,
            props,
            anm,
            face_stamps,
            faces_stamped,
            hud_staged,
            camera: venue_camera(&e),
        })
    }

    /// Frame-0 rigid transforms of scene-ANM record `anim_id - 1`, for a bound
    /// prop's rest pose - `None` (draw unposed) when the record is missing or
    /// its bone count is not the mesh's object count (retail's count-equality
    /// contract in `FUN_8001B964`).
    pub fn frame0_bone_offsets(
        &self,
        anim_id: u8,
        objects: usize,
    ) -> Option<Vec<([i16; 3], [i16; 3])>> {
        let anm = self.anm.as_ref()?;
        let rec_idx = usize::from(anim_id).checked_sub(1)?;
        let rec = anm.record_lenient(rec_idx).ok()?;
        if rec.bone_count as usize != objects {
            return None;
        }
        Some(
            (0..objects)
                .map(|b| match anm.bone_transform(rec_idx, 0, b) {
                    Some(t) => (
                        [t.t_x as i16, t.t_y as i16, t.t_z as i16],
                        [t.r_x as i16, t.r_y as i16, t.r_z as i16],
                    ),
                    None => ([0; 3], [0; 3]),
                })
                .collect(),
        )
    }
}

impl DanceVenue {
    /// The rigid transforms prop draw `draw` poses with on `props`' clock:
    /// its clip's cursor through the field prop pose key and sampler
    /// ([`legaia_engine_scene::field_env::posed_prop_offsets`]), frame `0`
    /// without a clock or a cursor for its clip. `None` (draw unposed) under
    /// the draw walker's count-equality contract.
    pub fn prop_offsets(
        &self,
        draw: &EnvDraw,
        props: Option<&legaia_engine_minigames::dance::HallProps>,
    ) -> Option<Vec<([i16; 3], [i16; 3])>> {
        self.prop_offsets_at(draw, prop_pose_key(draw.anim_id, props))
    }

    /// [`Self::prop_offsets`] at an explicit pose key.
    pub fn prop_offsets_at(
        &self,
        draw: &EnvDraw,
        key: legaia_engine_scene::field_env::PropPoseKey,
    ) -> Option<Vec<([i16; 3], [i16; 3])>> {
        let anm = self.anm.as_ref()?;
        let objects = self.resources.tmds.get(draw.res_tmd)?.tmd.objects.len();
        legaia_engine_scene::field_env::posed_prop_offsets(anm, draw.anim_id, key, objects)
    }
}

/// The pose key a hall prop on clip `anim_id` draws with on `props`' clock
/// ([`legaia_engine_scene::field_env::PropAnim::pose_key`]); the rest pose
/// without one.
pub fn prop_pose_key(
    anim_id: u8,
    props: Option<&legaia_engine_minigames::dance::HallProps>,
) -> legaia_engine_scene::field_env::PropPoseKey {
    use legaia_engine_scene::field_env::{PropAnim, PropPoseKey};
    let Some(c) = props.and_then(|p| p.clip(anim_id)) else {
        return PropPoseKey::REST;
    };
    PropAnim {
        anim_id,
        frames: c.frames,
        scaled_step: c.blends,
        step_div: c.step_div,
        cursor: c.cursor,
        flags: c.flags,
        rate: legaia_engine_minigames::dance::HALL_PROP_RATE as i16,
    }
    .pose_key()
}

/// Take the draws that bind a clip the scene's ANM bank can pose out of
/// `draws`: the hall's plain floor actors whose clip the template's tick runs
/// (`FUN_801D4098`).
fn split_prop_draws(
    draws: &mut Vec<VenueDraw>,
    anm: Option<&PlayerAnmBundle>,
    res: &SceneResources,
) -> Vec<VenueDraw> {
    let Some(anm) = anm else {
        return Vec::new();
    };
    let mut props = Vec::new();
    draws.retain(|vd| {
        let d = &vd.draw;
        let posable = d.anim_id != 0
            && res.tmds.get(d.res_tmd).is_some_and(|t| {
                legaia_engine_scene::field_env::posed_prop_offsets(
                    anm,
                    d.anim_id,
                    legaia_engine_scene::field_env::PropPoseKey::REST,
                    t.tmd.objects.len(),
                )
                .is_some()
            });
        if posable {
            props.push(*vd);
        }
        !posable
    });
    props
}

/// Resolve the venue's step-marker tiles off its `.MAP` and the overlay's
/// script table, as the step-marker walk does over [`DANCE_MARKER_WALK_RECT`]. `None` when the
/// overlay's table or the `.MAP` will not resolve.
pub fn marker_floor(
    index: &ProtIndex,
    scene: &Scene,
    overlay: &[u8],
) -> Option<(
    legaia_engine_field::minigame_floor::MarkerFloor,
    legaia_engine_field::dance_marker::MarkerScript,
)> {
    use legaia_engine_field::field_regions::parse_tile_triggers;
    use legaia_engine_field::minigame_floor as mf;
    let script = legaia_engine_field::dance_marker::MarkerScript::from_overlay(
        overlay,
        legaia_minigame_formats::dance_chart::DANCE_OVERLAY_BASE_VA,
    )?;
    let map = index
        .entry_bytes_extended(scene.field_map_index(index)?)
        .ok()?;
    let primary = parse_tile_triggers(map.get(MAP_TRIGGER_BLOCK_OFFSET..)?);
    let fallback = map
        .get(MAP_TRIGGER_FALLBACK_OFFSET..)
        .map(parse_tile_triggers)
        .unwrap_or_default();
    let ramp = mf::height_ramp();
    let (x0, z0, w, h) = DANCE_MARKER_WALK_RECT;
    let floor = mf::MarkerFloor::build(
        mf::FloorGrid::new(&map),
        &ramp,
        x0,
        z0,
        w,
        h,
        false,
        &primary,
        &fallback,
        script.clone(),
    );
    Some((floor, script))
}

/// `.MAP` primary trigger block, and the fallback the same kind-1 scan falls
/// through to.
const MAP_TRIGGER_BLOCK_OFFSET: usize = 0x10000;
const MAP_TRIGGER_FALLBACK_OFFSET: usize = 0x12000;

/// Take the draws standing where a marker tile stands out of `draws`: the tile
/// is that cell's draw, on the mesh its flipbook names.
fn split_marker_draws(
    draws: &mut Vec<VenueDraw>,
    floor: &legaia_engine_field::minigame_floor::MarkerFloor,
) -> Vec<VenueMarker> {
    let mut markers = Vec::new();
    draws.retain(|vd| {
        let d = &vd.draw;
        let tile = floor.tiles().iter().find(|t| {
            [
                i32::from(t.pos[0]),
                i32::from(t.pos[1]),
                i32::from(t.pos[2]),
            ] == [d.world_x, d.world_y, d.world_z]
        });
        if let Some(t) = tile {
            markers.push(VenueMarker {
                class: t.actor.class,
                venue_draw: *vd,
            });
        }
        tile.is_none()
    });
    markers
}

/// The tile the dance init latches the region box at before its floor pass
/// (`li a0,0x30` / `li a1,0x66`, `jal 0x800180EC` at `0x801CF1C4`).
pub const DANCE_FLOOR_PASS_TILE: (i32, i32) = (0x30, 0x66);

/// The rect `(x0, z0, width, height)` the dance init hands the step-marker
/// walk `FUN_801D2A10` (`a0..a3 = 0x28, 0x50, 0x14, 0x1E` at
/// `0x801CF1AC..0x801CF1BC`).
pub const DANCE_MARKER_WALK_RECT: (i32, i32, i32, i32) = (0x28, 0x50, 0x14, 0x1E);

/// The `.MAP`'s kind-1 trigger tables, primary then fallback.
fn map_triggers(
    map: &[u8],
) -> (
    Vec<legaia_engine_field::field_regions::TileTrigger>,
    Vec<legaia_engine_field::field_regions::TileTrigger>,
) {
    use legaia_engine_field::field_regions::parse_tile_triggers;
    (
        map.get(MAP_TRIGGER_BLOCK_OFFSET..)
            .map(parse_tile_triggers)
            .unwrap_or_default(),
        map.get(MAP_TRIGGER_FALLBACK_OFFSET..)
            .map(parse_tile_triggers)
            .unwrap_or_default(),
    )
}

/// The venue's static draw list: terrain tiles (records without
/// `FLAG_PLACED`) then placed objects, resolved through the same
/// [`field_env`] calls the field scene uses, each with the cross-draw
/// coplanar lift - ranked terrain first, as every host ranks them.
fn venue_draws(index: &ProtIndex, scene: &Scene, res: &SceneResources) -> Vec<VenueDraw> {
    use legaia_scene_formats::field_objects::FLAG_PLACED;
    let env_tmds = field_env::env_pack_tmd_indices(scene, res);
    let floor_lut = scene.field_floor_height_lut(index).ok().flatten();
    let binds = scene.field_object_binds(index).ok().flatten();
    // The placed layer is what the init's two floor walks spawn
    // (`crate::venue_floor`): the step-marker walk `FUN_801D2A10` over its
    // rect, every drawn cell with a kind-1 trigger at its anchor; and the
    // floor pass `FUN_801D3A2C` over the box latched at
    // [`DANCE_FLOOR_PASS_TILE`], which the door warp's field-entry word gates
    // off.
    let map = scene
        .field_map_bytes(index)
        .ok()
        .flatten()
        .unwrap_or_default();
    let (primary, fallback) = map_triggers(&map);
    let mut cells =
        crate::venue_floor::marker_walk_cells(&map, DANCE_MARKER_WALK_RECT, &primary, &fallback);
    if crate::venue_floor::dance_floor_pass_runs(
        0,
        legaia_engine_mode::mode_transition::REENTRY_FLAG,
    ) {
        let block = scene.field_map_region_block(index).ok().flatten();
        let region_box =
            crate::venue_floor::latched_region_box(block.as_deref(), DANCE_FLOOR_PASS_TILE);
        cells.extend(crate::venue_floor::floor_pass_cells(&map, region_box));
    }
    let placement_records = crate::venue_floor::keep_spawned(
        scene
            .field_object_placements(index)
            .ok()
            .flatten()
            .unwrap_or_default(),
        &cells,
    );
    let terrain_records: Vec<_> = scene
        .field_terrain_tiles(index)
        .ok()
        .flatten()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.flags & FLAG_PLACED == 0)
        .collect();
    let (placements, _) = field_env::resolve_placed_env_draws(
        &env_tmds,
        &placement_records,
        floor_lut,
        binds.as_ref(),
    );
    let (terrain, _) = field_env::resolve_env_draws(&env_tmds, &terrain_records, floor_lut);
    let mut ranked: Vec<EnvDraw> = Vec::with_capacity(terrain.len() + placements.len());
    ranked.extend(terrain.iter().copied());
    ranked.extend(placements.iter().copied());
    let planes = legaia_engine_scene::coplanar_draws::draw_plane_summaries(&ranked, res);
    // Ranked in retail's emission order (placements ahead of terrain), the
    // order equal-area ties resolve by; `ranked` keeps its own draw order.
    let lifts = legaia_engine_scene::coplanar_draws::coplanar_draw_offsets(
        &legaia_engine_scene::coplanar_draws::emission_order(&terrain, &placements),
        &planes,
    );
    let n_terrain = terrain.len();
    ranked
        .into_iter()
        .enumerate()
        .map(|(i, draw)| VenueDraw {
            draw,
            lift: lifts.get(&draw).copied().unwrap_or([0.0; 3]),
            placed: i >= n_terrain,
        })
        .collect()
}

/// What the entry staged over the walked-in state, and what the teardown
/// puts back. Lives on [`crate::minigame_state::MinigameState::dance_venue`] exactly
/// while the dance runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DanceVenueStage {
    /// The record's camera ([`venue_camera`]); the dance arm of
    /// `legaia_engine_world_views::camera_view::resolve_field_camera` frames with it.
    pub camera: FieldCameraView,
    /// `_DAT_80084540` as the walked-in scene had it (`0x801CF0D8` saves it
    /// to `DAT_801D5180`; `0x801D4184` restores it).
    pub saved_block_base: u32,
    /// The camera's visible-tile window as the walked-in scene had it.
    pub saved_view_window: [i8; 4],
    /// Bumps per staging, so a host holding a built venue can tell a re-entry
    /// from the run it built for.
    pub generation: u32,
}

/// Which edge [`sync_dance_venue`] took this
/// frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DanceVenueEdge {
    /// The entry's globals were staged (the dance began).
    Staged,
    /// The teardown's restores ran (the dance ended).
    Restored,
}

#[cfg(test)]
mod tests {
    use super::*;

    use legaia_engine_minigames::dance::DANCE_CAMERA_EASE_LEN;
    use legaia_engine_minigames::dance::DANCE_CAMERA_KEYS_QUALIFIER_VA;
    use legaia_engine_minigames::dance::DANCE_CAMERA_KEYS_VA;
    use legaia_engine_minigames::dance::DANCE_CAMERA_POSES_VA;
    use legaia_engine_minigames::dance::DANCE_CAMERA_SEGMENT;
    use legaia_engine_minigames::dance::DanceCameraTrack;
    use legaia_engine_minigames::dance::dance_camera_ease_table;

    /// The weight-1 cue takes a channel above `0x80` down one and leaves the
    /// rest, the `0x90` -> `0x8F` of retail's stage-panel packets.
    #[test]
    fn the_raised_cue_takes_one_unit_off_bright_channels() {
        assert_eq!(venue_cue_colour([0x90, 0xA0, 0xF8]), [0x8F, 0x9F, 0xF7]);
        assert_eq!(venue_cue_colour([0x80, 0x7F, 0x00]), [0x80, 0x7F, 0x00]);
        assert_eq!(venue_cue_colour([0xFF, 0x81, 0x40]), [0xFE, 0x80, 0x40]);
    }

    #[test]
    fn the_ease_table_is_a_half_cosine_rise_then_a_hold() {
        let t = dance_camera_ease_table();
        assert_eq!(t.len(), DANCE_CAMERA_EASE_LEN);
        assert_eq!((t[0], t[0x200], t[0x3FF]), (0, 0x800, 0xFFF));
        assert!(t[0x400..].iter().all(|&w| w == 0x1000));
        assert!(t.windows(2).all(|w| w[0] <= w[1]), "monotonic");
        for (i, &w) in t[..0x400].iter().enumerate() {
            let model = 2048.0 * (1.0 - (std::f64::consts::PI * i as f64 / 1024.0).cos());
            assert!(
                (f64::from(w) - model).abs() <= 1.5,
                "ease[{i}] = {w} vs {model}"
            );
        }
    }

    #[test]
    fn the_segment_step_is_the_magic_division_retail_runs() {
        // `mult` by 0x309E0185, `mfhi`, `sra 6`, minus the sign word.
        for timer in 0..=DANCE_CAMERA_SEGMENT {
            let x = (DANCE_CAMERA_SEGMENT - timer) << 10;
            let hi = ((i64::from(x) * 0x309E_0185_i64) >> 32) as i32;
            let magic = (hi >> 6) - (x >> 31);
            assert_eq!(magic, x / DANCE_CAMERA_SEGMENT, "timer {timer}");
        }
    }

    /// An overlay-shaped buffer: every key of the qualifier table names pose
    /// `k % 3`, every key of the other table pose `2`; pose `k` has angles
    /// `(100k, -100k, 0)` and eye `(0, 1000k, -1000k)`.
    fn synthetic_overlay() -> Vec<u8> {
        let base = legaia_minigame_formats::dance_chart::DANCE_OVERLAY_BASE_VA;
        let mut o = vec![0u8; (DANCE_CAMERA_KEYS_VA - base) as usize + 0x48];
        for k in 0..13u32 {
            let q = (DANCE_CAMERA_KEYS_QUALIFIER_VA - base + 4 * k) as usize;
            o[q..q + 4].copy_from_slice(&(k % 3).to_le_bytes());
            let r = (DANCE_CAMERA_KEYS_VA - base + 4 * k) as usize;
            o[r..r + 4].copy_from_slice(&2u32.to_le_bytes());
        }
        for p in 0..3i16 {
            let at = (DANCE_CAMERA_POSES_VA - base) as usize + 16 * p as usize;
            for (i, c) in [100 * p, -100 * p, 0, 0, 0, 1000 * p, -1000 * p, 0]
                .into_iter()
                .enumerate()
            {
                o[at + 2 * i..at + 2 * i + 2].copy_from_slice(&c.to_le_bytes());
            }
        }
        o
    }

    fn pose(k: i16) -> DanceCameraPose {
        DanceCameraPose {
            angles: [100 * k, -100 * k, 0],
            eye: [0, 1000 * i32::from(k), -1000 * i32::from(k)],
        }
    }

    #[test]
    fn the_track_opens_on_key_zero_then_eases_segment_by_segment() {
        let mut t = DanceCameraTrack::from_overlay(&synthetic_overlay()).expect("parses");
        let q = DanceMode::Qualifier;
        assert_eq!(t.counters(), (-1, 0));
        assert_eq!(t.pose(q), Some(pose(0)), "the entry's pose before a tick");
        // The first tick reloads the timer and lands on key 0 at weight 0.
        assert_eq!(t.tick(q, 1), Some(pose(0)));
        assert_eq!(t.counters(), (0, DANCE_CAMERA_SEGMENT));
        // Half-way through the segment: ease[512] = 0x800, the mean pose.
        let mut last = None;
        for _ in 0..(DANCE_CAMERA_SEGMENT + 1) / 2 {
            last = t.tick(q, 1);
        }
        let mid = last.unwrap();
        let (_, timer) = t.counters();
        let step = ((DANCE_CAMERA_SEGMENT - timer) << 10) / DANCE_CAMERA_SEGMENT;
        let w = i32::from(dance_camera_ease_table()[step as usize]);
        assert_eq!(mid.eye[1], 1000 * w / 0x1000);
        assert_eq!(mid.angles[1], (-100 * w / 0x1000) as i16);
        // The segment's last frame (timer 0) is the next key's pose exactly,
        // and the reload holds it.
        while t.counters().1 > 0 {
            last = t.tick(q, 1);
        }
        assert_eq!(last, Some(pose(1)));
        assert_eq!(t.tick(q, 1), Some(pose(1)));
        assert_eq!(t.counters(), (1, DANCE_CAMERA_SEGMENT));
    }

    #[test]
    fn the_key_wraps_to_one_never_zero() {
        let mut t = DanceCameraTrack::from_overlay(&synthetic_overlay()).unwrap();
        let q = DanceMode::Qualifier;
        let mut keys = Vec::new();
        for _ in 0..14 * (DANCE_CAMERA_SEGMENT + 1) {
            t.tick(q, 1);
            if keys.last() != Some(&t.counters().0) {
                keys.push(t.counters().0);
            }
        }
        assert_eq!(&keys[..14], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 1]);
        // Key 12 eases toward key 1, not key 0 (`li s1,1` at 0x801CF580).
        let mut t = DanceCameraTrack::from_overlay(&synthetic_overlay()).unwrap();
        while t.counters() != (12, 0) {
            t.tick(q, 1);
        }
        assert_eq!(t.pose(q), Some(pose(1)));
    }

    #[test]
    fn the_mode_picks_the_table_and_the_how_to_demo_holds_the_entry_pose() {
        let mut t = DanceCameraTrack::from_overlay(&synthetic_overlay()).unwrap();
        assert_eq!(t.tick(DanceMode::Finals, 1), Some(pose(2)));
        let mut t = DanceCameraTrack::from_overlay(&synthetic_overlay()).unwrap();
        for _ in 0..500 {
            assert_eq!(t.tick(DanceMode::HowTo, 1), None);
        }
        assert_eq!(t.counters(), (-1, 0), "the gate skips the whole block");
        // A frame delta of 2 drains the segment twice as fast.
        let mut t = DanceCameraTrack::from_overlay(&synthetic_overlay()).unwrap();
        t.tick(DanceMode::Qualifier, 2);
        t.tick(DanceMode::Qualifier, 2);
        assert_eq!(t.counters(), (0, DANCE_CAMERA_SEGMENT - 2));
    }

    #[test]
    fn a_track_pose_frames_through_the_entry_focus_and_h() {
        let e = dance_scene_entry();
        let entry = DanceCameraPose {
            angles: [
                e.camera_angles.0 as i16,
                e.camera_angles.1 as i16,
                e.camera_angles.2 as i16,
            ],
            eye: [0, e.camera_pair.0 as i32, e.camera_pair.1 as i32],
        };
        assert_eq!(venue_camera_at(&e, entry), venue_camera(&e));
        let moved = venue_camera_at(
            &e,
            DanceCameraPose {
                eye: [600, 0, 0],
                ..entry
            },
        );
        assert_eq!(moved.tr_eye, [100.0, 0.0, 0.0]);
        assert_eq!(
            (moved.focus, moved.h),
            (venue_camera(&e).focus, venue_camera(&e).h)
        );
    }

    /// A camera on the world origin looking down `+Z`, the eye `depth` world
    /// units back.
    fn straight_view(depth: f32) -> FieldCameraView {
        FieldCameraView {
            focus: [0.0; 3],
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            h: 512.0,
            tr_eye: [0.0, 0.0, depth],
        }
    }

    #[test]
    fn the_gpu_drops_a_polygon_wider_than_its_span_limit() {
        // 1023 px is the widest span drawn; 1024 is refused.
        assert!(psx_gpu_draws_triangle([[0, 0], [1023, 0], [0, 511]]));
        assert!(!psx_gpu_draws_triangle([[0, 0], [1024, 0], [0, 10]]));
        assert!(!psx_gpu_draws_triangle([[0, 0], [10, 0], [0, 512]]));
    }

    #[test]
    fn a_large_quad_near_the_eye_is_dropped_and_the_same_quad_far_off_is_kept() {
        // A 256-unit square in the z = 0 plane: one quad as two triangles.
        let quad = [
            [-128.0, -128.0, 0.0],
            [128.0, -128.0, 0.0],
            [-128.0, 128.0, 0.0],
            [128.0, 128.0, 0.0],
        ];
        let idx = [0, 1, 2, 1, 3, 2];
        // 2000 units off: 256 * 512 / 2000 = 65 px - drawn.
        assert_eq!(
            psx_gpu_visible_indices(&straight_view(2000.0), &quad, [0.0; 3], &idx),
            idx
        );
        // 60 units off: 256 * 512 / 60 = 2184 px - saturated past both limits.
        assert!(psx_gpu_visible_indices(&straight_view(60.0), &quad, [0.0; 3], &idx).is_empty());
        // The re-base is applied before the projection.
        let shifted: Vec<[f32; 3]> = quad.iter().map(|p| [p[0], p[1], p[2] - 500.0]).collect();
        assert_eq!(
            psx_gpu_visible_indices(&straight_view(1500.0), &shifted, [0.0, 0.0, 500.0], &idx),
            idx
        );
    }

    #[test]
    fn a_corner_behind_the_eye_smears_to_the_edge_instead_of_vanishing() {
        let v = straight_view(100.0);
        // Behind the eye: the divide saturates and the corner lands at
        // `OFX + 2 * IR1`, clamped to the SXY range.
        let behind = psx_screen_xy(&v, [300.0, 0.0, -200.0]);
        assert_eq!(behind[0], 0x3FF);
        let ahead = psx_screen_xy(&v, [0.0, 0.0, 0.0]);
        assert_eq!(ahead, [160, 114]);
    }

    #[test]
    fn the_entry_face_stamps_preload_every_floor_rig() {
        let s = entry_face_stamps(&dance_scene_entry());
        let rigs: Vec<usize> = s.iter().map(|s| s.rig).collect();
        assert_eq!(rigs, [0, 1, 2, 2, 3]);
        assert_eq!(s[0].pose, 1);
        assert!(s[1..].iter().all(|s| s.pose == 0));
        assert!(s[..3].iter().all(|s| s.mode == DanceMode::Finals));
        assert!(s[3..].iter().all(|s| s.mode == DanceMode::Qualifier));
    }

    #[test]
    fn a_latched_pose_stamps_nothing() {
        let mut e = dance_scene_entry();
        // One mode for all five: the repeats of slots 1 and 2 hit the latch.
        e.face_stamp_mode = [0; 5];
        let rigs: Vec<usize> = entry_face_stamps(&e).iter().map(|s| s.rig).collect();
        assert_eq!(rigs, [0, 2, 3]);
    }

    #[test]
    fn the_venue_camera_frames_the_qualifier_floor() {
        let e = dance_scene_entry();
        let v = venue_camera(&e);
        assert_eq!(v.focus, [6144.0, 0.0, 13056.0]);
        assert_eq!(v.h, 512.0);
        // The qualifier cast (`dance_cast`): Noa centre, kinds 2 / 3 flanking,
        // all at `z 0x3480`, standing on the floor at the spawn's height.
        let floor_y = f32::from(e.dancer_spawn.1);
        let vp = v.vp(4.0 / 3.0);
        for x in [0x1740, 0x1800, 0x18C0] {
            for y in [floor_y, floor_y - 250.0] {
                // `vp` is the Y-up render frame; the world is Y-down.
                let p = [x as f32, -y, 0x3480 as f32, 1.0];
                let mut c = [0.0f32; 4];
                for (row, out) in c.iter_mut().enumerate() {
                    *out = (0..4).map(|col| vp[col * 4 + row] * p[col]).sum();
                }
                assert!(c[3] > 0.0, "in front of the lens");
                let (sx, sy) = (c[0] / c[3], c[1] / c[3]);
                assert!(sx.abs() < 1.0 && sy.abs() < 1.0, "on screen: {sx} {sy}");
            }
        }
    }

    #[test]
    fn the_stub_map_and_the_audio_bank_come_off_the_record() {
        let e = dance_scene_entry();
        assert_eq!(
            venue_sfx_vab_index(&e),
            dance_art::DANCE_SFX_VAB_PROT_INDEX as u32
        );
        let map = legaia_prot::cdname::parse_str(&venue_cdname_stub(&e)).unwrap();
        assert_eq!(
            map.get(&e.stream_ids.0).map(String::as_str),
            Some(legaia_minigame_formats::dance_cast::DANCE_SCENE_NAME)
        );
    }
}

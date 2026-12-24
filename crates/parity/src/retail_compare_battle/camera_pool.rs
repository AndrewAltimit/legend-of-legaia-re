//! The displayed frame's camera, checked against the ordering tables.
//!
//! The battle floor is a procedural grid (`func_0x801d02c0`,
//! `docs/subsystems/battle-stage-camera.md`): every `POLY_GT4` it emits
//! (CLUT `0x77C0`, tpage `0x000D`) has its corners on a fixed lattice of
//! `0x100`-unit sub-cells, projected through the battle camera with the 4x
//! world scale. So a pose can be scored against an ordering table by how far
//! each drawn corner sits from the nearest projected lattice point. The table
//! being built fits the RAM's live pose; the older one fits the pose one pass
//! back, which names the step that pass walked the camera
//! ([`pass_steps`] reads it off the frame history; the grid confirms it).

use super::*;
use legaia_engine_camera::projection::{BATTLE_WORLD_SCALE, BattleCamPose, battle_vp};
use psx_ram_image::extract::PSX_RAM_KSEG0;
use psx_ram_image::prim_pool::{self, Prim};

/// The floor grid's texture address (`77c0c0c0 000dc0df ..`, the emitter's
/// literal UV words).
const GROUND_CLUT: u16 = 0x77C0;
const GROUND_TPAGE: u16 = 0x000D;
/// The 28 x 28-cell grid's corner lattice: `x0 = -0x1C00`, `z0 = -0x1E00`,
/// sub-cell `0x100`, 57 corners a side (`battle_backdrop::grid_origin`).
const LATTICE_X0: f32 = -7168.0;
const LATTICE_Z0: f32 = -7680.0;
const LATTICE_STEP: f32 = 256.0;
const LATTICE_SIDE: usize = 57;
/// Fewest floor quads a table needs to score a pose.
const MIN_QUADS: usize = 64;
/// Mean corner error (pixels) under which the newer table counts as drawn at
/// the RAM's pose.
const LIVE_FIT_PX: f32 = 1.0;

/// One floor `POLY_GT4`'s screen corners.
pub(super) type FloorQuad = [(i16, i16); 4];

/// Every ordering table's floor quads, by table.
fn ground_tables(ram: &[u8]) -> Vec<Vec<FloorQuad>> {
    ground_tables_at(ram).into_iter().map(|(_, q)| q).collect()
}

/// [`ground_tables`] keyed by each table's bucket-array start.
fn ground_tables_at(ram: &[u8]) -> Vec<(u32, Vec<FloorQuad>)> {
    prim_pool::find_ot_arrays(ram, PSX_RAM_KSEG0, 64)
        .iter()
        .filter_map(|ot| {
            let head = ot.head.checked_sub(PSX_RAM_KSEG0)? as usize;
            let quads: Vec<_> = prim_pool::chain_walk(ram, PSX_RAM_KSEG0, head)
                .into_iter()
                .filter_map(|c| match c.prim {
                    Prim::PolyGt4 {
                        verts, clut, tpage, ..
                    } if clut == GROUND_CLUT && tpage == GROUND_TPAGE => Some(verts),
                    _ => None,
                })
                .collect();
            (quads.len() >= MIN_QUADS).then_some((table_record_start(ram, ot.start), quads))
        })
        .collect()
}

/// The newest ordering table by the battle floor, for [`display_phase`]: the
/// one whose floor fits the RAM's live camera pose while the other's does
/// not. `None` without two floor tables, or when the camera did not move
/// across the pass (both fit).
pub(super) fn newest_table_by_ground(ram: &[u8], ctx: u32) -> Option<u32> {
    let tables = ground_tables_at(ram);
    if tables.len() < 2 {
        return None;
    }
    let (live, _) = retail_cam_tween(ram, ctx);
    let fits: Vec<u32> = tables
        .iter()
        .filter(|(_, q)| ground_error(&live, q) <= LIVE_FIT_PX)
        .map(|(start, _)| *start)
        .collect();
    (fits.len() == 1).then(|| fits[0])
}

/// The older ordering table's floor quads: the table beside the one whose
/// floor fits the RAM's live pose, when exactly one does. That table drew
/// the pass before the RAM's, so its floor names the pose that pass stood on
/// ([`RetailBattle::retake_turning_pose`] reads a one-frame shot's unsigned
/// steps against it). `None` under the same conditions as
/// [`newest_table_by_ground`].
pub(super) fn older_ground_quads(ram: &[u8], ctx: u32) -> Option<Vec<FloorQuad>> {
    let newest = newest_table_by_ground(ram, ctx)?;
    let mut older = ground_tables_at(ram)
        .into_iter()
        .filter(|(start, _)| *start != newest);
    let (_, quads) = older.next()?;
    older.next().is_none().then_some(quads)
}

/// The on-screen floor corners of each display record's ordering table.
///
/// The records name their tables outright (`+0x70`), where the pool walk
/// ([`prim_pool::find_ot_arrays`]) can miss the one a state was saved over.
fn record_floor_corners(ram: &[u8]) -> [Vec<(i16, i16)>; 2] {
    let ot = |i: u32| {
        game_anchors::u32_at(
            ram,
            display_lag::DOUBLE_BUFFER
                + i * display_lag::DOUBLE_BUFFER_STRIDE
                + display_lag::DOUBLE_BUFFER_OT,
        )
    };
    // Both tables hold as many buckets: the larger size where they stand that
    // far apart.
    let buckets = if ot(0).abs_diff(ot(1)) >= 0x4000 {
        4096
    } else {
        2048
    };
    std::array::from_fn(|i| {
        let start = ot(i as u32);
        if !in_ram(start) {
            return Vec::new();
        }
        let head = (start - PSX_RAM_KSEG0) as usize + (buckets - 1) * 4;
        prim_pool::chain_walk(ram, PSX_RAM_KSEG0, head)
            .into_iter()
            .filter_map(|c| match c.prim {
                Prim::PolyGt4 {
                    verts, clut, tpage, ..
                } if clut == GROUND_CLUT && tpage == GROUND_TPAGE => Some(verts),
                _ => None,
            })
            .flatten()
            .filter(|(x, y)| (0..320).contains(x) && (0..240).contains(y))
            .collect()
    })
}

/// The floor corners the pass before the RAM's drew, for
/// [`floor_hits`]: the on-screen corners of the table beside the one whose
/// floor lies on the RAM's own camera words to the pixel. `None` unless the
/// state holds two floor tables and one of them does.
pub(super) fn older_floor_corners(ram: &[u8], words: &[i32; 9]) -> Option<Vec<(i16, i16)>> {
    let tables = record_floor_corners(ram);
    let [a, b] = tables;
    let live = |t: &Vec<(i16, i16)>| !t.is_empty() && floor_hits(words, t) == t.len();
    if live(&a) {
        Some(b)
    } else if live(&b) {
        Some(a)
    } else {
        None
    }
}

/// Whether `pose` drew the floor of the pass before the RAM's, to the last
/// corner. `None` without that table ([`older_floor_corners`]).
pub(super) fn on_older_floor(ram: &[u8], pose: &BattleCamPose) -> Option<bool> {
    let corners = older_floor_corners(ram, &super::walker_tasks::camera_words(ram))?;
    let w = [
        pose.pitch as i32,
        pose.yaw as i32,
        0,
        pose.tr[0] as i32,
        pose.tr[1] as i32,
        pose.tr[2] as i32,
        -pose.focus[0] as i32,
        -pose.focus[1] as i32,
        -pose.focus[2] as i32,
    ];
    Some(!corners.is_empty() && floor_hits(&w, &corners) == corners.len())
}

/// How many of `corners` a floor drawn under the camera words `w` (the
/// walker's raw space, [`super::walker_tasks::camera_words`]) holds, in the
/// emitter's own integers: the grid pass loads the rotation under the `4x`
/// base, folds the stored focus' low nine bits into the eye trio through
/// `MVMVA` (`FUN_80026F50`, `0x80027064..0x80027110`) and hands grid-local
/// corners to `RTPT`, their `VY` `-1` left of the grid's centre line. Under
/// the words a table was drawn with every one of its corners is held, and one
/// unit off any of the fold's three words drops one in twenty or more. The
/// fold is all a floor shows: an eye word and a focus word that move it alike
/// read alike.
// REF: FUN_80026F50, FUN_801D02C0
pub(super) fn floor_hits(w: &[i32; 9], corners: &[(i16, i16)]) -> usize {
    let held = floor_corners(w);
    corners.iter().filter(|c| held.contains(c)).count()
}

/// Every lattice corner the grid pass puts on screen space under `w`.
pub(super) fn floor_corners(w: &[i32; 9]) -> std::collections::HashSet<(i16, i16)> {
    const H: u16 = 256;
    const CENTRE: [i64; 2] = [160, 114];
    let m = legaia_engine_camera::psx_camera::euler_q12([w[0], w[1], 0]);
    let turn = |i: usize, v: [i64; 3]| -> i64 {
        (0..3).map(|j| 4 * i64::from(m[i][j]) * v[j]).sum::<i64>()
    };
    let cell = |v: i32| i64::from((v - 0x8000) & 0x1FF);
    let focus = [cell(w[6]), 0, cell(w[8])];
    let tr: [i64; 3] =
        std::array::from_fn(|i| ((i64::from(w[3 + i]) << 12) + turn(i, focus)) >> 12);
    let mut held = std::collections::HashSet::new();
    for i in 0..LATTICE_SIDE as i64 {
        for j in 0..LATTICE_SIDE as i64 {
            let x = LATTICE_X0 as i64 + i * LATTICE_STEP as i64;
            let v = [
                x,
                if x < 0 { -1 } else { 0 },
                LATTICE_Z0 as i64 + j * LATTICE_STEP as i64,
            ];
            let mac: [i64; 3] = std::array::from_fn(|k| ((tr[k] << 12) + turn(k, v)) >> 12);
            if mac[2] <= 0 {
                continue;
            }
            let (q, _) = legaia_render_kernels::gte::gte_divide(H, mac[2].min(0xFFFF) as u16);
            let at = |k: usize| {
                let ir = mac[k].clamp(-0x8000, 0x7FFF);
                (((CENTRE[k] << 16) + ir * q) >> 16).clamp(-1024, 1023) as i16
            };
            held.insert((at(0), at(1)));
        }
    }
    held
}

/// [`ground_error`] for the shot retake: how far `pose` stands from the
/// floor a table drew.
pub(super) fn floor_fit(pose: &BattleCamPose, quads: &[FloorQuad]) -> f32 {
    ground_error(pose, quads)
}

/// The floor quads a table drawn at `pose` holds: the projected lattice,
/// rounded to the screen, four corners at a time.
#[cfg(test)]
pub(super) fn floor_table_at(pose: &BattleCamPose) -> Vec<FloorQuad> {
    let pts: Vec<(i16, i16)> = project_lattice(pose)
        .into_iter()
        .filter(|&(x, y)| (0.0..320.0).contains(&x) && (0.0..240.0).contains(&y))
        .map(|(x, y)| (x.round() as i16, y.round() as i16))
        .collect();
    let (quads, _) = pts.as_chunks::<4>();
    quads.to_vec()
}

/// The floor lattice projected under `pose`, screen pixels over 320 x 240.
fn project_lattice(pose: &BattleCamPose) -> Vec<(f32, f32)> {
    let m = battle_vp(pose, BATTLE_WORLD_SCALE, 4.0 / 3.0);
    let mut out = Vec::with_capacity(LATTICE_SIDE * LATTICE_SIDE);
    for i in 0..LATTICE_SIDE {
        for j in 0..LATTICE_SIDE {
            let v = [
                (LATTICE_X0 + i as f32 * LATTICE_STEP) * BATTLE_WORLD_SCALE,
                0.0,
                (LATTICE_Z0 + j as f32 * LATTICE_STEP) * BATTLE_WORLD_SCALE,
                1.0,
            ];
            let c: [f32; 4] = std::array::from_fn(|r| (0..4).map(|k| m[k * 4 + r] * v[k]).sum());
            if c[3] > 1.0 {
                out.push(((c[0] / c[3] + 1.0) * 160.0, (1.0 - c[1] / c[3]) * 120.0));
            }
        }
    }
    out
}

/// Mean distance from each on-screen corner of `quads` to the nearest
/// lattice point projected under `pose`.
fn ground_error(pose: &BattleCamPose, quads: &[[(i16, i16); 4]]) -> f32 {
    let pts = project_lattice(pose);
    let (mut sum, mut n) = (0.0f32, 0u32);
    for &(x, y) in quads.iter().flatten() {
        if !(0..320).contains(&x) || !(0..240).contains(&y) {
            continue;
        }
        let d = pts
            .iter()
            .map(|&(px, py)| (px - f32::from(x)).powi(2) + (py - f32::from(y)).powi(2))
            .fold(f32::MAX, f32::min);
        sum += d.sqrt();
        n += 1;
    }
    if n == 0 { f32::MAX } else { sum / n as f32 }
}

/// The step the pass the RAM holds walked the camera, as the older ordering
/// table's floor shows it: of the steps `1..=4`, the one whose one-pass
/// walk-back the older table fits best. `None` without two floor tables, when
/// no table fits the live pose (the RAM's camera is not the one the newer
/// table drew), or when the camera did not move on that pass (every
/// candidate is the live pose). Each candidate is scored on its best yaw
/// within [`OLDER_TABLE_YAW_SLACK`] of its own.
pub(super) fn older_table_step(ram: &[u8], ctx: u32) -> Option<u8> {
    let tables = ground_tables(ram);
    if tables.len() < 2 {
        return None;
    }
    let (live, _) = retail_cam_tween(ram, ctx);
    let live_err: Vec<f32> = tables.iter().map(|t| ground_error(&live, t)).collect();
    let newer = (0..tables.len()).min_by(|&a, &b| live_err[a].total_cmp(&live_err[b]))?;
    if live_err[newer] > LIVE_FIT_PX {
        return None;
    }
    let older = (0..tables.len()).find(|&t| t != newer)?;
    // A module shot built once walks `increment * step` a pass, not the
    // re-arm's widening share, so its candidates walk back on that law.
    let once = module_shot_walks_once(ram, ctx);
    let poses: Vec<(u8, BattleCamPose)> = (1..=4u8)
        .map(|s| {
            (
                s,
                if once {
                    displayed_module_cam_live(ram, ctx, &[s])
                } else {
                    displayed_cam_live_steps(ram, ctx, &[s], false, [None; 9], [0; 9], false)
                },
            )
        })
        .collect();
    if poses.iter().all(|(_, p)| *p == live) {
        return None;
    }
    pick_older_step(&poses, &tables[older])
}

/// Of the candidate one-pass walk backs, the step whose pose the older
/// table's floor fits best, each scored on its best yaw within
/// [`OLDER_TABLE_YAW_SLACK`] of its own.
pub(super) fn pick_older_step(poses: &[(u8, BattleCamPose)], older: &[FloorQuad]) -> Option<u8> {
    let fit = |p: &BattleCamPose| {
        (-OLDER_TABLE_YAW_SLACK..=OLDER_TABLE_YAW_SLACK)
            .map(|dy| {
                let mut q = *p;
                q.yaw = (q.yaw + dy as f32).rem_euclid(4096.0);
                ground_error(&q, older)
            })
            .fold(f32::MAX, f32::min)
    };
    poses
        .iter()
        .map(|(s, p)| (*s, fit(p)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(s, _)| s)
}

/// How far the older table's yaw may stand from a candidate's one-pass walk
/// back and still name its step. The step is how far the walker moved the
/// table's components; the yaw's endpoint moves between passes on its own
/// clock (the counter's drift, the attacker's re-face:
/// [`super::camera_align::case6_counter_yaw_drift`]), and a yaw the RAM holds
/// landed bounds its last move without naming it. Held to the candidate's own
/// yaw, a few units of it outweighed the focus: `battle_cave01_theeder_strike`
/// (history step `2`, focus z `412` walking to `144` at increment `27`) has an
/// older table that fits the step-`2` walk back (focus z `466`) at `0.73` px
/// on a yaw `4` units short of the RAM's and `1.27` px on the RAM's, where the
/// step-`3` walk back (`493`) read `1.21` and was taken. On the step its
/// arrival pass walks back on two passes of `54` against the walk's endpoint
/// shift, to focus z `520` (`image` `.974` to `1.000`; a sweep of the
/// displayed focus z reads best on `518..=522`).
const OLDER_TABLE_YAW_SLACK: i32 = 8;

#[cfg(test)]
mod tests {
    use super::*;

    /// The floor quads a table drawn at `pose` holds: the projected lattice,
    /// rounded to the screen, four corners at a time.
    fn table_at(pose: &BattleCamPose) -> Vec<FloorQuad> {
        floor_table_at(pose)
    }

    fn pose(yaw: f32, focus_z: f32) -> BattleCamPose {
        BattleCamPose {
            pitch: 128.0,
            yaw,
            tr: [0.0, 1024.0, 4926.0],
            focus: [0.0, 0.0, focus_z],
            roll: 0.0,
        }
    }

    /// `battle_cave01_theeder_strike`'s shape: the older table stands on the
    /// step-`2` walk back's focus with its yaw a few units off. The step is
    /// still `2`, where the candidate's own yaw alone would lose the focus to
    /// a turn; a yaw further off than the slack names no step of its own.
    #[test]
    fn the_older_tables_step_reads_through_a_yaw_drift() {
        let older = table_at(&pose(562.0, 466.0));
        let poses: Vec<(u8, BattleCamPose)> = (1..=4u8)
            .map(|s| (s, pose(566.0, 412.0 + 27.0 * f32::from(s))))
            .collect();
        assert_eq!(pick_older_step(&poses, &older), Some(2));
        let exact = table_at(&pose(566.0, 493.0));
        assert_eq!(pick_older_step(&poses, &exact), Some(3));
    }
}

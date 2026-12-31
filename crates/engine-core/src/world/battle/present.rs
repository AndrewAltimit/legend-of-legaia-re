//! The smooth battle camera (port enhancement, `WorldToggles::smooth_camera`):
//! what the hosts **draw** a battle with on the vsyncs between two battle
//! frames.
//!
//! Retail runs the whole battle pass once a battle frame - the camera walker
//! `FUN_8002149C`, the anim tick `FUN_80047430` with its root motion, the
//! cast modules - and the frame then waits out its step of `2`..`4` vsyncs
//! (`FUN_80016B6C`), so a battle glide or an approach draws 15 to 30 poses a
//! second. Unlike a field glide ([`legaia_engine_field::camera::Camera::led_delta`])
//! the battle camera has no fixed future pose: every pass re-arms its tween
//! from the live actor records. So the draw runs one battle frame behind
//! instead: [`World::observe_battle_present`] keeps the state the last
//! battle frame closed on beside the live one, and the draw accessors
//! ([`World::battle_draw_pose`], [`World::battle_draw_root`]) step from the
//! one to the other by the share of the current frame's vsyncs already shown.
//! The camera and every body root move on the same phase, so a framed body
//! holds still on screen as it does in retail.
//!
//! Presentation-only: the simulation, the camera ghost pass, the tint pass's
//! latch, the census and every `rand` draw read [`World::battle_cam_pose`]
//! and the actor records, never these. Off (`pin_retail`), on the per-vsync
//! cadence, or outside battle the accessors return the live values, bit for
//! bit.

use super::*;
use legaia_engine_camera::projection::BattleCamPose;
use legaia_engine_mode::mode::SceneMode;

/// A camera step at least this far in either angle (12-bit units) over one
/// battle frame is a cut, drawn at once, unless the tween that made it still
/// has as much of the way to go ([`is_shot_change`]).
pub const CUT_ANGLE: f32 = 480.0;
/// A camera translation step at least this long (eye-space units) is a cut.
pub const CUT_TR: f32 = 1800.0;
/// A camera focus step at least this long (raw battle units) is a cut.
pub const CUT_FOCUS: f32 = 480.0;
/// A step that lands its tween in one frame is a cut from this far on
/// ([`is_shot_change`]): the shortest shot change the recordings hold turns
/// `256` (`FUN_801D829C` with a duration the first pass spends).
pub const LANDED_CUT_ANGLE: f32 = 256.0;
/// See [`LANDED_CUT_ANGLE`].
pub const LANDED_CUT_TR: f32 = 900.0;
/// See [`LANDED_CUT_ANGLE`].
pub const LANDED_CUT_FOCUS: f32 = 240.0;
/// A body root step at least this long (raw battle units) over one battle
/// frame is a placement, not a move: the body is drawn where it landed.
pub const SNAP_ROOT: f32 = 1024.0;
/// A facing turn at least this large (12-bit units) is a turn-about, drawn at
/// once.
pub const SNAP_FACING: f32 = 1024.0;

/// Which camera owns the frame: a cut between owners is a snap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum CamSource {
    #[default]
    Boot,
    Phase,
    Stage,
}

/// One body's root: position `(x, y, z)` and facing (12-bit units).
type Root = [f32; 4];

/// One part of a body's pose: translation and rotation trio (12-bit units),
/// as `PoseFrame::bone_outputs` holds it.
type Bone = ([i16; 3], [i16; 3]);

/// A part translation step at least this long over one battle frame is a
/// placement, not a move: the body lands whole, root and pose
/// ([`World::observe_battle_present`]).
pub const SNAP_PART_MOVE: i32 = 512;
/// A part that turned at least this far (12-bit units, the true angle
/// between the two orientations) over one battle frame draws its landed
/// orientation; the rest of the body, and that part's own translation, still
/// step ([`slerp_pose_back`]). Below it a part turns along the short arc.
/// Near a half turn the short arc and the turn the clip meant can disagree,
/// so the step is not guessed: the fastest steady turns an art chain holds
/// (a spin kick's hand, `1730`) stay under it, and the turns past it are a
/// limb thrown to a new clip's first frame.
pub const SNAP_PART_ANGLE: i32 = 1792;

/// The draw-side state of one tick.
#[derive(Debug, Clone, Default)]
struct PresentSnap {
    source: CamSource,
    /// The camera pose without the screen shake.
    pose: Option<BattleCamPose>,
    /// Every actor slot's root, `None` for an inactive slot.
    roots: Vec<Option<Root>>,
    /// Every actor slot's pose (`Actor::pose_frame`), empty for none.
    poses: Vec<Vec<Bone>>,
    /// Every actor slot's value-readout anchor
    /// ([`World::battle_readout_trio`]), `None` for an inactive slot.
    readout: Vec<Option<[f32; 3]>>,
    /// Every live effect node, sorted by key ([`FxRec`]).
    fx: Vec<FxRec>,
}

/// One live effect node as the draw saw it: a move-VM scene part
/// ([`fx_node`]) or an effect-pool child ([`FX_POOL_CHILD`]).
#[derive(Debug, Clone, Copy, PartialEq)]
struct FxRec {
    key: u32,
    /// Its identity: the part's model selector, or the child's anim.
    kind: i32,
    /// Its age, which only climbs while the node lives: the scene's frame
    /// counter, or the child's frame cursor. A lower age under the same key
    /// is a new node in a reused slot.
    age: u32,
    pos: [f32; 3],
    /// Rotation trio, 12-bit units (`+0x24` / `+0x26` / `+0x28`).
    rot: [f32; 3],
}

/// The scene keys [`fx_node`] tags a part's node with: the summon creature's
/// scene, the move-FX scene, the Mystic shield's, a stage module's, and each
/// action-FX scene from [`FX_SCENE_ACTION`] on, in the order the draws list
/// them.
pub const FX_SCENE_SUMMON: u32 = 1;
/// See [`FX_SCENE_SUMMON`].
pub const FX_SCENE_MOVE: u32 = 2;
/// See [`FX_SCENE_SUMMON`].
pub const FX_SCENE_MYSTIC: u32 = 3;
/// See [`FX_SCENE_SUMMON`].
pub const FX_SCENE_STAGE: u32 = 4;
/// See [`FX_SCENE_SUMMON`].
pub const FX_SCENE_ACTION: u32 = 0x10;
/// The key an effect-pool child's node carries above its slot.
pub const FX_POOL_CHILD: u32 = 0xFFFF;
/// The key a cast arm's ribbon ring point carries above its index
/// (`BattleState::cast_ribbons`), and [`FX_FLIGHT_RIBBON`] a landed move
/// projectile's (`BattleState::flight_ribbons`): the anchors
/// `FUN_801E1D98` draws its streak ribbon on, which ride the bodies and
/// projectiles they were taken from.
pub const FX_CAST_RIBBON: u32 = 0xFFFE;
/// See [`FX_CAST_RIBBON`].
pub const FX_FLIGHT_RIBBON: u32 = 0xFFFD;

/// A step against the frame before's ([`World::battle_fx_shift`]'s wrap
/// test) at least this long, and at least twice as long as that step plus
/// this, is a looping node going back to its start, drawn where it landed.
pub const WRAP_MIN_STEP: f32 = 32.0;

/// A scene part's node: the scene key over the part's index.
pub fn fx_node(scene: u32, part: u32) -> u32 {
    (scene << 16) | (part & 0xFFFF)
}

/// Where the part dispatcher's walk reaches a draw's node: the scenes in the
/// order the draw lists take them, a scene's parts in list order whether
/// library mesh or draw-kind-4 build (`FUN_8001ADA4` runs both arms off one
/// list). A draw with no node keeps its place behind them. Two draws in one
/// ordering-table bucket paint the one walked first last, so a host stands its
/// parts and nodes in this order.
pub fn fx_walk_rank(node: Option<u32>) -> u64 {
    let Some(node) = node else {
        return u64::MAX;
    };
    let scene = match node >> 16 {
        FX_SCENE_MYSTIC => 0x1_0000,
        FX_SCENE_STAGE => 0x1_0001,
        s => u64::from(s),
    };
    (scene << 16) | u64::from(node & 0xFFFF)
}

/// A slot's pose between the last two frames' ([`slerp_pose_back`]), worked
/// out when a host first asks for it: a run that draws nothing turns no part.
#[derive(Debug, Clone, Default)]
struct DrawnPose {
    /// The live pose's own cursor words, as the tick left them.
    factor: u8,
    finished: bool,
    frame: std::sync::OnceLock<legaia_anm::PoseFrame>,
}

/// The smooth battle camera's two states and the phase between them
/// ([`World::observe_battle_present`]).
#[derive(Debug, Clone, Default)]
pub struct BattlePresent {
    /// The state the last battle frame closed on (with every cut since
    /// folded in, so a cut draws its landing at once).
    prev: PresentSnap,
    /// The state the latest tick left.
    cur: PresentSnap,
    /// The effect nodes of the frame before [`Self::prev`]'s, for the wrap
    /// test ([`World::battle_fx_shift`]): a node's last step tells a looping
    /// node's jump back to its start from a move.
    pprev_fx: Vec<FxRec>,
    /// The camera poses the last two battle frames closed on, newest first,
    /// with no cut folded in ([`is_shot_change`]).
    closed: [Option<BattleCamPose>; 2],
    /// The battle frame `cur` belongs to; `None` while inactive.
    frame: Option<u64>,
    /// The display tick that frame opened on.
    open_tick: u64,
    /// The last observed display tick.
    last_tick: u64,
    /// The share of the current frame already shown, `0.0..=1.0`.
    phase: f32,
    /// Each slot's drawn pose for this tick
    /// ([`World::battle_draw_pose_frame`]).
    drawn: Vec<Option<DrawnPose>>,
    /// Each slot's body landed this frame (placed, a cut, the formation
    /// recentre, a jumped limb, or the battle's first frame): what rides it
    /// and keeps no state of its own here (its after-image ghosts) lands
    /// with it ([`World::battle_ghost_carry`]).
    landed: Vec<bool>,
}

/// Whether a node that stood at `q`, then `p`, then `c` on three battle
/// frames went back to its start on the last: the step `p -> c` turns
/// against the step `q -> p` and is at least twice as long, plus
/// [`WRAP_MIN_STEP`]. A looping particle (a spark that rises and drops back
/// to its emitter, a ring point that runs round and re-seats) steps steadily
/// one way and then jumps the other; drawn on the line between, it would
/// sweep back across its path for the frame. A bounce turns too but keeps
/// its speed, and a node starting from rest has no last step, so both
/// still step.
pub fn is_wrap(q: [f32; 3], p: [f32; 3], c: [f32; 3]) -> bool {
    let last: [f32; 3] = std::array::from_fn(|k| p[k] - q[k]);
    let step: [f32; 3] = std::array::from_fn(|k| c[k] - p[k]);
    let dot: f32 = (0..3).map(|k| last[k] * step[k]).sum();
    let len = |v: &[f32; 3]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    dot < 0.0 && len(&step) >= 2.0 * len(&last) + WRAP_MIN_STEP
}

/// `d` folded onto the short way round a 12-bit turn.
fn wrap_angle(d: f32) -> f32 {
    (d + 2048.0).rem_euclid(4096.0) - 2048.0
}

fn dist(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y) * (x - y))
        .sum::<f32>()
        .sqrt()
}

/// Whether the step `from` -> `to` is a cut ([`CUT_ANGLE`], [`CUT_TR`],
/// [`CUT_FOCUS`]).
pub fn is_camera_cut(from: &BattleCamPose, to: &BattleCamPose) -> bool {
    wrap_angle(to.pitch - from.pitch).abs() >= CUT_ANGLE
        || wrap_angle(to.yaw - from.yaw).abs() >= CUT_ANGLE
        || dist(&to.tr, &from.tr) >= CUT_TR
        || dist(&to.focus, &from.focus) >= CUT_FOCUS
}

/// The step `from` -> `to` in units of the cut thresholds, lane by lane.
fn step_lanes(from: &BattleCamPose, to: &BattleCamPose) -> [f32; 8] {
    let tr = |i: usize| (to.tr[i] - from.tr[i]) / CUT_TR;
    let focus = |i: usize| (to.focus[i] - from.focus[i]) / CUT_FOCUS;
    [
        wrap_angle(to.pitch - from.pitch) / CUT_ANGLE,
        wrap_angle(to.yaw - from.yaw) / CUT_ANGLE,
        tr(0),
        tr(1),
        tr(2),
        focus(0),
        focus(1),
        focus(2),
    ]
}

/// Whether `b` runs the way `a` does and is at least `share` as long.
fn runs_on(a: &[f32; 8], b: &[f32; 8], share: f32) -> bool {
    let len = |v: &[f32; 8]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let (la, lb) = (len(a), len(b));
    la > 0.0 && lb >= share * la && dot >= 0.8 * la * lb
}

/// Whether the step `from` -> `to` is a change of shot, drawn at once, and
/// not a glide, drawn on the vsyncs between. `end` is the endpoint of the
/// tween still walking ([`BattleCamera::tween_end`]) and `before` the pose
/// one frame ahead of `from`.
///
/// Retail has one mover for both, the walker `FUN_8002149C`: a cut is a
/// tween that lands on its first pass, and a glide leaves the rest of its
/// way to go. So size alone is no test. The camera's return from a wide
/// summon shot opens on steps of `3900` TR units and is a glide; Lightning
/// Storm's turn of `460` and a pull-in of `1349` land at once and are cuts.
///
/// [`BattleCamera::tween_end`]: legaia_engine_battle_vm::battle_cam_script::BattleCamera::tween_end
pub fn is_shot_change(
    from: &BattleCamPose,
    to: &BattleCamPose,
    end: Option<&BattleCamPose>,
    before: Option<&BattleCamPose>,
) -> bool {
    let step = step_lanes(from, to);
    let left = end.map_or([0.0; 8], |e| step_lanes(to, e));
    if is_camera_cut(from, to) {
        return !runs_on(&step, &left, 0.25);
    }
    let landed = left.iter().all(|v| v.abs() < 1e-3);
    let far = wrap_angle(to.pitch - from.pitch).abs() >= LANDED_CUT_ANGLE
        || wrap_angle(to.yaw - from.yaw).abs() >= LANDED_CUT_ANGLE
        || dist(&to.tr, &from.tr) >= LANDED_CUT_TR
        || dist(&to.focus, &from.focus) >= LANDED_CUT_FOCUS;
    // The last step of a glide lands too; it goes on from the one before.
    landed && far && !before.is_some_and(|b| runs_on(&step, &step_lanes(b, from), 0.5))
}

/// A pose in the whole units the GTE's camera registers hold. PSX mode draws
/// the in-between frames through the same integer pipeline as a whole one
/// (`GteDrawCamera`); on a half unit every corner went through the `f32`
/// matrix instead, where a corner on a pixel's edge fell either way and the
/// two hosts' roundings parted.
fn whole_pose(p: BattleCamPose) -> BattleCamPose {
    BattleCamPose {
        pitch: p.pitch.round(),
        yaw: p.yaw.round(),
        tr: p.tr.map(f32::round),
        focus: p.focus.map(f32::round),
        roll: p.roll.round(),
    }
}

impl BattlePresent {
    fn reset(&mut self) {
        if self.frame.is_none() {
            return;
        }
        self.frame = None;
        self.phase = 1.0;
        self.prev.pose = None;
        self.cur.pose = None;
        self.closed = [None; 2];
        self.prev.roots.clear();
        self.cur.roots.clear();
        self.prev.poses.clear();
        self.cur.poses.clear();
        self.prev.fx.clear();
        self.cur.fx.clear();
        self.prev.readout.clear();
        self.cur.readout.clear();
        self.pprev_fx.clear();
        self.drawn.clear();
        self.landed.clear();
    }

    /// The share of the old frame still to draw, `None` when the draw is the
    /// live state.
    fn lag(&self) -> Option<f32> {
        (self.frame.is_some() && self.phase < 1.0).then_some(1.0 - self.phase)
    }

    /// The camera's carry back toward the frame before: `(pitch, yaw, tr,
    /// focus, roll)` deltas the draw subtracts `lag` of from the live pose.
    fn camera_delta(&self) -> Option<BattleCamPose> {
        let (Some(p), Some(c)) = (self.prev.pose, self.cur.pose) else {
            return None;
        };
        Some(BattleCamPose {
            pitch: wrap_angle(c.pitch - p.pitch),
            yaw: wrap_angle(c.yaw - p.yaw),
            tr: std::array::from_fn(|i| c.tr[i] - p.tr[i]),
            focus: std::array::from_fn(|i| c.focus[i] - p.focus[i]),
            roll: wrap_angle(c.roll - p.roll),
        })
    }

    /// Slot `i`'s root carry, `None` when the slot draws live.
    fn root_delta(&self, i: usize) -> Option<Root> {
        let p = (*self.prev.roots.get(i)?)?;
        let c = (*self.cur.roots.get(i)?)?;
        Some([
            c[0] - p[0],
            c[1] - p[1],
            c[2] - p[2],
            wrap_angle(c[3] - p[3]),
        ])
    }
}

impl World {
    /// The phase camera's pose without its shake, the shake, and the owner.
    fn battle_present_camera(&self) -> (CamSource, BattleCamPose, [f32; 2]) {
        if self.battle.stage_camera.is_some() {
            return (CamSource::Stage, self.battle_cam_pose(), [0.0; 2]);
        }
        match self.battle.camera.as_ref() {
            Some(c) => {
                let shaken = c.pose();
                let framing = c.framing_pose();
                (
                    CamSource::Phase,
                    framing,
                    [shaken.tr[0] - framing.tr[0], shaken.tr[1] - framing.tr[1]],
                )
            }
            None => (CamSource::Boot, self.battle_cam_pose(), [0.0; 2]),
        }
    }

    /// Record what this tick left for the smooth battle camera's draw
    /// ([`BattlePresent`]). Runs at the end of every [`World::tick`]; reads
    /// the world and writes only [`World::battle_present`].
    pub fn observe_battle_present(&mut self) {
        let active = self.toggles.smooth_camera
            && self.toggles.battle_sm_frame_cadence
            && self.mode == SceneMode::Battle;
        if !active {
            self.battle_present.reset();
            return;
        }
        let now = self.clock.display_frames;
        let frame = self.battle_frame_id();
        let span = self.battle.frame_clock.span().max(1);
        let (source, pose, _) = self.battle_present_camera();
        let mut bp = std::mem::take(&mut self.battle_present);
        let fresh = bp.frame.is_none() || now.saturating_sub(bp.last_tick) > span;
        if bp.frame != Some(frame) {
            std::mem::swap(&mut bp.prev, &mut bp.cur);
            // `cur` now holds the frame before `prev`: its nodes are the
            // wrap test's last step. The buffers swap, so a steady fight
            // allocates nothing here.
            std::mem::swap(&mut bp.pprev_fx, &mut bp.cur.fx);
            bp.open_tick = now;
            bp.closed = [bp.prev.pose, bp.closed[0]];
        }
        bp.cur.source = source;
        bp.cur.pose = Some(pose);
        bp.cur.roots.clear();
        let hold = &self.battle.node_yaw_hold;
        bp.cur
            .roots
            .extend(self.actors.iter().enumerate().map(|(i, a)| {
                a.active.then(|| {
                    let yaw = hold
                        .get(i)
                        .copied()
                        .flatten()
                        .unwrap_or(a.battle.facing_angle);
                    let m = &a.move_state;
                    let [x, y, z] = self
                        .battle_node_place(i)
                        .unwrap_or([m.world_x, m.world_y, m.world_z]);
                    [
                        f32::from(x),
                        f32::from(y),
                        f32::from(z),
                        f32::from(yaw & 0xFFF),
                    ]
                })
            }));
        bp.cur.readout.clear();
        bp.cur.readout.extend((0..self.actors.len()).map(|i| {
            self.actors[i]
                .active
                .then(|| self.battle_readout_trio(i))
                .flatten()
        }));
        bp.cur.poses.resize_with(self.actors.len(), Vec::new);
        for (out, a) in bp.cur.poses.iter_mut().zip(&self.actors) {
            out.clear();
            if a.active
                && let Some(p) = a.pose_frame.as_ref()
            {
                out.extend_from_slice(&p.bone_outputs);
            }
        }
        bp.cur.fx.clear();
        for (key, scene) in self.battle_fx_scenes() {
            let age = scene.frame;
            bp.cur.fx.extend(
                scene
                    .parts
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| !p.finished)
                    .map(|(i, p)| {
                        let s = &p.state;
                        FxRec {
                            key: fx_node(key, i as u32),
                            kind: i32::from(p.model_sel),
                            age,
                            pos: [s.world_x, s.world_y, s.world_z].map(f32::from),
                            rot: [s.render_24, s.render_26, s.render_28].map(f32::from),
                        }
                    }),
            );
        }
        bp.cur.fx.extend(
            self.effect_pool
                .children
                .iter()
                .enumerate()
                .filter(|(_, c)| c.frame_count != 0)
                .map(|(i, c)| FxRec {
                    key: fx_node(FX_POOL_CHILD, i as u32),
                    kind: i32::from(c.anim_id),
                    age: u32::from(c.frame_cursor),
                    pos: c.pos.map(|v| f32::from((v >> 8) as i16)),
                    rot: [0.0; 3],
                }),
        );
        // The streak ribbon's anchors: a cast arm's ring and a landed
        // projectile's bolts. A ring whose trail or point count changed is a
        // new ring (`kind`), so no point steps from another's.
        for (scene, ring) in [
            (FX_CAST_RIBBON, self.battle.cast_ribbons),
            (FX_FLIGHT_RIBBON, self.battle.flight_ribbons),
        ] {
            let Some(ring) = ring else {
                continue;
            };
            let kind = i32::from(ring.trail_id) | i32::from(ring.count) << 8;
            bp.cur.fx.extend(
                ring.points
                    .iter()
                    .take(usize::from(ring.count))
                    .enumerate()
                    .map(|(k, p)| FxRec {
                        key: fx_node(scene, k as u32),
                        kind,
                        age: 0,
                        pos: p.map(f32::from),
                        rot: [0.0; 3],
                    }),
            );
        }
        bp.cur.fx.sort_unstable_by_key(|r| r.key);
        // A landing holds for the rest of its frame: the vsyncs after the
        // open see the body already at its landing, not a placement.
        if bp.frame != Some(frame) || fresh {
            bp.landed.clear();
        }
        bp.landed.resize(bp.cur.roots.len(), fresh);
        if fresh {
            bp.prev.clone_from(&bp.cur);
            bp.pprev_fx.clear();
            bp.closed = [Some(pose), None];
        } else {
            // A cut, or a change of owner, draws its landing at once. So
            // does the formation recentre ([`formation_shift`]): it moves
            // the camera's focus with the bodies (`FUN_801EFE44` adds the
            // shift onto the focus pair), and the action framing's yaw seed
            // turns the camera in the same pass, so the camera lands with
            // the bodies it moved.
            let shifted = formation_shift(&bp.prev.roots, &bp.cur.roots);
            let cut = bp.prev.source != bp.cur.source
                || bp.prev.pose.is_none_or(|p| match source {
                    // The phase camera's mover is known; a stage module's
                    // stores are told by their size alone.
                    CamSource::Phase => {
                        let end = self.battle.camera.as_ref().and_then(|c| c.tween_end());
                        is_shot_change(&p, &pose, end.as_ref(), bp.closed[1].as_ref())
                    }
                    _ => is_camera_cut(&p, &pose),
                })
                || shifted.iter().any(|&s| s);
            if cut {
                bp.prev.source = bp.cur.source;
                bp.prev.pose = bp.cur.pose;
                // Every effect node lands with the shot, as every body does
                // below: an effect riding a body stepped across the new shot
                // while its body stood on it.
                bp.prev.fx.clone_from(&bp.cur.fx);
            }
            // So does a body placed rather than moved, or turned about, and
            // its pose with it; a pose whose skeleton changed lands too. A
            // cut lands every body, the formation recentre's among them: the
            // action seed's `FUN_801EFE44` puts an Attack's target on the
            // stage origin and moves every combatant by the same vector in
            // one pass. Drawn on the line, the whole formation would slide
            // hundreds of units across the floor for a frame.
            bp.prev.roots.resize(bp.cur.roots.len(), None);
            bp.prev.poses.resize_with(bp.cur.poses.len(), Vec::new);
            // A readout anchor that jumped lands where it landed, as does
            // the anchor of a body placed (below).
            bp.prev.readout.resize(bp.cur.readout.len(), None);
            for (p, c) in bp.prev.readout.iter_mut().zip(&bp.cur.readout) {
                if p.zip(*c).is_none_or(|(p, c)| dist(&p, &c) >= SNAP_ROOT) {
                    *p = *c;
                }
            }
            for i in 0..bp.cur.roots.len() {
                let (p, c) = (bp.prev.roots[i], bp.cur.roots[i]);
                let placed = match (p, c) {
                    (Some(p), Some(c)) => {
                        dist(&p[..3], &c[..3]) >= SNAP_ROOT
                            || wrap_angle(c[3] - p[3]).abs() >= SNAP_FACING
                    }
                    _ => true,
                };
                // A part that jumped rather than moved places the body too,
                // root with it: the pose and the root it rides land together,
                // or the drawn body is the new pose at the old spot.
                let placed = cut || placed || pose_jumped(&bp.prev.poses[i], &bp.cur.poses[i]);
                if placed {
                    bp.prev.roots[i] = c;
                    bp.prev.readout[i] = bp.cur.readout[i];
                }
                bp.landed[i] |= placed;
                if placed || bp.prev.poses[i].len() != bp.cur.poses[i].len() {
                    let (prev, cur) = (&mut bp.prev.poses, &bp.cur.poses);
                    prev[i].clone_from(&cur[i]);
                }
            }
        }
        bp.frame = Some(frame);
        bp.last_tick = now;
        bp.phase = (now.saturating_sub(bp.open_tick) as f32 / span as f32).clamp(0.0, 1.0);
        bp.mark_drawn_poses(&self.actors);
        self.battle_present = bp;
    }

    /// The battle camera pose this vsync **draws** with: the live pose
    /// ([`World::battle_cam_pose`]) carried back toward the last frame's by
    /// the share of the frame still to show, under the smooth camera; the
    /// live pose itself otherwise. The shake stays the live one. PSX mode
    /// takes the carried pose in whole units ([`whole_pose`]). A draw-side
    /// read only: nothing the simulation runs takes it.
    pub fn battle_draw_pose(&self) -> BattleCamPose {
        let live = self.battle_cam_pose();
        let (Some(lag), Some(d)) = (
            self.battle_present.lag(),
            self.battle_present.camera_delta(),
        ) else {
            return live;
        };
        let pose = BattleCamPose {
            pitch: live.pitch - lag * d.pitch,
            yaw: live.yaw - lag * d.yaw,
            tr: std::array::from_fn(|i| live.tr[i] - lag * d.tr[i]),
            focus: std::array::from_fn(|i| live.focus[i] - lag * d.focus[i]),
            roll: live.roll - lag * d.roll,
        };
        if legaia_engine_camera::psx_camera::fixed_point() {
            whole_pose(pose)
        } else {
            pose
        }
    }

    /// Battle body `slot`'s root this vsync **draws** at: `([x, y, z],
    /// facing)` in raw battle units and 12-bit facing units, on the same
    /// phase as [`Self::battle_draw_pose`]; the live root otherwise (the
    /// facing masked to `0..4096`). `None` past the actor table.
    pub fn battle_draw_root(&self, slot: usize) -> Option<([f32; 3], f32)> {
        let mut pos = self.battle_node_place(slot)?.map(f32::from);
        let mut facing = f32::from(self.battle_node_yaw(slot)? & 0xFFF);
        if let (Some(lag), Some(d)) = (
            self.battle_present.lag(),
            self.battle_present.root_delta(slot),
        ) {
            for (p, d) in pos.iter_mut().zip(d) {
                *p -= lag * d;
            }
            facing -= lag * d[3];
        }
        Some((pos, facing))
    }
}

impl BattlePresent {
    /// Mark the slots this tick draws off their live pose ([`Self::drawn`]),
    /// `None` where the slot draws its live pose.
    fn mark_drawn_poses(&mut self, actors: &[Actor]) {
        let lag = self.lag();
        self.drawn.clear();
        self.drawn.extend(actors.iter().enumerate().map(|(i, a)| {
            let (Some(_), Some(p), Some(c), Some(live)) = (
                lag,
                self.prev.poses.get(i),
                self.cur.poses.get(i),
                a.pose_frame.as_ref(),
            ) else {
                return None;
            };
            let live_draw =
                c.is_empty() || p.len() != c.len() || p == c || live.bone_outputs.len() != c.len();
            (!live_draw).then(|| DrawnPose {
                factor: live.factor,
                finished: live.finished,
                frame: Default::default(),
            })
        }));
    }

    /// `slot`'s drawn pose: its pose stepped `lag` of the way back toward the
    /// frame before, part by part ([`slerp_pose_back`]; a body with a part
    /// that moved past [`SNAP_PART_MOVE`] was folded into the frame before as
    /// placed, so it draws live), `None` where the slot draws its live pose.
    fn drawn_pose(&self, slot: usize) -> Option<&legaia_anm::PoseFrame> {
        let lag = self.lag()?;
        let d = self.drawn.get(slot)?.as_ref()?;
        let (p, c) = (self.prev.poses.get(slot)?, self.cur.poses.get(slot)?);
        Some(d.frame.get_or_init(|| {
            let mut bone_outputs = Vec::with_capacity(c.len());
            slerp_pose_back(p, c, lag, SNAP_PART_ANGLE, &mut bone_outputs);
            legaia_anm::PoseFrame {
                bone_outputs,
                factor: d.factor,
                finished: d.finished,
            }
        }))
    }
}

/// Part `p`'s rotation trio as the equivalent Euler triple
/// `(x + 0x800, 0x800 - y, z + 0x800)`: the same `Rz·Ry·Rx` turn, written the
/// other way. A keyframe stream can hold either form, and the decoder's
/// Euler-flip retry (`legaia_engine_battle_vm::battle_pose_blend`, the field
/// blender's twin) crosses from one to the other inside a blend, so two
/// samples one frame apart can differ by half a turn on two axes while the
/// part has turned a few degrees.
fn flip_euler(r: [i16; 3]) -> [i32; 3] {
    [
        i32::from(r[0]) + 0x800,
        0x800 - i32::from(r[1]),
        i32::from(r[2]) + 0x800,
    ]
}

/// Fill `out` with pose `c` carried `lag` of the way back toward `p`, part by
/// part, for the smooth field draw (the battle draw steps on the short arc,
/// [`slerp_pose_back`]). A part's rotation steps from
/// whichever of `p`'s two Euler forms ([`flip_euler`]) lies nearer `c`, so a
/// form change is not read as a swing. When any part still moved
/// `snap_move` or turned `snap_angle` (a clip change that jumps the limb) the
/// body draws its live pose whole: one part landed while the rest of the
/// body trails would split the body for the frame. Returns `false` for that
/// case, leaving `out` unspecified.
pub(in crate::world) fn carry_pose_back(
    p: &[Bone],
    c: &[Bone],
    lag: f32,
    (snap_move, snap_angle): (i32, i32),
    out: &mut Vec<Bone>,
) -> bool {
    let wrap = |d: i32| (d + 2048).rem_euclid(4096) - 2048;
    out.clear();
    for (p, c) in p.iter().zip(c) {
        let dt: [i32; 3] = std::array::from_fn(|k| i32::from(c.0[k]) - i32::from(p.0[k]));
        let step = |from: [i32; 3]| -> [i32; 3] {
            std::array::from_fn(|k| wrap(i32::from(c.1[k]) - from[k]))
        };
        let direct = step(p.1.map(i32::from));
        let flipped = step(flip_euler(p.1));
        let size = |d: &[i32; 3]| d.iter().map(|v| v.abs()).sum::<i32>();
        let dr = if size(&flipped) < size(&direct) {
            flipped
        } else {
            direct
        };
        if dt.iter().any(|d| d.abs() >= snap_move) || dr.iter().any(|d| d.abs() >= snap_angle) {
            return false;
        }
        let back = |c: i16, d: i32| (f32::from(c) - lag * d as f32).round() as i16;
        out.push((
            std::array::from_fn(|k| back(c.0[k], dt[k])),
            std::array::from_fn(|k| back(c.1[k], dr[k])),
        ));
    }
    true
}

/// A root step at least this long that two or more bodies share exactly over
/// one battle frame is the formation recentre, not a move
/// ([`formation_shift`]).
pub const RECENTRE_MIN_STEP: i32 = 64;

/// Which bodies the formation recentre moved this frame: every body whose
/// root stepped by the same integer vector, at least [`RECENTRE_MIN_STEP`]
/// long, as at least one other body did. The recentre (`FUN_801EFE44`, and
/// the round start's `FUN_801DB318`) adds one delta to every combatant it
/// walks, so the shared step is exact; two bodies walking never share one
/// to the unit.
fn formation_shift(prev: &[Option<Root>], cur: &[Option<Root>]) -> Vec<bool> {
    let step = |i: usize| -> Option<[i32; 3]> {
        let (p, c) = ((*prev.get(i)?)?, (*cur.get(i)?)?);
        let d: [i32; 3] = std::array::from_fn(|k| (c[k] - p[k]).round() as i32);
        let len2: i64 = d.iter().map(|v| i64::from(*v) * i64::from(*v)).sum();
        (len2 >= i64::from(RECENTRE_MIN_STEP).pow(2)).then_some(d)
    };
    let steps: Vec<Option<[i32; 3]>> = (0..cur.len()).map(step).collect();
    steps
        .iter()
        .enumerate()
        .map(|(i, d)| {
            d.is_some_and(|d| {
                steps
                    .iter()
                    .enumerate()
                    .any(|(j, e)| j != i && *e == Some(d))
            })
        })
        .collect()
}

/// Whether any part of pose `c` moved [`SNAP_PART_MOVE`] or more from `p`:
/// a limb thrown to a new spot, which the battle draw lands rather than
/// sweeps. Poses of different lengths are a new skeleton, handled apart.
fn pose_jumped(p: &[Bone], c: &[Bone]) -> bool {
    p.len() == c.len()
        && p.iter().zip(c).any(|(p, c)| {
            (0..3).any(|k| (i32::from(c.0[k]) - i32::from(p.0[k])).abs() >= SNAP_PART_MOVE)
        })
}

/// A part's rotation trio (12-bit units, `Rz·Ry·Rx` as the posed mesh
/// builders compose it) as a quaternion.
fn part_quat(r: [i16; 3]) -> glam::Quat {
    let a = |v: i16| f32::from(v) * std::f32::consts::TAU / 4096.0;
    glam::Quat::from_euler(glam::EulerRot::ZYX, a(r[2]), a(r[1]), a(r[0]))
}

/// The rotation trio of quaternion `q`, back on the 12-bit grid: one of the
/// two Euler forms of the turn, which compose to the same matrix.
fn quat_part(q: glam::Quat) -> [i16; 3] {
    let (z, y, x) = q.to_euler(glam::EulerRot::ZYX);
    let u = |v: f32| ((v * 4096.0 / std::f32::consts::TAU).round() as i32).rem_euclid(4096) as i16;
    [u(x), u(y), u(z)]
}

/// Fill `out` with pose `c` carried `lag` of the way back toward `p`, part
/// by part, for the smooth battle draw. Translations step on the line; a
/// rotation steps along the short arc between the two orientations
/// (spherical interpolation), so a part turns about one axis at an even rate
/// whichever Euler form either keyframe holds, and a body thrown through a
/// quarter turn between two clips (an art chain's clip change) sweeps
/// through it instead of landing. A part that turned `snap_angle` or more
/// draws its landed orientation, its translation still stepping with the
/// body ([`SNAP_PART_ANGLE`]). A part that did not turn keeps its trio bit
/// for bit.
pub(in crate::world) fn slerp_pose_back(
    p: &[Bone],
    c: &[Bone],
    lag: f32,
    snap_angle: i32,
    out: &mut Vec<Bone>,
) {
    let snap = snap_angle as f32 * std::f32::consts::TAU / 4096.0;
    out.clear();
    out.extend(p.iter().zip(c).map(|(p, c)| {
        let back =
            |c: i16, p: i16| (f32::from(c) - lag * (f32::from(c) - f32::from(p))).round() as i16;
        let t = std::array::from_fn(|k| back(c.0[k], p.0[k]));
        if p.1 == c.1 {
            return (t, c.1);
        }
        let (qp, qc) = (part_quat(p.1), part_quat(c.1));
        let r = if qp.angle_between(qc) >= snap {
            c.1
        } else {
            quat_part(qc.slerp(qp, lag))
        };
        (t, r)
    }));
}

impl World {
    /// Battle body `slot`'s pose this vsync **draws**: the live
    /// `pose_frame` carried back toward the last frame's on the same phase
    /// as [`Self::battle_draw_pose`], so a body's parts move with its root
    /// and the camera. `None` when the body draws its live pose (off, on the
    /// vsync a frame opens on its last frame's pose, or no pose).
    pub fn battle_draw_pose_frame(&self, slot: usize) -> Option<&legaia_anm::PoseFrame> {
        let drawn = self.battle_present.drawn_pose(slot)?;
        let live = self.actors.get(slot)?.pose_frame.as_ref()?;
        (drawn.bone_outputs.len() == live.bone_outputs.len()).then_some(drawn)
    }
}

impl World {
    /// The move-VM scenes whose parts the battle draws, keyed for
    /// [`fx_node`], in the order the draw lists walk them.
    pub(crate) fn battle_fx_scenes(
        &self,
    ) -> impl Iterator<Item = (u32, &legaia_engine_effects::summon::SummonScene)> {
        let c = &self.casting;
        c.active_summon
            .iter()
            .map(|s| (FX_SCENE_SUMMON, s))
            .chain(c.active_move_fx.iter().map(|s| (FX_SCENE_MOVE, s)))
            .chain(
                c.active_action_fx
                    .iter()
                    .enumerate()
                    .map(|(i, s)| (FX_SCENE_ACTION + i as u32, s)),
            )
            .chain(c.mystic_shield_fx.iter().map(|s| (FX_SCENE_MYSTIC, s)))
            .chain(c.stage_fx.iter().map(|s| (FX_SCENE_STAGE, s)))
    }

    /// How far the smooth battle camera carries effect node `node` (a draw's
    /// `node`, [`fx_node`]) off its live placement this vsync: `(position
    /// shift, rotation shift in radians)`, both added to the draw's own. A
    /// node on the same phase as the bodies and the camera stays on the body
    /// it rides. `None` when it draws live: off, no frame behind, a node
    /// born this frame (it draws where it spawned), a new node in a reused
    /// slot, one moved [`SNAP_ROOT`] in a frame, or a looping node going back
    /// to its start ([`is_wrap`]). A rotation turned [`SNAP_PART_ANGLE`]
    /// lands; the position still steps.
    pub fn battle_fx_shift(&self, node: u32) -> Option<([f32; 3], [f32; 3])> {
        let bp = &self.battle_present;
        let lag = bp.lag()?;
        let find = |v: &[FxRec]| v.binary_search_by_key(&node, |r| r.key).ok().map(|i| v[i]);
        let (p, c) = (find(&bp.prev.fx)?, find(&bp.cur.fx)?);
        if p.kind != c.kind || c.age < p.age || dist(&p.pos, &c.pos) >= SNAP_ROOT {
            return None;
        }
        // The same node one frame further back: its last step.
        if let Some(q) = find(&bp.pprev_fx).filter(|q| q.kind == p.kind && q.age <= p.age)
            && is_wrap(q.pos, p.pos, c.pos)
        {
            return None;
        }
        let dr: [f32; 3] = std::array::from_fn(|k| wrap_angle(c.rot[k] - p.rot[k]));
        let turn = if dr.iter().any(|d| d.abs() >= SNAP_PART_ANGLE as f32) {
            [0.0; 3]
        } else {
            dr.map(|d| -lag * d * std::f32::consts::TAU / 4096.0)
        };
        Some((std::array::from_fn(|k| -lag * (c.pos[k] - p.pos[k])), turn))
    }

    /// [`Self::battle_fx_shift`]'s position half for point `k` of the cast
    /// arm's ribbon ring (`flight = false`) or of a landed projectile's
    /// (`flight = true`), `None` when it draws live.
    pub fn battle_ribbon_point_shift(&self, flight: bool, k: usize) -> Option<[f32; 3]> {
        let scene = if flight {
            FX_FLIGHT_RIBBON
        } else {
            FX_CAST_RIBBON
        };
        self.battle_fx_shift(fx_node(scene, k as u32))
            .map(|(d, _)| d)
    }

    /// [`Self::battle_fx_shift`]'s position half for an effect-pool child
    /// in slot `slot`, `[0.0; 3]` when it draws live.
    pub fn battle_sprite_shift(&self, slot: u16) -> [f32; 3] {
        self.battle_fx_shift(fx_node(FX_POOL_CHILD, u32::from(slot)))
            .map_or([0.0; 3], |(d, _)| d)
    }
}

impl World {
    /// How far [`Self::battle_draw_root`] carries slot `slot`'s position off
    /// its live trio, `[0.0; 3]` when it draws live: the shift a draw-side
    /// pass anchored on the body (its ground shadow, its weapon trail) adds
    /// to stay on the drawn body.
    pub fn battle_draw_shift(&self, slot: usize) -> [f32; 3] {
        let (Some(lag), Some(d)) = (
            self.battle_present.lag(),
            self.battle_present.root_delta(slot),
        ) else {
            return [0.0; 3];
        };
        [-lag * d[0], -lag * d[1], -lag * d[2]]
    }

    /// The value-readout anchor of battle seat `slot` this vsync **draws**
    /// at: [`Self::battle_readout_trio`] carried back toward the last
    /// frame's on the same phase as [`Self::battle_draw_pose`], the live
    /// trio otherwise. Retail anchors a numeral on the trio the previous
    /// pass stored, one frame behind its body; carried on the drawn phase
    /// it keeps that frame's distance from the drawn body instead of
    /// stepping once a frame while the body glides. The trio is the body
    /// pair and the pose's centroid height, so a hit reaction that bobs the
    /// body or a clip that re-centres it moves the numeral with the body.
    pub fn battle_draw_readout_trio(&self, slot: usize) -> Option<[f32; 3]> {
        let live = self.battle_readout_trio(slot)?;
        let bp = &self.battle_present;
        let (Some(lag), Some(Some(p)), Some(Some(c))) = (
            bp.lag(),
            bp.prev.readout.get(slot),
            bp.cur.readout.get(slot),
        ) else {
            return Some(live);
        };
        Some(std::array::from_fn(|k| live[k] - lag * (c[k] - p[k])))
    }

    /// An after-image ghost's draw under the smooth battle camera: history
    /// frame `newer` (the ring slot the walk draws) carried back toward
    /// `older` (the slot one battle frame further back) by the share of the
    /// current frame still to show, as its position and, when the pose
    /// carries, its pose parts. The body draws a frame behind on that phase,
    /// so a ghost `depth` frames behind the live body draws `depth` frames
    /// behind the drawn one and trails it at the same distance, instead of
    /// standing still for a frame and jumping a slot while the body glides
    /// past. A pose with a limb that jumped ([`carry_pose_back`]) draws the
    /// slot's own pose at the carried position, as the body does. `None`
    /// draws the slot as it is: off, no older slot, a ghost placed rather
    /// than moved ([`SNAP_ROOT`]), or a ghost of body `slot` on a frame its
    /// body landed (a cut, a placement, the formation recentre): the body
    /// draws its live frame there, and the ghost keeps its distance from it.
    pub fn battle_ghost_carry(
        &self,
        slot: usize,
        newer: &crate::world::BattleGhostFrame,
        older: Option<&crate::world::BattleGhostFrame>,
    ) -> Option<([i32; 3], Option<Vec<Bone>>)> {
        let lag = self.battle_present.lag()?;
        if self
            .battle_present
            .landed
            .get(slot)
            .copied()
            .unwrap_or(true)
        {
            return None;
        }
        let older = older?;
        let (p, c) = (older.pos.map(|v| v as f32), newer.pos.map(|v| v as f32));
        if dist(&p, &c) >= SNAP_ROOT {
            return None;
        }
        let pos = std::array::from_fn(|k| (c[k] - lag * (c[k] - p[k])).round() as i32);
        let (pp, cp) = (&older.pose.bone_outputs, &newer.pose.bone_outputs);
        let mut bones = Vec::with_capacity(cp.len());
        let carried = pp.len() == cp.len()
            && carry_pose_back(pp, cp, lag, (SNAP_PART_MOVE, SNAP_PART_ANGLE), &mut bones);
        Some((pos, carried.then_some(bones)))
    }

    /// Whether battle body `slot` landed on the current battle frame under
    /// the smooth battle camera (a cut, the formation recentre, a placement,
    /// a jumped limb, the battle's first frame): it draws its live frame,
    /// and so does what rides it. `false` off.
    pub fn battle_draw_landed(&self, slot: usize) -> bool {
        self.battle_present.lag().is_some()
            && self
                .battle_present
                .landed
                .get(slot)
                .copied()
                .unwrap_or(false)
    }

    /// The share of the current battle frame the smooth battle camera's
    /// draw still carries back toward the frame before, `0.0` when the draw
    /// is the live state (off, on the per-vsync cadence, outside battle).
    /// What a draw-side pass with a once-a-frame step of its own (the value
    /// readout's rise) scales that step by to move on the same phase as the
    /// bodies and the camera.
    pub fn battle_draw_lag(&self) -> f32 {
        self.battle_present.lag().unwrap_or(0.0)
    }

    /// The battle frame on screen under the smooth battle camera, `None`
    /// while the draw is the live state throughout: what a draw-side pass
    /// that keeps its own last frame (the HUD's glides) keys it by.
    pub fn battle_draw_frame(&self) -> Option<u64> {
        self.battle_present.frame
    }

    /// Where battle body `slot`'s ground shadow sits off its drawn root this
    /// vsync: [`battle_shadow_offset`] over the pose and facing the body
    /// **draws** ([`Self::battle_draw_pose_frame`], [`Self::battle_draw_root`]),
    /// so the disc stays under the drawn body. Retail's draw takes the
    /// centroid of the pose it has just decoded for the body
    /// (`FUN_80048A08` `0x80049034..0x8004914C`), the pose it draws; under
    /// the smooth camera that pose is the carried one. Taken off the live
    /// pose instead, a clip that re-centres its body on the node (a
    /// knocked-down monster standing back up: the root steps one way, the
    /// pose's centroid the other, the body stays put) threw the disc off
    /// the body by the whole step on the vsync the frame opened and walked
    /// it back across the frame. The live offset, bit for bit, when the
    /// body draws live.
    pub fn battle_draw_shadow_offset(&self, slot: usize) -> Option<(i16, i16)> {
        let a = self.actors.get(slot)?;
        let Some(drawn) = self.battle_draw_pose_frame(slot) else {
            if self.battle_present.lag().is_none() || self.battle_present.root_delta(slot).is_none()
            {
                return Some(battle_shadow_offset(a));
            }
            // The pose draws live but the facing is carried.
            let (_, facing) = self.battle_draw_root(slot)?;
            return Some(shadow_offset_of(a, a.pose_frame.as_ref(), facing));
        };
        let (_, facing) = self.battle_draw_root(slot)?;
        Some(shadow_offset_of(a, Some(drawn), facing))
    }

    /// The centroid [`Self::battle_draw_shadow_offset`] turns, in the body's
    /// own frame: the vector `(pool[0x120], 0, pool[0x124])` the shadow's
    /// `MVMVA` takes through the body's matrix (`0x800490B0..0x80049104`).
    pub fn battle_draw_shadow_centroid(&self, slot: usize) -> Option<(i16, i16)> {
        let a = self.actors.get(slot)?;
        let pose = self
            .battle_draw_pose_frame(slot)
            .or(a.pose_frame.as_ref())?;
        shadow_centroid_of(a, Some(pose))
    }

    /// Slot `slot`'s drawn root on the integer grid the retail-arithmetic
    /// passes take: `([x, z], facing)`, rounded. The live record's own
    /// values when it draws live.
    pub fn battle_draw_root_i16(&self, slot: usize) -> Option<([i16; 2], u16)> {
        let a = self.actors.get(slot)?;
        if self.battle_present.lag().is_none() {
            let [x, _, z] = self.battle_node_place(slot)?;
            return Some(([x, z], a.battle.facing_angle));
        }
        let (p, f) = self.battle_draw_root(slot)?;
        Some((
            [p[0].round() as i16, p[2].round() as i16],
            (f.round() as i32).rem_euclid(4096) as u16,
        ))
    }
}

/// [`battle_shadow_offset`] over `pose` and a drawn `facing` (12-bit units,
/// fractional): the centroid of the playing stream's own parts
/// ([`super::locomotion::stream_pose`]'s cut), turned onto the ground.
fn shadow_offset_of(a: &Actor, pose: Option<&legaia_anm::PoseFrame>, facing: f32) -> (i16, i16) {
    let Some((cx, cz)) = shadow_centroid_of(a, pose) else {
        return (0, 0);
    };
    let facing = (facing.round() as i32).rem_euclid(4096) as u16;
    super::locomotion::body_offset(facing, cx, cz, 0x1000)
}

fn shadow_centroid_of(a: &Actor, pose: Option<&legaia_anm::PoseFrame>) -> Option<(i16, i16)> {
    let (player, pose) = (a.battle_animation.as_ref()?, pose?);
    let parts = &pose.bone_outputs;
    let n = usize::from(player.variant_track().stream_parts);
    let parts = if n != 0 && n < parts.len() {
        &parts[..n]
    } else {
        &parts[..]
    };
    Some(super::locomotion::pose_centroid_xz(parts))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battle_world() -> World {
        let mut w = World::new();
        w.mode = SceneMode::Battle;
        w.toggles.battle_sm_frame_cadence = true;
        w.toggles.smooth_camera = true;
        w.battle.stage_camera = Some(legaia_engine_battle::battle_stage_module::StageCamera {
            pitch: 32,
            yaw: 100,
            tr: [0, 1280, 7680],
            focus: [0, 0, 0],
        });
        w.set_battle_frame_step(3);
        w.advance_battle_pass();
        w
    }

    /// Step the display clock one vsync and observe, as a tick does.
    fn vsync(w: &mut World) {
        w.clock.display_frames += 1;
        w.observe_battle_present();
    }

    fn set_yaw(w: &mut World, yaw: i32) {
        w.battle.stage_camera.as_mut().unwrap().yaw = yaw;
    }

    /// The smooth draw takes a body from the place the plain draw does: its
    /// node's while the body is black, its seat's as soon as it is lit.
    #[test]
    fn a_held_place_is_drawn_only_while_the_body_is_black() {
        let mut w = battle_world();
        w.actors[0].active = true;
        w.actors[0].move_state.world_x = -548;
        w.battle.node_place_hold = vec![Some([0, 0, -170])];
        for (flag, x) in [
            (
                legaia_engine_battle_vm::battle_target_group::RENDER_FLAG_HIDDEN,
                0.0,
            ),
            (0, -548.0),
        ] {
            w.actors[0].battle.render_flag = flag;
            w.observe_battle_present();
            assert_eq!(w.battle_present.cur.roots[0].map(|r| r[0]), Some(x));
            assert_eq!(w.battle_node_place(0).map(|p| f32::from(p[0])), Some(x));
        }
    }

    /// Across a frame of three vsyncs the draw walks from the old frame's
    /// pose to the new one a third at a time, while the live pose has
    /// already landed.
    #[test]
    fn the_draw_walks_one_frame_behind() {
        let mut w = battle_world();
        w.observe_battle_present();
        // Run out the opening frame.
        while w.battle_present.phase > 0.0 {
            vsync(&mut w);
        }
        for _ in 0..3 {
            vsync(&mut w);
        }
        assert_eq!(w.battle_present.phase, 0.0, "a frame opens");
        set_yaw(&mut w, 190);
        w.observe_battle_present();
        let mut drawn = vec![w.battle_draw_pose().yaw];
        for _ in 0..2 {
            vsync(&mut w);
            drawn.push(w.battle_draw_pose().yaw);
        }
        assert_eq!(drawn, [100.0, 130.0, 160.0]);
        assert_eq!(w.battle_cam_pose().yaw, 190.0, "the simulation's pose");
        vsync(&mut w);
        assert_eq!(
            w.battle_draw_pose().yaw,
            190.0,
            "the next frame opens on it"
        );
    }

    /// The vsyncs the smooth camera carries through a party body leave it
    /// out while a command is open; off the commands, and on a frame drawn
    /// as stored, the body stays.
    #[test]
    fn a_body_the_glide_passes_through_is_left_out() {
        let mut w = battle_world();
        w.party.party_count = 1;
        w.actors[0].active = true;
        w.observe_battle_present();
        vsync(&mut w);
        // Stand the body on the lens: `eye = focus - R^T * tr`.
        let pose = w.battle_draw_pose();
        let rad = |u: f32| u / 4096.0 * std::f32::consts::TAU;
        let eye = legaia_engine_camera::psx_camera::psx_camera_eye(
            rad(pose.pitch),
            rad(pose.yaw),
            rad(pose.roll),
            pose.tr,
            pose.focus,
        );
        let scale = legaia_engine_camera::projection::BATTLE_WORLD_SCALE;
        w.actors[0].move_state.world_x = (eye[0] / scale) as i16;
        w.actors[0].move_state.world_z = (eye[2] / scale) as i16;
        for _ in 0..8 {
            vsync(&mut w);
        }
        assert!(!w.battle_body_on_lens(0), "no command is open");
        w.battle.command = Some(
            legaia_engine_battle_menus::battle_input::BattleCommandSession {
                actor: 0,
                party_slot: 0,
                no_escape: false,
                phase: legaia_engine_battle_menus::battle_input::CommandPhase::SpiritGuard,
            },
        );
        while w.battle_present.lag().is_none() {
            vsync(&mut w);
        }
        assert!(w.battle_body_on_lens(0), "on the lens");
        w.actors[0].battle_monster_id = Some(1);
        w.party.party_count = 0;
        assert!(!w.battle_body_on_lens(0), "a monster stays");
        w.party.party_count = 1;
        w.toggles.smooth_camera = false;
        w.observe_battle_present();
        assert!(!w.battle_body_on_lens(0), "retail draws the body");
    }

    /// Size does not tell a cut from a glide; what the tween has left does.
    /// The poses are retail's: the return from the wide summon shot of spell
    /// `0x82`, Lightning Storm's turn, a glide's last step and a hard store
    /// with a new tween behind it.
    #[test]
    fn a_shot_change_is_a_tween_that_lands_at_once() {
        let pose = |pitch: i32, yaw: i32, tr: [i32; 3]| BattleCamPose {
            pitch: pitch as f32,
            yaw: yaw as f32,
            tr: tr.map(|v| v as f32),
            focus: [0.0; 3],
            roll: 0.0,
        };
        let far = pose(128, 2099, [0, 0, 18022]);
        let on = pose(95, 2468, [0, 321, 14128]);
        let end = pose(0, 1271, [0, 1280, 2457]);
        let back = pose(95, 1730, [0, 321, 14128]);
        assert!(is_camera_cut(&far, &back));
        assert!(!is_shot_change(&far, &back, Some(&end), None), "a glide");
        assert!(is_shot_change(&far, &back, None, None), "a store");
        assert!(
            is_shot_change(&far, &on, Some(&pose(95, 2470, [0, 321, 14130])), None),
            "a store with a short tween behind it"
        );
        let held = pose(200, 3883, [0, 1536, 1638]);
        let turned = pose(3968, 247, [-1024, 768, 1228]);
        assert!(!is_camera_cut(&held, &turned));
        assert!(is_shot_change(&held, &turned, None, Some(&held)), "a cut");
        let (a, b, c) = (
            pose(0, 0, [0; 3]),
            pose(0, 300, [0; 3]),
            pose(0, 600, [0; 3]),
        );
        assert!(!is_shot_change(&b, &c, None, Some(&a)), "a glide's landing");
    }

    /// A yaw across the 12-bit wrap moves the short way round.
    #[test]
    fn the_yaw_wraps_the_short_way() {
        let mut w = battle_world();
        set_yaw(&mut w, 4090);
        w.observe_battle_present();
        while w.battle_present.phase > 0.0 {
            vsync(&mut w);
        }
        for _ in 0..3 {
            vsync(&mut w);
        }
        set_yaw(&mut w, 4096 + 30);
        w.observe_battle_present();
        vsync(&mut w);
        let y = w.battle_draw_pose().yaw;
        assert!((y - (4126.0 - 24.0)).abs() < 1e-3, "{y}");
    }

    /// A cut draws its landing at once, every body with it: the new shot
    /// opens on the bodies where they stand.
    #[test]
    fn a_cut_lands_the_camera_and_every_body() {
        let mut w = battle_world();
        w.actors[0].active = true;
        w.observe_battle_present();
        while w.battle_present.phase > 0.0 {
            vsync(&mut w);
        }
        for _ in 0..3 {
            vsync(&mut w);
        }
        set_yaw(&mut w, 100 + 1024);
        w.actors[0].move_state.world_x = 90;
        w.observe_battle_present();
        vsync(&mut w);
        assert_eq!(w.battle_draw_pose().yaw, 1124.0);
        assert_eq!(w.battle_draw_root(0).unwrap().0[0], 90.0);
    }

    /// A cut lands every effect node with the shot, and a ghost of a body
    /// that landed draws its own slot; without a cut both are carried.
    #[test]
    fn a_cut_lands_effects_and_ghosts() {
        let ghost = |x: i32| crate::world::BattleGhostFrame {
            last_key: None,
            ring_cursor: None,
            pose: legaia_anm::PoseFrame {
                bone_outputs: vec![([0, 0, 0], [0, 0, 0])],
                factor: 0,
                finished: false,
            },
            pos: [x, 0, 0],
            ghost_eligible: true,
            clip_key: 0,
            variant_track: Default::default(),
            frame: 0,
            morphs: Vec::new(),
        };
        let child = |w: &mut World, x: i32, cursor: u8| {
            let c = &mut w.effect_pool.children[0];
            c.frame_count = 8;
            c.anim_id = 3;
            c.frame_cursor = cursor;
            c.pos = [x << 8, 0, 0];
        };
        for cut in [false, true] {
            let mut w = battle_world();
            w.actors[0].active = true;
            child(&mut w, 100, 2);
            open_frame(&mut w);
            child(&mut w, 130, 3);
            if cut {
                set_yaw(&mut w, 100 + 1024);
            }
            w.observe_battle_present();
            vsync(&mut w);
            let carried_fx = w.battle_sprite_shift(0) != [0.0; 3];
            let carried_ghost = w
                .battle_ghost_carry(0, &ghost(30), Some(&ghost(0)))
                .is_some();
            assert_eq!(carried_fx, !cut, "effect node, cut {cut}");
            assert_eq!(carried_ghost, !cut, "ghost, cut {cut}");
        }
    }

    /// Without a cut, a body placed across the stage lands while one that
    /// walks is carried with the camera.
    #[test]
    fn placements_snap_and_walks_step() {
        let mut w = battle_world();
        w.actors[0].active = true;
        w.actors[1].active = true;
        w.observe_battle_present();
        while w.battle_present.phase > 0.0 {
            vsync(&mut w);
        }
        for _ in 0..3 {
            vsync(&mut w);
        }
        w.actors[0].move_state.world_x = 90;
        w.actors[1].move_state.world_x = 3000;
        w.observe_battle_present();
        vsync(&mut w);
        assert!((w.battle_draw_root(0).unwrap().0[0] - 30.0).abs() < 1e-3);
        assert_eq!(w.battle_draw_root(1).unwrap().0[0], 3000.0);
    }

    /// The formation recentre moves every combatant by one vector in one
    /// pass, and the camera's focus with them: the camera and every body
    /// land, as on a cut.
    #[test]
    fn the_formation_recentre_lands() {
        let mut w = battle_world();
        for a in &mut w.actors[..3] {
            a.active = true;
        }
        w.actors[1].move_state.world_x = 600;
        w.actors[2].move_state.world_z = 800;
        w.observe_battle_present();
        while w.battle_present.phase > 0.0 {
            vsync(&mut w);
        }
        for _ in 0..3 {
            vsync(&mut w);
        }
        for a in &mut w.actors[..2] {
            a.move_state.world_x += 300;
            a.move_state.world_z -= 813;
        }
        w.actors[2].move_state.world_z += 90;
        w.observe_battle_present();
        vsync(&mut w);
        assert_eq!(w.battle_draw_root(0).unwrap().0, [300.0, 0.0, -813.0]);
        assert_eq!(w.battle_draw_root(1).unwrap().0, [900.0, 0.0, -813.0]);
        assert_eq!(w.battle_draw_root(2).unwrap().0[2], 890.0);
        assert_eq!(
            formation_shift(
                &[Some([0.0; 4]), Some([5.0, 0.0, 0.0, 0.0])],
                &[Some([40.0, 0.0, 0.0, 0.0]), Some([45.0, 0.0, 0.0, 0.0])]
            ),
            [false, false],
            "a shared step under the floor is a walk"
        );
    }

    /// A body's parts step with its root: a part between two frames draws
    /// part way along and the vsync a frame opens draws the old frame's pose.
    #[test]
    fn the_pose_steps_with_the_camera() {
        let pose = |t: i16, r: i16| legaia_anm::PoseFrame {
            bone_outputs: vec![([t, 0, 0], [0, r, 0]), ([0, 0, 0], [0, 0, 0])],
            factor: 0,
            finished: false,
        };
        let mut w = battle_world();
        w.actors[0].active = true;
        w.actors[0].pose_frame = Some(pose(0, 4090));
        open_frame(&mut w);
        w.actors[0].pose_frame = Some(pose(30, 4096 + 26));
        w.observe_battle_present();
        let drawn = w.battle_draw_pose_frame(0).unwrap();
        assert_eq!(drawn.bone_outputs[0], ([0, 0, 0], [0, 4090, 0]));
        vsync(&mut w);
        let drawn = w.battle_draw_pose_frame(0).unwrap();
        assert_eq!(drawn.bone_outputs[0], ([10, 0, 0], [0, 5, 0]));
        vsync(&mut w);
        vsync(&mut w);
        assert!(
            w.battle_draw_pose_frame(0).is_none(),
            "the next frame opens on it"
        );
    }

    /// Run out the opening frame and open a fresh one on the current pose.
    fn open_frame(w: &mut World) {
        w.observe_battle_present();
        while w.battle_present.phase > 0.0 {
            vsync(w);
        }
        for _ in 0..3 {
            vsync(w);
        }
    }

    /// A limb thrown to a new spot (a part moved [`SNAP_PART_MOVE`]) lands
    /// the whole body, root with it: the drawn body is never the new pose
    /// at the old spot.
    #[test]
    fn a_thrown_limb_lands_the_body_and_its_root() {
        let pose = |t: i16| legaia_anm::PoseFrame {
            bone_outputs: vec![([0, 0, 0], [0, 0, 0]), ([t, 0, 0], [0, 0, 0])],
            factor: 0,
            finished: false,
        };
        let mut w = battle_world();
        w.actors[0].active = true;
        w.actors[0].pose_frame = Some(pose(0));
        open_frame(&mut w);
        w.actors[0].pose_frame = Some(pose(600));
        w.actors[0].move_state.world_x = 120;
        w.observe_battle_present();
        vsync(&mut w);
        assert!(
            w.battle_draw_pose_frame(0).is_none(),
            "the body draws its live pose whole"
        );
        assert_eq!(w.battle_draw_root(0).unwrap().0[0], 120.0, "and its root");
    }

    /// A part that turned near a half turn draws its landed orientation;
    /// its translation and every other part still step with the body.
    #[test]
    fn a_near_half_turn_lands_that_part_alone() {
        let pose = |a: i16, t: i16| legaia_anm::PoseFrame {
            bone_outputs: vec![([t, 0, 0], [0, a, 0]), ([t, 0, 0], [0, t, 0])],
            factor: 0,
            finished: false,
        };
        let mut w = battle_world();
        w.actors[0].active = true;
        w.actors[0].pose_frame = Some(pose(0, 0));
        open_frame(&mut w);
        w.actors[0].pose_frame = Some(pose(1900, 30));
        w.observe_battle_present();
        vsync(&mut w);
        let drawn = w.battle_draw_pose_frame(0).unwrap();
        assert_eq!(drawn.bone_outputs[0], ([10, 0, 0], [0, 1900, 0]));
        assert_eq!(drawn.bone_outputs[1], ([10, 0, 0], [0, 10, 0]));
    }

    /// The angle between two parts' orientations, 12-bit units.
    fn turn_between(a: [i16; 3], b: [i16; 3]) -> f32 {
        part_quat(a).angle_between(part_quat(b)) * 4096.0 / std::f32::consts::TAU
    }

    /// A body thrown through a quarter turn between two frames (an art
    /// chain's clip change: Vahn's root part turns about `1100` units from
    /// one clip's last frame to the next clip's first) sweeps through it
    /// along one arc rather than landing.
    #[test]
    fn a_quarter_turn_sweeps_on_the_arc() {
        let (from, to) = ([1496, 135, 2905], [387, 90, 3034]);
        let pose = |r: [i16; 3]| legaia_anm::PoseFrame {
            bone_outputs: vec![([0, 0, 0], r)],
            factor: 0,
            finished: false,
        };
        let mut w = battle_world();
        w.actors[0].active = true;
        w.actors[0].pose_frame = Some(pose(from));
        open_frame(&mut w);
        w.actors[0].pose_frame = Some(pose(to));
        w.observe_battle_present();
        let whole = turn_between(from, to);
        assert!(whole > 1024.0 && whole < SNAP_PART_ANGLE as f32, "{whole}");
        vsync(&mut w);
        let r = w.battle_draw_pose_frame(0).unwrap().bone_outputs[0].1;
        // A third of the way there, on the arc.
        assert!((turn_between(from, r) - whole / 3.0).abs() < 4.0);
        assert!((turn_between(r, to) - 2.0 * whole / 3.0).abs() < 4.0);
    }

    /// A part whose keyframes cross from one Euler form to the other
    /// (`(x, y, z)` and `(x + 0x800, 0x800 - y, z + 0x800)` are one turn)
    /// steps from the nearer form: Vahn's flinch writes one part
    /// `(3189, 2707, 927)` then `(1016, 3945, 3073)`, a few tens of degrees
    /// apart, which read per axis as a half turn and landed the part alone
    /// a frame ahead of the body.
    #[test]
    fn an_euler_form_change_steps_the_short_way() {
        let pose = |r: [i16; 3], s: i16| legaia_anm::PoseFrame {
            bone_outputs: vec![([0, 0, 0], r), ([0, 0, 0], [0, s, 0])],
            factor: 0,
            finished: false,
        };
        let mut w = battle_world();
        w.actors[0].active = true;
        w.actors[0].pose_frame = Some(pose([3189, 2707, 927], 0));
        open_frame(&mut w);
        w.actors[0].pose_frame = Some(pose([1016, 3945, 3073], 30));
        w.observe_battle_present();
        vsync(&mut w);
        let drawn = w.battle_draw_pose_frame(0).unwrap();
        // A third of the short arc from the old orientation to the new one,
        // whichever Euler form either keyframe holds.
        let (from, to) = ([3189, 2707, 927], [1016, 3945, 3073]);
        let whole = turn_between(from, to);
        assert!(whole < 600.0, "a few tens of degrees: {whole}");
        let r = drawn.bone_outputs[0].1;
        assert!((turn_between(from, r) - whole / 3.0).abs() < 4.0);
        assert!((turn_between(r, to) - 2.0 * whole / 3.0).abs() < 4.0);
        assert_eq!(
            drawn.bone_outputs[1].1,
            [0, 10, 0],
            "the body steps with it"
        );
    }

    /// An effect-pool child rides the drawn phase: one that moved steps
    /// with the bodies, one born this frame draws where it spawned, and a
    /// new child in a reused slot does not inherit the old one's path.
    #[test]
    fn effect_children_step_with_the_camera() {
        let mut w = battle_world();
        let child = |w: &mut World, x: i32, cursor: u8| {
            let c = &mut w.effect_pool.children[0];
            c.frame_count = 8;
            c.anim_id = 3;
            c.frame_cursor = cursor;
            c.pos = [x << 8, 0, 0];
        };
        child(&mut w, 100, 2);
        w.observe_battle_present();
        while w.battle_present.phase > 0.0 {
            vsync(&mut w);
        }
        for _ in 0..3 {
            vsync(&mut w);
        }
        child(&mut w, 130, 3);
        w.observe_battle_present();
        vsync(&mut w);
        let d = w.battle_sprite_shift(0);
        assert!((d[0] + 20.0).abs() < 1e-3, "{d:?}");
        assert_eq!(w.battle_sprite_shift(1), [0.0; 3], "no child there");
        // A new child in the same slot (its cursor back at the start).
        child(&mut w, 400, 0);
        w.observe_battle_present();
        assert_eq!(w.battle_sprite_shift(0), [0.0; 3]);
    }

    /// Run the current frame out and open the next, observing each vsync.
    fn next_frame(w: &mut World) {
        for _ in 0..8 {
            vsync(w);
            if w.battle_present.phase == 0.0 {
                return;
            }
        }
        panic!("no frame opened");
    }

    /// A looping child that steps steadily up and then drops back to its
    /// start draws where it landed on the frame it wraps, not on the line
    /// back across its path; a steady step and a bounce still step.
    #[test]
    fn a_looping_node_snaps_when_it_wraps() {
        assert!(
            !is_wrap([0.0; 3], [0.0, 40.0, 0.0], [0.0, -10.0, 0.0]),
            "a bounce"
        );
        assert!(!is_wrap([0.0; 3], [0.0, 40.0, 0.0], [0.0, 0.0, 0.0]));
        assert!(is_wrap(
            [0.0, 80.0, 0.0],
            [0.0, 120.0, 0.0],
            [0.0, 0.0, 0.0]
        ));
        assert!(
            !is_wrap([0.0; 3], [0.0, 0.0, 0.0], [0.0, 300.0, 0.0]),
            "from rest"
        );
        let mut w = battle_world();
        let child = |w: &mut World, y: i32, cursor: u8| {
            let c = &mut w.effect_pool.children[0];
            c.frame_count = 200;
            c.anim_id = 3;
            c.frame_cursor = cursor;
            c.pos = [0, y << 8, 0];
        };
        child(&mut w, 0, 1);
        w.observe_battle_present();
        for (k, y) in [40, 80, 120].into_iter().enumerate() {
            next_frame(&mut w);
            child(&mut w, y, 2 + k as u8);
            w.observe_battle_present();
            vsync(&mut w);
            let d = w.battle_sprite_shift(0);
            assert!(d[1] < 0.0, "a steady rise steps: {d:?}");
        }
        // Back to its start: the wrap.
        next_frame(&mut w);
        child(&mut w, 0, 5);
        w.observe_battle_present();
        vsync(&mut w);
        assert_eq!(w.battle_sprite_shift(0), [0.0; 3], "it lands at once");
    }

    /// A cast arm's ribbon ring point steps with the bodies; a ring whose
    /// point count changed draws live.
    #[test]
    fn ribbon_points_step_with_the_camera() {
        let ring = |x: i16, count: u8| legaia_engine_cast::cast_module_camera::CastRibbonRing {
            points: [[x, -192, 0]; legaia_engine_cast::cast_module_camera::RIBBON_CALLS],
            trail_id: 5,
            count,
        };
        let mut w = battle_world();
        w.battle.cast_ribbons = Some(ring(100, 4));
        w.observe_battle_present();
        next_frame(&mut w);
        w.battle.cast_ribbons = Some(ring(160, 4));
        w.observe_battle_present();
        vsync(&mut w);
        let d = w.battle_ribbon_point_shift(false, 2).unwrap();
        assert!((d[0] + 40.0).abs() < 1e-3, "{d:?}");
        assert!(
            w.battle_ribbon_point_shift(true, 2).is_none(),
            "no flight ring"
        );
        next_frame(&mut w);
        w.battle.cast_ribbons = Some(ring(200, 5));
        w.observe_battle_present();
        vsync(&mut w);
        assert!(
            w.battle_ribbon_point_shift(false, 2).is_none(),
            "a new ring"
        );
    }

    /// Retail mode, the per-vsync cadence and the field draw the live state.
    #[test]
    fn off_draws_the_live_state() {
        for flip in 0..3 {
            let mut w = battle_world();
            match flip {
                0 => w.toggles.pin_retail(),
                1 => w.toggles.battle_sm_frame_cadence = false,
                _ => w.mode = SceneMode::Field,
            }
            w.observe_battle_present();
            for _ in 0..3 {
                vsync(&mut w);
            }
            set_yaw(&mut w, 300);
            w.observe_battle_present();
            vsync(&mut w);
            assert_eq!(w.battle_draw_pose(), w.battle_cam_pose());
        }
    }

    /// The value readout's anchor walks the frame on the bodies' phase, and
    /// one that jumped lands at once.
    #[test]
    fn the_readout_anchor_steps_with_the_camera() {
        let near = |a: Option<[f32; 3]>, b: [f32; 3]| {
            a.is_some_and(|a| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3))
        };
        let mut w = battle_world();
        w.actors[0].active = true;
        w.battle.readout_trios = vec![Some([0.0, -300.0, 0.0])];
        open_frame(&mut w);
        w.battle.readout_trios = vec![Some([30.0, -390.0, 0.0])];
        w.observe_battle_present();
        assert!(near(w.battle_draw_readout_trio(0), [0.0, -300.0, 0.0]));
        assert_eq!(w.battle_draw_lag(), 1.0);
        vsync(&mut w);
        assert!(near(w.battle_draw_readout_trio(0), [10.0, -330.0, 0.0]));
        next_frame(&mut w);
        w.battle.readout_trios = vec![Some([30.0 + SNAP_ROOT, -390.0, 0.0])];
        w.observe_battle_present();
        assert!(
            near(
                w.battle_draw_readout_trio(0),
                [30.0 + SNAP_ROOT, -390.0, 0.0]
            ),
            "a jump lands"
        );
    }

    /// Off, the readout anchor and the shadow offset are the live ones.
    #[test]
    fn the_readout_anchor_is_live_off() {
        let mut w = battle_world();
        w.toggles.smooth_camera = false;
        w.actors[0].active = true;
        w.battle.readout_trios = vec![Some([0.0, -300.0, 0.0])];
        open_frame(&mut w);
        w.battle.readout_trios = vec![Some([30.0, -390.0, 0.0])];
        w.observe_battle_present();
        assert_eq!(w.battle_draw_readout_trio(0), Some([30.0, -390.0, 0.0]));
        assert_eq!(w.battle_draw_lag(), 0.0);
        assert_eq!(
            w.battle_draw_shadow_offset(0),
            Some(battle_shadow_offset(&w.actors[0]))
        );
    }

    /// A seat a later seat's hit walk turned draws under the heading its
    /// node copied in its own slice, until its next slice copies the new one
    /// (`FUN_80047430`'s tail, `0x80048084..0x800480A0`).
    #[test]
    fn a_seat_turned_behind_its_slice_draws_the_turn_a_pass_late() {
        let mut w = battle_world();
        w.actors[0].active = true;
        w.actors[1].active = true;
        w.actors[0].battle.facing_angle = 2048;
        w.actors[1].battle.facing_angle = 100;
        // Seat 1's hit walk: seat 0, ahead of it, has made its copy.
        let before = [w.actors[0].battle.facing_angle];
        w.actors[0].battle.facing_angle = 3847;
        w.hold_turned_node_yaws(&before);
        assert_eq!(w.battle_node_yaw(0), Some(2048));
        assert_eq!(w.battle_draw_root(0).unwrap().1, 2048.0);
        assert_eq!(w.battle_node_yaw(1), Some(100), "the walker's own is live");
        // A second turn in the pass leaves the node on the first copy.
        let before = [w.actors[0].battle.facing_angle];
        w.actors[0].battle.facing_angle = 3900;
        w.hold_turned_node_yaws(&before);
        assert_eq!(w.battle_node_yaw(0), Some(2048));
        // The seat's next slice copies the heading.
        w.tick_battle_animations_walk(false);
        assert_eq!(w.battle_node_yaw(0), Some(3900));
        assert_eq!(w.battle_draw_root(0).unwrap().1, 3900.0);
    }

    /// The homing flight's hit arm turns its victim from the draw tick,
    /// behind every node tick (`jal 0x801E09F8` at `0x80048130`): the
    /// landing pass draws the old heading. The same turn made by a module's
    /// own pass, ahead of the node ticks, shows at once.
    #[test]
    fn a_flights_hit_turns_its_victim_from_the_next_pass() {
        let mut w = battle_world();
        w.actors[0].active = true;
        w.actors[1].active = true;
        w.actors[0].battle.facing_angle = 0;
        w.actors[1].move_state.world_x = 1000;
        w.battle.in_draw_cast_tick = true;
        w.turn_victim_to_caster(0, 1);
        w.battle.in_draw_cast_tick = false;
        let turned = w.actors[0].battle.facing_angle;
        assert_ne!(turned, 0);
        assert_eq!(w.battle_node_yaw(0), Some(0));
        w.tick_battle_animations_walk(false);
        assert_eq!(w.battle_node_yaw(0), Some(turned));
        // Outside the draw tick nothing is held.
        w.actors[0].battle.facing_angle = 0;
        w.turn_victim_to_caster(0, 1);
        assert_eq!(w.battle_node_yaw(0), Some(turned));
    }

    /// Off retail's cadence the walk runs every vsync and nothing is held.
    #[test]
    fn the_per_vsync_cadence_holds_no_node_heading() {
        let mut w = battle_world();
        w.toggles.battle_sm_frame_cadence = false;
        w.actors[0].active = true;
        w.actors[0].battle.facing_angle = 3847;
        w.hold_turned_node_yaws(&[2048]);
        assert_eq!(w.battle_node_yaw(0), Some(3847));
    }
}

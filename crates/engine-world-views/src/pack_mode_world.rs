//! The in-world stage of a golf round or a race
//! ([`legaia_engine_expansion::mode_stage`]) as the hosts draw it: the
//! camera shot it frames through, and its world pieces - the hole's tinted
//! tiles or the track's kerbs and start line, balls, the cup and flag, the
//! aim arrow, the other seats' bodies, the boost trails - as screen
//! primitives projected through that frame.
//!
//! None of these are retail objects, and none carry disc bytes: each is a
//! small shape built here (a shaded disc for a ball, a ground strip for the
//! arrow, a flat stand-in figure for a body). Every corner carries its scene
//! depth ([`legaia_render_kernels::screen_prim::CornerDepth`]), so a host
//! depth-tests them against the field it already drew - a ball rolling
//! behind a wall is hidden by it - the same way both hosts draw the
//! overworld markers. The party leader is not here: it is the real player
//! actor, moved by `World::stage_pack_mode` and drawn with the field's
//! actors.

use legaia_engine_camera::psx_camera::FieldCameraView;
use legaia_engine_core::world::World;
use legaia_engine_expansion::mode_stage::{StageBody, StageFrame, StageShot};
use legaia_engine_field::camera::Camera;
use legaia_engine_field::camera_frame::{self, FIELD_CAM_DEPTH, FIELD_H, FieldCameraFrame, to_rad};
use legaia_engine_field::world_map_markers::{DISPLAY_H, DISPLAY_W, depth_toward};
use legaia_render_kernels::screen_prim::{CornerDepth, FlatQuad, ScreenPrim};

mod course;
mod duel;
mod podium;
mod poker;
mod track;

/// The ball's radius, world units.
pub const BALL_RADIUS: f32 = 11.0;
/// The cup's radius on the ground, world units.
pub const CUP_RADIUS: f32 = 22.0;
/// The flagpole's height, world units.
pub const FLAG_HEIGHT: f32 = 110.0;
/// An AI body's height and half-width, world units.
pub const BODY_HEIGHT: f32 = 128.0;
pub const BODY_HALF_WIDTH: f32 = 19.0;
/// The aim arrow's half-width, world units.
pub const ARROW_HALF_WIDTH: f32 = 6.0;
/// Segments of a disc.
const DISC_SEGMENTS: usize = 10;
/// The ordering-table bucket the nearest stage piece links at; a piece
/// links `depth`-many buckets past it, so farther pieces draw first.
const STAGE_OT_BASE: u32 = 16;
/// The band the marks laid on the ground (a hole's tints, a track's kerbs)
/// link in, past every standing piece, so they draw first, in their own
/// layer order, whatever their distance.
const GROUND_BAND: u32 = 0x8_0000;

/// The colour each seat's ball and body take (the top-down screen's).
pub fn seat_color(seat: usize) -> [u8; 4] {
    const C: [[u8; 4]; 8] = [
        [240, 220, 80, 255],
        [90, 170, 250, 255],
        [240, 110, 100, 255],
        [140, 230, 130, 255],
        [210, 130, 240, 255],
        [250, 170, 70, 255],
        [120, 230, 230, 255],
        [230, 230, 230, 255],
    ];
    C[seat % C.len()]
}

/// A stage shot's yaw (the mode angle the camera looks along) as the PSX
/// camera's render yaw: the field camera's eye sits at
/// `focus + (sin yaw, -cos yaw) * depth` on the ground plane and looks back
/// at the focus, so it looks along mode angle `yaw + 1024`.
pub fn shot_yaw_rad(shot_yaw: f32) -> f32 {
    to_rad(shot_yaw - 1024.0)
}

/// The frame a stage shot resolves to: the field camera's `H` and eye
/// depth (scaled by the camera's distance preset and the shot's own pull),
/// looking down at the shot's pitch on the shot's focus on the floor, along
/// the shot's yaw. A pack map's outer wall and ceiling limit the distance
/// ([`RoomShell`]).
pub fn stage_view(world: &World, cam: &Camera, shot: &StageShot) -> FieldCameraView {
    let [fx, fz] = shot.focus;
    let floor = world.sample_field_floor_height(fx as i32, fz as i32) as f32;
    let focus = [fx, floor - shot.lift, fz];
    let room = room_reach(world, focus, shot_yaw_rad(shot.yaw), to_rad(shot.pitch));
    FieldCameraView {
        focus,
        pitch: to_rad(shot.pitch),
        yaw: shot_yaw_rad(shot.yaw),
        roll: 0.0,
        h: FIELD_H,
        // A table shot (lifted off the floor) frames the table itself, so
        // the follow camera's distance preset does not scale it.
        tr_eye: [
            0.0,
            0.0,
            (FIELD_CAM_DEPTH
                * if shot.lift > 0.0 {
                    1.0
                } else {
                    cam.distance.scale()
                }
                * shot.distance)
                .min(room),
        ],
    }
}

/// How far from `focus` a camera at render yaw `yaw` and `pitch` (radians) may
/// stand inside the pack map's walls and ceiling; without limit off a pack
/// map.
pub fn room_reach(world: &World, focus: [f32; 3], yaw: f32, pitch: f32) -> f32 {
    (world.expansion.map.as_ref()).map_or(f32::INFINITY, |m| {
        RoomShell::of(&m.def, &m.grid).reach(focus, yaw, pitch)
    })
}

/// How far a stage shot's eye stays from the outer wall and the ceiling,
/// world units.
const ROOM_MARGIN: f32 = 64.0;
/// The nearest the room may push a shot's eye to its focus, world units.
const ROOM_NEAREST: f32 = 420.0;

/// What closes a pack map in: the backdrop round its rectangle and the
/// ceiling over it. The follow camera stays inside both by its fixed yaw and
/// pitch; a stage shot turns and climbs, and from behind either one the
/// whole room is hidden.
#[derive(Debug, Clone, Copy)]
struct RoomShell {
    /// The backdrop's planes, `-X`, `-Z`, `+X`, `+Z`; infinite on an open
    /// side.
    sides: [f32; 4],
    /// The heights of the backdrop's top and the ceiling, up positive.
    wall_top: f32,
    ceiling: f32,
}

impl RoomShell {
    fn of(
        def: &legaia_expansion_format::map::MapDef,
        grid: &legaia_expansion_format::map::TileGrid,
    ) -> Self {
        let mut shell = Self {
            sides: [
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
                f32::INFINITY,
                f32::INFINITY,
            ],
            wall_top: 0.0,
            ceiling: f32::INFINITY,
        };
        if let Some(b) = def.surround.as_ref().and_then(|s| s.backdrop.as_ref()) {
            let d = f32::from(b.distance) - 1.0;
            let [ox, oz] = def.tiles.origin.map(f32::from);
            let (w, h) = (grid.width as f32, grid.height as f32);
            // The sides in the backdrop's own order: n, e, s, w.
            for (side, at, tile) in [
                (3, 0, ox - d),
                (0, 1, oz - d),
                (1, 2, ox + w + d),
                (2, 3, oz + h + d),
            ] {
                if b.has_side(side) {
                    shell.sides[at] = tile * 128.0;
                }
            }
            shell.wall_top = f32::from(b.height);
        }
        if let Some(c) = def.ceiling.as_ref().filter(|c| c.cell.is_some()) {
            shell.ceiling = f32::from(c.height);
        }
        shell
    }

    /// How far from `focus` (Y down) an eye at render yaw `yaw`, looking down
    /// at `pitch` (radians), may stand and still be in the room.
    fn reach(&self, focus: [f32; 3], yaw: f32, pitch: f32) -> f32 {
        let up = pitch.sin();
        let back = [yaw.sin() * pitch.cos(), -yaw.cos() * pitch.cos()];
        let height = -focus[1];
        let mut reach = f32::INFINITY;
        if up > 1e-3 {
            reach = (self.ceiling - ROOM_MARGIN - height) / up;
        }
        for (axis, step) in back.into_iter().enumerate() {
            let from = focus[axis * 2];
            let to = if step < -1e-3 {
                (self.sides[axis] + ROOM_MARGIN - from) / step
            } else if step > 1e-3 {
                (self.sides[axis + 2] - ROOM_MARGIN - from) / step
            } else {
                continue;
            };
            // Over the top of the wall the room is in view again.
            if to.is_finite() && height + to * up < self.wall_top {
                reach = reach.min(to);
            }
        }
        reach.max(ROOM_NEAREST)
    }
}

/// The stage's camera frame, while the in-world stage owns the frame.
pub fn stage_frame(world: &World, cam: &Camera) -> Option<FieldCameraFrame> {
    let stage = world.pack_mode_stage()?;
    Some(FieldCameraFrame::Venue(stage_view(world, cam, &stage.shot)))
}

/// A projected point: display pixels and scene depth.
#[derive(Clone, Copy)]
struct Pt {
    x: f32,
    y: f32,
    depth: f32,
}

/// The frame's projection, and the world whose floor the pieces stand on.
struct Projector<'a> {
    vp: [f32; 16],
    eye: [f32; 3],
    world: &'a World,
}

impl<'a> Projector<'a> {
    fn new(world: &'a World, frame: &FieldCameraFrame, aabb: ([f32; 3], [f32; 3])) -> Option<Self> {
        Some(Self {
            vp: camera_frame::frame_vp(frame, aabb, DISPLAY_W / DISPLAY_H)?,
            eye: camera_frame::frame_eye(frame)?,
            world,
        })
    }

    /// A world point at height `lift` above the floor under `(x, z)`.
    fn on_floor(&self, x: f32, z: f32, lift: f32) -> [f32; 3] {
        [
            x,
            self.world.sample_field_floor_height(x as i32, z as i32) as f32 - lift,
            z,
        ]
    }

    /// A raw Y-down world point on the display, `None` behind the lens.
    fn at(&self, p: [f32; 3]) -> Option<Pt> {
        let v = [p[0], -p[1], p[2], 1.0];
        let row = |r: usize| (0..4).map(|c| self.vp[c * 4 + r] * v[c]).sum::<f32>();
        let w = row(3);
        if w < 1.0 {
            return None;
        }
        let x = (row(0) / w + 1.0) * 0.5 * DISPLAY_W;
        let y = (1.0 - row(1) / w) * 0.5 * DISPLAY_H;
        if x.abs() > 4096.0 || y.abs() > 4096.0 {
            return None;
        }
        Some(Pt {
            x,
            y,
            depth: depth_toward(&self.vp, p, self.eye)?,
        })
    }

    /// The bucket a piece at `p` links at: one per eight world units of
    /// distance, plus `layer` so a ground piece draws before what stands on
    /// it.
    fn ot(&self, p: [f32; 3], layer: u32) -> u32 {
        let d = [p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2]];
        let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        STAGE_OT_BASE + (dist / 8.0) as u32 * 4 + layer
    }

    /// The direction on screen that is "up" in the world at `p`, unit.
    fn screen_up(&self, p: [f32; 3]) -> Option<(f32, f32)> {
        let a = self.at(p)?;
        let b = self.at([p[0], p[1] - 16.0, p[2]])?;
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = (dx * dx + dy * dy).sqrt();
        (len > 1e-3).then(|| (dx / len, dy / len))
    }
}

fn quad(c: [Pt; 4], colors: [[u8; 4]; 4], blend: bool, ot: u32) -> ScreenPrim {
    let p = |q: Pt| (q.x.round() as i16, q.y.round() as i16);
    ScreenPrim::Flat(FlatQuad {
        xy: c.map(p),
        color: colors[0],
        gouraud: (colors.iter().any(|&k| k != colors[0])).then_some(colors),
        semi_transparent: blend,
        abr_mode: 0,
        ot_index: ot,
        depth: Some(CornerDepth::new(c.map(|q| q.depth))),
    })
}

fn tri(a: Pt, b: Pt, c: Pt, colors: [[u8; 4]; 3], blend: bool, ot: u32) -> ScreenPrim {
    quad(
        [a, b, c, c],
        [colors[0], colors[1], colors[2], colors[2]],
        blend,
        ot,
    )
}

/// A flat disc on the ground, as a fan of triangles.
fn ground_disc(
    out: &mut Vec<ScreenPrim>,
    pr: &Projector<'_>,
    centre: [f32; 2],
    r: f32,
    color: [u8; 4],
    blend: bool,
    layer: u32,
) {
    let c = pr.on_floor(centre[0], centre[1], 0.5);
    ground_disc_ot(out, pr, centre, r, color, blend, pr.ot(c, layer));
}

/// [`ground_disc`] at an explicit ordering-table bucket.
fn ground_disc_ot(
    out: &mut Vec<ScreenPrim>,
    pr: &Projector<'_>,
    centre: [f32; 2],
    r: f32,
    color: [u8; 4],
    blend: bool,
    ot: u32,
) {
    let c = pr.on_floor(centre[0], centre[1], 0.5);
    let Some(cp) = pr.at(c) else {
        return;
    };
    let rim: Vec<Option<Pt>> = (0..DISC_SEGMENTS)
        .map(|i| {
            let a = i as f32 / DISC_SEGMENTS as f32 * std::f32::consts::TAU;
            pr.at([centre[0] + a.cos() * r, c[1], centre[1] + a.sin() * r])
        })
        .collect();
    for i in 0..DISC_SEGMENTS {
        if let (Some(a), Some(b)) = (rim[i], rim[(i + 1) % DISC_SEGMENTS]) {
            out.push(tri(cp, a, b, [color; 3], blend, ot));
        }
    }
}

/// A ball: a disc facing the camera, bright at the top and shaded at the
/// rim, over its own blob shadow.
fn ball(out: &mut Vec<ScreenPrim>, pr: &Projector<'_>, pos: [f32; 2], tint: [u8; 4]) {
    ground_disc(out, pr, pos, BALL_RADIUS * 1.2, [0, 0, 0, 160], true, 3);
    let c = pr.on_floor(pos[0], pos[1], BALL_RADIUS);
    let (Some(cp), Some(top)) = (pr.at(c), pr.at([c[0], c[1] - BALL_RADIUS, c[2]])) else {
        return;
    };
    let r = ((top.x - cp.x).powi(2) + (top.y - cp.y).powi(2))
        .sqrt()
        .max(2.5);
    let ot = pr.ot(c, 0);
    let rim = [tint[0] / 2 + 60, tint[1] / 2 + 60, tint[2] / 2 + 60, 255];
    let hi = [255, 255, 255, 255];
    let centre = Pt {
        x: cp.x - r * 0.25,
        y: cp.y - r * 0.3,
        depth: cp.depth,
    };
    for i in 0..DISC_SEGMENTS {
        let a0 = i as f32 / DISC_SEGMENTS as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / DISC_SEGMENTS as f32 * std::f32::consts::TAU;
        let p = |a: f32| Pt {
            x: cp.x + a.cos() * r,
            y: cp.y + a.sin() * r,
            depth: cp.depth,
        };
        out.push(tri(centre, p(a0), p(a1), [hi, rim, rim], false, ot));
    }
    // The seat's colour as a band, so balls tell apart.
    out.push(quad(
        [
            Pt {
                x: cp.x - r * 0.7,
                y: cp.y + r * 0.15,
                depth: cp.depth,
            },
            Pt {
                x: cp.x + r * 0.7,
                y: cp.y + r * 0.15,
                depth: cp.depth,
            },
            Pt {
                x: cp.x - r * 0.6,
                y: cp.y + r * 0.45,
                depth: cp.depth,
            },
            Pt {
                x: cp.x + r * 0.6,
                y: cp.y + r * 0.45,
                depth: cp.depth,
            },
        ],
        [tint; 4],
        false,
        ot.saturating_sub(1).max(STAGE_OT_BASE),
    ));
}

/// The cup on the ground and its flag.
fn cup(out: &mut Vec<ScreenPrim>, pr: &Projector<'_>, pos: [f32; 2]) {
    ground_disc(out, pr, pos, CUP_RADIUS, [8, 8, 8, 255], false, 3);
    ground_disc(
        out,
        pr,
        pos,
        CUP_RADIUS + 4.0,
        [235, 235, 235, 255],
        false,
        4,
    );
    let base = pr.on_floor(pos[0], pos[1], 0.0);
    let top = [base[0], base[1] - FLAG_HEIGHT, base[2]];
    let Some(up) = pr.screen_up(base) else {
        return;
    };
    let (Some(b), Some(t)) = (pr.at(base), pr.at(top)) else {
        return;
    };
    let side = (-up.1, up.0);
    let ot = pr.ot(base, 1);
    let w = 1.0;
    let off = |p: Pt, s: f32| Pt {
        x: p.x + side.0 * s,
        y: p.y + side.1 * s,
        depth: p.depth,
    };
    out.push(quad(
        [off(t, -w), off(t, w), off(b, -w), off(b, w)],
        [[235, 235, 235, 255]; 4],
        false,
        ot,
    ));
    let flag_low = pr.at([top[0], top[1] + FLAG_HEIGHT * 0.25, top[2]]);
    let flag_tip = pr.at([top[0] + 36.0, top[1] + FLAG_HEIGHT * 0.12, top[2]]);
    if let (Some(lo), Some(tip)) = (flag_low, flag_tip) {
        out.push(tri(t, tip, lo, [[220, 40, 40, 255]; 3], false, ot));
    }
}

/// The aim arrow: a strip along the ground from the ball, and its head.
fn arrow(
    out: &mut Vec<ScreenPrim>,
    pr: &Projector<'_>,
    from: [f32; 2],
    angle: u16,
    length: f32,
    power: Option<u32>,
) {
    let a = f32::from(angle) / 4096.0 * std::f32::consts::TAU;
    let (dx, dz) = (a.cos(), a.sin());
    let (nx, nz) = (-dz, dx);
    let steps = 8;
    let head = 18.0;
    let body = (length - head).max(8.0);
    let start = BALL_RADIUS * 2.0;
    let color = |t: f32| match power {
        Some(p) => {
            let k = p.min(100) as f32 / 100.0;
            [255, (230.0 - 170.0 * k * t) as u8, 60, 220]
        }
        None => [255, 255, 255, 200],
    };
    let point = |d: f32, side: f32| {
        let x = from[0] + dx * d + nx * side;
        let z = from[1] + dz * d + nz * side;
        pr.at(pr.on_floor(x, z, 1.5))
    };
    for i in 0..steps {
        let (t0, t1) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
        let (d0, d1) = (start + body * t0, start + body * t1);
        let c = [
            point(d0, -ARROW_HALF_WIDTH),
            point(d0, ARROW_HALF_WIDTH),
            point(d1, -ARROW_HALF_WIDTH),
            point(d1, ARROW_HALF_WIDTH),
        ];
        if let [Some(a), Some(b), Some(c2), Some(d)] = c {
            let mid = pr.on_floor(from[0] + dx * d0, from[1] + dz * d0, 1.5);
            let (k0, k1) = (color(t0), color(t1));
            out.push(quad([a, b, c2, d], [k0, k0, k1, k1], true, pr.ot(mid, 2)));
        }
    }
    let base = start + body;
    if let (Some(l), Some(r), Some(tip)) = (
        point(base, -ARROW_HALF_WIDTH * 2.5),
        point(base, ARROW_HALF_WIDTH * 2.5),
        point(base + head, 0.0),
    ) {
        let mid = pr.on_floor(from[0] + dx * base, from[1] + dz * base, 1.5);
        let k = color(1.0);
        out.push(tri(l, r, tip, [k; 3], true, pr.ot(mid, 2)));
    }
}

/// Another seat's body: a stand-in figure on its shadow, facing the
/// camera - legs, a tunic in the seat's colour with a belt, arms, hands,
/// and a head with a cap of hair. A body under way swings its legs and
/// arms with the ground it covers, so a racer reads as running.
fn body(out: &mut Vec<ScreenPrim>, pr: &Projector<'_>, b: &StageBody) {
    let (pos, seat, boosting) = (b.pos, b.seat, b.boosting);
    ground_disc(out, pr, pos, BODY_HALF_WIDTH * 1.4, [0, 0, 0, 150], true, 3);
    racer_rings(out, pr, b);
    if boosting {
        ground_disc(
            out,
            pr,
            pos,
            BODY_HALF_WIDTH * 2.0,
            [80, 200, 255, 140],
            true,
            3,
        );
    }
    let feet = pr.on_floor(pos[0], pos[1], b.lift);
    let Some(up) = pr.screen_up(feet) else {
        return;
    };
    // A point `y` of the body's height up, `x` half-widths to the side.
    let at_h = |y: f32| pr.at([feet[0], feet[1] - BODY_HEIGHT * y, feet[2]]);
    let (Some(f), Some(n)) = (at_h(0.0), at_h(0.72)) else {
        return;
    };
    let scale = ((n.x - f.x).powi(2) + (n.y - f.y).powi(2)).sqrt() / (BODY_HEIGHT * 0.72);
    let half = BODY_HALF_WIDTH * scale;
    let side = (-up.1, up.0);
    let base_ot = pr.ot(feet, 1);
    // The figure's own points, all at the feet's depth so the parts never
    // fight each other.
    let fig = |x: f32, y: f32| Pt {
        x: f.x + side.0 * x * half + up.0 * y * BODY_HEIGHT * scale,
        y: f.y + side.1 * x * half + up.1 * y * BODY_HEIGHT * scale,
        depth: f.depth,
    };
    let part = |out: &mut Vec<ScreenPrim>, c: [Pt; 4], top: [u8; 4], bot: [u8; 4], z: u32| {
        out.push(quad(
            c,
            [top, top, bot, bot],
            false,
            base_ot.saturating_sub(z),
        ));
    };
    let tint = seat_color(seat);
    let sh = |c: [u8; 4], k: f32| {
        let m = |v: u8| (f32::from(v) * k).clamp(0.0, 255.0) as u8;
        [m(c[0]), m(c[1]), m(c[2]), 255]
    };
    let trousers = [58, 50, 46, 255];
    let skin = [236, 200, 160, 255];
    let hair = [70, 46, 30, 255];
    // The stride: a function of where the body stands, so it swings only
    // as the body moves and holds still at rest.
    let stride = ((pos[0] + pos[1]) * 0.06).sin() * 0.35;
    // Legs, each from the hip to a foot that swings with the stride.
    for (hip, swing) in [(-0.38f32, stride), (0.38, -stride)] {
        let foot = hip * 0.7 + swing;
        part(
            out,
            [
                fig(hip - 0.24, 0.46),
                fig(hip + 0.24, 0.46),
                fig(foot - 0.2, 0.0),
                fig(foot + 0.2, 0.0),
            ],
            trousers,
            sh(trousers, 0.6),
            0,
        );
    }
    // Arms behind the torso's edges, swinging against the legs.
    for (sx, swing) in [(-1.0f32, -stride), (1.0, stride)] {
        let hand = sx * 1.1 + swing * 0.8;
        part(
            out,
            [
                fig(sx * 0.95 - 0.2, 0.7),
                fig(sx * 0.95 + 0.2, 0.7),
                fig(hand - 0.18, 0.4),
                fig(hand + 0.18, 0.4),
            ],
            sh(tint, 0.8),
            sh(tint, 0.55),
            1,
        );
        let hc = fig(hand, 0.37);
        let r = half * 0.2;
        part(
            out,
            [
                Pt {
                    x: hc.x - r,
                    y: hc.y - r,
                    ..hc
                },
                Pt {
                    x: hc.x + r,
                    y: hc.y - r,
                    ..hc
                },
                Pt {
                    x: hc.x - r,
                    y: hc.y + r,
                    ..hc
                },
                Pt {
                    x: hc.x + r,
                    y: hc.y + r,
                    ..hc
                },
            ],
            skin,
            skin,
            1,
        );
    }
    // The tunic, broad at the shoulders and flaring a little at the hem,
    // and a belt.
    part(
        out,
        [
            fig(-1.0, 0.74),
            fig(1.0, 0.74),
            fig(-0.82, 0.42),
            fig(0.82, 0.42),
        ],
        sh(tint, 1.1),
        sh(tint, 0.62),
        2,
    );
    part(
        out,
        [
            fig(-0.86, 0.5),
            fig(0.86, 0.5),
            fig(-0.84, 0.46),
            fig(0.84, 0.46),
        ],
        [80, 52, 30, 255],
        [60, 40, 24, 255],
        3,
    );
    // The neck, the head and its cap of hair.
    part(
        out,
        [
            fig(-0.2, 0.78),
            fig(0.2, 0.78),
            fig(-0.24, 0.72),
            fig(0.24, 0.72),
        ],
        sh(skin, 0.8),
        sh(skin, 0.8),
        3,
    );
    let Some(h) = at_h(0.86) else {
        return;
    };
    let r = half * 0.62;
    // A disc (or a slice of one, `from..to` radians) on the screen, at the
    // feet's depth like every other part.
    let disc_at = |out: &mut Vec<ScreenPrim>,
                   c: Pt,
                   r: f32,
                   k0: [u8; 4],
                   k1: [u8; 4],
                   z: u32,
                   from: f32,
                   to: f32| {
        let steps = DISC_SEGMENTS;
        for i in 0..steps {
            let a0 = from + (to - from) * i as f32 / steps as f32;
            let a1 = from + (to - from) * (i + 1) as f32 / steps as f32;
            let p = |a: f32| Pt {
                x: c.x + a.cos() * r,
                y: c.y + a.sin() * r,
                depth: c.depth,
            };
            out.push(tri(
                c,
                p(a0),
                p(a1),
                [k0, k1, k1],
                false,
                base_ot.saturating_sub(z),
            ));
        }
    };
    let h = Pt {
        depth: f.depth,
        ..h
    };
    disc_at(
        out,
        h,
        r,
        skin,
        sh(skin, 0.82),
        4,
        0.0,
        std::f32::consts::TAU,
    );
    // The hair: the upper half of the head, a little wider.
    let tau = std::f32::consts::TAU;
    disc_at(
        out,
        Pt {
            y: h.y - r * 0.1,
            ..h
        },
        r * 1.08,
        sh(hair, 1.2),
        hair,
        5,
        tau * 0.5,
        tau,
    );
}

/// A racer's power-up rings on the ground: gold under a shield, violet
/// while slowed. Drawn under a stand-in figure and under a map NPC body
/// alike.
fn racer_rings(out: &mut Vec<ScreenPrim>, pr: &Projector<'_>, b: &StageBody) {
    if b.shielded {
        ground_disc(
            out,
            pr,
            b.pos,
            BODY_HALF_WIDTH * 2.3,
            [255, 210, 70, 120],
            true,
            4,
        );
    }
    if b.slowed {
        ground_disc(
            out,
            pr,
            b.pos,
            BODY_HALF_WIDTH * 1.9,
            [200, 110, 255, 140],
            true,
            4,
        );
    }
}

/// A boost trail: a fading ribbon through the racer's recent positions.
fn trail(out: &mut Vec<ScreenPrim>, pr: &Projector<'_>, points: &[[f32; 2]]) {
    let n = points.len();
    for i in 0..n.saturating_sub(1) {
        let (a, b) = (points[i], points[i + 1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dz * dz).sqrt().max(1e-3);
        let (nx, nz) = (-dz / len, dx / len);
        let w0 = 12.0 * (1.0 - i as f32 / n as f32);
        let w1 = 12.0 * (1.0 - (i + 1) as f32 / n as f32);
        let p = |q: [f32; 2], s: f32| pr.at(pr.on_floor(q[0] + nx * s, q[1] + nz * s, 18.0));
        if let (Some(p0), Some(p1), Some(p2), Some(p3)) = (p(a, -w0), p(a, w0), p(b, -w1), p(b, w1))
        {
            let alpha = |t: f32| (200.0 * (1.0 - t)) as u8;
            let k0 = [90, 210, 255, alpha(i as f32 / n as f32)];
            let k1 = [90, 210, 255, alpha((i + 1) as f32 / n as f32)];
            let mid = pr.on_floor(a[0], a[1], 18.0);
            out.push(quad(
                [p0, p1, p2, p3],
                [k0, k0, k1, k1],
                true,
                pr.ot(mid, 2),
            ));
        }
    }
}

/// The stage's world pieces through `frame`. Empty unless the in-world
/// stage owns the frame.
pub fn stage_prims(
    world: &World,
    frame: &FieldCameraFrame,
    aabb: ([f32; 3], [f32; 3]),
) -> Vec<ScreenPrim> {
    let Some(stage) = world.pack_mode_stage() else {
        return Vec::new();
    };
    let Some(pr) = Projector::new(world, frame, aabb) else {
        return Vec::new();
    };
    stage_pieces(&pr, stage)
}

fn stage_pieces(pr: &Projector<'_>, stage: &StageFrame) -> Vec<ScreenPrim> {
    if let Some(d) = &stage.duel {
        return duel::duel_pieces(pr, d);
    }
    if let Some(p) = &stage.poker {
        return poker::poker_pieces(pr, p);
    }
    if let Some(p) = &stage.podium {
        return podium::podium_pieces(pr, stage, p);
    }
    let mut out = Vec::new();
    if let Some(c) = &stage.course {
        course::course_pieces(&mut out, pr, c, stage.cup);
    }
    if let Some(t) = &stage.track {
        track::track_pieces(&mut out, pr, t);
    }
    for t in &stage.trails {
        trail(&mut out, pr, &t.points);
    }
    // A hopping leader's shadow stays on the ground under it (its field
    // drop shadow rides up with it).
    if let Some(l) = stage.leader.filter(|l| l.lift > 0.0) {
        let k = (1.0 - l.lift / 200.0).clamp(0.4, 1.0);
        ground_disc(
            &mut out,
            pr,
            l.pos,
            BODY_HALF_WIDTH * 1.6 * k,
            [0, 0, 0, (170.0 * k) as u8],
            true,
            3,
        );
    }
    if let Some(c) = stage.cup {
        cup(&mut out, pr, c);
    }
    if let Some(a) = stage.aim {
        arrow(&mut out, pr, a.from, a.angle, a.length, a.power);
    }
    // A body a map NPC draws is the field's actor; only the rest are
    // stand-in figures.
    for b in &stage.bodies {
        if b.actor.is_none() {
            body(&mut out, pr, b);
        } else {
            racer_rings(&mut out, pr, b);
        }
    }
    // The player's ball last, so a shared tee shows it on top.
    let mut balls: Vec<_> = stage.balls.iter().collect();
    balls.sort_by_key(|b| std::cmp::Reverse(b.seat));
    for b in balls {
        let tint = seat_color(b.seat);
        ball(&mut out, pr, b.pos, tint);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_camera::psx_camera::psx_camera_eye;

    #[test]
    fn a_shot_looks_down_its_yaw() {
        // For each mode angle the eye sits behind the focus, opposite the
        // look direction.
        for m in [0.0f32, 512.0, 1024.0, 2048.0, 3000.0] {
            let eye = psx_camera_eye(
                to_rad(legaia_engine_field::camera_frame::FIELD_PITCH_UNITS),
                shot_yaw_rad(m),
                0.0,
                [0.0, 0.0, 1000.0],
                [0.0, 0.0, 0.0],
            );
            let a = m / 4096.0 * std::f32::consts::TAU;
            let (lx, lz) = (a.cos(), a.sin());
            // Eye -> focus points along the look direction.
            let (dx, dz) = (-eye[0], -eye[2]);
            let len = (dx * dx + dz * dz).sqrt();
            let dot = (dx * lx + dz * lz) / len;
            assert!(dot > 0.999, "angle {m}: dot {dot}");
            assert!(eye[1] < 0.0, "the eye is above the focus (Y down)");
        }
    }

    #[test]
    fn a_shot_stays_inside_the_outer_wall_and_under_the_ceiling() {
        let room = RoomShell {
            sides: [0.0, f32::NEG_INFINITY, 4000.0, 4000.0],
            wall_top: 1000.0,
            ceiling: 2000.0,
        };
        // Beside the west wall, looking east: the eye stops short of it.
        let r = room.reach([1000.0, -100.0, 2000.0], shot_yaw_rad(0.0), to_rad(300.0));
        let back = r * to_rad(300.0).cos();
        assert!((back - (1000.0 - ROOM_MARGIN)).abs() < 1.0, "{back}");
        // Looking west the eye stands over the room's middle: only the
        // ceiling is in reach, 1836 units up.
        let r = room.reach(
            [1000.0, -100.0, 2000.0],
            shot_yaw_rad(2048.0),
            to_rad(700.0),
        );
        let up = r * to_rad(700.0).sin();
        assert!((up - (2000.0 - ROOM_MARGIN - 100.0)).abs() < 1.0, "{up}");
        // No wall on that side, and no ceiling: nothing limits it.
        let open = RoomShell {
            ceiling: f32::INFINITY,
            ..room
        };
        assert_eq!(
            open.reach([1000.0, 0.0, 2000.0], shot_yaw_rad(1024.0), to_rad(300.0)),
            f32::INFINITY
        );
    }
}

//! The sky past its own edge, on a view wider than retail's.
//!
//! A scene's sky is a shell of finite size - a dome round the set, or one flat
//! panel behind it - and a shot is framed so its end lies outside the 4:3
//! picture. The camera need not stand inside the dome: `opurud`'s first view of
//! Rim Elm is taken from some 9000 units off the centre of a dome 6900 in
//! radius, so the dome's outline stands just past the right of the console's
//! frame, and a wide view shows the clear colour beyond it.
//!
//! [`sky_fills`] continues the picture there: the same shell reflected in the
//! vertical plane through the eye and the shell's visible end. A reflection
//! that holds the eye turns each line of sight into another, so the picture
//! past the end is the picture before it, mirrored, and meets it without a
//! step. A scene may hang one shell in front of another (`opurud` has two), so
//! the end is that of all of them together and one plane reflects them all.
//! A dome narrows to its crown, so a picture that takes in the crown (`taiku`'s
//! first view of the Floating Castle) has rows near its top that end sooner:
//! the reflection leaves a notch there, and one more, in the plane of the
//! soonest of those ends, stands behind it.
//! Both play hosts draw the copies of [`sky_backing`] behind everything
//! else on the frame, and only on a clean frame wider than 4:3.

use glam::{Mat4, Vec3};

/// How many heights of the picture's edge the shell's end is looked for at.
const ROWS: usize = 17;

/// How many heights past the edge's top one the crown is looked for at. A line
/// of one height bends across the picture: the edge's top one leaves its middle
/// open above.
const CROWN_ROWS: usize = 8;

/// Pieces a triangle edge is cut in before its height is searched: seen from
/// close by, a long edge rises and falls again.
const EDGE_PIECES: usize = 4;

/// A sky mesh's triangles, in its own space.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkyShell {
    tris: Vec<[Vec3; 3]>,
    /// The lowest `y` (down) an opaque face reaches, for a shell that goes on
    /// below it in blended faces.
    rim: Option<f32>,
}

impl SkyShell {
    /// The shell of a triangle list, every face opaque.
    pub fn new(positions: &[[f32; 3]], indices: &[u32]) -> Self {
        Self::with_blended(positions, indices, |_| false)
    }

    /// The shell of a triangle list whose vertices `blended` tells apart.
    pub fn with_blended(
        positions: &[[f32; 3]],
        indices: &[u32],
        blended: impl Fn(usize) -> bool,
    ) -> Self {
        let at = |i: u32| positions.get(i as usize).copied().map(Vec3::from_array);
        let faces = indices.as_chunks::<3>().0;
        let tris = faces
            .iter()
            .filter_map(|t| Some([at(t[0])?, at(t[1])?, at(t[2])?]))
            .collect();
        let lowest = |blend: bool| {
            (faces.iter().flatten())
                .filter(|&&i| blended(i as usize) == blend)
                .filter_map(|&i| Some(at(i)?.y))
                .reduce(f32::max)
        };
        let rim = (lowest(false).zip(lowest(true)))
            .and_then(|(opaque, blended)| (blended > opaque).then_some(opaque));
        Self { tris, rim }
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// Where [`sky_feet`] mirrors this shell, in its own space: a dome's rim,
    /// `None` for a flat panel or a dome with no blended ring under it.
    pub fn foot(&self) -> Option<f32> {
        let corners = self.tris.iter().flatten();
        let (min, max) = corners.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), &p| {
            (lo.min(p), hi.max(p))
        });
        let span = max - min;
        self.rim.filter(|_| span.x.min(span.z) >= DOME_SPAN)
    }
}

/// The NCLIP word a reflected copy of a draw under `nclip` takes: the other
/// side is the one retail kept (`1` drops back faces, `2` front ones, `0`
/// neither).
pub fn reflected_nclip(nclip: u32) -> u32 {
    match nclip {
        1 => 2,
        2 => 1,
        n => n,
    }
}

/// One copy of a sky shell drawn behind the scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyCopy {
    /// Which of the skies this is a copy of.
    pub sky: usize,
    /// How far back it stands: layer `n` is behind layer `n - 1`, and copies
    /// of one layer sort by their own depth.
    pub layer: usize,
    pub model: Mat4,
    /// The NCLIP word it draws under.
    pub nclip: u32,
}

/// Every copy a wide frame draws behind the scene for `skies`, the shells it
/// draws and the model each is drawn at, under `clip` (projection times view)
/// and the NCLIP word `nclip`: the reflections past the right end and past the
/// left ([`sky_fills`]), then the shells where they stand. The last back the
/// panels the console's polygon-size limit skips past the 4:3 picture; they are
/// behind the reflections because a dome's lower ring can show a panel more
/// than the ring above, a tile of horizon beyond the end.
pub fn sky_backing(skies: &[(&SkyShell, Mat4)], clip: &Mat4, nclip: u32) -> Vec<SkyCopy> {
    if skies.is_empty() {
        return Vec::new();
    }
    sky_fills(skies, clip, nclip)
        .into_iter()
        .map(|m| (m, reflected_nclip(nclip)))
        .chain([(Mat4::IDENTITY, nclip)])
        .enumerate()
        .flat_map(|(layer, (turn, nclip))| {
            skies
                .iter()
                .enumerate()
                .map(move |(sky, (_, model))| SkyCopy {
                    sky,
                    layer,
                    model: turn * *model,
                    nclip,
                })
        })
        .collect()
}

/// The copies that stand under `domes`, the dome skies a frame draws from an
/// eye retail's camera does not have: each mirrored in the level plane its
/// opaque faces end at, as in still water. `dohaty`'s dome ends there above the
/// far edge of the sea, with one ring of the mirrored picture, fading out and
/// blended, under it. Retail's view hides all that behind the tower; from the
/// *Far* camera the ring blends over the clear
/// colour and reads as a black band. Nothing for a dome with no such ring: the
/// dark under it is the scene's own (the doorway of `ropeway2`'s pyramid).
/// Nothing either for one that ends above the eye, or for a flat panel.
pub fn sky_feet(domes: &[(&SkyShell, Mat4)], clip: &Mat4, nclip: u32) -> Vec<SkyCopy> {
    let Some(eye) = Eye::of(clip) else {
        return Vec::new();
    };
    domes
        .iter()
        .enumerate()
        .filter_map(|(sky, (shell, model))| {
            // In the mesh's own space, where `y` points down whichever way the
            // host's world does.
            let rim = shell.foot()?;
            if model.inverse().transform_point3(eye.at).y >= rim {
                return None;
            }
            let rim = model.transform_point3(Vec3::new(0.0, rim, 0.0)).y;
            Some(SkyCopy {
                sky,
                layer: FOOT_LAYER,
                model: reflection(Vec3::new(0.0, rim, 0.0), Vec3::Y) * *model,
                nclip: reflected_nclip(nclip),
            })
        })
        .collect()
}

/// Whether a frame draws [`sky_feet`]: its camera stands `distance` (over `1`)
/// times retail's from its focus, and the scene clears to a dark `clear_rgb`,
/// not to the colour its picture ends in. A shot at retail's distance keeps
/// the ring as it is drawn there (`korout`'s dark water under the bridge),
/// past the 4:3 picture too, so that the two views agree where they overlap.
pub fn sky_feet_due(distance: f32, clear_rgb: [u8; 3]) -> bool {
    distance > 1.0 && clear_rgb.iter().all(|&c| c <= FOOT_CLEAR_MAX)
}

/// The brightest channel of a clear colour that is a void, not a sky.
const FOOT_CLEAR_MAX: u8 = 48;

/// The least a dome spans each way; a flat backdrop spans one way only.
const DOME_SPAN: f32 = 3000.0;

/// The far layer of [`sky_feet`], behind all of [`sky_backing`]'s.
const FOOT_LAYER: usize = 4;

/// The reflections that continue `skies` past the ends they show inside the
/// picture: none when they reach the picture's edges, else the outline's one a
/// side, then the crown's where its rows end sooner. The world's `Y` axis is
/// the vertical.
fn sky_fills(skies: &[(&SkyShell, Mat4)], clip: &Mat4, nclip: u32) -> Vec<Mat4> {
    let Some(eye) = Eye::of(clip) else {
        return Vec::new();
    };
    // The drawn faces alone: the near half of a dome filmed from outside is
    // turned away and shows nothing.
    let kept: Vec<[Vec3; 3]> = skies
        .iter()
        .flat_map(|(shell, model)| shell.tris.iter().map(move |t| (t, model)))
        .filter_map(|(t, model)| {
            let w = t.map(|p| model.transform_point3(p));
            let row = |p: Vec3| {
                let c = *clip * p.extend(1.0);
                Vec3::new(c.x, c.y, c.w)
            };
            let front = glam::Mat3::from_cols(row(w[0]), row(w[1]), row(w[2])).determinant();
            let drawn = match nclip {
                1 => front > 0.0,
                2 => front < 0.0,
                _ => true,
            };
            drawn.then_some(w)
        })
        .collect();
    let ends = [1.0, -1.0].map(|side| (side, eye.end_of(&kept, side)));
    let plane = |side: f32, bearing: f32| {
        // The plane holds the eye, the vertical and the end's direction.
        let azimuth = bearing * side;
        let normal = eye.right * azimuth.cos() - eye.ahead * azimuth.sin();
        reflection(eye.at, normal)
    };
    let outlines = ends
        .iter()
        .filter_map(|&(side, end)| Some(plane(side, end?.outline)));
    let crowns = ends
        .iter()
        .filter_map(|&(side, end)| Some(plane(side, end?.crown?)));
    outlines.chain(crowns).collect()
}

/// The reflection in the plane through `at` with the unit `normal`.
fn reflection(at: Vec3, normal: Vec3) -> Mat4 {
    let n = normal;
    let col = |axis: Vec3| (axis - 2.0 * n.dot(axis) * n).extend(0.0);
    Mat4::from_cols(
        col(Vec3::X),
        col(Vec3::Y),
        col(Vec3::Z),
        (2.0 * n.dot(at) * n).extend(1.0),
    )
}

/// How far apart, in radians, the ends of two rows of one outline lie.
const OUTLINE_SPREAD: f32 = 0.01;

/// Where a picture's sky ends on one side, as bearings toward it.
#[derive(Clone, Copy)]
struct SkyEnd {
    /// The end most rows agree on.
    outline: f32,
    /// The soonest end of the rows at the picture's top, when they end before
    /// the outline: the shell narrowing to its crown.
    crown: Option<f32>,
}

/// How far the direction `d` rises over its level distance. The search for a
/// shell's end takes this at every step and a bearing only where it stops.
fn rise_of(d: Vec3) -> f32 {
    d.y / (d.x * d.x + d.z * d.z).sqrt().max(1e-3)
}

/// The eye of a clip matrix, with the picture's horizontal axes.
struct Eye {
    at: Vec3,
    ahead: Vec3,
    right: Vec3,
    inverse: glam::Mat3,
}

impl Eye {
    fn of(clip: &Mat4) -> Option<Self> {
        // The eye is where clip `x`, `y` and `w` are all zero, whatever the
        // depth row holds.
        let (x, y, w) = (clip.row(0), clip.row(1), clip.row(3));
        let rows = glam::Mat3::from_cols(x.truncate(), y.truncate(), w.truncate()).transpose();
        let inverse = rows.inverse();
        if !inverse.is_finite() {
            return None;
        }
        let at = inverse * -Vec3::new(x.w, y.w, w.w);
        let level = |v: Vec3| Vec3::new(v.x, 0.0, v.z).try_normalize();
        // A camera looking straight down has no horizon to fill.
        let ahead = level(inverse * Vec3::Z)?;
        let across = level(inverse * Vec3::X)?;
        let right = (across - ahead * across.dot(ahead)).try_normalize()?;
        Some(Self {
            at,
            ahead,
            right,
            inverse,
        })
    }

    /// The bearing of the direction `d`, positive toward `side`.
    fn bearing(&self, d: Vec3, side: f32) -> f32 {
        (d.dot(self.right) * side).atan2(d.dot(self.ahead))
    }

    /// The bearing of the faces' end on `side`, when the picture's edge there
    /// looks past it.
    fn end_of(&self, faces: &[[Vec3; 3]], side: f32) -> Option<SkyEnd> {
        let mut ends = [f32::NEG_INFINITY; ROWS + CROWN_ROWS];
        let look = |x: f32, y: f32| {
            let d = self.inverse * Vec3::new(x, y, 1.0);
            (self.bearing(d, side), rise_of(d))
        };
        let edge: [(f32, f32); ROWS] =
            std::array::from_fn(|k| look(side, k as f32 / (ROWS - 1) as f32 * 2.0 - 1.0));
        let (top, middle_top) = (edge[ROWS - 1].1, look(0.0, 1.0).1);
        let rises: [f32; ROWS + CROWN_ROWS] = std::array::from_fn(|k| match k.checked_sub(ROWS) {
            None => edge[k].1,
            Some(n) => top + (middle_top - top) * (n + 1) as f32 / CROWN_ROWS as f32,
        });
        for face in faces {
            for i in 0..3 {
                let (a, b) = (face[i] - self.at, face[(i + 1) % 3] - self.at);
                let mut next = (a, rise_of(a));
                for piece in 1..=EDGE_PIECES {
                    let (p, rise_p) = next;
                    let q = a.lerp(b, piece as f32 / EDGE_PIECES as f32);
                    let rise_q = rise_of(q);
                    next = (q, rise_q);
                    for (k, &rise) in rises.iter().enumerate() {
                        if (rise_p <= rise) == (rise_q <= rise) {
                            continue;
                        }
                        let (mut lo, mut hi) = (p, q);
                        for _ in 0..14 {
                            let mid = (lo + hi) * 0.5;
                            if (rise_of(mid) <= rise) == (rise_p <= rise) {
                                lo = mid;
                            } else {
                                hi = mid;
                            }
                        }
                        ends[k] = ends[k].max(self.bearing(lo, side));
                    }
                }
            }
        }
        // The rows whose sky ends inside the picture, having begun in it or
        // before it. A row that crosses the shell's lower rim ends at the rim,
        // anywhere in the picture; the rows of the outline agree.
        let ends_inside = |k: usize| ends[k] < edge[k].0 && ends[k] > -edge[k].0;
        let mut inside: Vec<f32> = (0..ROWS)
            .filter(|&k| ends_inside(k))
            .map(|k| ends[k])
            .collect();
        inside.sort_by(f32::total_cmp);
        let middle = *inside.get(inside.len() / 2)?;
        // The least of those: a plane past a row's own end would leave that
        // row open between the two.
        let outline = inside.into_iter().find(|e| middle - e <= OUTLINE_SPREAD)?;
        // The last rows are the picture's top. A rim that crosses the rows lies
        // at its bottom, so the run from the top down holds the crown alone.
        let above = (ROWS..rises.len()).filter(|&k| ends[k] > 0.0 && ends[k] < outline);
        let down = (0..ROWS)
            .rev()
            .take_while(|&k| ends_inside(k) && ends[k] < outline);
        let crown = above.chain(down).map(|k| ends[k]).reduce(f32::min);
        Some(SkyEnd { outline, crown })
    }
}

/// Floats a copy takes in [`sky_backing_flat`].
pub const SKY_COPY_FLOATS: usize = 19;

/// [`sky_backing`] over flat column-major matrices, `16` floats a model in
/// `models`: `[sky, layer, nclip, model * 16]` a copy.
pub fn sky_backing_flat(
    shells: &[&SkyShell],
    models: &[f32],
    clip: &[f32; 16],
    nclip: u32,
) -> Vec<f32> {
    let skies = placed(shells, models);
    flat(&sky_backing(&skies, &Mat4::from_cols_array(clip), nclip))
}

/// [`sky_feet`] in the layout of [`sky_backing_flat`].
pub fn sky_feet_flat(
    shells: &[&SkyShell],
    models: &[f32],
    clip: &[f32; 16],
    nclip: u32,
) -> Vec<f32> {
    let skies = placed(shells, models);
    flat(&sky_feet(&skies, &Mat4::from_cols_array(clip), nclip))
}

fn placed<'a>(shells: &[&'a SkyShell], models: &[f32]) -> Vec<(&'a SkyShell, Mat4)> {
    let models = models.as_chunks::<16>().0;
    (shells.iter().zip(models))
        .map(|(&s, m)| (s, Mat4::from_cols_slice(m)))
        .collect()
}

fn flat(copies: &[SkyCopy]) -> Vec<f32> {
    copies
        .iter()
        .flat_map(|c| {
            [c.sky as f32, c.layer as f32, c.nclip as f32]
                .into_iter()
                .chain(c.model.to_cols_array())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec4;

    /// A ring of `sides` inward-facing quads, `4000` high.
    fn dome(radius: f32) -> SkyShell {
        let sides = 20;
        let (mut pos, mut idx) = (Vec::new(), Vec::new());
        for s in 0..sides {
            let at = |s: usize| {
                let a = s as f32 / sides as f32 * std::f32::consts::TAU;
                (a.cos() * radius, a.sin() * radius)
            };
            let ((x0, z0), (x1, z1)) = (at(s), at(s + 1));
            let base = pos.len() as u32;
            pos.extend([
                [x0, -1000.0, z0],
                [x1, -1000.0, z1],
                [x0, 3000.0, z0],
                [x1, 3000.0, z1],
            ]);
            idx.extend([0, 1, 2, 1, 3, 2].map(|i| base + i));
        }
        SkyShell::new(&pos, &idx)
    }

    fn clip(eye: Vec3, target: Vec3, aspect: f32) -> Mat4 {
        glam::camera::rh::proj::directx::perspective(0.6, aspect, 4.0, 1.0e6)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y)
    }

    /// Whether the ray through `ndc` meets a drawn face of `shell` at `model`.
    fn covered(shell: &SkyShell, model: &Mat4, clip: &Mat4, nclip: u32, ndc: (f32, f32)) -> bool {
        shell.tris.iter().any(|t| {
            let c = t.map(|p| *clip * model.transform_point3(p).extend(1.0));
            if c.iter().any(|c: &Vec4| c.w <= 0.0) {
                return false;
            }
            let p = c.map(|c| (c.x / c.w - ndc.0, c.y / c.w - ndc.1));
            let turn = |a: (f32, f32), b: (f32, f32)| a.0 * b.1 - a.1 * b.0;
            let (u, v, w) = (turn(p[0], p[1]), turn(p[1], p[2]), turn(p[2], p[0]));
            let front = u + v + w > 0.0;
            let inside = (u >= 0.0 && v >= 0.0 && w >= 0.0) || (u <= 0.0 && v <= 0.0 && w <= 0.0);
            inside && (nclip == 0 || front == (nclip == 1))
        })
    }

    /// The word that keeps the dome's inner side under `clip`.
    fn inner_word(shell: &SkyShell) -> u32 {
        let inside = clip(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), 1.0);
        if covered(shell, &Mat4::IDENTITY, &inside, 1, (0.0, 0.01)) {
            1
        } else {
            2
        }
    }

    #[test]
    fn a_dome_round_the_camera_needs_no_fill() {
        let shell = dome(6900.0);
        let word = inner_word(&shell);
        for yaw in 0..12 {
            let a = yaw as f32 * 0.5;
            let c = clip(Vec3::ZERO, Vec3::new(a.sin(), 0.05, a.cos()), 21.0 / 9.0);
            assert!(sky_fills(&[(&shell, Mat4::IDENTITY)], &c, word).is_empty());
        }
    }

    /// The camera outside the dome: 4:3 is covered, 16:9 is not, and the fill
    /// covers the rest and meets the sky at its end.
    #[test]
    fn a_dome_filmed_from_outside_is_continued_past_its_outline() {
        let shell = dome(6900.0);
        let word = inner_word(&shell);
        let eye = Vec3::new(0.0, 900.0, 9000.0);
        // Aimed right of the centre, so the outline crosses the right margin.
        let target = Vec3::new(4400.0, 900.0, 0.0);
        let id = Mat4::IDENTITY;
        let narrow = clip(eye, target, 4.0 / 3.0);
        assert!(sky_fills(&[(&shell, id)], &narrow, word).is_empty());
        let wide = clip(eye, target, 16.0 / 9.0);
        let edge = (0.99, 0.0);
        assert!(!covered(&shell, &id, &wide, word, edge));
        let fills = sky_fills(&[(&shell, id)], &wide, word);
        assert_eq!(fills.len(), 1);
        assert!(covered(
            &shell,
            &fills[0],
            &wide,
            reflected_nclip(word),
            edge
        ));
        // Every column is covered by one or the other: no crack at the seam.
        for i in 0..400 {
            let ndc = (i as f32 / 200.0 - 1.0, 0.0);
            assert!(
                covered(&shell, &id, &wide, word, ndc)
                    || covered(&shell, &fills[0], &wide, reflected_nclip(word), ndc),
                "column {i} is open"
            );
        }
    }

    /// The reflection holds the eye, so a line of sight stays one.
    #[test]
    fn the_reflection_holds_the_eye() {
        let shell = dome(6900.0);
        let eye = Vec3::new(0.0, 900.0, 9000.0);
        let c = clip(eye, Vec3::new(4400.0, 900.0, 0.0), 16.0 / 9.0);
        let fills = sky_fills(&[(&shell, Mat4::IDENTITY)], &c, inner_word(&shell));
        assert!((fills[0].transform_point3(eye) - eye).length() < 0.5);
        assert!(fills[0].determinant() < 0.0);
    }

    /// A flat panel that ends inside the picture on both sides is continued
    /// on both.
    #[test]
    fn a_flat_panel_is_continued_on_both_sides() {
        let shell = SkyShell::new(
            &[
                [-2000.0, -500.0, 0.0],
                [2000.0, -500.0, 0.0],
                [-2000.0, 3000.0, 0.0],
                [2000.0, 3000.0, 0.0],
            ],
            &[0, 1, 2, 1, 3, 2],
        );
        let c = clip(
            Vec3::new(0.0, 500.0, 5000.0),
            Vec3::new(0.0, 500.0, 0.0),
            2.4,
        );
        assert_eq!(sky_fills(&[(&shell, Mat4::IDENTITY)], &c, 0).len(), 2);
    }

    /// A sky that narrows toward the picture's top leaves no notch between
    /// itself and its reflection.
    #[test]
    fn a_narrowing_crown_is_filled_to_the_top() {
        let shell = SkyShell::new(
            &[
                [-2500.0, -1500.0, 0.0],
                [2500.0, -1500.0, 0.0],
                [-2500.0, 1000.0, 0.0],
                [2500.0, 1000.0, 0.0],
                [-500.0, 3000.0, 0.0],
                [500.0, 3000.0, 0.0],
            ],
            &[0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4],
        );
        let c = clip(
            Vec3::new(0.0, 500.0, 5000.0),
            Vec3::new(0.0, 500.0, 0.0),
            2.0,
        );
        let copies = sky_backing(&[(&shell, Mat4::IDENTITY)], &c, 0);
        assert_eq!(copies.len(), 5);
        for i in 0..200 {
            for j in 0..100 {
                let ndc = (i as f32 / 100.0 - 0.995, j as f32 / 50.0 - 0.99);
                assert!(
                    copies.iter().any(|k| covered(&shell, &k.model, &c, 0, ndc)),
                    "{ndc:?} is open"
                );
            }
        }
    }

    /// A dome seen from above its opaque end stands on its mirror image, its
    /// blended ring aside, whichever way the host's world points; a panel, or
    /// a dome over the eye, has no foot.
    #[test]
    fn a_dome_seen_from_above_its_rim_has_a_foot() {
        // `dome` in a mesh's own space: `y` down, the last ring blended.
        let sides = 20;
        let (mut pos, mut idx) = (Vec::new(), Vec::new());
        for s in 0..sides {
            for (y0, y1) in [(-3000.0, 0.0), (0.0, 767.0)] {
                let at = |s: usize, y: f32| {
                    let a = s as f32 / sides as f32 * std::f32::consts::TAU;
                    [a.cos() * 5000.0, y, a.sin() * 5000.0]
                };
                let base = pos.len() as u32;
                pos.extend([at(s, y0), at(s + 1, y0), at(s, y1), at(s + 1, y1)]);
                idx.extend([0, 1, 2, 1, 3, 2].map(|i| base + i));
            }
        }
        let shell = SkyShell::with_blended(&pos, &idx, |v| pos[v][1] > 0.0 || v % 8 >= 4);
        assert_eq!(shell.rim, Some(0.0));
        let up = Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
        let id = Mat4::IDENTITY;
        for (model, sign) in [(id, 1.0), (up, -1.0)] {
            let clip = |y: f32| {
                clip(
                    Vec3::new(0.0, y * sign, 4000.0),
                    Vec3::new(0.0, 0.0, -4000.0),
                    1.3,
                )
            };
            let feet = sky_feet(&[(&shell, model)], &clip(-700.0), 2);
            assert_eq!(feet.len(), 1);
            assert_eq!((feet[0].layer, feet[0].nclip), (FOOT_LAYER, 1));
            let top = feet[0].model.transform_point3(Vec3::new(0.0, -3000.0, 0.0));
            assert_eq!(top.y * sign, 3000.0);
            assert!(sky_feet(&[(&shell, model)], &clip(700.0), 2).is_empty());
        }
        let above = clip(Vec3::new(0.0, -700.0, 4000.0), Vec3::ZERO, 1.3);
        let opaque = SkyShell::new(&pos, &idx);
        assert!(sky_feet(&[(&opaque, id)], &above, 2).is_empty(), "no ring");
        assert!(sky_feet_due(1.35, [10, 12, 18]));
        assert!(!sky_feet_due(1.0, [0; 3]));
        assert!(!sky_feet_due(1.35, [60, 56, 120]));
    }

    /// Two shells, one inside the other, turn in one plane: the one the wider
    /// of the two ends at.
    #[test]
    fn two_shells_share_one_plane() {
        let (near, far) = (dome(5000.0), dome(6900.0));
        let word = inner_word(&far);
        let eye = Vec3::new(0.0, 900.0, 9000.0);
        let c = clip(eye, Vec3::new(4400.0, 900.0, 0.0), 16.0 / 9.0);
        let id = Mat4::IDENTITY;
        let both = sky_fills(&[(&near, id), (&far, id)], &c, word);
        assert_eq!(both, sky_fills(&[(&far, id)], &c, word));
        let copies = sky_backing(&[(&near, id), (&far, id)], &c, word);
        let laid: Vec<_> = copies.iter().map(|c| (c.sky, c.layer)).collect();
        assert_eq!(laid, [(0, 0), (1, 0), (0, 1), (1, 1)]);
        assert_eq!(copies[0].model, copies[1].model);
    }

    /// A few bottom rows end at a slanted lower rim, one of them past the
    /// picture's middle: the plane stays on the outline the rest end at.
    #[test]
    fn a_lower_rim_does_not_move_the_end() {
        let shell = SkyShell::new(
            &[
                [-2000.0, 3000.0, 0.0],
                [3900.0, 3000.0, 0.0],
                [3900.0, -1200.0, 0.0],
                [1500.0, -1200.0, 0.0],
                [-2000.0, -100.0, 0.0],
            ],
            &[0, 1, 2, 0, 2, 3, 0, 3, 4],
        );
        let c = clip(
            Vec3::new(0.0, 500.0, 5000.0),
            Vec3::new(0.0, 500.0, 0.0),
            2.4,
        );
        let fills = sky_fills(&[(&shell, Mat4::IDENTITY)], &c, 0);
        assert_eq!(fills.len(), 1);
        let end = Vec3::new(-2000.0, 1000.0, 0.0);
        // The mirror moves a point by twice its distance from the plane.
        let off = (fills[0].transform_point3(end) - end).length() / 2.0;
        assert!(off <= OUTLINE_SPREAD * 5400.0, "{off}");
    }
}

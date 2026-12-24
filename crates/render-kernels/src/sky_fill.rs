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
//! Both play hosts draw the copies of [`sky_backing`] behind everything
//! else on the frame, and only on a clean frame wider than 4:3.

use glam::{Mat4, Vec3};

/// How many heights of the picture's edge the shell's end is looked for at.
const ROWS: usize = 17;

/// Pieces a triangle edge is cut in before its height is searched: seen from
/// close by, a long edge rises and falls again.
const EDGE_PIECES: usize = 4;

/// A sky mesh's triangles, in its own space.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkyShell {
    tris: Vec<[Vec3; 3]>,
}

impl SkyShell {
    /// The shell of a triangle list.
    pub fn new(positions: &[[f32; 3]], indices: &[u32]) -> Self {
        let at = |i: u32| positions.get(i as usize).copied().map(Vec3::from_array);
        let tris = indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|t| Some([at(t[0])?, at(t[1])?, at(t[2])?]))
            .collect();
        Self { tris }
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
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

/// The reflections that continue `skies` past the ends they show inside the
/// picture: none when they reach the picture's edges, at most one a side. The
/// world's `Y` axis is the vertical.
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
    [1.0, -1.0]
        .into_iter()
        .filter_map(|side| {
            let azimuth = eye.end_of(&kept, side)? * side;
            // The plane holds the eye, the vertical and the end's direction.
            let normal = eye.right * azimuth.cos() - eye.ahead * azimuth.sin();
            Some(reflection(eye.at, normal))
        })
        .collect()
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

    /// `p`'s bearing (positive toward `side`) and its rise over the distance.
    fn bearing(&self, d: Vec3, side: f32) -> (f32, f32) {
        let (across, along) = (d.dot(self.right) * side, d.dot(self.ahead));
        (across.atan2(along), d.y / across.hypot(along).max(1e-3))
    }

    /// The bearing of the faces' end on `side`, when the picture's edge there
    /// looks past it.
    fn end_of(&self, faces: &[[Vec3; 3]], side: f32) -> Option<f32> {
        let mut ends = [f32::NEG_INFINITY; ROWS];
        let edge: [(f32, f32); ROWS] = std::array::from_fn(|k| {
            let y = k as f32 / (ROWS - 1) as f32 * 2.0 - 1.0;
            self.bearing(self.inverse * Vec3::new(side, y, 1.0), side)
        });
        for face in faces {
            for i in 0..3 {
                let (a, b) = (face[i] - self.at, face[(i + 1) % 3] - self.at);
                for piece in 0..EDGE_PIECES {
                    let t = |n: usize| n as f32 / EDGE_PIECES as f32;
                    let (p, q) = (a.lerp(b, t(piece)), a.lerp(b, t(piece + 1)));
                    let (rise_p, rise_q) = (self.bearing(p, side).1, self.bearing(q, side).1);
                    for (k, &(_, rise)) in edge.iter().enumerate() {
                        if (rise_p <= rise) == (rise_q <= rise) {
                            continue;
                        }
                        let (mut lo, mut hi) = (p, q);
                        for _ in 0..14 {
                            let mid = (lo + hi) * 0.5;
                            if (self.bearing(mid, side).1 <= rise) == (rise_p <= rise) {
                                lo = mid;
                            } else {
                                hi = mid;
                            }
                        }
                        let bearing = self.bearing(lo, side).0;
                        ends[k] = ends[k].max(bearing);
                    }
                }
            }
        }
        // The rows whose sky ends inside the picture, having begun in it or
        // before it. A row that crosses the shell's lower rim ends at the rim,
        // anywhere in the picture; the rows of the outline agree.
        let mut inside: Vec<f32> = (0..ROWS)
            .filter(|&k| ends[k] < edge[k].0 && ends[k] > -edge[k].0)
            .map(|k| ends[k])
            .collect();
        inside.sort_by(f32::total_cmp);
        let outline = *inside.get(inside.len() / 2)?;
        // The least of those: a plane past a row's own end would leave that
        // row open between the two.
        inside.into_iter().find(|e| outline - e <= OUTLINE_SPREAD)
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
    let skies: Vec<(&SkyShell, Mat4)> = shells
        .iter()
        .zip(models.as_chunks::<16>().0)
        .map(|(&s, m)| (s, Mat4::from_cols_slice(m)))
        .collect();
    sky_backing(&skies, &Mat4::from_cols_array(clip), nclip)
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

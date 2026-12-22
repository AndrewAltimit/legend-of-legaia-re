//! A small CPU rasteriser for the TMD preview: orbit camera, z-buffer,
//! textured triangles sampled straight out of a PSX VRAM image.
//!
//! Explorer runs on egui's OpenGL backend, so it cannot reuse the wgpu
//! renderer; a preview at panel resolution is cheap enough on the CPU. The
//! mesh comes from `legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid`, and the
//! texel lookup is the page / CLUT addressing the site viewer's shader (and
//! `legaia_actor_formats::scene_gltf`) uses. UVs interpolate affinely, as the
//! PSX GPU does.

use psx_tim::Vram;
use rayon::prelude::*;

/// A triangulated TMD ready to draw.
pub struct Model {
    /// Drawn positions: the rest pose, or the last [`Model::pose`].
    pub positions: Vec<[f32; 3]>,
    /// TMD-local rest positions.
    pub rest: Vec<[f32; 3]>,
    /// The TMD object (= animation part) each vertex belongs to.
    pub object_ids: Vec<u32>,
    pub uvs: Vec<[u8; 2]>,
    pub cba_tsb: Vec<[u16; 2]>,
    /// Texture-modulation colour (`0x80` = neutral) for textured vertices.
    pub modulation: Vec<[u8; 3]>,
    /// Per-vertex fill colour for untextured prims.
    pub fill: Vec<[u8; 3]>,
    pub textured: Vec<u8>,
    pub indices: Vec<u32>,
    pub center: [f32; 3],
    pub radius: f32,
}

impl Model {
    /// Build from a TMD's bytes; `None` when it doesn't parse or has no
    /// triangles.
    pub fn from_tmd(bytes: &[u8]) -> Option<Self> {
        let tmd = legaia_tmd::parse(bytes).ok()?;
        let (mesh, obj, shading) = legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&tmd, bytes);
        Self::from_mesh(mesh, obj, Some(shading))
    }

    /// Build from a VRAM mesh the actor decoders produced (every prim
    /// textured unless `shading` says otherwise).
    pub fn from_mesh(
        mesh: legaia_tmd::mesh::VramMesh,
        object_ids: Vec<u32>,
        shading: Option<legaia_tmd::mesh::VertexShading>,
    ) -> Option<Self> {
        if mesh.indices.len() < 3 || mesh.positions.is_empty() {
            return None;
        }
        let n = mesh.positions.len();
        let pad = |v: Vec<[u8; 3]>, d: [u8; 3]| {
            let mut v = v;
            v.resize(n, d);
            v
        };
        let (fill, mut textured) = match shading {
            Some(s) => (s.colors, s.textured),
            None => (Vec::new(), vec![1; n]),
        };
        textured.resize(n, 1);
        let mut object_ids = object_ids;
        object_ids.resize(n, 0);
        let mut m = Self {
            modulation: pad(mesh.colors, [0x80; 3]),
            fill: pad(fill, [0xC0; 3]),
            textured,
            rest: mesh.positions.clone(),
            positions: mesh.positions,
            object_ids,
            uvs: mesh.uvs,
            cba_tsb: mesh.cba_tsb,
            indices: mesh.indices,
            center: [0.0; 3],
            radius: 1.0,
        };
        m.refit();
        Some(m)
    }

    /// Re-centre the camera target on the current positions' bounding box.
    pub fn refit(&mut self) {
        if self.positions.is_empty() {
            self.center = [0.0; 3];
            self.radius = 1.0;
            return;
        }
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for p in &self.positions {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let c = [
            (lo[0] + hi[0]) * 0.5,
            (lo[1] + hi[1]) * 0.5,
            (lo[2] + hi[2]) * 0.5,
        ];
        self.center = c;
        // Half the box diagonal, as the site's mesh viewers frame by.
        let d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
        self.radius = (0.5 * (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()).max(1.0);
    }

    /// Pose every object by its part's rigid transform: the PSX
    /// `Rz * Ry * Rx` rotation about the object origin, then the
    /// translation - the per-object assembly `FUN_8004998C` applies and
    /// `legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot` mirrors. Objects past
    /// the end of `parts` stay at rest.
    pub fn pose(&mut self, parts: &[legaia_actor_formats::monster_archive::PartPose]) {
        const A2R: f32 = std::f32::consts::TAU / 4096.0;
        let trig: Vec<([f32; 3], [f32; 6])> = parts
            .iter()
            .map(|p| {
                let (sx, cx) = (p.rx as f32 * A2R).sin_cos();
                let (sy, cy) = (p.ry as f32 * A2R).sin_cos();
                let (sz, cz) = (p.rz as f32 * A2R).sin_cos();
                (
                    [p.tx as f32, p.ty as f32, p.tz as f32],
                    [cx, sx, cy, sy, cz, sz],
                )
            })
            .collect();
        for (i, v) in self.rest.iter().enumerate() {
            let o = self.object_ids.get(i).copied().unwrap_or(0) as usize;
            self.positions[i] = match trig.get(o) {
                Some((t, [cx, sx, cy, sy, cz, sz])) => {
                    let r = legaia_tmd::mesh::rot_zyx(*v, *cx, *sx, *cy, *sy, *cz, *sz);
                    [r[0] + t[0], r[1] + t[1], r[2] + t[2]]
                }
                None => *v,
            };
        }
    }

    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// How many textured triangles `vram` can draw: their CLUT entries and
    /// the texels under their UV box are populated
    /// (`psx_tim::Vram::prim_texture_status`, the test the asset viewer
    /// drops prims by). `(covered, textured)`.
    pub fn texture_coverage(&self, vram: &psx_tim::Vram) -> (usize, usize) {
        let mut covered = 0;
        let mut textured = 0;
        for tri in self.indices.as_chunks::<3>().0 {
            let v = tri.map(|i| i as usize);
            if v.iter().any(|&i| self.textured.get(i) != Some(&1)) {
                continue;
            }
            textured += 1;
            let [cba, tsb] = self.cba_tsb[v[0]];
            let uvs = v.map(|i| (self.uvs[i][0], self.uvs[i][1]));
            if vram.prim_texture_status(cba, tsb, &uvs).ok() {
                covered += 1;
            }
        }
        (covered, textured)
    }

    /// Share of the mesh's surface whose baked colour words are near black
    /// (`legaia_tmd::mesh::dark_baked_share` over the rest pose, with the
    /// modulation of a textured prim and the fill of an untextured one).
    /// The dark-sky shell of `town01` (PROT 6) is the shape this reads: its
    /// sky dome is untextured gouraud authored `(0, 0, 0)` at every corner -
    /// few triangles, most of the surface.
    pub fn dark_baked_share(&self) -> f32 {
        let colors: Vec<[u8; 3]> = (0..self.rest.len())
            .map(|i| {
                if self.textured.get(i) == Some(&1) {
                    self.modulation.get(i)
                } else {
                    self.fill.get(i)
                }
                .copied()
                .unwrap_or([0x80; 3])
            })
            .collect();
        legaia_tmd::mesh::dark_baked_share(&self.rest, &colors, &self.indices)
    }
}

/// The lowest colour [`Shading::Lit`] shades a prim from, per channel, so a
/// prim baked near black still shows its shape under the viewer light.
const LIT_FLOOR: f32 = 72.0;

/// Vertical field of view of the orbit view, radians. The static site's
/// mesh viewers (`site/_content/monsters.html`, `site/js/mesh-view.js`) use
/// the same value, so a model frames alike on both.
pub const FOV_Y: f32 = 1.1;

/// Default camera distance in bounding-sphere radii (the site viewers'
/// `distance: 2.6`).
pub const DEFAULT_DISTANCE_RADII: f32 = 2.6;

/// Orbit camera around the model's bounding-box centre.
///
/// Sign convention: positive `pitch` puts the eye **above** the model
/// (PSX `-Y`), looking down at it; negative looks up from below.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Radians about the vertical axis.
    pub yaw: f32,
    /// Radians of elevation; positive looks down from above. Clamped to
    /// just short of the poles.
    pub pitch: f32,
    /// Distance multiplier over [`DEFAULT_DISTANCE_RADII`] (1 = default).
    pub zoom: f32,
    /// What the eye turns around, from the model's centre: zero except where
    /// the view moves over a place ([`Camera::slide`]).
    pub target: [f32; 3],
}

impl Camera {
    /// Move over the ground by a drag of `(dx, dy)` in a view `h` tall, so
    /// the spot under the pointer follows it; `radius` is the model's. Never
    /// past the model's bounds.
    pub fn slide(&mut self, dx: f32, dy: f32, h: f32, radius: f32) {
        let (sy, cy) = self.yaw.sin_cos();
        let f = (h * 0.5) / (FOV_Y * 0.5).tan();
        let unit = radius * DEFAULT_DISTANCE_RADII * self.zoom.max(0.05) / f.max(1.0);
        // The ground is seen at a slant, so a row of pixels is further along
        // it the lower the eye is.
        let along = dy * unit / self.pitch.sin().abs().max(0.3);
        let across = dx * unit;
        self.target[0] = (self.target[0] - across * cy - along * sy).clamp(-radius, radius);
        self.target[2] = (self.target[2] - across * sy + along * cy).clamp(-radius, radius);
    }
}

impl Default for Camera {
    /// The site's mesh-viewer pose: a three-quarter view of the model's
    /// front from slightly above (`pitch` 0.2, `yaw` 0.5 past the front,
    /// 2.6 radii out). Character and monster meshes face `+Z` and the
    /// camera sits on the `-Z` side at yaw 0, so the half turn puts the
    /// face toward the viewer.
    fn default() -> Self {
        Self {
            yaw: std::f32::consts::PI + 0.5,
            pitch: 0.2,
            zoom: 1.0,
            target: [0.0; 3],
        }
    }
}

/// How pixels get their colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shading {
    /// The model's edges alone, seen through: how it is built. A viewer aid.
    Wireframe,
    /// Retail: `texel * colour / 128` for textured prims, the baked fill
    /// for untextured ones; no light source.
    Textured,
    /// No textures: every prim in its colour under a fixed viewer light,
    /// so geometry reads when the entry carries no textures of its own.
    /// Colours are floored at a mid-dark grey so a prim baked black (a
    /// dark-sky shell's dome) still shows its shape. A viewer aid, not a
    /// claim about retail.
    Lit,
}

fn bgr555(c: u16) -> [u8; 3] {
    let e = |v: u16| ((v & 0x1F) as u32 * 255 / 31) as u8;
    [e(c), e(c >> 5), e(c >> 10)]
}

/// The 16-bit VRAM word a textured prim samples at page-local `(u, v)`.
fn texel(vram: &Vram, cba: u16, tsb: u16, u: usize, v: usize) -> u16 {
    let tpage_x = ((tsb & 0xF) as usize) * 64;
    let tpage_y = (((tsb >> 4) & 1) as usize) * 256;
    let clut_x = ((cba & 0x3F) as usize) * 16;
    let clut_y = ((cba >> 6) & 0x1FF) as usize;
    let (u, v) = (u & 0xFF, v & 0xFF);
    match (tsb >> 7) & 3 {
        0 => {
            let w = vram.pixel((tpage_x + (u >> 2)) & 1023, (tpage_y + v) & 511);
            let idx = (w >> ((u & 3) * 4)) & 0xF;
            vram.pixel((clut_x + idx as usize) & 1023, clut_y & 511)
        }
        1 => {
            let w = vram.pixel((tpage_x + (u >> 1)) & 1023, (tpage_y + v) & 511);
            let idx = (w >> ((u & 1) * 8)) & 0xFF;
            vram.pixel((clut_x + idx as usize) & 1023, clut_y & 511)
        }
        _ => vram.pixel((tpage_x + u) & 1023, (tpage_y + v) & 511),
    }
}

/// Screen position (`x`, `y` in pixels, `y` down) and view depth of the
/// model-space point `p` under `cam` in a `w * h` frame. Model space is
/// PSX: `+Y` down, so a positive `cam.pitch` raises the eye over `-Y`.
pub fn project_point(model: &Model, cam: Camera, w: usize, h: usize, p: [f32; 3]) -> [f32; 3] {
    let (sy, cy) = cam.yaw.sin_cos();
    let (sp, cp) = cam.pitch.sin_cos();
    let f = (h as f32 * 0.5) / (FOV_Y * 0.5).tan();
    let dist = model.radius * DEFAULT_DISTANCE_RADII * cam.zoom.max(0.05);
    let x = p[0] - model.center[0] - cam.target[0];
    let y = p[1] - model.center[1] - cam.target[1];
    let z = p[2] - model.center[2] - cam.target[2];
    // Yaw about Y, then pitch about X.
    let x1 = x * cy + z * sy;
    let z1 = -x * sy + z * cy;
    let y2 = y * cp - z1 * sp;
    let z2 = y * sp + z1 * cp + dist;
    [
        w as f32 * 0.5 + f * x1 / z2,
        h as f32 * 0.5 + f * y2 / z2,
        z2,
    ]
}

/// `cam` at the distance that has `model` fill the share `fill` of a `w * h`
/// view, at the angle it has. `slide` also moves the view over the ground to
/// the middle of what it shows, for a place looked down on, whose far side is drawn smaller
/// than its near one.
pub fn fit(model: &Model, mut cam: Camera, w: usize, h: usize, fill: f32, slide: bool) -> Camera {
    // Enough points for the outline of the largest map.
    let step = model.positions.len().div_ceil(8192).max(1);
    let half = [w as f32 * 0.5, h as f32 * 0.5];
    let near = model.radius * 0.01;
    // The box around the points on the screen, `None` with one behind the eye.
    let bounds = |cam: Camera| {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for &p in model.positions.iter().step_by(step) {
            let [x, y, z] = project_point(model, cam, w, h, p);
            if z < near {
                return None;
            }
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        }
        Some(b)
    };
    let fits = |cam: Camera| {
        bounds(cam).is_some_and(|b| {
            (0..2).all(|k| half[k] - b[k] <= half[k] * fill && b[k + 2] - half[k] <= half[k] * fill)
        })
    };
    let nearest = |cam: Camera| {
        let (mut lo, mut hi) = (0.1, 4.0);
        for _ in 0..16 {
            let zoom = (lo + hi) * 0.5;
            if fits(Camera { zoom, ..cam }) {
                hi = zoom;
            } else {
                lo = zoom;
            }
        }
        Camera { zoom: hi, ..cam }
    };
    cam = nearest(cam);
    for _ in 0..if slide { 4 } else { 0 } {
        let Some(b) = bounds(cam) else { break };
        cam.slide(
            half[0] - (b[0] + b[2]) * 0.5,
            half[1] - (b[1] + b[3]) * 0.5,
            h as f32,
            model.radius,
        );
        cam = nearest(cam);
    }
    cam
}

/// One opaque near-white line on the transparent image.
fn draw_edge(rgba: &mut [u8], w: usize, h: usize, a: [f32; 3], b: [f32; 3]) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let steps = dx.abs().max(dy.abs()).ceil().min(8192.0) as usize;
    for i in 0..=steps {
        let t = i as f32 / steps.max(1) as f32;
        let (x, y) = (a[0] + dx * t, a[1] + dy * t);
        if x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h {
            let o = (y as usize * w + x as usize) * 4;
            rgba[o..o + 4].copy_from_slice(&[235, 235, 225, 255]);
        }
    }
}

/// The ABR blend mode (texpage bits 5..=6) of a semi-transparent prim, or
/// `None` for an opaque one. The mesh builders carry the TMD group's ABE
/// bit in bit 15 of the per-vertex TSB word
/// (`legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT`), as the engine renderer
/// reads it (`legaia_engine_render::psx_blend`).
pub fn semi_mode(tsb: u16) -> Option<u8> {
    (tsb & legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT != 0).then_some(((tsb >> 5) & 3) as u8)
}

/// The PSX GPU's semi-transparency equation `mode` (ABR) on one channel:
/// background `b`, foreground `f`, both 0..=255.
pub fn blend_channel(mode: u8, b: f32, f: f32) -> f32 {
    match mode & 3 {
        0 => 0.5 * b + 0.5 * f,
        1 => b + f,
        2 => b - f,
        _ => b + 0.25 * f,
    }
    .clamp(0.0, 255.0)
}

/// Which of the two passes a triangle is being drawn in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    /// Every triangle, depth-written; a semi-transparent prim leaves out
    /// the pixels the blend pass draws.
    Opaque,
    /// The semi-transparent prims alone, far to near, depth-tested but not
    /// written, each pixel blended onto what lies under it.
    Blend,
}

/// Render `model` into a `w * h` RGBA8 buffer, transparent where nothing
/// is drawn; a semi-transparent pixel with nothing under it blends over
/// black. [`render_on`] names the backdrop the frame is shown on.
pub fn render(
    model: &Model,
    vram: &Vram,
    cam: Camera,
    shading: Shading,
    w: usize,
    h: usize,
) -> Vec<u8> {
    render_on(model, vram, cam, shading, w, h, [0; 3])
}

/// Render `model` into a `w * h` RGBA8 buffer as the PSX GPU composes it:
/// the opaque prims first, then the semi-transparent ones (the TMD
/// group's ABE bit) far to near, each blending by its texpage's ABR mode.
/// A textured semi-transparent prim blends only its texels whose STP bit
/// (bit 15) is set and draws the rest opaque; an untextured one blends
/// whole. A blended pixel over an empty one blends over `backdrop`, the
/// colour the frame is shown on, so the image stays transparent only where
/// nothing at all is drawn.
pub fn render_on(
    model: &Model,
    vram: &Vram,
    cam: Camera,
    shading: Shading,
    w: usize,
    h: usize,
    backdrop: [u8; 3],
) -> Vec<u8> {
    // Transparent where nothing is drawn: the view paints its backdrop
    // (`Palette::stage`) under the image, so it follows the theme.
    let mut rgba = vec![0u8; w * h * 4];
    if w == 0 || h == 0 {
        return rgba;
    }
    let near = model.radius * 0.01;

    let project = |p: [f32; 3]| project_point(model, cam, w, h, p);
    let screen: Vec<[f32; 3]> = model.positions.iter().map(|&p| project(p)).collect();
    if shading == Shading::Wireframe {
        for tri in model.indices.as_chunks::<3>().0 {
            let s = tri.map(|k| screen.get(k as usize).copied());
            let [Some(a), Some(b), Some(c)] = s else {
                continue;
            };
            if [a, b, c].iter().any(|p| p[2] < near) {
                continue;
            }
            for (p, q) in [(a, b), (b, c), (c, a)] {
                draw_edge(&mut rgba, w, h, p, q);
            }
        }
        return rgba;
    }
    let rows = band_rows(h);
    rgba.par_chunks_mut(rows * w * 4)
        .enumerate()
        .for_each(|(n, rgba)| {
            let mut depth = vec![f32::INFINITY; rgba.len() / 4];
            Frame {
                model,
                vram,
                cam,
                shading,
                w,
                h,
                top: n * rows,
                near,
                screen: &screen,
                rgba,
                depth: &mut depth,
                backdrop,
            }
            .run();
        });
    rgba
}

/// How many rows one band of a `h`-row frame has: the frame is rasterised in
/// full-width bands in parallel, a few to each worker, so a band the model
/// crowds into does not hold the rest up. Each band draws every triangle that
/// reaches it in the frame's order, so the picture does not depend on them.
fn band_rows(h: usize) -> usize {
    h.div_ceil(rayon::current_num_threads() * 4).max(8)
}

/// One band of a frame being rasterised: the inputs, and the band's rows of
/// the colour and depth buffers both passes write.
struct Frame<'a> {
    model: &'a Model,
    vram: &'a Vram,
    cam: Camera,
    shading: Shading,
    w: usize,
    h: usize,
    /// The band's first row in the frame.
    top: usize,
    near: f32,
    screen: &'a [[f32; 3]],
    rgba: &'a mut [u8],
    depth: &'a mut [f32],
    backdrop: [u8; 3],
}

impl Frame<'_> {
    /// Both passes over the band.
    fn run(mut self) {
        let mut semi = Vec::new();
        for tri in self.model.indices.as_chunks::<3>().0 {
            if self.draw(tri, Pass::Opaque) {
                semi.push(*tri);
            }
        }
        // Far to near by the triangle's mean view depth, as the engine's blend
        // pass orders its prims; a stable sort keeps the mesh order on ties.
        let screen = self.screen;
        let key = |t: &[u32; 3]| -> f32 {
            t.iter()
                .map(|&k| screen.get(k as usize).map_or(0.0, |p| p[2]))
                .sum()
        };
        semi.sort_by(|a, b| key(b).total_cmp(&key(a)));
        for tri in &semi {
            self.draw(tri, Pass::Blend);
        }
    }

    /// Rasterise one triangle in `pass`. Returns whether it is
    /// semi-transparent and still has pixels for the blend pass.
    fn draw(&mut self, tri: &[u32; 3], pass: Pass) -> bool {
        let (model, w, h) = (self.model, self.w, self.h);
        let shading = self.shading;
        let i = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        if i.iter().any(|&k| k >= self.screen.len()) {
            return false;
        }
        let s = [self.screen[i[0]], self.screen[i[1]], self.screen[i[2]]];
        if s.iter().any(|p| p[2] < self.near) {
            return false;
        }
        // Most triangles miss the band: tell those first.
        let end = self.top + self.depth.len() / w;
        let lo = s.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let hi = s.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        if hi.ceil() < self.top as f32 || lo.floor() >= end as f32 {
            return false;
        }
        let area =
            (s[1][0] - s[0][0]) * (s[2][1] - s[0][1]) - (s[2][0] - s[0][0]) * (s[1][1] - s[0][1]);
        if area.abs() < 1e-6 {
            return false;
        }
        let [cba, tsb] = model.cba_tsb.get(i[0]).copied().unwrap_or([0, 0]);
        let textured_prim = model.textured.get(i[0]).copied().unwrap_or(0) != 0;
        let tex = textured_prim && shading == Shading::Textured;
        let semi = semi_mode(tsb);
        // Lit mode samples no texels, so it has no STP bit to read: a
        // semi-transparent prim blends whole, at half strength whatever its
        // mode, so what it covers reads through the viewer aid too.
        let mode = match (semi, shading) {
            (Some(_), Shading::Lit) => Some(0),
            (m, _) => m,
        };
        // A prim with no STP bit to read blends every pixel, so the opaque
        // pass has nothing of it to draw.
        if pass == Pass::Opaque && mode.is_some() && !tex {
            return true;
        }
        let blend_mode = match pass {
            Pass::Blend => match mode {
                Some(m) => Some(m),
                None => return false,
            },
            Pass::Opaque => None,
        };

        let min_x = s
            .iter()
            .map(|p| p[0])
            .fold(f32::MAX, f32::min)
            .floor()
            .max(0.0) as usize;
        let max_x = s
            .iter()
            .map(|p| p[0])
            .fold(f32::MIN, f32::max)
            .ceil()
            .min(w as f32 - 1.0);
        let min_y = (lo.floor().max(0.0) as usize).max(self.top);
        let max_y = hi.ceil().min(h as f32 - 1.0);
        if max_x < 0.0 || max_y < 0.0 {
            return false;
        }
        let (max_x, max_y) = (max_x as usize, (max_y as usize).min(end - 1));

        let lit = if shading == Shading::Lit {
            lit_factor(model, i, self.cam)
        } else {
            1.0
        };
        // Lit mode: a textured prim has no fill of its own, so it shows its
        // modulation colour (neutral 0x80, lifted to read as mid grey).
        let (lit_src, boost) = if textured_prim {
            (&model.modulation, 1.5)
        } else {
            (&model.fill, 1.0)
        };

        let mut deferred = false;
        for y in min_y..=max_y {
            let py = y as f32 + 0.5;
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let w0 = ((s[1][0] - px) * (s[2][1] - py) - (s[2][0] - px) * (s[1][1] - py)) / area;
                let w1 = ((s[2][0] - px) * (s[0][1] - py) - (s[0][0] - px) * (s[2][1] - py)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = w0 * s[0][2] + w1 * s[1][2] + w2 * s[2][2];
                let di = (y - self.top) * w + x;
                if z >= self.depth[di] {
                    continue;
                }
                let lerp3 = |c: &[[u8; 3]]| -> [f32; 3] {
                    let a = c.get(i[0]).copied().unwrap_or([128; 3]);
                    let b = c.get(i[1]).copied().unwrap_or([128; 3]);
                    let d = c.get(i[2]).copied().unwrap_or([128; 3]);
                    [0, 1, 2].map(|k| w0 * a[k] as f32 + w1 * b[k] as f32 + w2 * d[k] as f32)
                };
                let rgb: [f32; 3] = if tex {
                    let uv = |k: usize| model.uvs.get(i[k]).copied().unwrap_or([0, 0]);
                    let u = w0 * uv(0)[0] as f32 + w1 * uv(1)[0] as f32 + w2 * uv(2)[0] as f32;
                    let v = w0 * uv(0)[1] as f32 + w1 * uv(1)[1] as f32 + w2 * uv(2)[1] as f32;
                    let t = texel(self.vram, cba, tsb & 0x1FF, u as usize, v as usize);
                    if t == 0 {
                        // PSX transparent texel.
                        continue;
                    }
                    // Inside a semi-transparent prim the texel's STP bit
                    // picks the pass: set blends, clear draws opaque.
                    let stp = t & 0x8000 != 0;
                    match pass {
                        Pass::Opaque if mode.is_some() && stp => {
                            deferred = true;
                            continue;
                        }
                        Pass::Blend if !stp => continue,
                        _ => {}
                    }
                    let c = bgr555(t);
                    let m = lerp3(&model.modulation);
                    [0, 1, 2].map(|k| c[k] as f32 * m[k] / 128.0)
                } else if shading == Shading::Lit {
                    let c = lerp3(lit_src);
                    [0, 1, 2].map(|k| (c[k] * boost).max(LIT_FLOOR) * lit)
                } else {
                    lerp3(&model.fill)
                };
                let o = di * 4;
                let rgb = match blend_mode {
                    Some(m) => {
                        let under = if self.rgba[o + 3] == 0 {
                            self.backdrop
                        } else {
                            [self.rgba[o], self.rgba[o + 1], self.rgba[o + 2]]
                        };
                        [0, 1, 2].map(|k| blend_channel(m, under[k] as f32, rgb[k]))
                    }
                    None => {
                        self.depth[di] = z;
                        rgb
                    }
                };
                self.rgba[o] = rgb[0].clamp(0.0, 255.0) as u8;
                self.rgba[o + 1] = rgb[1].clamp(0.0, 255.0) as u8;
                self.rgba[o + 2] = rgb[2].clamp(0.0, 255.0) as u8;
                self.rgba[o + 3] = 255;
            }
        }
        deferred
    }
}

/// The viewer light's strength on triangle `i` of the drawn (posed) mesh:
/// its face normal in view space against a light from the upper left.
fn lit_factor(model: &Model, i: [usize; 3], cam: Camera) -> f32 {
    let (sy, cy) = cam.yaw.sin_cos();
    let (sp, cp) = cam.pitch.sin_cos();
    let light = {
        let l = [-0.4f32, -0.7, -0.6];
        let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        [l[0] / n, l[1] / n, l[2] / n]
    };
    let p = [
        model.positions[i[0]],
        model.positions[i[1]],
        model.positions[i[2]],
    ];
    let a = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    let b = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    let n = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    let n = [n[0] / len, n[1] / len, n[2] / len];
    let x1 = n[0] * cy + n[2] * sy;
    let z1 = -n[0] * sy + n[2] * cy;
    let n = [x1, n[1] * cp - z1 * sp, n[1] * sp + z1 * cp];
    let d = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).abs();
    0.35 + 0.65 * d
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fitted model fills its share of the view and no more, whatever its
    /// shape and the view's.
    #[test]
    fn a_fitted_model_fills_the_view_and_stays_inside_it() {
        for size in [[400.0, 10.0, 10.0], [10.0, 400.0, 30.0]] {
            let [x, y, z] = size;
            let positions = vec![[-x, -y, -z], [x, y, z], [x, -y, z], [-x, y, -z]];
            let mut m = Model {
                rest: positions.clone(),
                object_ids: vec![0; 4],
                uvs: vec![[0; 2]; 4],
                cba_tsb: vec![[0; 2]; 4],
                modulation: vec![[0x80; 3]; 4],
                fill: vec![[0; 3]; 4],
                textured: vec![0; 4],
                indices: vec![0, 1, 2],
                positions,
                center: [0.0; 3],
                radius: 1.0,
            };
            m.refit();
            for (w, h) in [(1600, 400), (300, 900)] {
                for slide in [false, true] {
                    // A place is seen from well above; the ground of a
                    // level view runs away from it.
                    let start = Camera {
                        pitch: if slide { 0.85 } else { 0.2 },
                        ..Camera::default()
                    };
                    let cam = fit(&m, start, w, h, 0.8, slide);
                    let most = m
                        .positions
                        .iter()
                        .map(|&p| {
                            let [x, y, _] = project_point(&m, cam, w, h, p);
                            let (w, h) = (w as f32 * 0.5, h as f32 * 0.5);
                            ((x - w).abs() / w).max((y - h).abs() / h)
                        })
                        .fold(0.0, f32::max);
                    assert!((0.78..=0.801).contains(&most), "{size:?} {w}x{h}: {most}");
                }
            }
        }
    }

    #[test]
    fn empty_model_input_is_rejected() {
        assert!(Model::from_tmd(&[]).is_none());
        assert!(Model::from_tmd(&[0u8; 64]).is_none());
    }

    #[test]
    fn texture_coverage_reads_the_clut_and_the_page_under_the_uvs() {
        // One 4bpp triangle: CLUT at (0, 480), texture page 5 (x 320),
        // UVs 0..=15 (4 VRAM words wide, 16 rows).
        let cba = 480 << 6;
        let tsb = 5;
        let m = Model {
            positions: vec![[0.0; 3]; 3],
            rest: vec![[0.0; 3]; 3],
            object_ids: vec![0; 3],
            uvs: vec![[0, 0], [15, 0], [0, 15]],
            cba_tsb: vec![[cba, tsb]; 3],
            modulation: vec![[0x80; 3]; 3],
            fill: vec![[0; 3]; 3],
            textured: vec![1; 3],
            indices: vec![0, 1, 2],
            center: [0.0; 3],
            radius: 1.0,
        };
        let mut vram = psx_tim::Vram::new();
        assert_eq!(m.texture_coverage(&vram), (0, 1), "nothing uploaded");
        vram.write_clut_row(0, 480, &[0x11; 32]);
        assert_eq!(m.texture_coverage(&vram), (0, 1), "palette, no texels");
        vram.write_block(320, 0, 4, 16, &[0x22; 4 * 2 * 16]);
        assert_eq!(m.texture_coverage(&vram), (1, 1));
        // An untextured triangle is not counted either way.
        let flat = Model {
            textured: vec![0; 3],
            ..m
        };
        assert_eq!(flat.texture_coverage(&psx_tim::Vram::new()), (0, 0));
    }

    /// The default pose looks down on the model from above: on a floor
    /// square under the model (PSX `+Y` is down), the edge nearer the eye
    /// draws lower on screen than the far edge, and the top of the model
    /// sits nearer the eye than its feet.
    #[test]
    fn default_camera_looks_down_from_above() {
        let m = Model {
            positions: Vec::new(),
            rest: Vec::new(),
            object_ids: Vec::new(),
            uvs: Vec::new(),
            cba_tsb: Vec::new(),
            modulation: Vec::new(),
            fill: Vec::new(),
            textured: Vec::new(),
            indices: Vec::new(),
            center: [0.0; 3],
            radius: 100.0,
        };
        let cam = Camera::default();
        assert!(cam.pitch > 0.0);
        let (w, h) = (320, 240);
        // The camera sits toward the yaw-rotated -Z; probe along that axis.
        let (s, c) = cam.yaw.sin_cos();
        let toward_eye = |d: f32| [s * d, 50.0, -c * d];
        let near = project_point(&m, cam, w, h, toward_eye(60.0));
        let far = project_point(&m, cam, w, h, toward_eye(-60.0));
        assert!(near[2] < far[2], "probe axis points at the eye");
        assert!(
            near[1] > far[1],
            "near floor edge below far edge: {near:?} {far:?}"
        );
        let head = project_point(&m, cam, w, h, [0.0, -100.0, 0.0]);
        let feet = project_point(&m, cam, w, h, [0.0, 100.0, 0.0]);
        assert!(head[2] < feet[2], "head nearer the eye than feet");
        assert!(head[1] < feet[1], "head draws above feet");
    }

    fn per3<T: Copy>(a: T, b: T) -> Vec<T> {
        vec![a, a, a, b, b, b]
    }

    /// Two screen-filling triangles facing the camera, the first `far`
    /// behind the second; `fill` and `tsb` per triangle.
    fn stacked(fill: [[u8; 3]; 2], tsb: [u16; 2], textured: u8) -> Model {
        let tri = |z: f32| {
            [
                [-2000.0, -2000.0, z],
                [2000.0, -2000.0, z],
                [0.0, 2000.0, z],
            ]
        };
        let mut positions = tri(40.0).to_vec();
        positions.extend(tri(-40.0));
        Model {
            rest: positions.clone(),
            positions,
            object_ids: vec![0; 6],
            uvs: vec![[0, 0]; 6],
            cba_tsb: per3([480 << 6, tsb[0]], [480 << 6, tsb[1]]),
            modulation: vec![[0x80; 3]; 6],
            fill: per3(fill[0], fill[1]),
            textured: vec![textured; 6],
            indices: vec![0, 1, 2, 3, 4, 5],
            center: [0.0; 3],
            radius: 100.0,
        }
    }

    const FRONT: Camera = Camera {
        yaw: 0.0,
        pitch: 0.0,
        zoom: 1.0,
        target: [0.0; 3],
    };

    fn centre(rgba: &[u8]) -> [u8; 4] {
        let o = (8 * 16 + 8) * 4;
        [rgba[o], rgba[o + 1], rgba[o + 2], rgba[o + 3]]
    }

    #[test]
    fn a_semi_transparent_prim_blends_by_its_abr_mode() {
        let semi = |abr: u16| legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT | (abr << 5);
        let vram = Vram::new();
        let draw = |tsb_front: u16| {
            let m = stacked([[200, 40, 0], [40, 100, 200]], [0, tsb_front], 0);
            centre(&render(&m, &vram, FRONT, Shading::Textured, 16, 16))
        };
        // Opaque: the near prim covers the far one.
        assert_eq!(draw(0), [40, 100, 200, 255]);
        // ABR 0 averages, 1 adds, 2 subtracts, 3 adds a quarter.
        assert_eq!(draw(semi(0)), [120, 70, 100, 255]);
        assert_eq!(draw(semi(1)), [240, 140, 200, 255]);
        assert_eq!(draw(semi(2)), [160, 0, 0, 255]);
        assert_eq!(draw(semi(3)), [210, 65, 50, 255]);
        // Over nothing it blends onto the backdrop the view names.
        let lone = stacked([[0; 3], [40, 100, 200]], [0, semi(0)], 0);
        let lone = Model {
            indices: vec![3, 4, 5],
            ..lone
        };
        let px = centre(&render_on(
            &lone,
            &vram,
            FRONT,
            Shading::Textured,
            16,
            16,
            [100, 100, 100],
        ));
        assert_eq!(px, [70, 100, 150, 255]);
        // Drawn first in the mesh but nearer the eye, a semi prim still
        // blends over the opaque prim behind it (the blend pass runs last).
        let mut m = stacked([[200, 40, 0], [40, 100, 200]], [0, semi(0)], 0);
        m.indices = vec![3, 4, 5, 0, 1, 2];
        assert_eq!(
            centre(&render(&m, &vram, FRONT, Shading::Textured, 16, 16)),
            [120, 70, 100, 255]
        );
    }

    /// Inside a textured semi-transparent prim only the texels with the STP
    /// bit blend; the rest draw opaque, as the PSX GPU does.
    #[test]
    fn a_textured_semi_prim_blends_only_its_stp_texels() {
        let semi0 = legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT | 2 << 7 | 5;
        let tex = |word: u16| {
            // 15-bit page 5 (x 320): every texel the prims sample is `word`.
            let mut vram = Vram::new();
            vram.write_block(320, 0, 1, 1, &word.to_le_bytes());
            let mut m = stacked([[0; 3]; 2], [5 | 2 << 7, semi0], 1);
            // The far prim is untextured red, the near one textured.
            m.textured[..3].fill(0);
            m.fill[..3].fill([248, 0, 0]);
            centre(&render(&m, &vram, FRONT, Shading::Textured, 16, 16))
        };
        // Blue texel without STP: opaque (the interpolated neutral colour
        // word lands a hair under 0x80).
        assert_eq!(tex(0x7C00), [0, 0, 254, 255]);
        // The same texel with STP: averaged with the red behind it.
        assert_eq!(tex(0xFC00), [123, 0, 127, 255]);
    }

    #[test]
    fn bgr555_expands_to_full_range() {
        assert_eq!(bgr555(0x7FFF), [255, 255, 255]);
        assert_eq!(bgr555(0x001F), [255, 0, 0]);
        assert_eq!(bgr555(0x7C00), [0, 0, 255]);
    }

    #[test]
    fn a_slide_moves_the_ground_with_the_pointer_and_stays_over_the_model() {
        let m = Model::from_mesh(
            legaia_tmd::mesh::VramMesh {
                positions: vec![
                    [-500.0, 0.0, -500.0],
                    [500.0, 0.0, -500.0],
                    [0.0, 0.0, 500.0],
                ],
                indices: vec![0, 1, 2],
                ..Default::default()
            },
            Vec::new(),
            None,
        )
        .unwrap();
        let mut cam = Camera {
            yaw: 0.4,
            pitch: 1.2,
            ..Camera::default()
        };
        let at = |cam| project_point(&m, cam, 400, 400, m.center);
        let before = at(cam);
        cam.slide(30.0, 20.0, 400.0, m.radius);
        let after = at(cam);
        assert!((after[0] - before[0] - 30.0).abs() < 3.0, "{after:?}");
        assert!((after[1] - before[1] - 20.0).abs() < 3.0, "{after:?}");
        cam.slide(1e6, 1e6, 400.0, m.radius);
        assert!(cam.target.iter().all(|t| t.abs() <= m.radius));
    }
}

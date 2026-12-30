//! The opt-in battle frame cost's host half: price the frame this redraw
//! draws on the GPU model (`legaia_engine_system::gpu_draw_cost`) and hand
//! the wait to the world, whose next battle pass takes the larger of it and
//! its CPU term (`WorldToggles::battle_gpu_cost_step`,
//! `World::note_drawn_table_cost`).
//!
//! What is priced: every textured and untextured scene draw through its own
//! view-projection and NCLIP word (the meshes' CPU copies,
//! `Renderer::set_keep_cpu_meshes`), and every screen primitive as a quad
//! packet. The text and sprite overlays (the HUD's panels and digits) are not.

use super::super::*;
use legaia_engine_system::gpu_draw_cost::{self as gc, Faces, MeshStreams, PolyKind, TableCost};

/// `LEGAIA_DIAG_GPU_COST=<path>`: the per-frame cost log, priced whether or
/// not the frame step reads it. Read once.
pub(in crate::window) fn gpu_cost_diag_path() -> Option<&'static std::path::Path> {
    static PATH: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    PATH.get_or_init(|| std::env::var_os("LEGAIA_DIAG_GPU_COST").map(Into::into))
        .as_deref()
}

/// The faces a draw keeps under its per-draw NCLIP word, else the frame's.
fn faces_of(marks: &[(usize, u32)], i: usize, frame_word: u32) -> Faces {
    let word = marks
        .iter()
        .rev()
        .find(|(k, _)| *k == i)
        .map_or(frame_word, |(_, w)| *w);
    Faces::of_word(word)
}

fn streams(cpu: &legaia_engine_render::MeshCpuCopy) -> MeshStreams<'_> {
    MeshStreams {
        positions: &cpu.positions,
        words: &cpu.words,
        colors: &cpu.colors,
        indices: &cpu.indices,
        textured: cpu.textured,
        uvs: &cpu.uvs,
    }
}

/// The mesh draws' part of a frame's table of `ot_len` buckets. `nclip`
/// holds the textured and the untextured draws' winding words, and `stage` is
/// the battle stage's textured and untextured meshes, whose faces the leaves
/// test against the display before they link.
pub(super) fn price_scene_draws(
    draws: &[SceneDraw<'_>],
    color_draws: &[ColorSceneDraw<'_>],
    nclip: [&[(usize, u32)]; 2],
    frame_word: u32,
    ot_len: u32,
    skip: (&[usize], &[usize]),
    stage: [Option<&legaia_engine_render::MeshCpuCopy>; 2],
) -> TableCost {
    let tested = |cpu: &legaia_engine_render::MeshCpuCopy, i: usize| {
        stage[i].is_some_and(|s| std::ptr::eq(s, cpu))
    };
    let mut cost = if ot_len == gc::BATTLE_OT_LEN {
        TableCost::ordered()
    } else {
        TableCost::new(ot_len)
    };
    for (i, d) in draws.iter().enumerate() {
        if skip.0.contains(&i) {
            continue;
        }
        if let Some(cpu) = d.mesh.cpu_copy() {
            let m = d.mvp.to_cols_array();
            gc::add_tested_mesh_draw(
                &mut cost,
                streams(cpu),
                &m,
                faces_of(nclip[0], i, frame_word),
                tested(cpu, 0),
            );
        }
    }
    for (i, d) in color_draws.iter().enumerate() {
        if skip.1.contains(&i) {
            continue;
        }
        if let Some(cpu) = d.mesh.cpu_copy() {
            let m = d.mvp.to_cols_array();
            gc::add_tested_mesh_draw(
                &mut cost,
                streams(cpu),
                &m,
                faces_of(nclip[1], i, frame_word),
                tested(cpu, 1),
            );
        }
    }
    cost
}

/// The screen primitives' part: each a four-corner packet in the display's
/// own coordinates. PROT 0920's streaks (`rain`) are one line packet each,
/// where the primitives hold a quad for every run of pixels a line lights.
pub(super) fn price_screen_prims(
    cost: &mut TableCost,
    prims: [&[legaia_render_kernels::screen_prim::ScreenPrim]; 2],
    rain: &[legaia_render_kernels::cast_rain::RainLine],
) {
    use legaia_render_kernels::cast_rain::RAIN_OT;
    use legaia_render_kernels::screen_prim::ScreenPrim;
    cost.link_at(0);
    for l in rain {
        let p = |(x, y): (i16, i16)| [i32::from(x), i32::from(y)];
        cost.add_line(p(l.head), p(l.tail));
    }
    for p in prims.into_iter().flatten() {
        if !rain.is_empty() && matches!(p, ScreenPrim::Flat(q) if q.ot_index == RAIN_OT) {
            continue;
        }
        let (shaded, textured, semi) = match p {
            ScreenPrim::Textured(q) => (q.gouraud.is_some(), true, q.semi_transparent),
            ScreenPrim::Flat(q) => (q.gouraud.is_some(), false, q.semi_transparent),
        };
        let v = p.corners().map(|(x, y)| [i32::from(x), i32::from(y)]);
        cost.add_quad(
            v,
            PolyKind {
                quad: true,
                shaded,
                textured,
                semi,
            },
        );
    }
}

impl PlayWindowApp {
    /// Whether this redraw prices its frame: a battle frame for the world's
    /// frame step (`WorldToggles::battle_gpu_cost_step`) or for the
    /// diagnostic alone ([`gpu_cost_diag_path`]), a field or cutscene frame
    /// for the opt-in field step (`WorldToggles::field_gpu_cost_step`).
    pub(super) fn gpu_cost_pricing(&self) -> bool {
        let w = &self.session.host.world;
        if w.mode == SceneMode::Battle {
            w.toggles.battle_gpu_cost_step
                || w.toggles.battle_mednafen_gpu_wait()
                || (w.toggles.battle_poly_frame_cost && w.toggles.battle_poly_window_count)
                || gpu_cost_diag_path().is_some()
        } else {
            w.field_frame_priced_mode()
                && (w.toggles.field_gpu_cost_step || gpu_cost_diag_path().is_some())
        }
    }

    /// The ordering table's bucket count the priced frame walks
    /// (`0x1F8003A6`): `4096` in every battle state, `2048` in every field
    /// one.
    pub(super) fn gpu_cost_ot_len(&self) -> u32 {
        if self.session.host.world.mode == SceneMode::Battle {
            gc::BATTLE_OT_LEN
        } else {
            gc::FIELD_OT_LEN
        }
    }

    /// Hand the priced frame to the world. `LEGAIA_DIAG_GPU_COST=<path>`
    /// appends a row a frame: the tick, the battle frame, action state, module
    /// phase and frame step, the draw and DMA hblanks and the polygons, beside
    /// a retail `gpu.csv`'s `draw` / `dma` / `polys`, and the census by class;
    /// last, `med`, the whole wait on mednafen's rules (a mednafen film's
    /// `med_drawn`).
    pub(super) fn note_battle_gpu_cost(&mut self, mut cost: TableCost) {
        cost.settle();
        let (draw, dma) = cost.hblanks();
        let med = cost.med.hblanks().0;
        if let Some(path) = gpu_cost_diag_path() {
            use std::io::Write;
            let new = !path.exists();
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                if new {
                    let _ = writeln!(
                        f,
                        "tick,frame,state,phase,step,draw,dma,polys,census,stage,grid,bodies,ghosts,shadows,effects,sprites,trails,med"
                    );
                }
                let w = &self.session.host.world;
                let c = self.session.host.battle_link_last;
                let _ = writeln!(
                    f,
                    "{},{},{},{},{},{draw:.1},{dma:.1},{},{},{},{},{},{},{},{},{},{},{med:.1}",
                    self.tick_no,
                    w.battle_frame_id(),
                    w.battle_ctx.action_state,
                    w.casting.module_phase,
                    w.battle.frame_clock.step,
                    cost.polys,
                    c.total(),
                    c.stage,
                    c.grid,
                    c.bodies,
                    c.ghosts,
                    c.shadows,
                    c.effects,
                    c.sprites,
                    c.trails
                );
            }
        }
        // Stored either way; the next pass reads it only under the toggle.
        let w = &self.session.host.world;
        let timing = if w.mode == SceneMode::Battle && w.toggles.battle_mednafen_gpu_wait() {
            legaia_engine_system::gpu_draw_cost::GpuTiming::Mednafen
        } else {
            w.toggles.gpu_cost_timing
        };
        self.session
            .host
            .world
            .note_drawn_table_cost(cost.total_hblanks_for(timing));
        self.session.host.world.note_drawn_polys(cost.polys);
    }
}

/// `LEGAIA_DIAG_BATTLE_PRIMS=<path>`: the battle frame's primitives, one
/// packet per line (`legaia_engine_system::prim_census`), rewritten every
/// battle frame so the file holds the captured one. Read once.
pub(in crate::window) fn battle_prims_diag_path() -> Option<&'static std::path::Path> {
    static PATH: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    PATH.get_or_init(|| std::env::var_os("LEGAIA_DIAG_BATTLE_PRIMS").map(Into::into))
        .as_deref()
}

/// `LEGAIA_DIAG_PRIMS_ANY_MODE=1`: write the census on field, overworld and
/// minigame frames too, for a field state's table (`ot-census-diff.py`). The
/// rows' `ot` stays the battle leaf's bucket; a field reader pairs on page,
/// CLUT and corners. Read once.
pub(in crate::window) fn prims_diag_any_mode() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LEGAIA_DIAG_PRIMS_ANY_MODE").is_some())
}

/// The field layers' draw watermarks of the frame being built, for the census
/// header under [`prims_diag_any_mode`]: `(layer, textured draws, colour
/// draws)` after each layer pushed.
pub(in crate::window) static LAYER_MARKS: std::sync::Mutex<Vec<(&'static str, usize, usize)>> =
    std::sync::Mutex::new(Vec::new());

/// Note a layer's end in [`LAYER_MARKS`] (a census frame only).
pub(in crate::window) fn note_layer(name: &'static str, textured: usize, color: usize) {
    if prims_diag_any_mode()
        && let Ok(mut m) = LAYER_MARKS.lock()
    {
        if name == "start" {
            m.clear();
        }
        m.push((name, textured, color));
    }
}

/// Whether this battle frame's census is written: always, unless
/// `LEGAIA_DIAG_BATTLE_PRIMS_TICKS=<tick>,..` names the ticks to keep.
/// Read once.
pub(in crate::window) fn battle_prims_diag_tick(tick: u64) -> bool {
    static TICKS: std::sync::OnceLock<Option<Vec<u64>>> = std::sync::OnceLock::new();
    TICKS
        .get_or_init(|| {
            std::env::var("LEGAIA_DIAG_BATTLE_PRIMS_TICKS")
                .ok()
                .map(|v| v.split(',').filter_map(|t| t.trim().parse().ok()).collect())
        })
        .as_ref()
        .is_none_or(|ticks| ticks.contains(&tick))
}

/// The census file of one battle frame: the path, with a `{tick}` in it
/// replaced by the frame's tick, so a film keeps one file a frame.
pub(in crate::window) fn battle_prims_diag_file(
    path: &std::path::Path,
    tick: u64,
) -> std::path::PathBuf {
    let s = path.to_string_lossy();
    if s.contains("{tick}") {
        s.replace("{tick}", &format!("{tick:05}")).into()
    } else {
        path.to_path_buf()
    }
}

/// The battle table entry the renderer links a primitive at, for the census:
/// its corners' floored `SZ` averaged (`prim_near_reject::corner_sz`).
fn battle_entry(row: [f32; 4], corners: &[[f32; 3]]) -> u32 {
    use legaia_render_kernels::prim_near_reject as near;
    let sz: Vec<i32> = corners
        .iter()
        .map(|&c| near::corner_sz(row, c, 1.0))
        .collect();
    near::ot_entry_sz(&sz, false, near::BATTLE_SHIFT_DEFAULT) as u32
}

/// What one pass of the frame holds for the primitive census: its draws,
/// their NCLIP and `DRAW_ORDER_*` marks, the index the effect draws start
/// at, and the backdrop's mesh.
pub(super) struct CensusPass<'d, 'm, D> {
    pub draws: &'d [D],
    pub nclip: &'d [(usize, u32)],
    pub order: &'d [(usize, u8)],
    pub fx_start: usize,
    pub stage: Option<&'m legaia_engine_render::MeshCpuCopy>,
    pub cpu: fn(&D) -> Option<&legaia_engine_render::MeshCpuCopy>,
    pub mvp: fn(&D) -> [f32; 16],
}

impl<D> CensusPass<'_, '_, D> {
    fn rows<'a>(
        &'a self,
        pass: &'static str,
        frame_word: u32,
    ) -> impl Iterator<Item = legaia_engine_system::prim_census::MeshDraw<'a>> + 'a {
        self.draws.iter().enumerate().filter_map(move |(i, d)| {
            let cpu = (self.cpu)(d)?;
            let class = if self.stage.is_some_and(|s| std::ptr::eq(s, cpu)) {
                "stage"
            } else if i >= self.fx_start {
                "fx"
            } else {
                "scene"
            };
            Some(legaia_engine_system::prim_census::MeshDraw {
                streams: streams(cpu),
                mvp: (self.mvp)(d),
                faces: faces_of(self.nclip, i, frame_word),
                pass,
                draw: i,
                class,
                entry: Some(battle_entry),
                order: self
                    .order
                    .iter()
                    .rev()
                    .find(|(k, _)| *k == i)
                    .map_or(0, |(_, w)| *w),
            })
        })
    }
}

/// The mesh half of the census: every textured then every untextured draw.
pub(super) fn battle_prim_census_meshes(
    tex: CensusPass<'_, '_, SceneDraw<'_>>,
    color: CensusPass<'_, '_, ColorSceneDraw<'_>>,
    frame_word: u32,
) -> String {
    legaia_engine_system::prim_census::prims_jsonl(
        tex.rows("tex", frame_word)
            .chain(color.rows("color", frame_word)),
        &[],
        320.0,
        240.0,
    )
}

/// The screen half of the census, appended to `out`.
pub(super) fn battle_prim_census_screen(
    out: &mut String,
    prims: &[&[legaia_render_kernels::screen_prim::ScreenPrim]],
) {
    use legaia_render_kernels::screen_prim::ScreenPrim;
    // A scene-sorted primitive's own entry (sixteen view units deep), the
    // overlay's slot for any other.
    let entry =
        |p: &ScreenPrim, slot: u32| p.scene_key().map_or(slot, |key| (key / 16.0).ceil() as u32);
    let rows: Vec<_> = prims
        .iter()
        .flat_map(|p| p.iter())
        .map(|p| match p {
            ScreenPrim::Textured(q) => legaia_engine_system::prim_census::ScreenRow {
                xy: q.xy,
                textured: true,
                clut: q.clut,
                tpage: q.tpage,
                semi: q.semi_transparent,
                gouraud: q.gouraud.is_some(),
                color: {
                    let c = q.gouraud.map_or(q.color, |g| g[0]);
                    [c as u8, (c >> 8) as u8, (c >> 16) as u8]
                },
                ot: entry(p, q.ot_index),
            },
            ScreenPrim::Flat(q) => legaia_engine_system::prim_census::ScreenRow {
                xy: q.xy,
                textured: false,
                clut: 0,
                tpage: u16::from(q.abr_mode & 3) << 5,
                semi: q.semi_transparent,
                gouraud: q.gouraud.is_some(),
                color: {
                    let c = q.gouraud.map_or(q.color, |g| g[0]);
                    [c[0], c[1], c[2]]
                },
                ot: entry(p, q.ot_index),
            },
        })
        .collect();
    out.push_str(&legaia_engine_system::prim_census::prims_jsonl(
        std::iter::empty(),
        &rows,
        320.0,
        240.0,
    ));
}

//! `asset-viewer battle-scene` boots a battle scene driven by the
//! engine-vm battle-action state machine and renders the assembled party +
//! monster meshes under the orbit camera with a live SM HUD.

use crate::cli::Bundle;
use crate::mesh_bounds::{WorldActorMesh, mesh_aabb};
use crate::pad_keymap::keymap_pad;
use anyhow::{Context, Result};
use glam::{Mat4, Vec3};
use legaia_engine_render::{
    RenderTarget, Scene as RenderScene, SceneDraw, TextOverlay, UploadedFontAtlas, UploadedVram,
    window::{EngineWindow, orbit_camera_mvp},
};
use legaia_engine_scene::scene::ProtIndex;
use legaia_engine_system::input::{InputState, PadButton};
use legaia_engine_ui::{TextDraw, text_draws_for};
use legaia_font::Font;
use psx_tim::Vram;
use std::path::Path;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::WindowId;

/// Boot a battle scene driven by the engine-vm battle-action state machine.
///
/// Loads the party's and four monsters' battle bodies, builds a `World` in
/// `SceneMode::Battle` with 3 party + 4 monster slots, queues the supplied action ID, and ticks
/// the world per frame. HUD shows: current `ActionState` (decoded into
/// the human-readable variant name), queued action, per-slot liveness,
/// and any battle-end cause emitted by the SM.
///
/// Inputs:
///  - Triangle: cycle queued_action through 0..=5 (Tactical / Item /
///    Magic / Attack / Spirit / Run).
///  - Cross: re-trigger the SM by writing `ActionState::Begin` into the
///    ctx (useful when the SM lands in a Stay-forever state).
///  - Esc: quit.
pub(crate) fn run_battle_scene(extracted_root: &Path, queued_action: u8) -> Result<()> {
    use legaia_engine_core::world::World;
    use legaia_engine_mode::mode::SceneMode;

    let prot_path = extracted_root.join("PROT.DAT");
    if !prot_path.exists() {
        anyhow::bail!(
            "missing {} (run legaia-extract first, or point --extracted-root at its output folder)",
            prot_path.display()
        );
    }
    let font = Font::load_from_extracted(extracted_root).with_context(|| {
        format!(
            "load extracted font under {} (run `legaia-extract` - it writes extracted/font/ - or `font-extract --disc <bin>`)",
            extracted_root.display()
        )
    })?;
    let bundle_dirs = Bundle::Battle.dirs(extracted_root);
    let bundle_dirs_ref: Vec<&Path> = bundle_dirs.iter().map(|p| p.as_path()).collect();
    let (mut vram, tim_count) = legaia_tmd::vram_targeted::build_vram_from_dirs(&bundle_dirs_ref);
    log::info!(
        "battle bundle: {} TIM(s) across {} dir(s)",
        tim_count,
        bundle_dirs.len()
    );
    let index = ProtIndex::open_extracted(extracted_root)
        .with_context(|| format!("open ProtIndex at {}", extracted_root.display()))?;
    let bodies = load_bodies(&index, &mut vram)?;
    let party = bodies.iter().filter(|b| b.party).count() as u8;
    let monsters = bodies.len() as u8 - party;
    let actor_count = bodies.len();
    log::info!("battle scene: {party} party + {monsters} monster bodies");

    let mut world = World::default();
    world.enter_battle(party, monsters);
    let _ = SceneMode::Battle; // import kept stable for readers
    // Queue the requested action - enter_battle seeded action_state at Begin.
    world.battle_ctx.queued_action = queued_action;

    let event_loop =
        legaia_app_theme::startup_guard::guarded(EventLoop::new).context("create event loop")?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = BattleSceneApp {
        title: format!("Battle scene - {actor_count} actors, queued_action={queued_action}"),
        actor_count,
        win: EngineWindow::new(),
        font,
        font_atlas: None,
        vram_cpu: Some(vram),
        uploaded_vram: None,
        bodies,
        meshes: Vec::new(),
        seats: world.actors[..actor_count]
            .iter()
            .map(|a| (a.move_state.world_x, a.move_state.world_z))
            .collect(),
        world,
        // Set from the seated bodies once they are uploaded.
        scene_aabb: ([-1.0; 3], [1.0; 3]),
        input: InputState::new(),
        last_dt_ms: 16,
        battle_stats: BattleSmStats::default(),
        prev_input_pad: 0,
    };
    event_loop.run_app(&mut app).context("event loop")?;
    Ok(())
}

/// The camera's middle turn about the rows, radians: 0 looks along them, a
/// quarter turn stands right behind the party.
const BEHIND_PARTY: f32 = 1.4;
/// How far the camera sways either way, radians.
const SWAY: f32 = 0.15;

/// The party the demo seats: Vahn, Noa and Gala, by roster slot.
const PARTY: usize = 3;
/// The monsters the demo seats: as many as the row has places of their own
/// for (a fifth stands on the fourth's).
const MONSTERS: usize = 4;
/// The monster stat archive's extraction entry.
const MONSTER_ARCHIVE_ENTRY: u32 = 867;

/// One combatant's mesh in its opening pose, textured from the VRAM band its
/// seat owns.
struct Body {
    party: bool,
    mesh: legaia_tmd::mesh::VramMesh,
}

/// The bodies as the battle loader builds them, party first: each member
/// assembled from their player file with nothing equipped, then the first
/// monsters of the stat archive that decode. Their textures go into `vram`.
///
/// The bundle's `tmd_scan` folders hold no combatant: `0871` is the
/// effect-model library and `0874` the field heads. A party body is spliced
/// from compressed sections and a monster's sits in a compressed archive
/// slot, so neither is a loose TMD a scan finds.
fn load_bodies(index: &ProtIndex, vram: &mut Vram) -> Result<Vec<Body>> {
    use legaia_actor_formats::monster_archive;
    use legaia_engine_battle::battle_attach_swap::mask_tmd;
    use legaia_engine_battle::battle_party_form::{PartyFormSources, build_party_battle_form};
    use legaia_engine_core::battle_party_form::ProtFormDisc;
    use legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot;

    let mut bodies = Vec::with_capacity(PARTY + MONSTERS);
    let disc = ProtFormDisc(index);
    let sources = PartyFormSources::load(&disc).context("load the battle party sources")?;
    for slot in 0..PARTY {
        let Some(form) = build_party_battle_form(&disc, &sources, vram, slot, slot, &[0; 5]) else {
            log::warn!("battle scene: no body for party slot {slot}");
            continue;
        };
        // The assembly holds a piece's equipped variants too; the table names
        // the ones the opening pose draws.
        let drawn = form
            .model_table
            .as_ref()
            .map(|t| mask_tmd(&form.tmd, &t.drawn_objects(usize::from(t.idle_parts))));
        let tmd = drawn.as_ref().unwrap_or(&form.tmd);
        bodies.push(Body {
            party: true,
            mesh: tmd_to_vram_mesh_posed_rot(tmd, &form.tmd_bytes, &form.rest_pose),
        });
    }

    let archive = index
        .entry_bytes(MONSTER_ARCHIVE_ENTRY)
        .context("read the monster archive")?;
    let mut seat = 0;
    for id in 1..=monster_archive::slot_count(&archive) as u16 {
        if seat == MONSTERS {
            break;
        }
        let Ok(Some(monster)) = monster_archive::mesh(&archive, id) else {
            continue;
        };
        let (Ok(tmd), Ok(Some(idle))) = (
            legaia_tmd::parse(monster.tmd_bytes()),
            monster_archive::idle_animation(&archive, id),
        ) else {
            continue;
        };
        // Seats the texture; the mesh it returns is unposed, so only its
        // relocated texture words are kept.
        let Some(placed) = monster.battle_render_mesh(seat as u8, vram) else {
            continue;
        };
        let pose: Vec<_> = idle
            .frame(0)
            .unwrap_or_default()
            .iter()
            .map(|p| ([p.tx, p.ty, p.tz], [p.rx as i16, p.ry as i16, p.rz as i16]))
            .collect();
        let mut mesh = tmd_to_vram_mesh_posed_rot(&tmd, monster.tmd_bytes(), &pose);
        if mesh.indices.is_empty() || mesh.cba_tsb.len() != placed.cba_tsb.len() {
            continue;
        }
        mesh.cba_tsb = placed.cba_tsb;
        bodies.push(Body { party: false, mesh });
        seat += 1;
    }
    if bodies.is_empty() {
        anyhow::bail!("no combatant decodes from PROT.DAT");
    }
    Ok(bodies)
}

/// Per-frame battle-action StepOutcome counts + last cause for HUD.
#[derive(Default, Clone)]
struct BattleSmStats {
    stay: u64,
    transition: u64,
    complete: u64,
    unknown: u64,
    last_state_byte: u8,
    last_to_state_byte: u8,
    last_complete_cause: Option<legaia_engine_battle_vm::battle_action::BattleEndCause>,
}

/// Battle-mode viewer state. Shape mirrors `FieldApp` minus the per-record
/// cycle bookkeeping (battles are a single state machine, not a record
/// sequence).
struct BattleSceneApp {
    title: String,
    actor_count: usize,
    win: EngineWindow,
    font: Font,
    font_atlas: Option<UploadedFontAtlas>,
    vram_cpu: Option<Vram>,
    uploaded_vram: Option<UploadedVram>,
    bodies: Vec<Body>,
    meshes: Vec<WorldActorMesh>,
    world: legaia_engine_core::world::World,
    /// Where each fighter stands between actions, `(x, z)`.
    seats: Vec<(i16, i16)>,
    scene_aabb: ([f32; 3], [f32; 3]),
    input: InputState,
    last_dt_ms: u32,
    battle_stats: BattleSmStats,
    /// Pad-mask snapshot from the previous tick - used for edge-trigger
    /// detection on Triangle / Cross.
    prev_input_pad: u16,
}

impl BattleSceneApp {
    fn upload_assets(&mut self) {
        let Some(r) = self.win.renderer.as_ref() else {
            return;
        };
        for body in &self.bodies {
            let m = &body.mesh;
            let (aabb_lo, aabb_hi) = mesh_aabb(&m.positions);
            match r.upload_vram_mesh(
                &m.positions,
                &m.uvs,
                &m.cba_tsb,
                &m.normals,
                &m.colors,
                &m.indices,
            ) {
                Ok(mesh) => self.meshes.push(WorldActorMesh {
                    mesh,
                    aabb_lo,
                    aabb_hi,
                }),
                Err(e) => {
                    log::error!("battle body upload: {e}");
                    return;
                }
            }
        }
        // Frame what stands on the field: every body's bounds at its seat, a
        // body's facing taking its widest side either way.
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (m, a) in self.meshes.iter().zip(&self.world.actors) {
            let at = [
                f32::from(a.move_state.world_x),
                f32::from(a.move_state.world_y),
                f32::from(a.move_state.world_z),
            ];
            let side = [0, 2]
                .iter()
                .flat_map(|&i| [m.aabb_lo[i].abs(), m.aabb_hi[i].abs()])
                .fold(0.0, f32::max);
            for i in 0..3 {
                let (a, b) = if i == 1 {
                    (m.aabb_lo[1], m.aabb_hi[1])
                } else {
                    (-side, side)
                };
                lo[i] = lo[i].min(at[i] + a);
                hi[i] = hi[i].max(at[i] + b);
            }
        }
        if !self.meshes.is_empty() {
            // The orbit camera stands well outside the box's sphere, which a
            // row of standing bodies fills a small part of: come closer.
            for i in 0..3 {
                let (mid, half) = ((lo[i] + hi[i]) * 0.5, (hi[i] - lo[i]) * 0.27);
                (lo[i], hi[i]) = (mid - half, mid + half);
            }
            self.scene_aabb = (lo, hi);
        }
        if let Some(vram_cpu) = self.vram_cpu.take() {
            match r.upload_vram(&vram_cpu) {
                Ok(v) => self.uploaded_vram = Some(v),
                Err(e) => log::error!("VRAM upload failed: {e:#}"),
            }
        }
        match r.upload_font(&self.font) {
            Ok(a) => self.font_atlas = Some(a),
            Err(e) => log::error!("font atlas upload failed: {e:#}"),
        }
    }

    fn tick_battle_frame(&mut self) {
        use legaia_engine_battle_vm::battle_action::{ActionState, StepOutcome};
        let outcome = self.world.tick();
        match outcome {
            Some(StepOutcome::Stay) => {
                self.battle_stats.stay += 1;
            }
            Some(StepOutcome::Transition { from, to }) => {
                self.battle_stats.transition += 1;
                self.battle_stats.last_state_byte = from;
                self.battle_stats.last_to_state_byte = to;
                // Nothing here plays the walk back a finished action ends
                // with, so the next one starts from the seats: without it
                // every fighter ends up in one heap.
                if to == ActionState::EndOfAction.as_byte() {
                    for (a, &(x, z)) in self.world.actors.iter_mut().zip(&self.seats) {
                        (a.move_state.world_x, a.move_state.world_z) = (x, z);
                    }
                }
            }
            Some(StepOutcome::BattleComplete) => {
                self.battle_stats.complete += 1;
                self.battle_stats.last_complete_cause = self.world.battle.end;
            }
            Some(StepOutcome::UnknownState { state }) => {
                self.battle_stats.unknown += 1;
                self.battle_stats.last_state_byte = state;
            }
            None => {}
        }
    }

    /// Edge-trigger handler: on Triangle press cycle queued_action; on
    /// Cross press re-seed the SM at Begin so we can watch it run again.
    fn handle_edges(&mut self) {
        let pad = self.input.pad();
        let pressed_now = pad & !self.prev_input_pad;
        if pressed_now & PadButton::Triangle.mask() != 0 {
            let next = (self.world.battle_ctx.queued_action + 1) % 6;
            self.world.battle_ctx.queued_action = next;
            log::info!("queued_action -> {next}");
        }
        if pressed_now & PadButton::Cross.mask() != 0 {
            self.world.battle_ctx.action_state =
                legaia_engine_battle_vm::battle_action::ActionState::Begin.as_byte();
            log::info!("re-seeding SM at ActionState::Begin");
        }
        self.prev_input_pad = pad;
    }

    /// The two rows seen over the party's shoulder, the camera swaying a little:
    /// a full orbit spent half its time with one row hidden behind the other.
    fn camera_mvp(&self, aspect: f32) -> Mat4 {
        let turn = BEHIND_PARTY + SWAY * (self.win.elapsed_secs() * 0.4).sin();
        orbit_camera_mvp(
            self.scene_aabb.0,
            self.scene_aabb.1,
            1.0,
            0.45,
            turn,
            aspect,
        ) * Mat4::from_translation(-self.field_offset())
    }

    /// How far the whole field stands from its seats. A battle action moves
    /// every fighter so that its target is the origin; the middle of the
    /// fighters' own offsets is that move, whichever of them is walking.
    fn field_offset(&self) -> Vec3 {
        let mut off: [Vec<i32>; 2] = Default::default();
        for (a, &(x, z)) in self.world.actors.iter().zip(&self.seats) {
            off[0].push(i32::from(a.move_state.world_x) - i32::from(x));
            off[1].push(i32::from(a.move_state.world_z) - i32::from(z));
        }
        let [x, z] = off.map(|mut v| {
            v.sort_unstable();
            v.get(v.len() / 2).copied().unwrap_or(0) as f32
        });
        Vec3::new(x, 0.0, z)
    }

    fn actor_model(&self, slot: usize) -> Mat4 {
        let a = &self.world.actors[slot];
        let pos = Vec3::new(
            a.move_state.world_x as f32,
            a.move_state.world_y as f32,
            a.move_state.world_z as f32,
        );
        // The party faces the monster row and the monsters face back.
        let yaw = f32::from(a.battle.facing_angle & 0xFFF) / 4096.0 * std::f32::consts::TAU;
        Mat4::from_translation(pos)
            * Mat4::from_rotation_y(yaw)
            * Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0))
    }

    fn build_hud(&self) -> Vec<TextDraw> {
        if self.font_atlas.is_none() {
            return Vec::new();
        }
        use legaia_engine_battle_vm::battle_action::ActionState;

        let mut out = Vec::new();
        let white = [1.0, 1.0, 1.0, 1.0];
        let dim = [0.7, 0.85, 1.0, 1.0];
        let warn = [1.0, 0.6, 0.4, 1.0];

        let line1 = format!("battle  actors {}", self.actor_count);
        out.extend(text_draws_for(
            &self.font.layout_ascii(&line1),
            (8, 8),
            white,
        ));
        let fps = 1000u32.checked_div(self.last_dt_ms).unwrap_or(0);
        let line2 = format!(
            "frame {}   {:>3} fps   t {:.1}s",
            self.world.frame,
            fps,
            self.win.elapsed_secs()
        );
        out.extend(text_draws_for(
            &self.font.layout_ascii(&line2),
            (8, 26),
            dim,
        ));

        let state_byte = self.world.battle_ctx.action_state;
        let state_name = ActionState::from_byte(state_byte)
            .map(|s| format!("{s:?}"))
            .unwrap_or_else(|| format!("Unknown(0x{state_byte:02X})"));
        let line3 = format!(
            "state {} (0x{:02X})  queued {}",
            state_name, state_byte, self.world.battle_ctx.queued_action
        );
        out.extend(text_draws_for(
            &self.font.layout_ascii(&line3),
            (8, 44),
            white,
        ));

        let line4 = format!(
            "stay {}  transition {}  complete {}  unknown {}",
            self.battle_stats.stay,
            self.battle_stats.transition,
            self.battle_stats.complete,
            self.battle_stats.unknown,
        );
        let color = if self.battle_stats.unknown > 0 {
            warn
        } else {
            dim
        };
        out.extend(text_draws_for(
            &self.font.layout_ascii(&line4),
            (8, 62),
            color,
        ));

        let mut alive = String::with_capacity(40);
        alive.push_str("alive ");
        for (i, actor) in self.world.actors[..self.actor_count].iter().enumerate() {
            alive.push_str(&format!(
                "{}{} ",
                if i < 3 { 'P' } else { 'M' },
                actor.battle.liveness
            ));
        }
        out.extend(text_draws_for(
            &self.font.layout_ascii(&alive),
            (8, 80),
            dim,
        ));

        if let Some(cause) = self.battle_stats.last_complete_cause {
            let line = format!("battle complete: {cause:?}");
            out.extend(text_draws_for(
                &self.font.layout_ascii(&line),
                (8, 98),
                warn,
            ));
        }

        let surface = self
            .win
            .renderer()
            .map(|r| r.surface_size())
            .unwrap_or((960, 720));
        // Laid out at the font's own size, enlarged at the end.
        let k = crate::text::scale(surface);
        out.extend(text_draws_for(
            &self
                .font
                .layout_ascii("A: next action    Z: run it again    Esc: quit"),
            (8, (surface.1 as i32) / k - 24),
            dim,
        ));
        crate::text::enlarge(out, k)
    }
}

impl ApplicationHandler for BattleSceneApp {
    fn resumed(&mut self, evl: &ActiveEventLoop) {
        if !self.win.open(evl, &self.title) {
            return;
        }
        self.upload_assets();
        self.win.request_redraw();
    }

    fn window_event(&mut self, evl: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => evl.exit(),
            WindowEvent::Resized(size) => self.win.handle_resize(size.width, size.height),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        ..
                    },
                ..
            } => {
                if matches!(code, KeyCode::Escape) && state == ElementState::Pressed {
                    evl.exit();
                    return;
                }
                if let Some(button) = keymap_pad(code) {
                    let mut mask = self.input.pad();
                    if state == ElementState::Pressed {
                        mask |= button.mask();
                    } else {
                        mask &= !button.mask();
                    }
                    self.input.set_pad(mask);
                }
            }
            WindowEvent::RedrawRequested => {
                let dt = self.win.advance_tick(1000);
                let text = self.uploaded_vram.as_ref().zip(self.font_atlas.as_ref());
                let text = text.map(|(vram, atlas)| (&self.font, atlas, vram));
                if crate::loading::waiting(&self.win, &self.title, text) {
                    return;
                }
                self.last_dt_ms = dt.as_millis().min(1000) as u32;
                let target_frames = self.win.drain_ticks(dt, 8);
                self.handle_edges();
                for _ in 0..target_frames {
                    self.tick_battle_frame();
                }
                if let (Some(r), Some(vram), Some(atlas)) = (
                    self.win.renderer.as_ref(),
                    self.uploaded_vram.as_ref(),
                    self.font_atlas.as_ref(),
                ) {
                    let (w, h) = r.surface_size();
                    let aspect = w as f32 / h.max(1) as f32;
                    let cam = self.camera_mvp(aspect);
                    let draws: Vec<SceneDraw<'_>> = self
                        .meshes
                        .iter()
                        .enumerate()
                        .map(|(slot, m)| SceneDraw {
                            mesh: &m.mesh,
                            mvp: cam * self.actor_model(slot),
                            cue: None,
                        })
                        .collect();
                    let hud = self.build_hud();
                    let overlay = TextOverlay {
                        atlas,
                        draws: &hud,
                        blend: &[],
                    };
                    let scene = RenderScene {
                        vram,
                        draws: &draws,
                        color_draws: &[],
                        overlay_lines: None,
                        overlay_sprites: None,
                        overlay_sprites_2: None,
                        overlay_text: Some(&overlay),
                        overlay_chrome: None,
                        clear_color: None,
                    };
                    if let Err(e) = r.render(RenderTarget::Scene(&scene)) {
                        log::error!("render error: {e:#}");
                    }
                }
                self.win.request_redraw();
            }
            _ => {}
        }
    }
}

//! Extracted from `window.rs` (mechanical split; behavior-preserving).

use super::*;
use legaia_engine_world_views::minigame_caption::WorldMinigameCaption;

#[path = "minigames/baka_fighter.rs"]
mod baka_fighter;
#[path = "minigames/dance.rs"]
pub(super) mod dance;
#[path = "minigames/fishing.rs"]
mod fishing;
#[path = "minigames/muscle_dome.rs"]
mod muscle_dome;
#[path = "minigames/slot_machine.rs"]
mod slot_machine;

/// The vertex streams a posed surface mesh was last uploaded from: equal
/// streams mean the GPU buffers already hold this frame's mesh.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct MeshKey {
    pub(super) positions: Vec<[f32; 3]>,
    pub(super) uvs: Vec<[u8; 2]>,
    pub(super) cba_tsb: Vec<[u16; 2]>,
    pub(super) colors: Vec<[u8; 3]>,
    pub(super) flat_rgba: Vec<u8>,
    pub(super) textured_indices: Vec<u32>,
    pub(super) untextured_indices: Vec<u32>,
}

/// The Baka duel surface on the GPU: the duel VRAM (re-uploaded when the
/// engine's surface generation moves - a rung seats a new opponent) and this
/// frame's posed meshes, the textured and untextured halves of the one
/// buffer set `BakaDuelScene` builds.
pub(super) struct BakaDuelGpu {
    pub(super) generation: u32,
    pub(super) vram: UploadedVram,
    /// The surface's draws, in the order retail links them.
    pub(super) parts: Vec<VenuePart>,
    /// The surface camera's `vp_raw` for this frame's aspect
    /// (`DuelCamera` for the duel, `DomeCamera` for the dome).
    pub(super) mvp: Mat4,
}

pub(super) use legaia_engine_minigame_scenes::venue_link::{VenueLink, VenueRunSpan};

/// One draw of a minigame surface: the textured and untextured halves of a
/// run of its triangles.
pub(super) struct VenuePart {
    pub(super) link: VenueLink,
    /// The back faces do not draw (`VenueRunSpan::both_sides` down).
    pub(super) culled: bool,
    pub(super) textured: Option<UploadedVramMesh>,
    pub(super) untextured: Option<UploadedColorMesh>,
}

/// A minigame surface's per-vertex streams, as its scene poses them.
pub(super) struct VenueStreams<'a> {
    pub(super) positions: &'a [[f32; 3]],
    pub(super) uvs: &'a [[u8; 2]],
    pub(super) cba_tsb: &'a [[u16; 2]],
    /// Both faces of a sheet modelled twice draw ([`venue_words`]).
    pub(super) keep_twins: bool,
    pub(super) colors: &'a [[u8; 3]],
    pub(super) flat_rgba: &'a [u8],
    /// The ground cells' corners per vertex, or empty.
    pub(super) ground_refs: &'a [[f32; 8]],
    /// The triangles: all of them in link order, then the textured and the
    /// untextured ones.
    pub(super) indices: &'a [u32],
    pub(super) textured_indices: &'a [u32],
    pub(super) untextured_indices: &'a [u32],
}

/// A venue's CBA / TSB words as this frame's look takes them: PSX mode judges
/// every primitive's winding itself, so its words go up without the clean
/// frame's double-sided tag (`venue_link::mark_twins`). `keep_twins` (a
/// `--retail` session) leaves it off too, and draws both faces.
pub(super) fn venue_words<'a>(
    r: &legaia_engine_render::Renderer,
    words: &'a [[u16; 2]],
    keep_twins: bool,
) -> std::borrow::Cow<'a, [[u16; 2]]> {
    if keep_twins || r.psx_mode() {
        words
            .iter()
            .map(|w| legaia_engine_minigame_scenes::venue_link::untagged(*w))
            .collect()
    } else {
        words.into()
    }
}

impl VenueStreams<'_> {
    /// Upload one draw per run of `runs` in PSX mode, where the two halves of
    /// a run carry their primitives' places in the one walk, and one draw of
    /// the lot otherwise (or with no runs). `what` names the surface in a
    /// failure's log line.
    pub(super) fn upload(
        &self,
        r: &legaia_engine_render::Renderer,
        what: &str,
        runs: &[VenueRunSpan],
    ) -> Vec<VenuePart> {
        let all = [VenueRunSpan {
            link: VenueLink::Mean,
            both_sides: true,
            whole: 0..self.indices.len(),
            textured: 0..self.textured_indices.len(),
            untextured: 0..self.untextured_indices.len(),
        }];
        let runs = if r.psx_mode() && !runs.is_empty() {
            runs
        } else {
            &all
        };
        let normals = vec![[0.0f32; 3]; self.positions.len()];
        let fill: Vec<[u8; 3]> = self
            .flat_rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| [c[0], c[1], c[2]])
            .collect();
        let cba_tsb = &venue_words(r, self.cba_tsb, self.keep_twins);
        let blend = legaia_engine_render::psx_blend::blend_words_of_tsb(cba_tsb);
        runs.iter()
            .map(|run| {
                let whole = &self.indices[run.whole.clone()];
                let tex = &self.textured_indices[run.textured.clone()];
                let untex = &self.untextured_indices[run.untextured.clone()];
                let (walk_textured, walk_untextured) = r
                    .psx_mode()
                    .then(|| {
                        legaia_engine_render::LinkWalk::split(
                            self.positions.len(),
                            whole,
                            tex,
                            untex,
                        )
                    })
                    .flatten()
                    .unzip();
                let textured = (!tex.is_empty())
                    .then(|| {
                        r.upload_vram_mesh_with_flat_refs(
                            self.positions,
                            self.uvs,
                            cba_tsb,
                            &normals,
                            self.colors,
                            tex,
                            self.ground_refs,
                            walk_textured,
                        )
                        .map_err(|e| log::warn!("{what}: textured upload failed: {e:#}"))
                        .ok()
                    })
                    .flatten();
                let untextured = (!untex.is_empty())
                    .then(|| {
                        r.upload_color_mesh_linked(
                            self.positions,
                            &fill,
                            untex,
                            &blend,
                            walk_untextured,
                        )
                        .map_err(|e| log::warn!("{what}: untextured upload failed: {e:#}"))
                        .ok()
                    })
                    .flatten();
                VenuePart {
                    link: run.link,
                    culled: !run.both_sides,
                    textured,
                    untextured,
                }
            })
            .collect()
    }
}

/// The dance venue on the GPU: the `other7` hall the dance overlay's entry
/// loads (`legaia_engine_minigame_scenes::dance_venue::DanceVenue`), drawn in place of
/// the walked-in scene for as long as the entry's globals are staged. Its own
/// VRAM (the venue upload plus the HUD page and the five entry face stamps),
/// so the field VRAM is never touched and needs no restore.
pub(super) struct DanceVenueGpu {
    /// The staging generation this copy was built for.
    pub(super) generation: u32,
    /// How the hall's packet colours were staged, which the props' later
    /// bakes reuse.
    pub(super) shade: dance::VenueShade,
    pub(super) vram: UploadedVram,
    /// The CPU copy the hall's ambient tree repaints; re-uploaded when it wrote.
    pub(super) cpu_vram: psx_tim::Vram,
    /// Whether the HUD page reached the venue VRAM.
    pub(super) hud_staged: bool,
    /// The hall's draws, one per record in object-local coordinates under
    /// its own placement ([`VenuePlace`]), then the walk-ground heightfield
    /// (already in world space). Drawn record by record, PSX mode reads each
    /// record's GTE registers back out of its matrix, so a corner floors
    /// where the decoration pass and the actor draw floor it.
    pub(super) hall: Vec<VenueHallRecord>,
    /// The step-marker tiles: the hall's wall panels and stage screens.
    pub(super) markers: Vec<VenueMarkerGpu>,
    /// The hall's animated props (the spotlight beams and their fixtures),
    /// posed on the run's clip clock.
    pub(super) props: Vec<VenuePropGpu>,
    /// The venue the props pose off (its scene ANM bank and meshes).
    pub(super) venue: Option<legaia_engine_minigame_scenes::dance_venue::DanceVenue>,
    /// The floor's body meshes + choreography bank off this venue, handed to
    /// the cast surface when this copy is installed.
    pub(super) cast_assets:
        Option<std::sync::Arc<legaia_engine_minigame_scenes::dance_cast_scene::DanceCastAssets>>,
}

/// One hall record: its bake and this frame's upload of it.
#[derive(Default)]
pub(super) struct VenueHallRecord {
    /// Where the record stands and how it links.
    pub(super) place: VenuePlace,
    /// The textured half.
    pub(super) textured: VenueTexturedBake,
    /// The untextured half.
    pub(super) untextured: VenueColorBake,
    /// The walk ground's cells (`field_ground::flat_refs`) in PSX mode; empty
    /// on every other record.
    pub(super) ground_refs: Vec<[f32; 8]>,
    /// This frame's upload of [`Self::textured`], carrying only the
    /// triangles the PSX GPU draws under the venue camera
    /// (`dance_venue::psx_gpu_visible_indices`), and the index list it holds.
    pub(super) textured_gpu: Option<UploadedVramMesh>,
    pub(super) textured_kept: Option<Vec<u32>>,
    /// The same for [`Self::untextured`].
    pub(super) untextured_gpu: Option<UploadedColorMesh>,
    pub(super) untextured_kept: Option<Vec<u32>>,
}

/// A hall draw's placement as the renderer takes it: its model matrix and
/// its link word.
///
/// Retail draws each record through its own GTE registers: a decoration
/// cell's `RT` is the camera matrix times the record's rotation and its `TR`
/// the record's place less the focus under the eye words (`FUN_801F7088`),
/// a placed object's `TR` its place under the camera's own `TR`
/// (`FUN_8001ADA4`), both floored by `MulMatrix` / `MVMVA`. A bake in world
/// space folds those floors into one `f32` point and puts about one corner in
/// ten a row low (`minigame_dance_retail_go_out`'s stage screen); drawn under
/// its record's matrix, the vertex stage rebuilds the registers whole
/// (`legaia_render_kernels::gte::GteDrawCamera::draw_registers`).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct VenuePlace {
    /// The record's place and q3.12 rotation (`FUN_80026988`), whole units.
    pub(super) psx: Mat4,
    /// [`Self::psx`] with the cross-draw coplanar lift, for the clean
    /// frame's per-pixel depth (the linked frame sorts coplanar draws by
    /// their links instead, as the console does).
    pub(super) clean: Mat4,
    /// The draw's link word: `DRAW_ORDER_FAR_CORNER` for a record with flag
    /// `0x800`, `DRAW_ORDER_CELL` for a decoration cell.
    pub(super) order: u8,
    /// The record (`None` for the heightfield), for the diagnostics.
    pub(super) draw: Option<legaia_engine_minigame_scenes::dance_venue::VenueDraw>,
}

impl VenuePlace {
    /// The placement of `vd` (`VenueDraw::placement`, the kernel the browser
    /// play page draws its hall records under too).
    pub(super) fn of(vd: &legaia_engine_minigame_scenes::dance_venue::VenueDraw) -> Self {
        Self::placed(vd, vd.placement())
    }

    /// The placement of `vd` this frame, turned to `camera` if its record
    /// asks for it (`VenueDraw::placement_from`).
    pub(super) fn facing(
        vd: &legaia_engine_minigame_scenes::dance_venue::VenueDraw,
        camera: &legaia_engine_camera::psx_camera::FieldCameraView,
    ) -> Self {
        Self::placed(vd, vd.placement_from(camera))
    }

    fn placed(
        vd: &legaia_engine_minigame_scenes::dance_venue::VenueDraw,
        p: legaia_engine_minigame_scenes::dance_venue::VenuePlacement,
    ) -> Self {
        Self {
            psx: Mat4::from_cols_array(&p.psx),
            clean: Mat4::from_cols_array(&p.clean),
            order: u8::from(p.far_corner) * legaia_engine_render::DRAW_ORDER_FAR_CORNER
                + u8::from(p.cell) * legaia_engine_render::DRAW_ORDER_CELL,
            draw: Some(*vd),
        }
    }

    /// Whether retail drops this record whole at the eye
    /// (`VenuePlacement::near_culled`).
    pub(super) fn near_culled(
        &self,
        camera: &legaia_engine_camera::psx_camera::FieldCameraView,
    ) -> bool {
        self.draw
            .is_some_and(|vd| vd.placement().near_culled(camera))
    }

    /// The model matrix the frame draws this record with.
    pub(super) fn model(&self, linked: bool) -> Mat4 {
        if linked { self.psx } else { self.clean }
    }
}

/// One step-marker tile: each mesh its flipbook row can stage, baked at the
/// tile's place, and the one on the GPU this frame.
pub(super) struct VenueMarkerGpu {
    /// The script row.
    pub(super) class: usize,
    /// The mesh a tile shows before its first step, the record's own.
    pub(super) rest_slot: i16,
    /// The tile's place (every mesh of its row stands there).
    pub(super) place: VenuePlace,
    pub(super) baked: std::collections::HashMap<i16, (VenueTexturedBake, VenueColorBake)>,
    /// What the uploads hold: the mesh and the kept triangles of each half.
    pub(super) shown: Option<(i16, Vec<u32>, Vec<u32>)>,
    pub(super) textured_gpu: Option<UploadedVramMesh>,
    pub(super) untextured_gpu: Option<UploadedColorMesh>,
}

/// One animated hall prop: its draw, each pose it has shown baked at its
/// place, and the one on the GPU this frame.
pub(super) struct VenuePropGpu {
    pub(super) venue_draw: legaia_engine_minigame_scenes::dance_venue::VenueDraw,
    pub(super) place: VenuePlace,
    pub(super) baked: std::collections::HashMap<
        legaia_engine_scene::field_env::PropPoseKey,
        (VenueTexturedBake, VenueColorBake),
    >,
    /// What the uploads hold: the pose and the kept triangles of each half.
    pub(super) shown: Option<(
        legaia_engine_scene::field_env::PropPoseKey,
        Vec<u32>,
        Vec<u32>,
    )>,
    /// Whether they hold corners placed through the frame's GTE registers
    /// (`VenueDraw::posed_gte`).
    pub(super) gte_placed: bool,
    pub(super) textured_gpu: Option<UploadedVramMesh>,
    pub(super) untextured_gpu: Option<UploadedColorMesh>,
}

/// One venue draw's textured half in its record's own coordinates, kept
/// CPU-side so each frame can re-upload the triangles the GPU would draw.
#[derive(Default)]
pub(super) struct VenueTexturedBake {
    /// Object-local corners, drawn under the record's [`VenuePlace`].
    pub(super) positions: Vec<[f32; 3]>,
    /// The same corners placed in world space, which the GPU's span test
    /// (`dance_venue::psx_gpu_visible_indices`) projects.
    pub(super) world: Vec<[f32; 3]>,
    pub(super) uvs: Vec<[u8; 2]>,
    pub(super) cba_tsb: Vec<[u16; 2]>,
    pub(super) normals: Vec<[f32; 3]>,
    pub(super) colors: Vec<[u8; 3]>,
    pub(super) indices: Vec<u32>,
}

/// One venue draw's untextured half, as [`VenueTexturedBake`].
#[derive(Default)]
pub(super) struct VenueColorBake {
    pub(super) positions: Vec<[f32; 3]>,
    pub(super) world: Vec<[f32; 3]>,
    pub(super) colors: Vec<[u8; 3]>,
    pub(super) blend: Vec<u16>,
    pub(super) indices: Vec<u32>,
}

/// The dance floor's posed bodies on the GPU for this frame
/// ([`legaia_engine_minigame_scenes::dance_cast_scene::DanceCastSurface::frame`]). They
/// sample the venue's VRAM and draw under the venue camera.
pub(super) struct DanceCastGpu {
    pub(super) textured: Option<UploadedVramMesh>,
    pub(super) untextured: Option<UploadedColorMesh>,
}

impl PlayWindowApp {
    /// The monster stat archive (PROT 867) bytes, decoded + cached on first
    /// use. `None` if no disc is attached or the entry can't be read.
    pub(super) fn monster_archive_bytes(&mut self) -> Option<std::sync::Arc<Vec<u8>>> {
        if self.monster_archive.is_none() {
            const MONSTER_ARCHIVE_PROT_ENTRY: u32 = 867;
            match self
                .session
                .host
                .index
                .entry_bytes(MONSTER_ARCHIVE_PROT_ENTRY)
            {
                Ok(b) => self.monster_archive = Some(b),
                Err(e) => {
                    log::warn!("play-window: monster archive (PROT 867) load skipped: {e:#}");
                    return None;
                }
            }
        }
        self.monster_archive.clone()
    }
}

impl PlayWindowApp {
    /// Fire the minigame sessions' queued SFX cues (the fishing hub's and
    /// point exchange's blips) into the director's scheduler - the session's
    /// step (`BootSession::enqueue_minigame_sfx_cues`), shared with the
    /// browser play page.
    pub(super) fn drain_minigame_sfx_cues(&mut self) {
        let _ = self.session.enqueue_minigame_sfx_cues();
    }
}

impl PlayWindowApp {
    /// Re-upload `cpu_vram_base` to the GPU. Silent when the renderer is not
    /// up yet (a headless tick), which is the same guard every other VRAM
    /// mutation in this window carries.
    pub(in crate::window) fn upload_cpu_vram(&mut self) {
        if let (Some(r), Some(base)) = (self.win.renderer.as_ref(), self.cpu_vram_base.as_ref()) {
            match r.upload_vram(base) {
                Ok(v) => self.uploaded_vram = Some(v),
                Err(e) => log::error!("play-window: VRAM upload: {e:#}"),
            }
        }
    }
}

impl PlayWindowApp {
    /// Per-frame driver for every minigame side-channel this window hosts:
    /// the minigame and Baka duel cue queues, the dance auto-end and venue,
    /// the fishing venue actors, the Baka round chrome and the Muscle Dome
    /// hub-screen sounds. The effect pool itself is aged by `World::tick`,
    /// where every host reaches it.
    pub(super) fn tick_minigame_extras(&mut self) {
        self.drain_minigame_sfx_cues();
        // The Baka Fighter exchange hit (`BAKA_CUE_HIT`, written by the rules
        // kernel's damage step): the session's step, which self-gates to the
        // duel. The tick's audio frame fires it against the resident class-2
        // bank the same tick.
        let _ = self.session.enqueue_baka_sfx_cues();
        self.sync_dance_venue();
        self.stage_dance_hud_art();
        self.tick_fishing_actors();
        self.tick_baka_chrome();
        self.tick_muscle_hub();
        self.tick_slot_marquee();
    }
}

/// The window's own title, shown whenever no minigame caption is up.
pub(super) const WINDOW_TITLE: &str = "Legend of Legaia";

impl PlayWindowApp {
    /// The live minigame's status caption (`engine-minigame-scenes::minigame_status`),
    /// the one row model the browser play page exports as
    /// `play_mg_caption_json`. `None` outside a minigame.
    ///
    /// This host's two answers: the slot machine draws itself once its art
    /// is uploaded, and the fishing rows name the keys of the live binding
    /// table - or, while a controller was pressed last, that controller's
    /// buttons (`Mapping::prompt_label`, the play page's rule too) - plus
    /// `Ctrl+P`, the chord that opens the point exchange.
    pub(super) fn minigame_caption(
        &self,
    ) -> Option<legaia_engine_minigame_scenes::minigame_status::MinigameCaption> {
        use legaia_engine_minigame_scenes::minigame_status as ms;
        // Built every frame (the title bar asks), so the keys borrow their
        // labels; only a controller's are made.
        let label = |b: &'static str| -> std::borrow::Cow<'_, str> {
            match self.last_pad {
                None => self.mapping.key_label_for_button(b).unwrap_or(b).into(),
                Some(_) => self
                    .mapping
                    .prompt_label(b, self.last_pad)
                    .unwrap_or_else(|| b.to_string())
                    .into(),
            }
        };
        let [cross, circle, square, triangle, start] =
            ["Cross", "Circle", "Square", "Triangle", "Start"].map(label);
        self.session
            .host
            .world
            .minigame_caption(&ms::StatusHost {
                slot_machine_drawn: self.slot_gpu.is_some(),
                fishing_keys: ms::FishingKeys {
                    cast: &cross,
                    back: &circle,
                    reel_a: &cross,
                    reel_b: &square,
                    menu: &triangle,
                    quit: &start,
                    prizes: "Ctrl+P",
                },
            })
            .map(|c| c.in_words(legaia_engine_ui::prompt_words::prompt_words))
    }

    /// The title bar text for this frame: the window's name, then the
    /// minigame caption when one has rows.
    pub(super) fn window_title_line(&self) -> String {
        match self.minigame_caption().map(|c| c.title_line()) {
            Some(line) if !line.is_empty() => format!("{WINDOW_TITLE} - {line}"),
            _ => WINDOW_TITLE.to_string(),
        }
    }

    /// Show the minigame caption in the **title bar**, outside the game
    /// picture. The rows used to be printed inside the frame at fixed stage
    /// pens, where they lost to the game's own chrome: this window draws a
    /// game's screen primitives after its text layer, so the Baka Fighter
    /// title logo sat on the prompt row, and a long row ran off the frame's
    /// right edge. The default window is exactly the 4:3 stage, with no
    /// margin to move them into, so the caption leaves the surface
    /// altogether - which also keeps it out of every captured frame.
    /// Written only when the line changes.
    pub(super) fn sync_minigame_caption_title(&mut self) {
        let line = self.window_title_line();
        if line == self.caption_title {
            return;
        }
        if let Some(w) = self.win.window.as_ref() {
            w.set_title(&line);
        }
        self.caption_title = line;
    }
}

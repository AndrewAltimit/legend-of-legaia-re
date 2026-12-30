//! The field map's meshes: scene VRAM, the per-slot env mesh (rest, posed,
//! lit, morphed) and the mesh buffers the page uploads.

use super::*;
use legaia_engine_scene::mesh_memo::{KEEP_BUILDS, MeshMemo};

/// The emitter samples of the meshes the page was handed, by
/// [`LegaiaRuntime::field_mesh_key`]'s key: the lights of a scene built
/// again come from the meshes kept as well as the new ones.
static EMITTERS_MEMO: MeshMemo<Vec<legaia_render_kernels::scene_lighting::EmitterSample>> =
    MeshMemo::new(8 << 20).keeping(KEEP_BUILDS);

/// Whether each mesh has light-source rows that draw
/// ([`LegaiaRuntime::field_mesh_has_lit_rows`]), by its bytes and VRAM.
static LIT_ROWS_MEMO: MeshMemo<bool> = MeshMemo::new(1 << 20).keeping(KEEP_BUILDS);

/// Start a scene build for this module's memos.
pub(crate) fn begin_mesh_memos_build() {
    EMITTERS_MEMO.begin_build();
    LIT_ROWS_MEMO.begin_build();
}

/// What a plain env mesh is built from: the TMD's bytes, the texels and
/// palettes it samples, and whether coplanar primitives are nudged apart.
fn env_mesh_key(
    rt: &legaia_engine_scene::scene_resources::ResolvedTmd,
    vram: &psx_tim::Vram,
) -> legaia_engine_scene::mesh_memo::ContentKey {
    use legaia_engine_scene::mesh_memo::ContentKey;
    let nudge = [u8::from(legaia_tmd::mesh::coplanar_nudge())];
    ContentKey::pair(
        ContentKey::of_mesh_in_vram(&rt.tmd, &rt.raw, vram),
        ContentKey::of_bytes(&nudge),
    )
}

#[wasm_bindgen]
impl LegaiaRuntime {
    // ----------------------------------------------------------------- map

    /// Field VRAM (1 MB) - the image every mesh below samples. The engine's own
    /// scene VRAM, not a viewer-side rebuild.
    ///
    /// While a field-to-battle transition draws over a landed capture, this is the
    /// emitter's **cloned** page instead - the scene VRAM with the captured
    /// field frame (and, for the curtain, its per-frame intermediate) blitted
    /// into the texture-page rects the style bodies sample. The pristine page
    /// comes back the moment the transition drops, via the same dirty flag.
    pub fn field_vram_bytes(&self) -> Vec<u8> {
        if let Some(page) = self.battle_intro.as_ref().and_then(|i| i.shown_vram()) {
            return page.as_bytes().to_vec();
        }
        self.res()
            .map(|r| r.vram.as_bytes().to_vec())
            .unwrap_or_default()
    }

    /// [`Self::field_vram_bytes`] as a view of the engine's own image, for the
    /// per-frame re-upload: valid until the next call into the engine, so the
    /// page hands it straight to GL.
    pub fn field_vram_view(&self) -> js_sys::Uint8Array {
        let bytes: &[u8] = match self.battle_intro.as_ref().and_then(|i| i.shown_vram()) {
            Some(page) => page.as_bytes(),
            None => self.res().map(|r| r.vram.as_bytes()).unwrap_or(&[]),
        };
        // SAFETY: the page reads the view before anything else runs in this
        // module, so nothing can grow the memory or move the image under it.
        unsafe { js_sys::Uint8Array::view(bytes) }
    }

    /// True when a field VRAM effect (water CLUT-walk shimmer, jou's ambient
    /// palette cyclers / lightning, scripted CLUT fx) changed texels since
    /// the last call - the page then re-uploads [`Self::field_vram_bytes`].
    /// Reading clears the flag.
    pub fn field_vram_take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.field_vram_dirty)
    }

    /// `[lo, hi)`: the rows of [`Self::field_vram_view`] that can differ from
    /// what the page last uploaded through it, so the re-upload reads and
    /// diffs those rows only ([`Self::field_vram_rows_view`]); empty when none
    /// can. Every write to the shown image (the scene VRAM, or the battle
    /// intro's captured page while it stands) widens the span
    /// (`Vram::take_touched_rows`), and the whole image is in it when the
    /// shown image swaps. Reading starts the span over, so the page reads it
    /// at each re-upload, before the view.
    pub fn field_vram_take_rows(&mut self) -> Vec<u32> {
        let captured = self
            .battle_intro
            .as_ref()
            .is_some_and(|i| i.shown_vram().is_some());
        let swapped = std::mem::take(&mut self.field_vram_full)
            || std::mem::replace(&mut self.field_vram_rows_captured, captured) != captured;
        // Both spans start over on every read: the one not shown now is
        // re-sent whole when it is shown again (a swap).
        let page = self
            .battle_intro
            .as_mut()
            .and_then(|i| i.take_captured_touched_rows());
        let scene = self
            .scene_host
            .host_mut()
            .and_then(|h| h.resources.as_mut())
            .and_then(|r| r.vram.take_touched_rows());
        let (lo, hi) = if swapped {
            (0, psx_tim::VRAM_HEIGHT)
        } else {
            match if captured { page } else { scene } {
                Some(span) => span,
                None => return Vec::new(),
            }
        };
        vec![lo as u32, hi as u32]
    }

    /// Rows `[lo, hi)` of [`Self::field_vram_view`], whole rows of 2048 bytes:
    /// the span [`Self::field_vram_take_rows`] names. A view of the engine's
    /// own image, valid until the next call into the engine.
    pub fn field_vram_rows_view(&self, lo: u32, hi: u32) -> js_sys::Uint8Array {
        let bytes: &[u8] = match self.battle_intro.as_ref().and_then(|i| i.shown_vram()) {
            Some(page) => page.as_bytes(),
            None => self.res().map(|r| r.vram.as_bytes()).unwrap_or(&[]),
        };
        let row = psx_tim::VRAM_WIDTH * 2;
        let end = (hi as usize * row).min(bytes.len());
        let start = (lo as usize * row).min(end);
        // SAFETY: as `field_vram_view`.
        unsafe { js_sys::Uint8Array::view(&bytes[start..end]) }
    }

    /// The battle intro's captured page came or went: the image the view
    /// shows swapped, so the next re-upload takes every row.
    pub(crate) fn mark_field_vram_swapped(&mut self) {
        self.field_vram_dirty = true;
        self.field_vram_full = true;
    }

    /// `{"pack_count", "placements", "terrain", "ground_quads"}` for the status
    /// line; `null` before a scene is entered.
    pub fn field_status_json(&self) -> String {
        match self.field.as_ref() {
            Some(f) => format!(
                r#"{{"pack_count":{},"placements":{},"terrain":{},"ground_quads":{}}}"#,
                f.pack_count,
                f.placements.len(),
                f.terrain.len(),
                f.ground.as_ref().map(|h| h.quad_count()).unwrap_or(0),
            ),
            None => "null".to_string(),
        }
    }

    /// The content key of env slot `slot`'s unposed mesh as
    /// [`Self::field_mesh`] builds it: its TMD's bytes, whether coplanar
    /// primitives are nudged apart and the texels and palettes it samples
    /// (`ContentKey::of_mesh_in_vram`: a VRAM word changed elsewhere, as when
    /// a new ground texture moves the pack's own, leaves it), as hex. Two builds with one key make the same arrays, so the
    /// page keeps a mesh it uploaded for a scene it rebuilds (a pack map
    /// re-entered after an edit) instead of building it again. Empty for a
    /// slot out of range. Valid until the next tick.
    pub fn field_mesh_key(&mut self, slot: u32) -> String {
        let Some(host) = self.scene_host.host() else {
            return String::new();
        };
        let (Some(f), Some(res)) = (self.field.as_mut(), host.resources.as_ref()) else {
            return String::new();
        };
        let Some(rt) = f.env_tmds.get(slot as usize).and_then(|&i| res.tmds.get(i)) else {
            return String::new();
        };
        let key = env_mesh_key(rt, &res.vram);
        // A page that keeps the mesh never asks for it, so the light set
        // takes the samples of the build that made it.
        let res_idx = f.env_tmds[slot as usize];
        match EMITTERS_MEMO.get(&key) {
            Some(em) => {
                f.emitters.insert((res_idx, 0), (*em).clone());
            }
            None => {
                f.mesh_keys.insert(res_idx, key);
            }
        }
        key.to_hex()
    }

    /// The env slots of the scene's sky meshes, placed objects and terrain
    /// (`scene_assembly::sky_shell`), which [`Self::field_sky_backing`] and
    /// [`Self::field_sky_feet`] answer for. Constant for a scene build.
    pub fn field_sky_slots(&mut self) -> Vec<u32> {
        let (Some(f), Some(host)) = (self.field.as_mut(), self.scene_host.host()) else {
            return Vec::new();
        };
        let Some(res) = host.resources.as_ref() else {
            return Vec::new();
        };
        if f.sky_shells.is_none() {
            let slots: std::collections::BTreeSet<usize> = (f.placements.iter().chain(&f.terrain))
                .map(|d| d.env_slot)
                .collect();
            f.sky_shells = Some(
                slots
                    .into_iter()
                    .filter_map(|slot| {
                        let rtmd = res.tmds.get(*f.env_tmds.get(slot)?)?;
                        if !legaia_engine_scene::scene_assembly::may_be_sky(&rtmd.tmd) {
                            return None;
                        }
                        let mesh = rtmd.build_filtered_vram_mesh_lit_vertices(&res.vram).0;
                        let shell = legaia_engine_scene::scene_assembly::sky_shell(&mesh)?;
                        Some((slot, shell))
                    })
                    .collect(),
            );
        }
        let mut slots: Vec<u32> = f
            .sky_shells
            .iter()
            .flat_map(|s| s.keys().map(|&k| k as u32))
            .collect();
        slots.sort_unstable();
        slots
    }

    /// The copies of the frame's skies that a view wider than 4:3 draws behind
    /// it (`legaia_render_kernels::sky_fill::sky_backing`, which the native
    /// window's placed-object pass draws too). `slots` are the env slots of the
    /// sky draws ([`Self::field_sky_slots`]), `models` their models, `16`
    /// floats each, and `vp` the view-projection. `[draw, layer, nclip, model *
    /// 16]` a copy; empty at 4:3 and off the field.
    pub fn field_sky_backing(&self, slots: &[u32], models: &[f32], vp: &[f32]) -> Vec<f32> {
        let mode = self
            .scene_host
            .session()
            .map_or(legaia_engine_mode::mode::SceneMode::Title, |s| {
                s.frame_draw_mode()
            });
        if self.page_toggles.view_widen <= 1.0
            || mode == legaia_engine_mode::mode::SceneMode::WorldMap
        {
            return Vec::new();
        }
        let (Some(shells), Ok(vp)) = (self.sky_shells_of(slots), vp.try_into()) else {
            return Vec::new();
        };
        legaia_render_kernels::sky_fill::sky_backing_flat(
            &shells,
            models,
            vp,
            self.play_render_nclip_mode(),
        )
    }

    /// The feet of the frame's dome skies, in the layout and from the
    /// arguments of [`Self::field_sky_backing`]
    /// (`legaia_render_kernels::sky_fill::sky_feet`, which the native window
    /// draws too). Empty at retail's camera distance.
    pub fn field_sky_feet(&self, slots: &[u32], models: &[f32], vp: &[f32]) -> Vec<f32> {
        let Some(s) = self.scene_host.session() else {
            return Vec::new();
        };
        if s.frame_draw_mode() == legaia_engine_mode::mode::SceneMode::WorldMap
            || !legaia_render_kernels::sky_fill::sky_feet_due(
                s.camera.blended_distance_scale(),
                s.host.world.frame_clear_rgb(),
            )
        {
            return Vec::new();
        }
        let (Some(shells), Ok(vp)) = (self.sky_shells_of(slots), vp.try_into()) else {
            return Vec::new();
        };
        legaia_render_kernels::sky_fill::sky_feet_flat(
            &shells,
            models,
            vp,
            self.play_render_nclip_mode(),
        )
    }

    /// Select + build environment-pack slot `slot`; subsequent `field_mesh_*`
    /// reads return that mesh.
    pub fn field_mesh(&mut self, slot: u32) -> Result<u32, JsValue> {
        self.field_mesh_posed(slot, 0)
    }

    /// Select + build environment-pack slot `slot` **posed at frame 0** of
    /// scene ANM record `anim_id - 1` - the rest state of a placed prop whose
    /// object bind names a clip (cupboard doors closed on the cabinet's front
    /// face, the windmill's sails on their hub). Falls back to the raw
    /// object-local mesh when the pose can't resolve (no scene bundle, or the
    /// clip's bone count doesn't match the mesh's object count - retail's
    /// count-equality contract, `FUN_8001B964`), exactly as the native
    /// play-window falls back to its unposed instance. `anim_id == 0` is the
    /// plain unposed build ([`Self::field_mesh`]).
    pub fn field_mesh_posed(&mut self, slot: u32, anim_id: u32) -> Result<u32, JsValue> {
        let s = slot as usize;
        let anim = anim_id.min(u8::MAX as u32) as u8;
        let res_idx = {
            let f = self
                .field
                .as_ref()
                .ok_or_else(|| JsValue::from_str("field_mesh: no scene"))?;
            if f.cur.as_ref().map(|(key, _, _)| *key) == Some((s, anim)) {
                return Ok(slot);
            }
            *f.env_tmds
                .get(s)
                .ok_or_else(|| JsValue::from_str(&format!("field_mesh: slot {s} out of range")))?
        };
        let offsets: Option<Vec<([i16; 3], [i16; 3])>> = if anim == 0 {
            None
        } else {
            self.frame0_bone_offsets(anim, res_idx)
        };
        let built = {
            let res = self
                .res()
                .ok_or_else(|| JsValue::from_str("field_mesh: no resources"))?;
            let rtmd = res
                .tmds
                .get(res_idx)
                .ok_or_else(|| JsValue::from_str("field_mesh: tmd missing"))?;
            let (mut mesh, flat) = match &offsets {
                Some(o) => {
                    legaia_engine_scene::scene_assembly::build_hybrid_env_mesh_posed(rtmd, o)
                }
                None => legaia_engine_scene::scene_assembly::build_hybrid_env_mesh(rtmd, &res.vram),
            };
            let emitters = crate::play_lighting::tagged_emitters(rtmd, &mut mesh, &flat, &res.vram);
            (mesh, flat, emitters)
        };
        if let Some(f) = self.field.as_mut() {
            if anim == 0
                && let Some(key) = f.mesh_keys.remove(&res_idx)
            {
                let bytes = std::mem::size_of_val(&built.2[..]) + 64;
                EMITTERS_MEMO.put(key, std::sync::Arc::new(built.2.clone()), bytes);
            }
            f.emitters.insert((res_idx, anim), built.2);
            f.cur = Some(((s, anim), built.0, built.1));
        }
        Ok(slot)
    }

    /// Select + build environment-pack slot `slot` (unposed) with its
    /// **light-source rows** shaded for a draw at the record angles
    /// `(rot_x, rot_y, rot_z)` under the world's live field light - the
    /// `legaia_engine_field::field_lit_mesh` kernel the native window shades
    /// its env draws with. Returns whether the mesh has lit rows at all; for a
    /// mesh without any, the build is the plain [`Self::field_mesh`] one and
    /// the page keeps sharing that upload across draws.
    pub fn field_mesh_lit(
        &mut self,
        slot: u32,
        rot_x: u32,
        rot_y: u32,
        rot_z: u32,
    ) -> Result<bool, JsValue> {
        self.field_mesh_posed_lit(slot, 0, rot_x, rot_y, rot_z)
    }

    /// [`Self::field_mesh_lit`] for a placed prop posed at frame 0 of scene
    /// ANM record `anim_id - 1` ([`Self::field_mesh_posed`]): the lit rows'
    /// normals turn with each bone before the draw's rotation folds in.
    /// `anim_id == 0` is the unposed build.
    pub fn field_mesh_posed_lit(
        &mut self,
        slot: u32,
        anim_id: u32,
        rot_x: u32,
        rot_y: u32,
        rot_z: u32,
    ) -> Result<bool, JsValue> {
        self.field_mesh_lit_fold(slot, anim_id, [rot_x, rot_y, rot_z], false)
    }

    /// [`Self::field_mesh_lit`] for a **terrain / decoration cell**: its
    /// record angles fold into the light matrix in the per-cell prep's own
    /// order (`legaia_engine_field::field_lit_mesh::cell_light_matrix`,
    /// `L * Rz * Ry * Rx`), not the placed object's `L * Rot`.
    pub fn field_mesh_cell_lit(
        &mut self,
        slot: u32,
        rot_x: u32,
        rot_y: u32,
        rot_z: u32,
    ) -> Result<bool, JsValue> {
        self.field_mesh_lit_fold(slot, 0, [rot_x, rot_y, rot_z], true)
    }

    pub(crate) fn field_mesh_lit_fold(
        &mut self,
        slot: u32,
        anim_id: u32,
        [rot_x, rot_y, rot_z]: [u32; 3],
        cell: bool,
    ) -> Result<bool, JsValue> {
        let s = slot as usize;
        let anim = anim_id.min(u8::MAX as u32) as u8;
        let light = self
            .scene_host
            .host()
            .map(|h| h.world.presentation.field_light)
            .ok_or_else(|| JsValue::from_str("field_mesh_lit: no scene"))?;
        let res_idx = *self
            .field
            .as_ref()
            .ok_or_else(|| JsValue::from_str("field_mesh_lit: no scene"))?
            .env_tmds
            .get(s)
            .ok_or_else(|| JsValue::from_str(&format!("field_mesh_lit: slot {s} out of range")))?;
        let offsets: Option<Vec<([i16; 3], [i16; 3])>> = if anim == 0 {
            None
        } else {
            self.frame0_bone_offsets(anim, res_idx)
        };
        let (mesh, flat, lit) = {
            let res = self
                .res()
                .ok_or_else(|| JsValue::from_str("field_mesh_lit: no resources"))?;
            let rtmd = res
                .tmds
                .get(res_idx)
                .ok_or_else(|| JsValue::from_str("field_mesh_lit: tmd missing"))?;
            let (mut mesh, mut flat, lit) = match &offsets {
                Some(o) => {
                    legaia_engine_scene::scene_assembly::build_hybrid_env_mesh_posed_lit(rtmd, o)
                }
                None => {
                    legaia_engine_scene::scene_assembly::build_hybrid_env_mesh_lit(rtmd, &res.vram)
                }
            };
            if legaia_engine_field::field_lit_mesh::has_lit_rows(&lit) {
                use legaia_engine_field::field_lit_mesh as flm;
                let angles = [rot_x as u16, rot_y as u16, rot_z as u16];
                let folded = if cell {
                    flm::cell_light_matrix(&light, angles)
                } else {
                    flm::placed_light_matrix(
                        &light,
                        &flm::draw_rotation(angles[0], angles[1], angles[2]),
                    )
                };
                flm::shade_lit_rows_rgba_folded(&mut mesh.colors, &mut flat, &lit, &light, &folded);
                // The lit rows' TSB mark, which the depth cue's raised weight
                // passes over (engine-render's `raised_cue_skipped`), as the
                // native window tags its lit copy.
                flm::tag_lit_rows(&mut mesh.cba_tsb, &lit);
            }
            legaia_render_kernels::scene_lighting::tag_emissive_hybrid(
                &rtmd.raw, &mut mesh, &flat, &res.vram,
            );
            (mesh, flat, lit)
        };
        let has_lit = legaia_engine_field::field_lit_mesh::has_lit_rows(&lit);
        if let Some(f) = self.field.as_mut() {
            // Not the plain build's cache key: a later `field_mesh(slot)`
            // must rebuild the unshaded stream.
            f.cur = Some(((usize::MAX, 0), mesh, flat));
        }
        Ok(has_lit)
    }

    /// Whether env-pack slot `slot` carries light-source rows - the page's
    /// "needs a per-rotation shaded copy" test.
    pub fn field_mesh_has_lit_rows(&self, slot: u32) -> bool {
        let Some(res_idx) = self
            .field
            .as_ref()
            .and_then(|f| f.env_tmds.get(slot as usize).copied())
        else {
            return false;
        };
        let Some(res) = self.res() else {
            return false;
        };
        res.tmds.get(res_idx).is_some_and(|rtmd| {
            // Only a light-source group's corners are lit rows, and most
            // meshes hold none: the headers answer for them.
            let may_be = rtmd.tmd.objects.iter().any(|o| {
                legaia_tmd::legaia_prims::group_headers_lenient_iter(
                    &rtmd.raw,
                    o.primitives_byte_offset,
                    o.primitives_byte_size,
                )
                .any(|g| (0x10..=0x17).contains(&g.flags))
            });
            if !may_be {
                return false;
            }
            let key = legaia_engine_scene::mesh_memo::ContentKey::of_mesh_in_vram(
                &rtmd.tmd, &rtmd.raw, &res.vram,
            );
            *LIT_ROWS_MEMO.get_or(key, || {
                let (_, lit) = rtmd.build_filtered_vram_mesh_lit_vertices(&res.vram);
                (legaia_engine_field::field_lit_mesh::has_lit_rows(&lit), 64)
            })
        })
    }

    /// The content key of env slot `slot`'s shaded copies less the draw's
    /// rotation: [`Self::field_mesh_key`]'s bytes and the live field light.
    /// Two builds with one key and one rotation make the same arrays from
    /// [`Self::field_mesh_lit`] (or [`Self::field_mesh_cell_lit`]), so the page
    /// keeps the upload across a scene rebuild. Empty for a slot out of range.
    pub fn field_lit_mesh_key(&self, slot: u32) -> String {
        let Some((rtmd, vram)) = self.res().and_then(|res| {
            let at = *self.field.as_ref()?.env_tmds.get(slot as usize)?;
            Some((res.tmds.get(at)?, &res.vram))
        }) else {
            return String::new();
        };
        env_mesh_key(rtmd, vram).to_hex() + ":" + &self.field_light_key()
    }

    /// The live field light as one comparable key (angles + back colour) -
    /// the page re-shades its lit env copies when it changes (op `4C 8A`).
    pub fn field_light_key(&self) -> String {
        self.scene_host
            .host()
            .map(|h| {
                let l = h.world.presentation.field_light;
                format!(
                    "{},{},{},{},{},{}",
                    l.angles[0], l.angles[1], l.angles[2], l.back[0], l.back[1], l.back[2]
                )
            })
            .unwrap_or_default()
    }

    pub fn field_mesh_positions(&self) -> Vec<f32> {
        let Some((_, m, _)) = self.field_cur() else {
            return Vec::new();
        };
        m.positions.iter().flatten().copied().collect()
    }

    /// Drain the env-pack slots whose VDF morph deltas changed since the
    /// last call (the engine world's ambient morph parts + the scene-entry
    /// pulse, ticked by the sim's ambient drain). The page re-uploads each
    /// slot's positions from [`Self::field_morph_positions`] - the play
    /// page's side of the `FUN_8001C604` render substitution.
    pub fn field_morph_slots(&mut self) -> Vec<u32> {
        let Some(host) = self.scene_host.host_mut() else {
            return Vec::new();
        };
        let mut slots: Vec<u32> = host
            .world
            .take_morph_dirty_slots()
            .into_iter()
            .map(|(s, _)| s as u32)
            .collect();
        slots.sort_unstable();
        slots.dedup();
        slots
    }

    /// How far env-pack slot `slot`'s morph moves any vertex coordinate from
    /// its authored place, in world units, for the page to judge whether the
    /// morph can be seen before it pays for the mesh build. Reads the live
    /// deltas and holds them, so [`Self::field_morph_positions`] builds the
    /// state the world asked for when the page gets round to it. With no live
    /// lane the slot's state is its rest pose: `FUN_8001C604` copies the rest
    /// vertices into scratch on every draw and adds each lane scaled by its
    /// weight (`0x8001C680..0x8001C6A0`, then `lhu a3,0xa0(s4)` into
    /// `FUN_8005B038`), so a drained envelope or a dropped gate draws the
    /// authored mesh. The held state becomes rest and the answer is negative:
    /// `-1 - reach` of the state it replaced (the mesh the buffer may still
    /// hold), or `-1` if there was none.
    pub fn field_morph_reach(&mut self, slot: u32) -> f32 {
        let s = slot as usize;
        let live = self
            .field
            .as_ref()
            .and_then(|f| f.env_tmds.get(s).copied())
            .and_then(|res_idx| {
                let host = self.scene_host.host()?;
                let rtmd = host.resources.as_ref()?.tmds.get(res_idx)?;
                Some(host.world.morph_env_deltas(s, rtmd))
            })
            .unwrap_or_default();
        let is_live = !live.is_empty();
        let reach = self
            .field_morph_last
            .get(&slot)
            .into_iter()
            .flatten()
            .flat_map(|(_, deltas)| deltas.iter().flatten())
            .map(|c| c.unsigned_abs())
            .max()
            .map_or(0.0, f32::from);
        if is_live {
            let now = live
                .iter()
                .flat_map(|(_, deltas)| deltas.iter().flatten())
                .map(|c| c.unsigned_abs())
                .max()
                .map_or(0.0, f32::from);
            self.field_morph_last.insert(slot, live);
            now
        } else {
            // Rest: an empty held state stages no delta.
            if self.field_morph_last.contains_key(&slot) {
                self.field_morph_last.insert(slot, Vec::new());
            }
            -1.0 - reach
        }
    }

    /// Morphed vertex positions for env-pack slot `slot`: the plain
    /// (`anim 0`) hybrid mesh build with the VDF deltas staged onto the TMD
    /// group vertices - the live ones, or those [`Self::field_morph_reach`]
    /// last held. Stream order matches the uploaded rest-pose mesh (the prim
    /// walk is position-independent); empty when no morph ever targeted the
    /// slot.
    pub fn field_morph_positions(&mut self, slot: u32) -> Vec<f32> {
        self.field_morph_reach(slot);
        let s = slot as usize;
        let Some(res_idx) = self.field.as_ref().and_then(|f| f.env_tmds.get(s).copied()) else {
            return Vec::new();
        };
        let Some(host) = self.scene_host.host() else {
            return Vec::new();
        };
        let Some(res) = host.resources.as_ref() else {
            return Vec::new();
        };
        let Some(rtmd) = res.tmds.get(res_idx) else {
            return Vec::new();
        };
        let Some(held) = self.field_morph_last.get(&slot) else {
            return Vec::new();
        };
        let mut m = rtmd.clone();
        for (group, deltas) in held {
            m.stage_group_deltas(*group, deltas);
        }
        legaia_engine_scene::scene_assembly::hybrid_env_positions_memo(
            &m,
            &res.vram,
            &mut self.field_morph_memo,
        )
    }

    /// The placement draws whose own-object morph changed this frame: an
    /// object that starts or stops drawing a morph of its own, or whose own
    /// lanes moved. A shared pack slot's mesh carries one owner's lanes
    /// ([`Self::field_morph_slots`]); a placed object whose lanes part from
    /// that owner's draws its own mesh (`World::object_morph_splits`), as
    /// retail stages each actor's lanes onto its own draw (`FUN_8001ADA4` ->
    /// `FUN_8001C604`). The page asks [`Self::field_object_morph_positions`]
    /// for each. Empty, without allocating, in a scene with no such object.
    ///
    /// REF: FUN_8001ADA4, FUN_8001C604
    pub fn field_object_morph_draws(&mut self) -> Vec<u32> {
        let mut out = Vec::new();
        let Some(host) = self.scene_host.host_mut() else {
            return out;
        };
        let dirty = host.world.take_object_morph_dirty();
        if self.field_object_morph.is_empty() && dirty.is_empty() {
            return out;
        }
        let Some(f) = self.field.as_ref() else {
            return out;
        };
        let world = &host.world;
        let splits = world.object_morph_splits();
        let models = world.object_live_models();
        let swaps = field_env::placed_model_swaps(&f.placement_records, models);
        for (i, (d, record)) in f.placements.iter().zip(&f.placement_records).enumerate() {
            let i = i as u32;
            let slot = swaps
                .get(i as usize)
                .copied()
                .flatten()
                .unwrap_or(d.env_slot);
            // The draw's bind record: the morph owner key
            // (`World::set_object_morph_targets` keys the anchor's bind).
            let now = record
                .and_then(|r| u16::try_from(r).ok())
                .filter(|&r| splits.contains(&(r, slot)));
            let was = self.field_object_morph.get(&i).copied();
            if now != was || now.is_some_and(|r| dirty.contains(&r)) {
                out.push(i);
            }
            match now {
                Some(r) => {
                    self.field_object_morph.insert(i, r);
                }
                None => {
                    self.field_object_morph.remove(&i);
                }
            }
        }
        out
    }

    /// The morphed positions of placement draw `place_idx`'s own object
    /// ([`Self::field_object_morph_draws`]), in the stream order of the
    /// slot's plain build ([`Self::field_morph_positions`]); empty when the
    /// draw takes the slot's shared mesh.
    pub fn field_object_morph_positions(&mut self, place_idx: u32) -> Vec<f32> {
        let Some(&record) = self.field_object_morph.get(&place_idx) else {
            return Vec::new();
        };
        let Some(f) = self.field.as_ref() else {
            return Vec::new();
        };
        let Some(host) = self.scene_host.host() else {
            return Vec::new();
        };
        let world = &host.world;
        let Some(d) = f.placements.get(place_idx as usize) else {
            return Vec::new();
        };
        let swaps = field_env::placed_model_swaps(&f.placement_records, world.object_live_models());
        let slot = swaps
            .get(place_idx as usize)
            .copied()
            .flatten()
            .unwrap_or(d.env_slot);
        let Some(res) = host.resources.as_ref() else {
            return Vec::new();
        };
        let Some(rtmd) = f.env_tmds.get(slot).and_then(|&ri| res.tmds.get(ri)) else {
            return Vec::new();
        };
        let mut m = rtmd.clone();
        for (group, obj) in rtmd.tmd.objects.iter().enumerate() {
            if let Some(d) =
                world.object_own_morph_deltas(record, slot, group as u32, obj.vertices.len())
            {
                m.stage_group_deltas(group as u32, &d);
            }
        }
        legaia_engine_scene::scene_assembly::hybrid_env_positions_memo(
            &m,
            &res.vram,
            &mut self.field_morph_memo,
        )
    }

    /// The placement draws whose object the op-`43 07` deformation is
    /// breaking up this frame (`World::object_shatters`, the native window's
    /// `PosedFrame::object_shattered`); empty while none is. The page asks
    /// [`Self::field_object_shatter`] for each one's shards.
    pub fn field_object_shatter_draws(&self) -> Vec<u32> {
        let (Some(f), Some(h)) = (self.field.as_ref(), self.scene_host.host()) else {
            return Vec::new();
        };
        let shatters = h.world.object_shatters();
        if shatters.is_empty() {
            return Vec::new();
        }
        let hit = |k: &Option<usize>| k.is_some_and(|k| shatters.contains_key(&k));
        (f.placement_keys.iter().enumerate())
            .filter(|(_, k)| hit(k))
            .map(|(i, _)| i as u32)
            .collect()
    }

    /// Placement draw `place_idx`'s shattered object-local corners, one per
    /// index of its mesh; empty while it is whole. Selects the mesh the
    /// object draws now, so the `field_mesh_*` readers then describe it, with
    /// [`Self::field_mesh_shard_cba_tsb`] for its texture pages.
    pub fn field_object_shatter(&mut self, place_idx: u32) -> Vec<f32> {
        use legaia_render_kernels::shatter::{SweepFrame, shatter_local_triangles};
        let i = place_idx as usize;
        let picked = self.field.as_ref().zip(self.scene_host.host());
        let Some((slot, input)) = picked.and_then(|(f, h)| {
            let key = f.placement_keys.get(i).copied().flatten()?;
            let input = *h.world.object_shatters().get(&key)?;
            let models = h.world.object_live_models();
            let swaps = field_env::placed_model_swaps(&f.placement_records, models);
            let swapped = swaps.get(i).copied().flatten();
            Some((swapped.unwrap_or(f.placements.get(i)?.env_slot), input))
        }) else {
            return Vec::new();
        };
        if self.field_mesh_posed(slot as u32, 0).is_err() {
            return Vec::new();
        }
        let Some((_, m, _)) = self.field_cur() else {
            return Vec::new();
        };
        // Every object measures along its own axes here, so the triangles
        // need no object apart from another.
        let ids = vec![0; m.positions.len()];
        shatter_local_triangles(&m.positions, &m.indices, &ids, &input, |_| {
            SweepFrame::MODEL
        })
        .into_iter()
        .flatten()
        .collect()
    }

    /// The selected mesh's CLUT / texture-page words as a shard of placement
    /// draw `place_idx`'s object takes them (`shatter::shard_tpage`).
    pub fn field_mesh_shard_cba_tsb(&self, place_idx: u32) -> Vec<u16> {
        let word = (self.field.as_ref())
            .and_then(|f| f.placement_keys.get(place_idx as usize).copied().flatten())
            .zip(self.scene_host.host())
            .and_then(|(k, h)| h.world.object_draw_tints().get(&k).copied())
            .map_or(0, |(word, _)| word);
        (self.field_cur().map(|(_, m, _)| m.cba_tsb.iter()))
            .into_iter()
            .flatten()
            .flat_map(|&[cba, tsb]| [cba, legaia_render_kernels::shatter::shard_tpage(tsb, word)])
            .collect()
    }

    pub fn field_mesh_uvs(&self) -> Vec<u8> {
        let Some((_, m, _)) = self.field_cur() else {
            return Vec::new();
        };
        m.uvs.iter().flatten().copied().collect()
    }

    pub fn field_mesh_cba_tsb(&self) -> Vec<u16> {
        let Some((_, m, _)) = self.field_cur() else {
            return Vec::new();
        };
        m.cba_tsb.iter().flatten().copied().collect()
    }

    pub fn field_mesh_indices(&self) -> Vec<u32> {
        self.field_cur()
            .map(|(_, m, _)| m.indices.clone())
            .unwrap_or_default()
    }

    pub fn field_mesh_flat_rgba(&self) -> Vec<u8> {
        self.field_cur()
            .map(|(_, _, f)| f.clone())
            .unwrap_or_default()
    }

    /// Positions of environment-pack slot `slot` **posed at pose key
    /// `frame`** ([`Self::field_placement_frames`]' value) of scene ANM record
    /// `anim_id - 1` - the per-frame re-pose the draw walker (`FUN_8001B964`)
    /// does off a placed prop's live cursor.
    /// Same vertex order as [`Self::field_mesh_posed`]'s frame-0 build (the two
    /// differ only in the per-object transform), so the page can upload the
    /// mesh once and rewrite just its positions each frame. Empty when the pose
    /// can't resolve (no bundle / bone-count mismatch) - the caller then leaves
    /// the prop at its rest pose.
    pub fn field_mesh_posed_frame_positions(
        &self,
        slot: u32,
        anim_id: u32,
        frame: u32,
    ) -> Vec<f32> {
        let s = slot as usize;
        let anim = anim_id.min(u8::MAX as u32) as u8;
        let Some(f) = self.field.as_ref() else {
            return Vec::new();
        };
        let Some(&res_idx) = f.env_tmds.get(s) else {
            return Vec::new();
        };
        let key = PropPoseKey::from_i32(frame as i32);
        let Some(offsets) = self.frame_bone_offsets(anim, res_idx, key) else {
            return Vec::new();
        };
        let Some(res) = self.res() else {
            return Vec::new();
        };
        let Some(rtmd) = res.tmds.get(res_idx) else {
            return Vec::new();
        };
        let (mesh, _flat) =
            legaia_engine_scene::scene_assembly::build_hybrid_env_mesh_posed(rtmd, &offsets);
        mesh.positions.iter().flatten().copied().collect()
    }

    /// The flat colour stream of a prop carrying light-source rows
    /// ([`Self::field_mesh_posed_lit`]) **posed at pose key `frame`** and
    /// shaded at the draw rotation `(rot_x, rot_y, rot_z)` under the world's
    /// live field light: the lit rows' normals turn with each bone, so a
    /// swinging door's shade follows its swing. The native window re-shades
    /// every off-rest pose it rebuilds the same way (`shade_lit_rows` in
    /// `field_render::prop_animation`). Same vertex order as
    /// [`Self::field_mesh_posed_frame_positions`]; empty when the pose cannot
    /// resolve, and the page then keeps the colours it has.
    pub fn field_mesh_posed_frame_lit_rgba(
        &self,
        slot: u32,
        anim_id: u32,
        frame: u32,
        rot_x: u32,
        rot_y: u32,
        rot_z: u32,
    ) -> Vec<u8> {
        let s = slot as usize;
        let anim = anim_id.min(u8::MAX as u32) as u8;
        let Some(light) = self
            .scene_host
            .host()
            .map(|h| h.world.presentation.field_light)
        else {
            return Vec::new();
        };
        let Some(&res_idx) = self.field.as_ref().and_then(|f| f.env_tmds.get(s)) else {
            return Vec::new();
        };
        let key = PropPoseKey::from_i32(frame as i32);
        let Some(offsets) = self.frame_bone_offsets(anim, res_idx, key) else {
            return Vec::new();
        };
        let Some(rtmd) = self.res().and_then(|res| res.tmds.get(res_idx)) else {
            return Vec::new();
        };
        let (mut mesh, mut flat, lit) =
            legaia_engine_scene::scene_assembly::build_hybrid_env_mesh_posed_lit(rtmd, &offsets);
        if legaia_engine_field::field_lit_mesh::has_lit_rows(&lit) {
            let rot = legaia_engine_field::field_lit_mesh::draw_rotation(
                rot_x as u16,
                rot_y as u16,
                rot_z as u16,
            );
            legaia_engine_field::field_lit_mesh::shade_lit_rows_rgba(
                &mut mesh.colors,
                &mut flat,
                &lit,
                &light,
                &rot,
            );
        }
        flat
    }
}

impl LegaiaRuntime {
    /// The sky shells of `slots`, once [`Self::field_sky_slots`] has built
    /// them; `None` when one of them is no sky.
    fn sky_shells_of(
        &self,
        slots: &[u32],
    ) -> Option<Vec<&legaia_render_kernels::sky_fill::SkyShell>> {
        let known = self.field.as_ref()?.sky_shells.as_ref()?;
        slots.iter().map(|&s| known.get(&(s as usize))).collect()
    }
}

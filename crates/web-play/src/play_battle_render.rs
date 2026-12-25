//! Browser battle **3D presentation**: the browser twin of the native
//! window's `enter_battle_render` / `exit_battle_render`
//! (`crates/engine-shell/.../window/battle/scene_entry.rs`), over the stage
//! both resolve through `legaia_engine_session::battle_stage`. [`crate::play_battle`] owns
//! the rules-side presentation (HUD rows, banner, submenus); this module owns
//! what stands *behind* that overlay once a random encounter fires:
//!
//! * the **battle-stage backdrop**: the scene's `scene_tmd_stream` half-dome
//!   rebuilt through [`SceneLoadKind::Battle`] (the Field build excludes the
//!   stage textures), object-list-edited by
//!   [`legaia_scene_formats::battle_backdrop::drawn_objects_tmd`] (`FUN_800513F0`
//!   drops object 1) and drawn **twice** - the second copy pre-appended here
//!   under the per-stage transform (`SCUS_942.54` mirror table
//!   `DAT_80078B50`, [`legaia_scene_formats::battle_backdrop::MirrorXTable`];
//!   half-turn fallback) with [`legaia_tmd::mesh::VramMesh::append_scaled`]'s
//!   winding flip, so the page uploads ONE mesh and the horizon closes;
//! * the **ground grid** (`func_0x801d02c0`,
//!   [`legaia_scene_formats::battle_backdrop::build_ground_grid`]) plus its per-stage
//!   depth-cue far colour (`DAT_80078C1C`,
//!   [`legaia_engine_battle_vm::battle_ground_grid::OutdoorCueTable`]);
//! * the **battle VRAM**: stage build + flame atlas (PROT 870,
//!   [`legaia_engine_scene::scene::upload_flame_atlas_into_vram`]) + per-slot
//!   monster texture injection + the party texture bands, all into a
//!   throwaway copy the page uploads while the fight runs - battle exit
//!   re-uploads the untouched field VRAM (the restore
//!   `crate::runtime::LegaiaRuntime::step_field_vram_fx`'s battle guard
//!   always assumed);
//! * **monster meshes** from the PROT 867 archive
//!   ([`legaia_actor_formats::monster_archive::MonsterMesh::battle_render_mesh`],
//!   per-slot CBA/TSB relocation + texture injection), bound to the live
//!   enemy actor slots with their idle + action clips installed on the world
//!   so the shared battle SM poses them;
//! * **party battle forms**, assembled per character from the player battle
//!   files' equipment-id sections
//!   ([`legaia_actor_formats::battle_char_assembly`], PROT 863..866) and relocated
//!   into the present-party ordinal's runtime VRAM band, with the real
//!   texture-pool pixels + battle palette overlay (PROT 1204/1205 + the
//!   PROT 1203 rest pose as the per-member fallback, exactly the native
//!   fallback ladder).
//!
//! Actors are exported **object-local** with per-vertex object ids; the page
//! poses them per frame from [`LegaiaRuntime::play_battle_actor_pose`] - the
//! live `pose_frame` the engine's own `tick_battle_animations` maintains
//! (rest pose fallback until the first battle tick lands), the same
//! `R.v + T` composition every other site animator runs.
//!
//! The **battle camera** is the SAME phase-scripted retail camera the native
//! window runs - [`legaia_engine_battle_vm::battle_cam_script`] (`FUN_801D5854`
//! framing cases, `FUN_801D829C` glides): the dialogue close-up, the far
//! "menu" framing with the idle orbit, and the per-character submenu
//! close-up, driven from the live world state by the shared `drive` on the
//! retail 2-vsync step cadence. The page consumes a ready view-projection
//! matrix ([`LegaiaRuntime::play_battle_camera_vp`], the shared
//! `battle_vp` = the native `psx_camera_mvp` composition) instead of
//! re-projecting the pose through its orbit camera.
//!
//! The effect layer that draws *on top* of this - effect-pool billboards,
//! `etmd` FX models, the move-VM scene-graph parts, the summon creature and
//! the target-select cursor tint - lives in [`crate::play_battle_fx`].
//!
//! The field move-VM stager parts are not a battle draw on either host: the
//! way into a battle re-seeds retail's actor lists (`FUN_8001E1B4`,
//! `0x8001E324..0x8001E364`), so `World::active_field_fx_part_draws` is
//! empty there (`World::field_pool_drawn`) and both hosts' `field_parts`
//! lists come back empty. The battle-intro emitter runs on the page through
//! `LegaiaRuntime::battle_intro`.
//!
//! The mid-battle VRAM re-stamps - the per-tick facial animation
//! (`legaia_engine_session::battle_vram::stamp_battle_faces`), the status CLUT recolour
//! (`engine-battle::battle_status_clut`, `FUN_8004CE2C` pass 4) and the effect
//! CLUT stage (`engine-battle::battle_effect_clut`, `FUN_801DEA50`'s palette
//! arm) - run here through [`crate::play_battle_vram`] against the
//! [`BattleRender::vram`] copy, and the page re-uploads it on
//! [`LegaiaRuntime::play_battle_vram_take_dirty`]. The party build below
//! collects each member's face tracks ([`BattleRender::faces`]) for that
//! channel, from the same player-file entries the native loader reads.

use crate::runtime::LegaiaRuntime;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::battle_stage::BattleStage;
use wasm_bindgen::prelude::*;

mod actor_exports;
mod camera;
mod stage_exports;

/// Retail 4x uniform battle world scale (base matrix `0x8007BF10` =
/// `16384 * I`; GTE `4096` = 1.0), composed per drawn object by
/// `FUN_80048A08`.
///
/// **Every battle draw class rides it**, not just the combatants: the arena
/// backdrop is registered as an ordinary background actor and goes through
/// the same path. The page composes it onto the actor draws (mesh scale +
/// pre-scaled translation); the stage class carries it in its uploaded
/// vertices instead ([`BattleMesh::stage_positions`]), because the page's
/// per-draw scale for those is `1.0`. The camera's translation trio is
/// authored in this scaled space, so a class left at raw 1x would be
/// orbited at four times the intended radius.
pub(crate) const BATTLE_WORLD_SCALE: f32 = legaia_engine_camera::projection::BATTLE_WORLD_SCALE;

/// Host-safe log: the browser console on wasm, stderr on the native test
/// build (`crate::console_log` is a hard wasm-only stub that panics off-web,
/// and this module runs under the disc-gated native oracles).
pub(crate) fn web_log(s: &str) {
    #[cfg(target_arch = "wasm32")]
    crate::console_log(s);
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{s}");
}

/// The stage shell a [`BattleRender`] can rebuild its backdrop from.
struct WebStageShell {
    tmd: legaia_tmd::Tmd,
    raw: Vec<u8>,
    second: legaia_scene_formats::battle_backdrop::SecondCopy,
    objects: Vec<usize>,
    /// Where the shell's and the spun slot's primitives link, a copy at a
    /// time (the native window's `upload_stage_shell`).
    walk: legaia_engine_scene_host::scene_host::BackdropLinkWalk,
}

/// The backdrop mesh for one object list: the shell drawn twice, the second
/// copy under the per-stage transform. The disc shell is an authored HALF;
/// the second copy closes the horizon. `append_scaled` reverses winding on a
/// negative determinant, and a mirrored copy B, which retail draws both-sided
/// (`0x48000000`), is carried once per winding; the page draws the mesh under
/// [`LegaiaRuntime::play_battle_backdrop_nclip`]
/// (`legaia_engine_scene_host::scene_host::backdrop_shell_mesh`).
fn stage_shell_mesh(
    tmd: &legaia_tmd::Tmd,
    raw: &[u8],
    second: legaia_scene_formats::battle_backdrop::SecondCopy,
    objects: &[usize],
) -> Option<BattleMesh> {
    let tmd0 = legaia_scene_formats::battle_backdrop::objects_tmd(tmd, objects);
    let (mut first, _oids, shading) = legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&tmd0, raw);
    let one = crate::packet_color::hybrid(&first, &shading);
    // The enhanced light's normals are one copy's, over its textured prims, as
    // the native window's textured half has them: taken over the whole shell,
    // a mirrored copy B's two windings cancel and it lights by facets.
    let textured: Vec<u32> = (first.indices.as_chunks::<3>().0.iter())
        .filter(|t| one[t[0] as usize * 4 + 3] != 0)
        .flatten()
        .copied()
        .collect();
    first.normals = legaia_tmd::mesh::compute_smooth_normals(&first.positions, &textured);
    // Copy A, copy B, and a both-sided copy B's reversed twin
    // (`backdrop_shell_mesh`): one packet-colour run per appended copy.
    let vmesh = legaia_engine_scene_host::scene_host::backdrop_shell_mesh(&first, second);
    let copies = vmesh.positions.len() / first.positions.len().max(1);
    let flat = one.repeat(copies);
    (!vmesh.indices.is_empty()).then_some(BattleMesh { mesh: vmesh, flat })
}

/// One copy of the backdrop's drawn slot 1 - the object the backdrop draw
/// turns about Y every frame (`BattleStageLayers`), so no second copy and no
/// transform is baked in; the page draws it twice under
/// [`LegaiaRuntime::play_battle_backdrop_spun_models`].
fn stage_slot_mesh(tmd: &legaia_tmd::Tmd, raw: &[u8], objects: &[usize]) -> Option<BattleMesh> {
    if objects.is_empty() {
        return None;
    }
    let tmd0 = legaia_scene_formats::battle_backdrop::objects_tmd(tmd, objects);
    let (vmesh, _oids, shading) = legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&tmd0, raw);
    let flat = crate::packet_color::hybrid(&vmesh, &shading);
    (!vmesh.indices.is_empty()).then_some(BattleMesh { mesh: vmesh, flat })
}

/// One page-uploadable battle mesh in the play page's scene-mesh shape.
#[derive(Clone)]
struct BattleMesh {
    mesh: legaia_tmd::mesh::VramMesh,
    /// Per-vertex `[r, g, b, textured_flag]` for the hybrid shader; empty =
    /// fully textured (the page passes `null`).
    flat: Vec<u8>,
}

impl BattleMesh {
    /// Wrap a purely-textured mesh, carrying its per-prim packet colours into
    /// the `a_flat_rgba` stream so the browser shader can run retail's
    /// `texel * colour / 128` modulation. An actor or grid uploaded with an
    /// empty stream falls back to the renderer's neutral constant, i.e. draws
    /// at the raw texel with the baked contrast thrown away.
    fn textured(mesh: legaia_tmd::mesh::VramMesh) -> Self {
        let flat = crate::packet_color::textured(&mesh);
        BattleMesh { mesh, flat }
    }

    fn positions(&self) -> Vec<f32> {
        self.mesh.positions.iter().flatten().copied().collect()
    }
    /// [`Self::positions`] lifted into the scaled battle stage space -
    /// what the **stage class** (arena backdrop + ground grid) uploads.
    ///
    /// Retail's `0x8007BF10 = 16384*I` base matrix is composed per drawn
    /// object (`FUN_80048A08`), and the arena is registered as an ordinary
    /// background *actor*, so the stage rides the same scale the combatants
    /// do. The page composes `BATTLE_WORLD_SCALE` onto the actor draws only
    /// (its per-draw `scale` field), so the stage carries it in its
    /// vertices instead - same world, one scale, no page change.
    ///
    /// Leaving the stage at raw 1x under a camera whose translation trio is
    /// authored in the scaled space orbited the eye at four times the
    /// intended radius (straight through the arena shell on one side) and
    /// drew every actor `3 * seat` away from its own ground cell. The
    /// native window's sibling is `PlayWindowApp::battle_stage_model`.
    fn stage_positions(&self) -> Vec<f32> {
        self.mesh
            .positions
            .iter()
            .flatten()
            .map(|v| v * BATTLE_WORLD_SCALE)
            .collect()
    }
    fn uvs(&self) -> Vec<u8> {
        self.mesh.uvs.iter().flatten().copied().collect()
    }
    fn cba_tsb(&self) -> Vec<u16> {
        self.mesh.cba_tsb.iter().flatten().copied().collect()
    }
}

/// A body's TMD and its bytes, shared between the bind and its rebuilds.
type TmdSrc = std::sync::Arc<(legaia_tmd::Tmd, Vec<u8>)>;

/// One battle actor's render bundle, index-parallel with the JS side's
/// per-actor mesh instances.
#[derive(Clone)]
struct BattleActorRender {
    /// World actor-table slot this mesh is bound to.
    actor_idx: usize,
    mesh: BattleMesh,
    /// Per-vertex TMD object index (the rigid part each vertex hangs from);
    /// empty = the upload is already statically posed (the PROT 1204
    /// fallback) and must never be re-posed.
    object_ids: Vec<u32>,
    /// Idle frame-0 pose, `6 x i32` per part - what
    /// [`LegaiaRuntime::play_battle_actor_pose`] serves until the world's
    /// first battle tick publishes a live `pose_frame`.
    rest_pose: Vec<i32>,
    /// The body's TMD and its bytes, kept to rebuild the object-local
    /// positions with the playing clip's morph lanes blended in
    /// ([`LegaiaRuntime::play_battle_actor_morph`]): a monster's archive TMD,
    /// an assembled party form's. `None` for a fallback party form and
    /// summon creatures.
    morph_src: Option<std::sync::Arc<(legaia_tmd::Tmd, Vec<u8>)>>,
    /// The body's TMD and bytes its **untextured half** is built from
    /// (`legaia_engine_world_views::battle_draws::battle_body_color_mesh`,
    /// the `play_battle_actor_color_*` exports): a monster's or summon
    /// creature's archive TMD, an assembled party form's. `None` for an
    /// upload with no rig to pose it by.
    color_src: Option<TmdSrc>,
}

/// The live battle render state, built on the `Field -> Battle` mode edge
/// and dropped on exit.
pub(crate) struct BattleRender {
    /// Battle VRAM (stage + flame atlas + monster/party texture bands). The
    /// page uploads this for the fight and restores the field VRAM after.
    pub(crate) vram: psx_tim::Vram,
    backdrop: Option<BattleMesh>,
    /// The backdrop's drawn slot 1, one copy ([`stage_slot_mesh`]): the
    /// object the backdrop draw spins, on a keeping stage the horizon mist
    /// ribbon. `None` on a one-object draw list.
    backdrop_spun: Option<BattleMesh>,
    /// The stage shell (TMD + raw bytes + second-copy transform) and the
    /// object list `backdrop` was built from
    /// (`SceneHost::battle_stage_object_indices`); a mid-fight change - the
    /// evolved-Cort arrival's slot-0 rebind - rebuilds `backdrop`
    /// ([`LegaiaRuntime::tick_battle_stage_shell_web`]).
    shell: Option<WebStageShell>,
    ground: Option<BattleMesh>,
    /// Ground-grid depth-cue far colour, display `0..1`, applied by the page
    /// as a **per-draw** cue on the grid mesh (the native `DrawCue` seam).
    grid_far: Option<[f32; 3]>,
    /// `DAT_80078C1C` outdoor-table membership of the stage - the battle
    /// tint pass's `DAT_8007BDA8` flag (`World::battle_actor_draw_plan`).
    outdoor: bool,
    actors: Vec<BattleActorRender>,
    /// How many of the five battle texture slots the entry build consumed.
    /// A mid-battle summon injects its creature texture into the next one
    /// ([`LegaiaRuntime::spawn_summon_creature_web`]) - the browser twin of
    /// the native window's `battle_tex_slots_used`.
    pub(crate) tex_slots_used: u8,
    /// Bumped per battle entry - and once more per mid-battle summon spawn -
    /// so the page knows to re-upload.
    pub(crate) generation: u32,
    /// Party members the per-tick facial animator is registered for
    /// ([`crate::play_battle_vram`]): only assembled members whose band
    /// holds the REAL texture-pool pixels (the face-frame strip the stamps
    /// copy from), chars 0..2 on bands 0..2 - the retail animator's own
    /// coverage.
    pub(crate) faces: Vec<crate::play_battle_vram::BattleMemberFace>,
}

impl BattleRender {
    /// Whether this fight has a stage dome - the browser twin of the native
    /// window's `battle_stage_mesh.is_some()`.
    ///
    /// The dome is what makes the open band above it sky, so it is the
    /// selector behind [`LegaiaRuntime::play_scene_clear_color`]. A battle
    /// whose stage failed to build still gets its monsters, and still gets
    /// the ordinary scene clear behind them.
    pub(crate) fn stage_present(&self) -> bool {
        self.backdrop.is_some() || self.ground.is_some()
    }

    /// World actor-table slot of each bound mesh, in mesh order. The FX
    /// exports key their per-actor rows off this so they stay
    /// index-parallel with `play_battle_actor_transforms`.
    pub(crate) fn actor_slots(&self) -> Vec<usize> {
        self.actors.iter().map(|a| a.actor_idx).collect()
    }

    /// Put the meshes in seat order. The page draws them in list order, and
    /// retail's bodies' list (`FUN_800480D8`) draws a seat at a time from seat
    /// 0: where two bodies' primitives share an ordering-table entry, the
    /// lower seat's paints last. A caller past the build bumps the generation.
    fn sort_seats(&mut self) {
        self.actors.sort_by_key(|a| a.actor_idx);
    }

    /// Mesh `i`'s world actor slot, rest packet-colour stream and per-vertex
    /// object ids - what [`crate::play_battle_limb_dim`] re-colours.
    /// Bound actor mesh `i`'s triangle list (the stream
    /// [`Self::actor_colour_stream`]'s per-vertex colours index).
    pub(crate) fn actor_indices(&self, i: usize) -> Option<&[u32]> {
        self.actors.get(i).map(|a| a.mesh.mesh.indices.as_slice())
    }

    /// Bound actor mesh `i`'s world slot.
    #[cfg(test)]
    pub(crate) fn actor_slot(&self, i: usize) -> Option<usize> {
        Some(self.actors.get(i)?.actor_idx)
    }

    /// Bound actor mesh `i`'s world slot and the TMD its untextured half is
    /// built from ([`BattleActorRender::color_src`]).
    pub(crate) fn actor_color_src(&self, i: usize) -> Option<(usize, &TmdSrc)> {
        let a = self.actors.get(i)?;
        Some((a.actor_idx, a.color_src.as_ref()?))
    }

    pub(crate) fn actor_colour_stream(&self, i: usize) -> Option<(usize, &[u8], &[u32])> {
        self.actors
            .get(i)
            .map(|a| (a.actor_idx, a.mesh.flat.as_slice(), a.object_ids.as_slice()))
    }

    /// Append a mid-battle summon creature's mesh bundle and adopt the VRAM
    /// its texture was injected into. Called by
    /// [`LegaiaRuntime::spawn_summon_creature_web`] after the world side of
    /// the seat is installed; the caller bumps the generation so the page
    /// re-uploads the battle scene with the new mesh.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push_summon_actor(
        &mut self,
        vram: psx_tim::Vram,
        tex_slot: u8,
        actor_idx: usize,
        mesh: legaia_tmd::mesh::VramMesh,
        object_ids: Vec<u32>,
        rest_pose: Vec<i32>,
        morph_src: std::sync::Arc<(legaia_tmd::Tmd, Vec<u8>)>,
    ) {
        self.vram = vram;
        self.tex_slots_used = self.tex_slots_used.max(tex_slot.saturating_add(1));
        // A second cast reuses the same seat, so replace rather than append -
        // two mesh entries bound to one actor slot would draw the creature
        // twice at identical transforms.
        self.actors.retain(|a| a.actor_idx != actor_idx);
        self.actors.push(BattleActorRender {
            actor_idx,
            mesh: BattleMesh::textured(mesh),
            object_ids,
            rest_pose,
            color_src: Some(morph_src.clone()),
            morph_src: Some(morph_src),
        });
        self.sort_seats();
    }
}

impl BattleRender {
    /// [`LegaiaRuntime::bind_split_monsters_web`]'s half: give every live
    /// monster seat without a mesh the bundle of a bound seat holding the
    /// same monster, and return how many it bound. Allocation-free while
    /// every seat is bound.
    fn bind_split_seats(&mut self, actors: &[legaia_engine_core::world::Actor]) -> usize {
        let mut bound = 0usize;
        for (i, a) in actors.iter().enumerate() {
            let Some(id) = a.battle_monster_id else {
                continue;
            };
            if !a.active || self.actors.iter().any(|r| r.actor_idx == i) {
                continue;
            }
            let Some(src) = self.actors.iter().find(|r| {
                actors
                    .get(r.actor_idx)
                    .is_some_and(|b| b.battle_monster_id == Some(id))
            }) else {
                continue;
            };
            let render = BattleActorRender {
                actor_idx: i,
                ..src.clone()
            };
            self.actors.push(render);
            bound += 1;
        }
        self.sort_seats();
        bound
    }

    /// Put a monster an expansion wave seated mid-battle on its seat: adopt
    /// the VRAM its texture was injected into and replace whatever mesh the
    /// seat drew (the downed monster it takes over from). The caller bumps
    /// the generation so the page re-uploads the battle scene.
    fn push_wave_monster(&mut self, vram: psx_tim::Vram, render: BattleActorRender) {
        self.vram = vram;
        self.actors.retain(|a| a.actor_idx != render.actor_idx);
        self.actors.push(render);
        self.sort_seats();
    }
}

/// Flatten one animation frame to the `[tx, ty, tz, rx, ry, rz] x parts`
/// stream the page animator consumes (angles unsigned 12-bit, `4096` = turn).
fn flatten_frame(frame: &[legaia_actor_formats::monster_archive::PartPose]) -> Vec<i32> {
    let mut out = Vec::with_capacity(frame.len() * 6);
    for t in frame {
        out.extend_from_slice(&[
            t.tx as i32,
            t.ty as i32,
            t.tz as i32,
            t.rx as i32,
            t.ry as i32,
            t.rz as i32,
        ]);
    }
    out
}

impl LegaiaRuntime {
    /// Across the encounter transition's frames, have what the coming battle
    /// edge reads off the disc ready: one step a display frame
    /// ([`legaia_engine_scene_host::scene_host::SceneHost::prewarm_battle_edge`]),
    /// from the frame after the transition arms, whose capture is that frame's
    /// cost. Writes no world state, so nothing the simulation or a frame
    /// draws can see whether it ran.
    pub(crate) fn step_battle_prewarm(&mut self) {
        let Some(host) = self.scene_host.host_mut() else {
            return;
        };
        let in_transition = matches!(
            host.world.encounters.session.as_ref().map(|s| s.phase()),
            Some(legaia_engine_battle::encounter::EncounterPhase::Transition { .. })
        ) && host.world.battle.intro.is_some();
        if !in_transition {
            // The hand-over frame is under way: no top-up can land inside it,
            // so the queue already holds all it will. It plays back down from
            // here.
            #[cfg(target_arch = "wasm32")]
            if self.battle_prewarm_step.is_some()
                && let Some(out) = self.audio_out.as_ref()
            {
                out.brace_for_stall(false);
            }
            self.battle_prewarm_step = None;
            return;
        }
        let step = match self.battle_prewarm_step {
            None => {
                // The hand-over frame runs long, whatever is ready for it. A
                // cue fired from here to just past it sounds later by the
                // brace, a third of the page's own queue.
                #[cfg(target_arch = "wasm32")]
                if let Some(out) = self.audio_out.as_ref() {
                    out.brace_for_stall(true);
                }
                self.battle_prewarm_step = Some(0);
                return;
            }
            Some(usize::MAX) => return,
            Some(step) => step,
        };
        self.battle_prewarm_step = Some(if host.prewarm_battle_edge(step) {
            step + 1
        } else {
            usize::MAX
        });
    }

    /// React to the `Field -> Battle` mode edge: build the battle VRAM +
    /// meshes the shared battle SM's poses are drawn with. The browser twin of the native
    /// `enter_battle_render`; soft-fails leg by leg (a scene with no stage
    /// still gets monsters over the field VRAM, a failed assembly falls back
    /// to PROT 1204, a fully failed build leaves the overlay-only battle
    /// the page had before).
    ///
    /// `stage` and `archive` are what the battle edge resolved
    /// (`battle_stage::stage_battle_world`, which has already written the
    /// world state the stage leaves - the native window's same step); this
    /// build only reads them.
    pub(crate) fn enter_battle_render(
        &mut self,
        stage: Option<BattleStage>,
        archive: Option<std::sync::Arc<Vec<u8>>>,
    ) {
        self.battle_render = None;
        // The party's forms are the engine's to build (normally already done
        // by the tick that entered the battle); this covers a battle entered
        // outside a tick.
        if let Some(host) = self.scene_host.host_mut() {
            host.ensure_battle_party_forms();
        }
        let Some(host) = self.scene_host.host() else {
            return;
        };
        let monsters = host.world.battle_monster_texture_slots();
        if monsters.is_empty() {
            return;
        }
        let Some(field_base) = host.resources.as_ref().map(|r| r.vram.clone()) else {
            return;
        };
        let Some(archive) = archive else {
            return;
        };

        // Stage backdrop (scene battle build). Its VRAM becomes the battle
        // base so the dome renders textured; field VRAM is the fallback.
        let mut vram = match &stage {
            Some(s) => s.resources.vram.clone(),
            None => field_base,
        };
        // Battle effect-texture atlas (PROT 870) into the battle copy only -
        // battle exit discards it, the field VRAM base is untouched.
        if let Err(e) =
            legaia_engine_scene::scene::upload_flame_atlas_into_vram(&host.index, &mut vram, true)
        {
            web_log(&format!("play battle: flame-atlas upload skipped: {e:#}"));
        }

        let mut backdrop = None;
        let mut backdrop_spun = None;
        let mut shell = None;
        let mut ground = None;
        let mut grid_far = None;
        let outdoor = stage.as_ref().is_some_and(|st| st.outdoor);
        // REF: FUN_800513f0 - the backdrop registration whose object-list
        // edit + second-copy transform this host consumes through
        // `legaia_scene_formats::battle_backdrop`, exactly like the native window.
        if let Some(BattleStage {
            resources,
            second,
            grid_far: gf,
            ..
        }) = &stage
        {
            let (tmd, raw) = &resources.dome;
            // `_DAT_8007B64B` (region `+8` bit 5) keeps object 1, and the
            // evolved-Cort arrival's hand-back rebinds slot 0 to it - one
            // shared kernel, `SceneHost::battle_stage_object_indices`.
            let objects = self
                .scene_host
                .host()
                .map(|h| h.battle_stage_object_indices(tmd.objects.len()))
                .unwrap_or_else(|| {
                    legaia_scene_formats::battle_backdrop::drawn_object_indices(tmd.objects.len())
                });
            // Every slot but 1 is the baked shell; slot 1 is the spun copy
            // (`SceneHost::battle_stage_layers`, the native window's split).
            let layers = legaia_engine_scene_host::scene_host::BattleStageLayers::split(&objects);
            backdrop = stage_shell_mesh(tmd, raw, *second, &layers.fixed);
            backdrop_spun = stage_slot_mesh(tmd, raw, &layers.spun);
            shell = Some(WebStageShell {
                walk: legaia_engine_scene_host::scene_host::BackdropLinkWalk::new(
                    tmd, raw, &objects, *second,
                ),
                tmd: tmd.clone(),
                raw: raw.clone(),
                second: *second,
                objects,
            });
            // Flat tiled ground grid under the actors (retail's
            // func_0x801d02c0), textured from the constant retail
            // page/CLUT/UV window the scene battle VRAM populates.
            // Pre-cue colour = the settled battle ambient (`0x8007B7B0` ->
            // `RGBC`), the same one the native host draws with. On retail's
            // own plane (the implied `VY` of each grid-local X word), linked
            // into the far bucket like the native grid.
            let grid = legaia_scene_formats::battle_backdrop::build_ground_grid_rgbc_retail_plane(
                legaia_engine_battle_vm::battle_ground_grid::GRID_RGBC_SETTLED,
            );
            if !grid.indices.is_empty() {
                ground = Some(BattleMesh::textured(grid));
                grid_far = Some(*gf);
            }
        }

        // Monster meshes: per-slot texture injection into the battle VRAM +
        // idle / action clips for the shared SM pose hook.
        let mut actors: Vec<BattleActorRender> = Vec::new();
        // The texture slots the monster binds consumed; a mid-battle summon
        // injects its creature texture into the next one.
        let mut bound_slots: Vec<u8> = Vec::new();
        for (actor_idx, monster_id, slot) in monsters {
            let mesh = match legaia_actor_formats::monster_archive::mesh(&archive, monster_id) {
                Ok(Some(m)) => m,
                Ok(None) => continue,
                Err(e) => {
                    web_log(&format!(
                        "play battle: monster {monster_id} mesh decode: {e:#}"
                    ));
                    continue;
                }
            };
            let Ok(tmd) = legaia_tmd::parse(mesh.tmd_bytes()) else {
                continue;
            };
            let Some((vmesh, object_ids)) =
                mesh.battle_render_mesh_with_object_ids(slot, &mut vram)
            else {
                continue;
            };
            // The boss effect page the loader stages behind every id above
            // `0xB2` (Cort's Mystic Shield samples it).
            legaia_actor_formats::monster_archive::write_boss_effect_page(
                &archive, monster_id, &mut vram,
            );
            if vmesh.indices.is_empty() {
                continue;
            }
            bound_slots.push(slot);
            let idle = legaia_actor_formats::monster_archive::idle_animation(&archive, monster_id)
                .ok()
                .flatten();
            let rest_pose = idle
                .as_ref()
                .and_then(|a| a.frames.first())
                .map(|f| flatten_frame(f))
                .unwrap_or_default();
            // The monster's action clips (the `+0x4C` tag table) are the
            // engine's to install - `SceneHost::tick` stages them the tick a
            // battle is up, independent of this build - so none is staged
            // here; the install below sets the texture slot and the idle.
            let src = std::sync::Arc::new((tmd, mesh.tmd_bytes().to_vec()));
            actors.push(BattleActorRender {
                actor_idx,
                mesh: BattleMesh::textured(vmesh),
                object_ids,
                rest_pose,
                morph_src: Some(src.clone()),
                color_src: Some(src),
            });
        }
        let tex_slots_used =
            legaia_engine_battle::battle_party_form::monster_tex_slots_used(bound_slots);

        // Party battle forms per present-party ordinal: the CHARACTER picks
        // the content (player file 863 + cslot), the ORDINAL picks the
        // runtime texture band - the live-verified retail rule. The engine
        // built and installed them at battle entry
        // (`SceneHost::ensure_battle_party_forms`, run by `SceneHost::tick`
        // for every session): clips, art bank and art records are already on
        // the actors. This page replays the band pixels into its battle VRAM
        // and takes the meshes and face tracks.
        let mut party_faces: Vec<crate::play_battle_vram::BattleMemberFace> = Vec::new();
        if let Some(party) = host.battle_party_forms() {
            party.vram_writes.replay(&mut vram);
            for form in &party.forms {
                if let Some(render) = party_actor_render(form) {
                    actors.push(render);
                    // Facial animation (FUN_8004C7B4): register the member's
                    // per-action face tracks so the per-tick stamp pass
                    // (`tick_battle_vram_channel`) re-stamps the current
                    // eye/mouth frame onto the band's live face rows.
                    if let Some(tracks) = form.face_tracks.clone() {
                        party_faces.push(crate::play_battle_vram::BattleMemberFace::new(
                            form.member,
                            form.cslot,
                            tracks,
                            form.art_face_tracks.clone(),
                        ));
                    }
                }
            }
        }

        if actors.is_empty() {
            return;
        }

        // Each monster's texture slot and idle clip are the world's,
        // installed on the battle edge (`battle_stage::stage_battle_world`).
        let faces = party_faces;
        // The battle boundary: retail rebuilds the battle context (the
        // `+0x220` Stone latches and the per-slot palette copies) per
        // fight, and the bands are re-assigned per fight here too - a
        // pristine copy from the last fight would restage the wrong
        // palette. The latch arm (`sync_status`) runs later this same tick.
        self.battle_hud.status_clut.reset();

        self.battle_render_generation = self.battle_render_generation.wrapping_add(1);
        web_log(&format!(
            "play battle: 3D render built ({} actor meshes, backdrop {}, grid {}, {} faces)",
            actors.len(),
            backdrop.is_some(),
            ground.is_some(),
            faces.len()
        ));
        // Built monsters first, for their texture slots; drawn by seat.
        actors.sort_by_key(|a| a.actor_idx);
        self.battle_render = Some(BattleRender {
            vram,
            backdrop,
            backdrop_spun,
            shell,
            ground,
            grid_far,
            outdoor,
            actors,
            tex_slots_used,
            generation: self.battle_render_generation,
            faces,
        });
    }

    /// Stage-module render edits, mid-fight - the browser twin of the native
    /// `tick_battle_stage_shell`: apply the battle `MoveImage`s a stage
    /// module queued (`World::apply_battle_vram_moves`) to the battle VRAM,
    /// and rebuild the backdrop when its object list changed
    /// (`SceneHost::battle_stage_object_indices`), bumping the generation so
    /// the page re-uploads the battle scene.
    pub(crate) fn tick_battle_stage_shell_web(&mut self) {
        let Some(host) = self.scene_host.host_mut() else {
            return;
        };
        // The stage module's VRAM edit is the shared re-stamp step's
        // (`step_battle_vram_edits`); this is the mesh half.
        let Some(br) = self.battle_render.as_mut() else {
            return;
        };
        let Some(sh) = br.shell.as_mut() else {
            return;
        };
        let objects = host.battle_stage_object_indices(sh.tmd.objects.len());
        if objects == sh.objects {
            return;
        }
        let layers = legaia_engine_scene_host::scene_host::BattleStageLayers::split(&objects);
        br.backdrop = stage_shell_mesh(&sh.tmd, &sh.raw, sh.second, &layers.fixed);
        br.backdrop_spun = stage_slot_mesh(&sh.tmd, &sh.raw, &layers.spun);
        sh.walk = legaia_engine_scene_host::scene_host::BackdropLinkWalk::new(
            &sh.tmd, &sh.raw, &objects, sh.second,
        );
        sh.objects = objects;
        self.battle_render_generation = self.battle_render_generation.wrapping_add(1);
        br.generation = self.battle_render_generation;
    }

    /// Bind the meshes of the monsters an expansion pack's wave seated since
    /// the last tick - the browser twin of the native window's
    /// `bind_wave_monsters`. The world half (each seat's texture slot and
    /// idle) is the session step both hosts run
    /// (`battle_stage::stage_wave_monsters`), whether or not this page holds
    /// a battle render; the render half injects each texture into its slot
    /// and swaps the seat's mesh, as [`Self::enter_battle_render`] builds the
    /// opening monsters'. Nothing arrives without a pack.
    pub(crate) fn bind_wave_monsters_web(&mut self) {
        let Some(host) = self.scene_host.host_mut() else {
            return;
        };
        if host.world.mode != legaia_engine_mode::mode::SceneMode::Battle {
            return;
        }
        // Runs per battle tick: the index's shared copy, never a clone of the
        // whole archive.
        let archive = host
            .index
            .entry_bytes(legaia_engine_session::battle_stage::MONSTER_ARCHIVE_PROT_INDEX)
            .ok();
        let seats = legaia_engine_session::battle_stage::stage_wave_monsters(
            host,
            archive.as_deref().map(Vec::as_slice),
        );
        let (Some(archive), false) = (archive, seats.is_empty()) else {
            return;
        };
        let Some(br) = self.battle_render.as_mut() else {
            return;
        };
        let mut vram = br.vram.clone();
        let mut bound = 0usize;
        for seat in seats {
            let Ok(Some(mesh)) =
                legaia_actor_formats::monster_archive::mesh(&archive, seat.monster_id)
            else {
                continue;
            };
            let Ok(tmd) = legaia_tmd::parse(mesh.tmd_bytes()) else {
                continue;
            };
            let Some((vmesh, object_ids)) =
                mesh.battle_render_mesh_with_object_ids(seat.tex_slot, &mut vram)
            else {
                continue;
            };
            legaia_actor_formats::monster_archive::write_boss_effect_page(
                &archive,
                seat.monster_id,
                &mut vram,
            );
            if vmesh.indices.is_empty() {
                continue;
            }
            let rest_pose =
                legaia_actor_formats::monster_archive::idle_animation(&archive, seat.monster_id)
                    .ok()
                    .flatten()
                    .and_then(|a| a.frames.first().map(|f| flatten_frame(f)))
                    .unwrap_or_default();
            let src = std::sync::Arc::new((tmd, mesh.tmd_bytes().to_vec()));
            br.push_wave_monster(
                vram.clone(),
                BattleActorRender {
                    actor_idx: seat.actor,
                    mesh: BattleMesh::textured(vmesh),
                    object_ids,
                    rest_pose,
                    morph_src: Some(src.clone()),
                    color_src: Some(src),
                },
            );
            bound += 1;
        }
        if bound == 0 {
            return;
        }
        self.battle_render_generation = self.battle_render_generation.wrapping_add(1);
        br.generation = self.battle_render_generation;
        web_log(&format!("play battle: bound {bound} wave monster mesh(es)"));
    }

    /// Bind the mesh of a monster seat a cast split off a seated monster
    /// mid-fight: Divide's clone (PROT 0940, `0x801F78B8`). Retail's clone
    /// shares its caster's monster record (`0x801C9348[seat] =
    /// 0x801C9348[caster]`) and its display template's model word
    /// (`0x80076764[seat].+0x04` from the caster's row, `0x801F7E78..
    /// 0x801F7E9C`), so it draws the caster's mesh out of the caster's
    /// texture band - nothing new is uploaded. The browser twin of the native
    /// window, whose clone draws through the `tmd_binding` it copied off the
    /// caster. Without it the page has no mesh for the seat: the clone can be
    /// targeted but is never drawn.
    pub(crate) fn bind_split_monsters_web(&mut self) {
        let (Some(host), Some(br)) = (self.scene_host.host(), self.battle_render.as_mut()) else {
            return;
        };
        if host.world.mode != legaia_engine_mode::mode::SceneMode::Battle {
            return;
        }
        let bound = br.bind_split_seats(&host.world.actors);
        if bound == 0 {
            return;
        }
        self.battle_render_generation = self.battle_render_generation.wrapping_add(1);
        br.generation = self.battle_render_generation;
        web_log(&format!(
            "play battle: bound {bound} split monster mesh(es)"
        ));
    }

    /// Drop the battle render state on the `Battle -> Field` edge. The page
    /// notices `play_battle_active()` fall and restores the field VRAM
    /// texture from `field_vram_bytes` - the field-side copy was never
    /// touched, exactly the native exit contract.
    pub(crate) fn exit_battle_render(&mut self) {
        self.battle_render = None;
        // Release the host-side summon seat. `World::finish_battle` restores
        // the engine actor table, but the slot index is this host's and used
        // to survive into the next fight, where the second cast would reuse a
        // seat the new battle had already handed out.
        // The same release the native window runs (`World::release_summon_seat`):
        // mesh binding, texture slot, clip and pose all go with the seat.
        if let Some(slot) = self.summon_actor_slot.take()
            && let Some(host) = self.scene_host.host_mut()
        {
            host.world.release_summon_seat(slot);
        }
    }
}

/// The page's render record for a party member's battle form: an assembled
/// form uploads unposed with its object ids and frame-0 rest pose (the page
/// animator poses it per frame); a PROT 1204 fallback uploads pre-posed from
/// its PROT 1203 record and is never re-posed.
fn party_actor_render(
    form: &legaia_engine_battle::battle_party_form::PartyBattleForm,
) -> Option<BattleActorRender> {
    let (vmesh, object_ids, rest_pose) = if form.assembled {
        let (vmesh, object_ids) =
            legaia_tmd::mesh::tmd_to_vram_mesh_with_object_ids(&form.tmd, &form.tmd_bytes);
        let rest_pose = form
            .idle
            .as_ref()
            .and_then(|a| a.frames.first())
            .map(|f| flatten_frame(f))
            .unwrap_or_default();
        (vmesh, object_ids, rest_pose)
    } else if form.rest_pose.is_empty() {
        let vmesh = legaia_tmd::mesh::tmd_to_vram_mesh(&form.tmd, &form.tmd_bytes);
        (vmesh, Vec::new(), Vec::new())
    } else {
        let vmesh = legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot(
            &form.tmd,
            &form.tmd_bytes,
            &form.rest_pose,
        );
        (vmesh, Vec::new(), Vec::new())
    };
    if vmesh.indices.is_empty() {
        return None;
    }
    // The untextured half poses by the same object ids, so only a rigged
    // (assembled) form carries one. The textured half takes the same
    // source for the playing clip's morph lanes: a party seat's lanes are
    // linked out of its equipment sections at load (`FUN_80052FA0`), and
    // `World::battle_morphed_tmd` blends them as it does a monster's, so a
    // weapon that bends through its swing (Noa's `0x11`) bends here too.
    let color_src = (!object_ids.is_empty())
        .then(|| std::sync::Arc::new((form.tmd.clone(), form.tmd_bytes.clone())));
    Some(BattleActorRender {
        actor_idx: form.member,
        mesh: BattleMesh::textured(vmesh),
        object_ids,
        rest_pose,
        morph_src: color_src.clone(),
        color_src,
    })
}

#[cfg(test)]
mod battle_cam_web_tests;
#[cfg(test)]
mod party_morph_tests;
#[cfg(test)]
mod split_seat_tests;

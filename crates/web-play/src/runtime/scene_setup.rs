//! Scene entry: `enter_field` and its JsValue-free core, the New Game slate,
//! and the page-facing render state rebuilt for the entered scene (map, NPC
//! clips, player seat and rig).

use super::*;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Boot a named CDNAME scene (e.g. `"town01"`) and assemble everything the
    /// page draws. This is the real field entry: the scene's assets, the
    /// walkability grid + elevation overrides, the MAN system script, the player
    /// install, the encounter session. World-map labels (`map01`..`map03`) route
    /// through the world-map entry, which installs the overworld controller
    /// instead.
    ///
    /// Returns the same JSON as [`Self::state_json`]. Throws when the disc isn't
    /// loaded or the label is unknown.
    pub fn enter_field(&mut self, name: &str) -> Result<String, JsValue> {
        // The scene list is up beside an open pause menu, which would stay on
        // over the picked scene and hold its music. (The native Scenes page
        // opens over the field alone.)
        self.play_menu_close();
        self.enter_field_core(name, false)
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Establish a fresh New Game slate - the browser twin of the native
    /// `BootSession::begin_new_game`: `World::begin_new_game` (flags, money,
    /// bag, clock, pending transitions) plus the SCUS starting party + bag.
    /// The page used to enter `opdeene` without this, so after a Continue,
    /// a card import or a picker visit a "New game" kept the old roster,
    /// gold and story flags.
    pub fn begin_new_game(&mut self) {
        // With a disc loaded this is the session's own slate
        // (`BootSession::begin_new_game_slate`: the seeded world, and the
        // title theme stopped so the prologue's own BGM or its scripted
        // silence owns the audio).
        if let Some(session) = self.scene_host.session_mut() {
            session.begin_new_game_slate();
            return;
        }
        if let Some(d) = self.scene_host.director_mut() {
            use legaia_engine_scene_host::scene_host::BgmDirector;
            d.stop();
        }
        self.world.begin_new_game();
    }
}

impl LegaiaRuntime {
    /// JsValue-free body of [`Self::enter_field`]. `resume` marks a card
    /// load's entry ([`crate::resume`]), whose save the shared kernel
    /// applies after this returns; `false` for a picker / door /
    /// opening-chain entry.
    pub(crate) fn enter_field_core(&mut self, name: &str, resume: bool) -> Result<String, String> {
        self.enter_field_seated(name, resume, EntrySeat::Story)
    }

    /// Enter a leg of the New Game opening: no picker seat is armed, as the
    /// native `BootSession::enter_field_live` arms none. Arming one walked
    /// every scene on the disc for its arrivals first
    /// (`SceneHost::arrival_catalog`), a quarter of the New Game's load on
    /// this page, for a seat the opening never takes.
    pub(crate) fn enter_opening_field(&mut self, name: &str) -> Result<String, String> {
        self.enter_field_seated(name, false, EntrySeat::Opening)
    }

    /// A **plain** picker visit to `name`: staged as [`Self::enter_field`]
    /// stages it, but seated by the default door rule
    /// (`SceneHost::arm_picker_entry_seat`) without the selector's entry
    /// beat (`SceneHost::arm_picker_story_entry`), so no arrival cutscene
    /// plays. It is the seat the map viewer's live preview takes
    /// (`legaia_engine_scene_host::scene_live::LiveScene`), which is what a
    /// side-by-side comparison of the two hosts needs. Rust-side only: the
    /// page's scene list enters through [`Self::enter_field`].
    pub fn enter_field_plain(&mut self, name: &str) -> Result<String, String> {
        self.enter_field_seated(name, false, EntrySeat::Plain)
    }

    /// [`Self::enter_field_core`] with the seat rule chosen.
    fn enter_field_seated(
        &mut self,
        name: &str,
        resume: bool,
        seat: EntrySeat,
    ) -> Result<String, String> {
        self.field_morph_last.clear();
        self.field_object_morph.clear();
        let host = self
            .scene_host
            .host_mut()
            .ok_or_else(|| "enter_field: call load_disc first".to_string())?;
        // Faithful-play arming, matching the native play-window's flags:
        // dialogue through the field VM (so branch handlers - flag sets,
        // GIVE_ITEM, scene changes - actually execute), retail's leading-edge
        // wall footprint, solid NPC bodies, per-step terrain follow, and NPCs
        // walking their MAN-authored routes.
        host.world.toggles.use_vm_dialogue = true;
        // The page lands its drawn frame for a framebuffer-reading `43 12`
        // copy (`play_land_frame_grab`), as the native window does.
        host.world.enable_frame_grab(true);
        host.world.locomotion.follow_terrain_height = true;
        // Retail's footing glide (`FUN_801D1BA0`), over the step snap.
        host.world.locomotion.vertical_settle = true;
        host.world.locomotion.leading_edge_wall_probes = true;
        host.world.npcs.solid = true;
        host.world.npcs.animate = true;
        // Free-roam story staging for PICKER entries only - the engine's one
        // rule (`World::stage_picker_entry`), shared with the native
        // `--scene` entry. The opening chain's legs and the prologue skip's
        // `town01` re-enter through here too, and a card Load's resume is not
        // a picker visit either.
        host.world.stage_picker_entry(name, resume);
        // A picked scene seats the party where the disc's doors land them,
        // on the story arrival whose entry beat plays there when the scene
        // has one (`SceneHost::arm_picker_story_entry`, the native `--scene`
        // entry's and Scenes page's rule too). The arm stands down for the
        // opening chain's legs and a cutscene-owned entry; a card Load's
        // resume carries its own seat.
        if !resume {
            match seat {
                EntrySeat::Story => {
                    host.arm_picker_story_entry(name);
                }
                EntrySeat::Plain => {
                    host.arm_picker_entry_seat(name);
                }
                EntrySeat::Opening => {}
            }
        }
        // The page's runtime twins of the native launch switches
        // (`crate::play_toggles`).
        self.apply_page_toggles();
        let host = self
            .scene_host
            .host_mut()
            .ok_or_else(|| "enter_field: call load_disc first".to_string())?;
        let world_map = legaia_engine_scene::scene::is_world_map_scene(name);
        if world_map {
            host.enter_world_map_scene(name)
                .map_err(|e| format!("enter_field({name}): {e:#}"))?;
            // A picked overworld starts in walk mode with the retail top-view
            // debug camera reachable through its own chord
            // (`_DAT_8007B98C`); a Load or a New Game does not arm it. The
            // engine's one rule, which the native `--scene` entry asks too.
            if !resume {
                host.world.arm_picker_world_map_debug();
            }
        } else {
            host.enter_field_scene(name, 0)
                .map_err(|e| format!("enter_field({name}): {e:#}"))?;
        }
        // The scene host cleared the WORLD's camera state (timeline, op-0x45
        // params); this is the engine camera's half, which only an in-world
        // `SceneEntered` tick otherwise runs. Without it a scene picked
        // mid-cutscene kept the interrupted shot's globals and focus latch
        // and was framed by the old scene's camera. The native
        // `BootSession::enter_field_live` is the paired site.
        self.scene_host.camera_mut().reset_for_scene_entry();
        if !world_map {
            // Retail reaches the field through the mode table, not through a
            // call: whoever wants the field stores `MAIN INIT` (2) and mode
            // 2's handler stages the field overlay, calls the per-scene
            // initializer and hands the word to `MAIN MODE` at `0x80025E50`.
            // `BootSession::enter_field_live` performs exactly this pair, and
            // the overworld's entry (`enter_world_map_live`) performs
            // neither - so the branch above is the same branch the native
            // host takes. Without it this page's word arrived at `MAIN MODE`
            // through `adopt_world_mode` alone, one frame late and with no
            // INIT frame in the trace at all.
            let plan = self.seat_enter(legaia_engine_mode::mode::GameMode::MainInit);
            debug_assert!(
                matches!(plan, Some(legaia_engine_mode::mode::ModeInitPlan::Stage(st))
                    if st.overlay_entry == legaia_engine_title::title_overlay::FIELD_SCENE_INIT_PC),
                "MAIN INIT's plan should name the per-scene initializer"
            );
        }
        if self.live_battles {
            self.arm_live_battles(name);
        }
        // A split entry's render state is the page's next call
        // (`play_load_build_render_state`). Only an opening leg and a resume
        // split.
        let split = self.load_split_entry && (resume || matches!(seat, EntrySeat::Opening));
        if !split {
            self.load_split_entry = false;
            self.rebuild_render_state().map_err(js_error_text)?;
        }
        // A deliberate scene boot restages BGM from scratch: clear the dedupe
        // latch, so the scene's own op-`0x35` start is honoured (and re-stages
        // its track's bank) even if it names the track already playing. No
        // scene bank is staged: retail loads a bank only with its track
        // (`legaia_engine_scene_host::scene_host::SCENE_LOCAL_BGM_FALLBACK_ID`).
        // New scene -> drop any SFX cues still queued for the old one, and
        // fade out what the old scene still has sounding before the new
        // scene's bank is uploaded (`AudioDirector::begin_scene_switch`, the
        // native direct entry's call too).
        if let Some(d) = self.scene_host.director_mut() {
            d.begin_scene_switch();
        }
        // A card Load's score hand-off lands here: stop whatever was
        // sounding (the title theme), then restore the track the entry
        // started, so the scene's own start of that track finds it already
        // sounding.
        self.run_pending_bgm_handoff();
        Ok(self.state_json())
    }
}

/// How an entry seats the player.
#[derive(Clone, Copy)]
enum EntrySeat {
    /// The scene picker's: on the scene's story arrival, whose entry beat
    /// plays (`SceneHost::arm_picker_story_entry`).
    Story,
    /// The default door seat (`SceneHost::arm_picker_entry_seat`).
    Plain,
    /// None armed: the New Game opening's own.
    Opening,
}

/// A `JsValue` error as text, without touching the JS runtime off-wasm
/// (where every `JsValue` accessor panics) - the testable cores return
/// `String` errors.
fn js_error_text(e: JsValue) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        e.as_string()
            .unwrap_or_else(|| "rebuild_render_state failed".to_string())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = e;
        "rebuild_render_state failed".to_string()
    }
}

impl LegaiaRuntime {
    /// Rebuild the page-facing render state for the scene the host now holds:
    /// the assembled map, the lead's posed mesh, the NPC catalog. Runs on scene
    /// entry and on every door the engine walks through.
    pub(crate) fn rebuild_render_state(&mut self) -> Result<(), JsValue> {
        self.begin_render_state()?;
        while self.step_render_state() {}
        Ok(())
    }

    /// The first part of [`Self::rebuild_render_state`]: the scene's draws.
    /// [`Self::step_render_state`] runs the rest.
    pub(crate) fn begin_render_state(&mut self) -> Result<(), JsValue> {
        // A scene swap drops the previous scene's script-spawned actors
        // with it (the MAN loader's retire sweep); the page re-uploads
        // whatever the new scene spawns.
        self.pending_dynamic_mesh_slots.clear();
        self.dynamic_mesh_slots.clear();
        self.scene_aabb = None;
        self.dynamic_mesh_cur = None;
        self.field = None;
        self.player = None;
        self.actors.clear();
        self.scene_anm = None;
        self.locomotion_anm = None;
        self.field_vram_anim = None;
        // The scene's light sets are the static draws' and the actors': the
        // native window derives them on every scene load, so a door back into
        // a scene of the same name (its story-hidden placements and its
        // actors re-staged) derives them afresh here too.
        self.scene_lights = None;
        self.occluder_build = None;
        let Some(host) = self.scene_host.host() else {
            return Ok(());
        };
        let (Some(scene), Some(res)) = (host.scene.as_ref(), host.resources.as_ref()) else {
            return Err(JsValue::from_str(
                "enter: the scene loaded but built no resources",
            ));
        };
        let name = scene.name.clone();
        let is_world_map = legaia_engine_scene::scene::is_world_map_scene(&name);
        let follow = host.world.object_floor_follow_records();
        let (field, occluders) = crate::play::begin_field_render(
            &host.index,
            scene,
            res,
            is_world_map,
            &host.world.object_render_scales(),
            &|r, x, z| host.world.object_floor_follow_y(&follow, r, x, z),
        );
        self.field = Some(field);
        self.occluder_build = Some(occluders);
        Ok(())
    }

    /// Run the next part of a render state begun: the occlusion fade's
    /// triangles in steps, then what is left in one. `true` while more is
    /// left.
    pub(crate) fn step_render_state(&mut self) -> bool {
        let Some(mut build) = self.occluder_build.take() else {
            return false;
        };
        if let Some(res) = (self.scene_host.host()).and_then(|h| h.resources.as_ref())
            && let Some(field) = self.field.as_mut()
            && build.step(field, res)
        {
            self.occluder_build = Some(build);
            return true;
        }
        self.finish_render_state();
        false
    }

    fn finish_render_state(&mut self) {
        let is_world_map = self.field.as_ref().is_some_and(|f| f.is_world_map);
        // The sea past the map's edge, which a wide map display reaches (the
        // native window's call at its ground upload).
        // Open field ground runs on likewise, for a wide view.
        if !self.page_toggles.retail
            && let Some(hf) = self.field.as_mut().and_then(|f| f.ground.as_mut())
            && let Some(scene) = self.scene_host.host().and_then(|h| h.scene.as_ref())
        {
            if is_world_map {
                legaia_engine_scene::sea_apron::extend(hf);
            } else {
                legaia_engine_scene::ground_apron::extend(hf, &scene.name);
            }
        }
        // Volumetric fog: where the ground is, so the bank lies on it and
        // spills off its rims - the call the native window makes at its
        // scene load (`install_fog_ground`), over the same static draws:
        // less the story-hidden placements, each at its render scale.
        if let Some(host) = self.scene_host.host_mut()
            && let (Some(scene), Some(res)) = (host.scene.as_ref(), host.resources.as_ref())
            && let Some(fr) = self.field.as_ref()
        {
            let hidden = host.world.hidden_object_records();
            let (fog_placements, fog_scales): (Vec<_>, Vec<_>) = fr
                .placements
                .iter()
                .cloned()
                .zip(fr.placement_scales.iter().copied())
                .zip(&fr.placement_keys)
                .filter(|(_, r)| !r.is_some_and(|r| hidden.contains(&r)))
                .map(|(p, _)| p)
                .unzip();
            let source = legaia_engine_scene::fog_ground::source_for_scene(
                &fr.terrain,
                &fog_placements,
                &fog_scales,
                res,
                scene,
                &host.index,
            );
            host.world.fog_volume.set_ground_source(&scene.name, source);
        }
        // The scene's actors, bound to the world by the step the native
        // window runs too (`scene_actors::bind_scene_actors`): the lead's
        // locomotion clips, the NPC clip cursors, the floor snap. It hands
        // back the pose sources (the scene bundle poses the MAN NPCs and the
        // bound placed props; the locomotion bundle the global-pool
        // specials), the NPC catalog and the clip players the actor layer
        // draws from; the lead's mesh is this page's own.
        self.bind_scene_actors();
        self.build_player_rig();
        // CLUT-walk shimmer (water / waterfall scenes): parse the bundle's
        // type-6 walker table and park its source strips into the host's
        // VRAM - this must land before the page's post-entry
        // `field_vram_bytes` upload, which is why it lives in the rebuild.
        // The ambient move-VM tree needs no sibling here: the scene host
        // spawned it into the live world at scene entry, and
        // `step_field_vram_fx` drains it against the same VRAM.
        self.field_vram_anim = None;
        if let Some(host) = self.scene_host.host_mut()
            && let (Some(scene), Some(res)) = (host.scene.as_ref(), host.resources.as_mut())
        {
            let frame_step = host.world.clock.frame_step.max(1);
            // One resolve + park for every host
            // (`legaia_engine_scene::clut_walk_anim::ClutWalkAnim::install`):
            // the type-6 table on a field scene, the kingdom's slot-5 table
            // on an overworld, the Drake complement rows, and the legacy
            // ocean-head fallback.
            if let Some(install) = legaia_engine_scene::clut_walk_anim::ClutWalkAnim::install(
                scene,
                &host.index,
                &mut res.vram,
            ) {
                if install.ocean_fallback {
                    crate::console_log(
                        "play: no slot-5 CLUT-walk table in the kingdom bundle; \
                         falling back to the legacy ocean-head cycle",
                    );
                }
                for (x, y) in &install.missing_cells {
                    crate::console_log(&format!(
                        "play: CLUT-walk source cell ({x}, {y}) has no VRAM data \
                         (strip residency gap)"
                    ));
                }
                self.field_vram_anim = Some(crate::field_scene_anim::FieldSceneAnim::clut_only(
                    install.anim,
                    frame_step,
                ));
            }
        }
    }

    /// Bind the entered scene's actors
    /// ([`legaia_engine_session::scene_actors::bind_scene_actors`]) and
    /// adopt what it resolved into the actor layer
    /// ([`crate::field_actors::FieldActors::adopt`]).
    fn bind_scene_actors(&mut self) {
        let Some(host) = self.scene_host.host_mut() else {
            self.actors.clear();
            return;
        };
        let mut b = legaia_engine_session::scene_actors::bind_scene_actors(host);
        self.scene_anm = b.scene_anm.take();
        self.locomotion_anm = b.locomotion_anm.take();
        self.actors.adopt(b);
    }

    /// A `CC F8 50` re-staged the player's model, or the party's lead moved:
    /// rebuild the rig from the new mesh, the native window's twin
    /// (`rebind_live_npc_models` there drains the same signal).
    pub(crate) fn follow_player_rig_change(&mut self) {
        if let Some(h) = self.scene_host.host_mut()
            && h.world.take_player_rig_change()
        {
            legaia_engine_session::scene_actors::rebind_lead_rig(h, self.locomotion_anm.as_ref());
            self.build_player_rig();
        }
    }

    /// Resolve the lead's field-form mesh out of the global TMD pool (PROT 0874
    /// §0, seeded by `enter_field_scene`). The clips the world ticks into the
    /// player actor's `pose_frame` are the world's, bound by
    /// `scene_actors::bind_lead_rig`.
    ///
    /// Mirrors the native play-window's player bind: the disc TMD's object table
    /// is truncated to the clip's bone count (retail caps the live object count
    /// at 10 - groups 10/11 are equipment-swap templates and are never drawn), so
    /// bone `i` poses object `i`.
    /// REF: FUN_8001E890
    pub(super) fn build_player_rig(&mut self) {
        let Some(host) = self.scene_host.host_mut() else {
            return;
        };
        // The overworld draws the lead's field form too (retail walks the
        // same mesh across the continent; the native window binds it on
        // both), so a kingdom scene keeps the rig. So does an expansion
        // mode: a golf round or race played on a pack map enters its map
        // under the mode seat, with the leader as its golfer or racer.
        if !matches!(
            host.world.mode,
            SceneMode::Field | SceneMode::WorldMap | SceneMode::Expansion
        ) {
            return;
        }
        let roster_lead = usize::from(host.world.field_leader());
        // The lead's field form, or the model a `CC F8 50` re-staged the
        // player onto - one resolution for both hosts
        // (`SceneHost::player_rig_mesh`).
        let Some(g) = host.player_rig_mesh() else {
            crate::console_log(&format!(
                "play: no rig mesh for roster slot {roster_lead} (model {:?})",
                host.world.locomotion.player_live_model
            ));
            return;
        };
        // The party locomotion bundle (PROT 0874 §1) banks the Vahn / Noa / Gala
        // trio only. The bone cap follows the MESH's slot (a scene-bank model
        // has none); the clip player stays the roster lead's, whose settle
        // pick binds scene records itself while the party-bank bit is down.
        let locomotion_bank = host
            .index
            .entry_bytes(legaia_actor_formats::character_pack::PROT_ENTRY_INDEX)
            .ok()
            .and_then(|b| legaia_actor_formats::character_pack::field_locomotion_anm(&b).ok());
        let lead = g.party_slot.unwrap_or(usize::MAX);
        let rec = |slot| legaia_actor_formats::character_pack::locomotion_record_index(lead, slot);
        let bones = locomotion_bank
            .as_ref()
            .filter(|_| lead <= 2)
            .and_then(|bundle| {
                let idx = rec(legaia_actor_formats::character_pack::LOCOMOTION_IDLE_SLOT);
                bundle.record(idx).ok().map(|r| r.bone_count as usize)
            });
        let mut tmd = g.tmd.clone();
        if let Some(b) = bones {
            tmd.objects.truncate(b);
        }
        let (base, object_ids, shading) =
            legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&tmd, &g.raw);
        if base.indices.is_empty() {
            crate::console_log("play: the lead's field mesh has no renderable prims");
            return;
        }
        let flat = crate::packet_color::hybrid(&base, &shading);
        let posed = Vec::with_capacity(base.positions.len() * 3);
        self.player = Some(PlayerRig {
            base,
            object_ids,
            flat,
            posed,
        });
        self.player_rig_gen = self.player_rig_gen.wrapping_add(1);
    }
}

//! `SceneHost` construction, PROT/disc/extracted openers, scene loading, and simple accessors.

use super::*;

impl SceneHost {
    /// A game leaves the title: its next scene entry loads over the title's
    /// VRAM. A scene load keeps the words it does not upload, as the
    /// GPU does (`WorldToggles::field_vram_carry`), and the opening's palette
    /// cyclers read them back.
    ///
    /// At a `cold` title ([`legaia_engine_core::world::World::title_is_cold`],
    /// read before the title's random word is taken) the image of whatever the
    /// host ran behind the menu goes: no console has loaded a scene before it.
    /// After a game, that game's words stand wherever the title's own pages do
    /// not cover them.
    ///
    /// The image is staged, not written into the running scene's: a load that
    /// enters no scene leaves the player in one that still draws its own.
    pub fn leave_title_vram(&mut self, cold: bool) {
        let mut vram = match self.resources.as_ref() {
            Some(res) if !cold => res.vram.clone(),
            _ => psx_tim::Vram::new(),
        };
        if let Err(err) = legaia_engine_scene::scene::upload_title_textures(&self.index, &mut vram)
        {
            log::warn!("title textures not uploaded: {err:#}");
        }
        self.entry_vram = Some(vram);
    }

    /// The next scene entry loads over `vram`, as a door's entry loads over the
    /// image of the scene it leaves (`WorldToggles::field_vram_carry`): a
    /// harness that enters a scene cold hands over what stood there. It takes
    /// the place of a title's image staged since.
    pub fn enter_over_vram(&mut self, vram: psx_tim::Vram) {
        self.left_vram = Some(vram);
    }

    /// Where a save written now would resume: the loaded scene's CDNAME
    /// label and its banner name (the scene MAN's section 2, the string
    /// retail's `FUN_8003AEB0` installs as the entry banner and copies into
    /// the save-state location field - `docs/formats/place-names.md`). Both
    /// empty when no scene is loaded; the location alone is empty for a
    /// scene whose MAN carries no printable banner (the Shift-JIS endings).
    ///
    /// The MAN is re-read from the PROT index rather than cached: it runs
    /// once per save. The native session and the page's card / LGSF writers
    /// each carried a copy of this derivation; this is the one both call.
    pub fn current_resume(&self) -> legaia_save::SaveResume {
        let Some(scene) = self.scene.as_ref() else {
            return legaia_save::SaveResume::default();
        };
        let location = scene
            .field_man_payload(&self.index)
            .ok()
            .flatten()
            .and_then(|man| legaia_scene_formats::place_names::scene_name(&man))
            .map(|n| n.name)
            .unwrap_or_default();
        legaia_save::SaveResume {
            scene: scene.name.clone(),
            location,
        }
    }

    /// Build a host over an already-opened ProtIndex.
    pub fn new(index: Arc<ProtIndex>) -> Self {
        let mut world = legaia_engine_core::world::World::default();
        // The menu-warp drain resolves a quick-travel `scene_id` (a raw
        // CDNAME TOC index) against this map; installing it here means every
        // host that builds a SceneHost gets the Door of Wind warp for free.
        if let Some(map) = index.cdname_map() {
            world.install_scene_toc_names(map.clone());
        }
        Self {
            index,
            world,
            scene: None,
            assets: None,
            resources: None,
            entry_vram: None,
            left_vram: None,
            model_bank: legaia_engine_scene::model_bank::SceneModelBank::default(),
            frame_time: legaia_engine_core::FrameTime::new(),
            map_resolver: Box::new(NullMapIdResolver),
            monster_archive_cache: None,
            bse_bank_cache: None,
            move_power_loaded: false,
            battle_tutorial_loaded: false,
            cast_effect_pool_loaded: false,
            battle_party_forms: None,
            party_form_memo: Default::default(),
            battle_stage_memo: Default::default(),
            map_display_links: Default::default(),
            battle_link: None,
            battle_link_scratch: Default::default(),
            battle_link_pages: Default::default(),
            battle_link_second: None,
            battle_link_creature: None,
            battle_link_last: Default::default(),
            last_minigame_warp: None,
            headless_clip_banks: None,
            pending_entry_seat: None,
            pending_scene_override: None,
            failed_pack_mode_map: None,
            pending_scene_build: None,
            expansion_entry_build: None,
            expansion_preload: Default::default(),
            quiet_expansion_arrivals: false,
            expansion_collision: None,
            arrival_catalog: None,
            pending_picker_arrivals: None,
            pending_picker_override: None,
            picker_seat: None,
            scene_destinations: Vec::new(),
            field_triggers: (Vec::new(), Vec::new()),
            field_intra_teleports: (Vec::new(), Vec::new()),
            field_man_cache: None,
            prestage_plan_equipment: [[0; 5]; 4],
            last_trigger_tile: None,
            new_game_defaults: None,
            // DAT_8007B6EC boot value - FUN_8001FFA4 stores -1.
            bgm_volume_raw: legaia_engine_menus::new_game::GAME_STATE_COLD_RESET.bgm_volume_raw,
            bgm_track_word: None,
            pending_bgm_swap: None,
            pending_bgm_install: None,
            bgm_latched: None,
            bgm_door_close: None,
            door_track_read: 0,
            door_seek_poll: None,
            bgm_battle_return: None,
            bgm_return_kept_source: false,
            bgm_ending_source: false,
        }
    }

    /// Open the host directly from an extracted directory.
    pub fn open_extracted(extracted_root: impl AsRef<Path>) -> Result<Self> {
        let p = ProtIndex::open_extracted(extracted_root.as_ref())?;
        Ok(Self::new(Arc::new(p)))
    }

    /// Open the host directly from a `.bin` disc image. The disc is walked
    /// once to extract `PROT.DAT` and `CDNAME.TXT` from the ISO9660 tree;
    /// the extracted bytes are then handed to [`ProtIndex::from_bytes`].
    ///
    /// This is the user-facing path: ship the engine, the user supplies a
    /// disc image, no extraction step needed. Native targets only - WASM
    /// uses `from_prot_bytes` with the bytes supplied via JS.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_disc(disc_bin: impl AsRef<Path>) -> Result<Self> {
        use legaia_engine_scene::vfs::Vfs;
        let vfs = legaia_engine_scene::vfs::DiscVfs::open(disc_bin.as_ref())?;
        let prot_bytes = vfs
            .read("prot.dat")
            .with_context(|| "PROT.DAT not present in disc image")?;
        // CDNAME.TXT may live at either DATA/CDNAME.TXT or top-level. The
        // ISO walker stores the path verbatim.
        let cdname_bytes = vfs
            .read("cdname.txt")
            .or_else(|_| vfs.read("data/cdname.txt"))
            .ok();
        let cdname_text = match cdname_bytes {
            Some(b) => Some(String::from_utf8(b).context("CDNAME.TXT is not valid UTF-8")?),
            None => None,
        };
        let p = ProtIndex::from_bytes(prot_bytes, cdname_text.as_deref())?
            .with_disc_version(legaia_engine_scene::vfs::disc_version(&vfs));
        Ok(Self::new(Arc::new(p)))
    }

    /// Build a host from raw in-memory PROT.DAT bytes. WASM-safe - no
    /// filesystem access. Pass `cdname_text` if the CDNAME.TXT contents are
    /// available; omit to skip scene-name resolution.
    pub fn from_prot_bytes(prot_bytes: Vec<u8>, cdname_text: Option<&str>) -> Result<Self> {
        Self::from_prot_bytes_of(prot_bytes, cdname_text, None)
    }

    /// [`Self::from_prot_bytes`] for a disc whose build the caller read off
    /// its `SYSTEM.CNF`: a mapped PAL build's overlays then read in USA
    /// coordinates (`ProtIndex::with_disc_version`), as [`Self::open_disc`]
    /// arranges for a disc it opens itself.
    pub fn from_prot_bytes_of(
        prot_bytes: Vec<u8>,
        cdname_text: Option<&str>,
        version: Option<legaia_prot::DiscVersion>,
    ) -> Result<Self> {
        let p = ProtIndex::from_bytes(prot_bytes, cdname_text)?.with_disc_version(version);
        Ok(Self::new(Arc::new(p)))
    }

    /// Replace the map-id → scene-name resolver. Call once at startup with
    /// the engine's preferred resolver.
    pub fn set_map_resolver(&mut self, resolver: Box<dyn MapIdResolver + Send + Sync>) {
        self.map_resolver = resolver;
    }

    /// Load (or reload) the active scene without entering it. The world's
    /// `SceneMode` is left untouched. Use [`enter_field_scene`] if you want
    /// the field VM kicked off too.
    ///
    /// [`enter_field_scene`]: SceneHost::enter_field_scene
    pub fn load_scene(&mut self, name: &str) -> Result<&Scene> {
        // Release any sustained-SFX voices the outgoing scene still holds -
        // the retail teardown runs from the mode initializer on mode entry
        // (`jal 0x80017910` at `0x8001DDA8`). The request rides the world's
        // SFX ring queue to the host's director, which keys the voices off.
        // REF: FUN_80017910, FUN_8001DCF8
        self.world.release_sustained_sfx();
        // An expansion-pack cutscene ends at the door, and a pack map's hidden
        // NPCs are that visit's own (the identity with no pack: nothing runs).
        self.world.expansion.cutscene.clear();
        self.world.expansion.cutscene.hidden.clear();
        // A scene load that lands while a battle is still up (a host's scene
        // picker, a debug seat) abandons that battle first, so its results
        // sequencer and field snapshot cannot ride into the next fight.
        self.world.abandon_live_battle();
        // The same for a minigame left up.
        self.world.abandon_live_minigame();
        // And for a window one of the departing scene's scripts opened: a
        // shop, a prize counter, an inn or coin panel.
        self.world.abandon_scene_screens();
        // Scene-to-scene teardown sweep over the actor pool. Retail's field
        // initialiser `FUN_801D6704` runs `FUN_801D7518` once per actor list
        // on a **warp** entry (`_DAT_8007B8B8 == 2`) and not on a cold one -
        // and retail's warp entry is a return from battle / a minigame / an
        // FMV, NOT a door change (`docs/subsystems/field-locomotion.md`).
        // "a scene is already loaded" is therefore a wider condition than
        // retail's: it also covers the door changes retail takes the
        // fresh-actor arm on. The engine has no surviving-actor pool across a
        // scene load, so the sweep is the engine's teardown either way.
        // PORT: FUN_801D7518 (live wiring; kernel = `scene_transition_sweep::sweep_actor`)
        if self.scene.is_some() {
            self.world.scene_transition_actor_sweep();
        }
        // Re-allocate + reset the scene control block `_DAT_801C6EA4` before
        // the new scene's records are installed. Retail's reset also clears
        // the tile-descriptor pointer `_DAT_8007B450`, which is what keeps a
        // tile board from surviving into the next scene.
        // PORT: FUN_8003A024 (live wiring; the reset image itself is
        // `legaia_engine_system::scus_leaf_kernels::SCENE_CONTROL_BLOCK_RESET`)
        self.world.reset_scene_control_block();
        // A scene load is a mode switch in retail, and the mode initialiser's
        // per-stage init resets the whole actor pool (`FUN_8001E1B4`,
        // `0x8001E324..0x8001E364`): no battle effect - nor a dev spawn left
        // in the move-FX / summon seats - rides into the next scene.
        // REF: FUN_8001E1B4
        self.world.teardown_battle_effects();
        // The narration roller is a pool actor (`FUN_80037174`) and goes with
        // the rest: a record's terminal SceneChange does not wait for it, so
        // `opdeene`'s Seru-history crawl is still up when the scene ends.
        self.world.cutscene.narration = None;
        // The roller's config block (`*0x801C6EA4 +0x4C..+0x52`) is scene
        // state too: the scene reset stores `0x40 / 8 / 4 / 0`
        // (`0x8003A0BC..0x8003A0DC`), so neither a `4C E8` seed nor a release
        // count a record left behind (`map01`'s closing `w0 = 5`) carries into
        // the next scene's crawls.
        // REF: FUN_8003A024
        self.world.cutscene.narration_seed =
            legaia_engine_field::cutscene_narration::RollerSeed::SCENE_RESET;
        // Any scene load leaves the pack map the player was in; an
        // expansion-map entry seats the next one after its load.
        self.world.expansion.map = None;
        self.expansion_entry_build = None;
        let overrides = self.pending_scene_override.take();
        let mut scene = Scene::load(&self.index, name)?;
        scene.overrides = overrides;
        // The field init's CLUT-walk actors hold pool slots for the scene's
        // life (`World::actor_pool_top`).
        let walkers = legaia_engine_scene::clut_walk_anim::ClutWalkAnim::walkers(&scene);
        self.world.terrain.clut_walk_actors = walkers.len();
        self.world.terrain.clut_walk_clocks = walkers;
        // `_DAT_80084540`: the scene's raw CDNAME define (the `block_range`
        // start, before the extraction-frame shift `Scene::start` carries).
        self.world.battle.map_id = self.index.block_range(name).map_or(0, |(raw, _)| raw);
        let assets = legaia_engine_scene::scene_assets::SceneAssets::build(&scene);
        // The scene ANM bundle's per-record end-latch lengths: how long any
        // scene-bank clip a cutscene record pokes onto the player plays, at
        // the record's own step (a gated record's scaled step included).
        let scene_anm = legaia_engine_scene::npc_catalog::scene_anm_bundle(&scene);
        self.world.locomotion.scene_clip_meta = scene_anm
            .as_ref()
            .map(|b| {
                (0..b.record_count as usize)
                    .map(|i| {
                        b.record(i).map_or((0, false, 0), |r| {
                            (r.frame_count, r.blends(), (r.flag & 0xFF) as u8)
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        // The party locomotion bundle (PROT 0874 section 1): what the end
        // latch of a party-bank clip waits. Once a session; the bundle is
        // not per scene.
        if self.world.locomotion.party_clip_meta.is_empty() {
            let bundle = self
                .index
                .entry_bytes(legaia_actor_formats::character_pack::PROT_ENTRY_INDEX)
                .ok()
                .and_then(|b| legaia_actor_formats::character_pack::field_locomotion_anm(&b).ok());
            self.world.locomotion.party_clip_meta = bundle
                .as_ref()
                .map(|b| {
                    (0..b.record_count as usize)
                        .map(|i| {
                            b.record(i).map_or((0, false, 0), |r| {
                                (r.frame_count, r.blends(), (r.flag & 0xFF) as u8)
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
        }
        self.world.locomotion.scene_clip_ticks = self
            .world
            .locomotion
            .scene_clip_meta
            .iter()
            .map(|&(frames, gated, div)| {
                let step = legaia_engine_vm::actor_tick::clip_step(
                    legaia_engine_field::field_anim::CLIP_RATE,
                    gated,
                    div,
                );
                legaia_engine_vm::actor_tick::clip_end_ticks(frames, step)
            })
            .collect();
        // The second scene label `0x80084558`. The packet copies the active
        // buffer into it (`FUN_80056758(0x80084558, 0x80084548)` at
        // `0x8001FDDC` in `FUN_8001FD44`) *after* the resolver `FUN_8001D7F8`
        // has overwritten that buffer with the staged destination, so it is
        // the destination's own label, lower-cased - every block on the
        // library cards holds the active label here. A card Save carries it;
        // a card load restores its own after the entry.
        if self.scene.is_some() {
            self.world.party.previous_scene = Some(name.to_ascii_lowercase());
        }
        self.scene = Some(scene);
        self.assets = Some(assets);
        self.refresh_scene_destinations();
        // Cache the `.MAP` kind-1 tile-trigger tables + the MAN payload for
        // the per-frame walk-on dispatch, and mark the last-tile compare
        // stale (retail's scene-init state - the first tick fires the
        // trigger at the spawn/arrival tile).
        self.field_triggers = self
            .scene
            .as_ref()
            .and_then(|s| s.field_tile_triggers(&self.index).ok())
            .unwrap_or_default();
        self.field_intra_teleports = self
            .scene
            .as_ref()
            .and_then(|s| s.field_intra_scene_teleports(&self.index).ok())
            .unwrap_or_default();
        self.field_man_cache = self
            .scene
            .as_ref()
            .and_then(|s| s.field_man_payload(&self.index).ok().flatten())
            .map(Arc::new);
        // Per-scene save permission (`_DAT_8007B6A8`). Retail's MAN loader
        // seeds it from the header's `[0x01] & 1` as it walks the buffer;
        // seeding here covers both entry paths (field + world map) off the
        // one cached payload, and a scene with no MAN clears it.
        // PORT: FUN_8003AEB0 (live wiring; kernel =
        //       `World::install_scene_save_permission`)
        // The loader's first act, ahead of any payload read: system flag 7
        // goes up on every scene load. It is what keeps the developer
        // records gated on it (C1 = [7]) from ever spawning.
        // PORT: FUN_8003AEB0 (live wiring; kernel =
        //       `World::man_load_entry_flags`)
        self.world.man_load_entry_flags();
        let man_header = self
            .field_man_cache
            .as_ref()
            .and_then(|man| legaia_scene_formats::man_section::parse(man).ok());
        self.world
            .install_scene_save_permission(man_header.as_ref());
        // The equipment re-bake the loader makes mid-walk (`0x8003B2B8`).
        // PORT: FUN_8003AEB0 (live wiring; kernel =
        //       `World::man_load_equipment_rebake`)
        if man_header.is_some() {
            self.world.man_load_equipment_rebake();
        }
        // The actor-list work retail's MAN loader `FUN_8003AEB0` does around
        // its own decode: two inlined `FUN_8003CF40` retire sweeps, the
        // submode open `FUN_801D9C3C()`, and the fixed-template scene-actor
        // spawn `FUN_801DE478(0xF)`. Runs whether or not this scene carries a
        // MAN, matching retail - `FUN_8003AEB0` reaches all four before any
        // payload-dependent branch.
        // PORT: FUN_801D9C3C, FUN_801DE478 (live wiring; kernels in
        //       `field_submode`)
        self.world.man_load_actor_reset();
        // The loader's last act: the place-name banner - a `4C E1` text
        // balloon carrying the MAN's section-2 name, seated when system flag
        // 2 is armed, and the flag cleared either way.
        // PORT: FUN_8003AEB0 (live wiring; kernel =
        //       `crate::place_name_banner::man_load_banner`)
        let banner_name = self
            .field_man_cache
            .as_ref()
            .map(|man| crate::place_name_banner::man_scene_name_bytes(man))
            .unwrap_or_default();
        crate::place_name_banner::man_load_place_name_banner(&mut self.world, &banner_name);
        // The loader also installs the section-5 trailer pointer
        // `DAT_80073EE0` - on a kingdom map, the location table the map
        // display labels.
        // PORT: FUN_8003AEB0 (live wiring; the table parser is
        //       `legaia_scene_formats::place_names::world_map_table`)
        self.world
            .install_world_map_locations(self.field_man_cache.as_deref().map(|m| m.as_slice()));
        // The scene's CD-XA one-shots, for a host that stages clips
        // asynchronously to have them resident before the op fires - plus the
        // announcer lines a minigame door in this scene opens onto.
        self.world.audio.field_xa_prestage = Vec::new();
        if let Some(man) = self.field_man_cache.as_ref() {
            let own = legaia_engine_core::world::scene_xa_prestage(man);
            let door = legaia_engine_core::world::scene_minigame_door_xa_prestage(man);
            self.world.queue_xa_prestage(own);
            self.world.queue_xa_prestage(door);
        }
        self.last_trigger_tile = None;
        Ok(self.scene.as_ref().unwrap())
    }

    /// Decode + cache the just-loaded scene's named scene-change destinations
    /// (`0x3F` ops) from its MAN, via
    /// [`legaia_engine_field::man_field_scripts::scene_destinations`]. Clears to empty when
    /// the scene carries no MAN or it doesn't parse. Called by [`Self::load_scene`]
    /// so every scene-entry path keeps the table current.
    fn refresh_scene_destinations(&mut self) {
        self.scene_destinations = self
            .scene
            .as_ref()
            .and_then(|s| s.field_man_payload(&self.index).ok().flatten())
            .and_then(|man| {
                let mf = legaia_scene_formats::man_section::parse(&man).ok()?;
                Some(legaia_engine_field::man_field_scripts::scene_destinations(
                    &mf, &man,
                ))
            })
            .unwrap_or_default();
    }

    /// The current scene's disc-sourced **named scene-change destinations**
    /// (`0x3F` ops): every town / dungeon its controller script can warp to,
    /// each with its `i16` index + entry tile. Empty when no scene is loaded or
    /// the scene has no destination table. See
    /// [`legaia_engine_field::man_field_scripts::scene_destinations`].
    pub fn scene_destinations(
        &self,
    ) -> &[legaia_engine_field::man_field_scripts::SceneDestination] {
        &self.scene_destinations
    }

    /// Seat the player on raw world `(x, z)` ([`legaia_engine_core::world::World::debug_seat_player`])
    /// as a player **standing** there, not one arriving: the walk-on
    /// dispatcher's last-tile pair is stamped with the seat tile, so a trigger
    /// under the seat does not fire on the first tick. Walk-on records fire
    /// on a tile *crossing* (`FUN_801D1EC4` compares the player's tile with
    /// the stored pair and returns on a match), and a retail capture of a
    /// player stood on a trigger tile holds that tile in the pair already -
    /// the crossing that fired it, if any, is behind it. A debug affordance
    /// shared by every seat host (`LEGAIA_SEAT`, the play page's
    /// `play_debug_seat`, the retail comparison corpus).
    ///
    /// REF: FUN_801D1EC4
    pub fn debug_seat_standing(&mut self, x: i16, z: i16) -> bool {
        if !self.world.debug_seat_player(x, z) {
            return false;
        }
        let quant = |w: i16| i32::from(w) >> 7;
        let (tx, tz) = (quant(x), quant(z));
        if (0..=0x7F).contains(&tx) && (0..=0x7F).contains(&tz) {
            self.last_trigger_tile = Some((tx as u8, tz as u8));
        }
        // The overworld's portals are entity auto-engages, not walk-on
        // records, so the stamp above does not reach them: hold the seat tile
        // for them the same way (a walked crossing caught between its portal
        // firing and the next scene loading stands on that portal).
        if self.world.mode == legaia_engine_mode::mode::SceneMode::WorldMap {
            self.world.world_map.seat_hold_tile = Some((tx, tz));
        }
        true
    }

    /// [`Self::debug_seat_standing`] for a player the scene has only just
    /// taken in: no tile is stored yet, so a trigger under the seat fires on
    /// the first compare, as at a door's arrival (`bylon`'s `P2[19]`, whose
    /// `4C 30` raises the mist under the tile the map's door lands on).
    pub fn debug_seat_arriving(&mut self, x: i16, z: i16) -> bool {
        let seated = self.debug_seat_standing(x, z);
        if seated {
            self.last_trigger_tile = None;
        }
        seated
    }

    /// `true` when the world position `(world_x, world_z)` falls on a tile that
    /// carries a **gate-1 walk-on trigger** - the per-tile compare the field loop
    /// fires on a tile crossing (a town exit, a scripted story beat). Read-only
    /// view of the `.MAP` kind-1 trigger tables cached at scene load.
    ///
    /// A host that seats the player somewhere other than a door arrival (the
    /// browser play page's scene picker does exactly that) needs this: dropping
    /// them onto a trigger tile fires it on the first tick, which reads to the
    /// player as "the scene immediately warped somewhere else".
    pub fn tile_has_walk_on_trigger(&self, world_x: i16, world_z: i16) -> bool {
        // Retail tile quantisation, matching the walk-on dispatch.
        let quant = |w: i16| -> i32 { (i32::from(w) - 0x40) >> 7 };
        let (tx, tz) = (quant(world_x), quant(world_z));
        if !(0..=0x7F).contains(&tx) || !(0..=0x7F).contains(&tz) {
            return false;
        }
        let (primary, fallback) = &self.field_triggers;
        legaia_engine_field::field_regions::lookup_tile_trigger(
            primary, fallback, tx as u8, tz as u8,
        )
        .is_some_and(|t| t.gate == 1)
    }

    /// The script bytes of the record the player's tile re-runs while its
    /// re-poll bit is up ([`legaia_engine_core::world::WALK_ON_REPOLL_FLAG`]).
    /// The record is spawned and ended inside one game frame, so no context
    /// stands between frames for a driver to read what it polls the pad for.
    pub fn repoll_record(&self) -> Option<Vec<u8>> {
        let w = &self.world;
        if w.flags.story_flags & legaia_engine_core::world::WALK_ON_REPOLL_FLAG == 0 {
            return None;
        }
        let m = &w.actors.get(usize::from(w.player_actor_slot?))?.move_state;
        let tile = |v: i16| u8::try_from(i32::from(v) >> 7).ok();
        let (primary, fallback) = &self.field_triggers;
        let hit = legaia_engine_field::field_regions::lookup_tile_trigger(
            primary,
            fallback,
            tile(m.world_x)?,
            tile(m.world_z)?,
        )?;
        let man = self.field_man_cache.as_ref()?;
        let file = legaia_scene_formats::man_section::parse(man).ok()?;
        let (start, pc0, len) = legaia_engine_field::man_field_scripts::partition_record_span(
            &file,
            man,
            2,
            usize::from(hit.record),
        )?;
        man.get(start + pc0..start + len).map(<[u8]>::to_vec)
    }

    /// A [`SceneDestinationResolver`] over the current scene's destinations -
    /// the live resolver for the `0x3F` named-scene-change `i16` index space,
    /// rebuilt from disc each scene entry. (The `0x3E` door-warp keeps the
    /// separate `u8`-keyed [`map_resolver`](Self::map_resolver).)
    pub fn destination_resolver(&self) -> SceneDestinationResolver {
        SceneDestinationResolver::new(self.scene_destinations.clone())
    }

    /// Borrow the current scene's typed asset snapshot. `None` if no scene
    /// is loaded.
    pub fn assets(&self) -> Option<&legaia_engine_scene::scene_assets::SceneAssets> {
        self.assets.as_ref()
    }

    /// Replace the effect-script catalog used by the effect VM pool.
    ///
    /// Call once after loading PROT 873 (`efect.dat`) and parsing its
    /// pack1 slice via [`legaia_engine_vm::effect_vm::EffectCatalog::from_pack1_bytes`].
    /// An empty catalog is safe - `BattleHostImpl::ui_element` will simply
    /// not spawn any pool entries until a real catalog is wired.
    pub fn set_effect_catalog(&mut self, catalog: legaia_engine_vm::effect_vm::EffectCatalog) {
        self.world.effect_catalog = catalog;
    }

    /// Convenience: hand off a path to the SCUS `extracted/` root, get a
    /// host with no scene loaded yet.
    pub fn from_extracted_root(root: impl Into<PathBuf>) -> Result<Self> {
        Self::open_extracted(root.into())
    }
}

//! Entering and stepping an expansion-pack map: `SceneHost::enter_expansion_map`
//! and the per-tick exit / zone step.
//!
//! A pack map is a field scene entered over a retail **base scene**
//! (`docs/formats/expansion-pack-maps.md`). The entry is the ordinary
//! [`SceneHost::enter_field_scene`] of the base scene with a
//! [`SceneOverride`] armed: `load_scene` seats it on the [`Scene`], so every
//! `.MAP` read of the entry - collision grid, floor ladder, placed props,
//! ground cells - comes from the pack's tiles, and the base scene's MAN stays
//! off. The base scene's VRAM, geometry pack and sound load as they would
//! for the retail scene, which is what draws the map.
//!
//! What a retail scene does through its MAN a pack map does through
//! [`ActiveMap`] on `World::expansion.map`: the host feeds it the player's
//! tile every tick, an exit it reports becomes a scene change, and each
//! trigger it fires goes to the pack's battle, dialog or quest runtime. Its
//! encounter zones key the pack's encounter roll on the world side
//! (`World::expansion_encounter_key`).

use super::*;
use legaia_engine_core::world::HeldSoundscape;
use legaia_engine_expansion::modes::ModeReturnPlace;

use legaia_engine_expansion::map::{ActiveMap, FiredTrigger};
use legaia_engine_expansion::quest::QuestEvent;
use legaia_engine_scene::expansion_map::tile_centre_world;
use legaia_expansion_format::ExpansionPack;
use legaia_expansion_format::map::{ExitTarget, MapEvent};
use legaia_expansion_format::refs::DiscRef;

/// What [`SceneHost::expansion_reload_seat`] reads off the running world.
#[derive(Debug, Clone)]
pub enum ExpansionReloadSeat {
    /// Not on a pack map: the reload re-activates the pack and enters
    /// nothing.
    OffPack,
    /// On pack map `map` but off its field (a fight, a screen) or under one
    /// of the pack's cutscenes: the reload waits.
    Busy {
        /// The pack map the player is on.
        map: String,
    },
    /// On pack map `map`'s field at world `(x, z)` facing the 12-bit angle:
    /// re-enter it there ([`SceneHost::enter_expansion_map_seated`]).
    Field {
        /// The pack map the player is on.
        map: String,
        /// `(x, z, facing)`.
        seat: (i16, i16, u16),
        /// What the map sounds like, which plays through the reload.
        sound: Option<Box<HeldSoundscape>>,
    },
}

impl SceneHost {
    /// Make `pack` the world's active expansion pack through the one
    /// activation path, [`legaia_engine_core::world::World::activate_expansion`]
    /// (its battle tables, formations and XP curve go in with it). Its maps
    /// can then be entered with [`Self::enter_expansion_map`]. Fails with the
    /// pack's own problem list, leaving no pack active.
    pub fn activate_expansion_pack(&mut self, pack: Arc<ExpansionPack>) -> Result<()> {
        // The prepared-map cache keeps the maps this version of the pack
        // leaves as they were (`MapPreloader::sync_pack`) and drops the rest
        // when the new pack is first asked for a map.
        self.expansion_entry_build = None;
        self.world.activate_expansion(pack).map_err(|problems| {
            anyhow::anyhow!(
                "the expansion pack does not activate: {}",
                problems.join("; ")
            )
        })
    }

    /// The resource build of the pack map the player is on, before the
    /// effect-texture underlay: what [`crate::scene_host::field_scene_build`]
    /// makes of the base scene with the map's override seated. The native
    /// play window starts its own scene build from it instead of building
    /// the same scene again. `None` off a pack map.
    pub fn expansion_entry_build(
        &self,
    ) -> Option<&Arc<legaia_engine_scene::scene_resources::SceneResources>> {
        self.expansion_entry_build.as_ref()
    }

    /// Turn the background preparation of the maps an entered pack map's
    /// exits lead to on or off (`crate::expansion_preload`). Off, a map is
    /// still cached once entered.
    pub fn set_expansion_preload(&mut self, on: bool) {
        self.expansion_preload.enabled = on;
    }

    /// [`Self::set_expansion_preload`] while a map is on: turned off, the
    /// preparations under way stop as well; turned on, the running map's
    /// neighbours are asked for, as its entry would have. The workbench's 3D
    /// preview prepares nothing while the map is being edited - the work
    /// would run on the editor's own thread - and does once the author walks
    /// the map.
    pub fn switch_expansion_preload(&mut self, on: bool) {
        self.set_expansion_preload(on);
        if !on {
            self.expansion_preload.cancel_background();
        } else if let (Some(pack), Some(map)) = (
            self.world.expansion.pack.clone(),
            self.active_expansion_map().map(str::to_string),
        ) {
            self.expansion_preload.request_neighbours(&pack, &map);
        }
    }

    /// Move finished background preparations into the cache and, where no
    /// worker thread runs them (the browser build), run one phase of the
    /// next. `true` while stepped work remains. The play page calls it on
    /// idle frames; it reads nothing of the world.
    pub fn step_expansion_preload(&mut self) -> bool {
        self.expansion_preload.drain();
        let Some(pack) = self.world.expansion.pack.clone() else {
            return false;
        };
        let index = self.index.clone();
        self.expansion_preload.step(&index, &pack)
    }

    /// Stage a new version of the active pack for a reload in place: `map_id`
    /// (the map the player is on) is prepared from it by
    /// [`crate::expansion_preload::StagedReload::step`] while the running
    /// version plays on. [`Self::adopt_expansion_reload`] activates it.
    pub fn stage_expansion_reload(
        &self,
        pack: Arc<ExpansionPack>,
        map_id: Option<&str>,
    ) -> crate::expansion_preload::StagedReload {
        self.expansion_preload.stage(pack, map_id)
    }

    /// Activate a staged version ([`Self::activate_expansion_pack`]), what it
    /// prepared kept for the entry that follows.
    pub fn adopt_expansion_reload(
        &mut self,
        staged: crate::expansion_preload::StagedReload,
    ) -> Result<()> {
        self.activate_expansion_pack(staged.pack().clone())?;
        self.expansion_preload.adopt(staged);
        Ok(())
    }

    /// Run a slice of pack map `map_id`'s preparation ahead of its entry
    /// ([`crate::expansion_preload::MapPreloader::step_map`]). `true` while
    /// more is left.
    pub fn step_expansion_map_preparation(&mut self, map_id: &str) -> bool {
        let Some(pack) = self.world.expansion.pack.clone() else {
            return false;
        };
        let index = self.index.clone();
        if self.expansion_preload.step_map(&index, &pack, map_id) {
            return true;
        }
        // The first entry with pack monsters reads the casts' effects, which
        // nothing drops again: a step of their own.
        let due =
            !self.cast_effect_pool_loaded && !self.world.expansion_base_monster_ids().is_empty();
        if due {
            self.ensure_cast_effect_pool();
        }
        due
    }

    /// The id of the pack map the player is in, if any.
    pub fn active_expansion_map(&self) -> Option<&str> {
        self.world.expansion.map.as_ref().map(|m| m.map_id.as_str())
    }

    /// Where a hot reload of the active pack would put the player back: the
    /// one reading both play hosts take before they re-activate the pack
    /// (the native window's `End` and `--expansion-watch`, the play page's
    /// `reload_expansion`).
    ///
    /// A fight counts from the moment it is armed - the field-to-battle
    /// transition plays while the mode is still the field's - and a card
    /// screen or a mode round is not the field either: activation would
    /// take the map out from under them, so those answer
    /// [`ExpansionReloadSeat::Busy`] and the reload waits. So does a pack
    /// cutscene in play (an arrival such as the sample's `tower_intro`, a
    /// trigger's, the workbench's preview of one): the re-entry would drop
    /// the run, and its shot with it, so the camera snapped from the
    /// cutscene's framing to the follow camera's and the scene never
    /// finished. The edit goes in once the cutscene ends.
    pub fn expansion_reload_seat(&self) -> ExpansionReloadSeat {
        use legaia_engine_battle::encounter::EncounterPhase;
        let Some(map) = self.active_expansion_map().map(str::to_string) else {
            return ExpansionReloadSeat::OffPack;
        };
        let fighting = self.world.encounters.session.as_ref().is_some_and(|s| {
            matches!(
                s.phase(),
                EncounterPhase::Transition { .. }
                    | EncounterPhase::Triggered(_)
                    | EncounterPhase::Battling { .. }
            )
        });
        if self.world.mode != legaia_engine_mode::mode::SceneMode::Field
            || fighting
            || self.world.expansion_cutscene_active()
        {
            return ExpansionReloadSeat::Busy { map };
        }
        let Some(p) = self.world.actors.first() else {
            return ExpansionReloadSeat::OffPack;
        };
        let seat = (
            p.move_state.world_x,
            p.move_state.world_z,
            (p.move_state.render_26 as u16) & 0x0FFF,
        );
        let sound = self.world.expansion_soundscape().map(Box::new);
        ExpansionReloadSeat::Field { map, seat, sound }
    }

    /// Settle a hot reload's re-entry of the map the player stood on
    /// ([`Self::expansion_reload_seat`], then
    /// [`Self::enter_expansion_map_seated`]): a reload is not an arrival, so
    /// no place-name banner, and the scene comes straight up with the pad
    /// free rather than out of the installer's fade to black
    /// ([`legaia_engine_core::world::World::retire_map_install_tail`]) - the
    /// workbench re-enters on every edit. Both hosts' reloads call it.
    ///
    /// `sound` is the seat's. `true` when it plays on
    /// ([`legaia_engine_core::world::World::resume_expansion_soundscape`]);
    /// otherwise the host starts the map's music as an entry does.
    pub fn settle_expansion_reload(&mut self, sound: Option<Box<HeldSoundscape>>) -> bool {
        self.world.cutscene.text_balloon = None;
        self.world.retire_map_install_tail();
        sound.is_some_and(|s| self.world.resume_expansion_soundscape(*s))
    }

    /// Enter map `map_id` of the active pack as a playable field scene, the
    /// player at spawn `spawn` (the map's first spawn when empty).
    ///
    /// Fails, leaving the running scene as it was, when no pack is active,
    /// the map or spawn is unknown, the tiles do not resolve, or the base
    /// scene does not load.
    pub fn enter_expansion_map(&mut self, map_id: &str, spawn: &str) -> Result<()> {
        self.enter_expansion_map_seated(map_id, spawn, None)
    }

    /// [`Self::enter_expansion_map`] with the player seated at world
    /// `(x, z)` facing the 12-bit angle `facing` instead of at the spawn -
    /// a save made on the map resuming where it was made. The spawn's tile
    /// still stands as the last tile seen, so no zone fires on the seat.
    pub fn enter_expansion_map_seated(
        &mut self,
        map_id: &str,
        spawn: &str,
        seat: Option<(i16, i16, u16)>,
    ) -> Result<()> {
        let pack = self
            .world
            .expansion
            .pack
            .clone()
            .context("no expansion pack is active")?;
        let def = pack
            .maps
            .get(map_id)
            .with_context(|| format!("pack '{}' has no map '{map_id}'", pack.manifest.id))?;
        let point = def
            .spawn(spawn)
            .with_context(|| format!("map '{map_id}' has no spawn {spawn:?}"))?
            .clone();
        // Everything the entry builds before it touches the world: from the
        // cache when the map was entered before or prepared from a
        // neighbour, else built here (`crate::expansion_preload`).
        #[cfg(not(target_arch = "wasm32"))]
        let started = std::time::Instant::now();
        self.expansion_preload.drain();
        let was_ready = self.expansion_preload.ready_maps().contains(&map_id);
        let was_pending = self.expansion_preload.pending_maps().contains(&map_id);
        let index = self.index.clone();
        let prepared = self
            .expansion_preload
            .obtain(&index, &pack, map_id)
            .with_context(|| format!("map '{map_id}'"))?;
        for (level, note) in &prepared.notes {
            log::log!(*level, "{note}");
        }
        let grid = &prepared.grid;
        let base_name = prepared.base_name.clone();
        let n_scenery = prepared.n_scenery;
        self.expansion_collision = Some((map_id.to_string(), (*prepared.collision).clone()));
        let (sx, sz) = match seat {
            Some((x, z, _)) => (x, z),
            None => tile_centre_world(def, point.tile[0], point.tile[1]),
        };
        let seat_tile = def
            .tile_at_world(grid, i32::from(sx), i32::from(sz))
            .unwrap_or((point.tile[0], point.tile[1]));
        self.pending_scene_override = Some(prepared.overrides.clone());
        self.pending_scene_build = prepared
            .build
            .clone()
            .map(|b| (prepared.overrides.clone(), b));
        self.set_entry_seat(sx, sz);
        self.world.arm_arrival_facing(point.facing);
        if let Err(e) = self.enter_field_scene(&base_name, 0) {
            self.pending_scene_override = None;
            self.pending_scene_build = None;
            self.disarm_entry_seat();
            return Err(e);
        }
        self.pending_scene_build = None;
        self.expansion_entry_build = prepared.build.clone();
        // The base scene has no MAN under the override, so the entry fell
        // back to running its event-script record 0 as field bytecode; a pack
        // map runs no retail script at all.
        self.world.load_field_script(Vec::new());
        // No retail encounters: the map's encounter zones are the pack's
        // (`ActiveMap::encounter_table`).
        self.world.encounters.session = None;
        self.world.refresh_encounter_rollable();
        // The seat: the spawn tile's centre on its floor, facing the spawn's
        // sector.
        let y = self
            .world
            .sample_field_floor_height(i32::from(sx), i32::from(sz));
        if let Some(player) = self.world.actors.first_mut() {
            player.move_state.world_x = sx;
            player.move_state.world_z = sz;
            player.move_state.world_y = y.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        }
        self.world.face_player_sector(point.facing);
        // The map's NPCs: the placements the entry seated on the scene,
        // standing on their tiles (`World::install_expansion_npcs`).
        let npcs = self
            .scene
            .as_ref()
            .and_then(|s| s.overrides.as_ref())
            .map(|o| o.npcs.clone())
            .unwrap_or_default();
        let mut facings: Vec<u8> = def.npcs.iter().map(|n| n.facing).collect();
        let mut scenery: Vec<bool> = def.npcs.iter().map(|n| n.scenery).collect();
        facings.resize(facings.len() + n_scenery, 0);
        scenery.resize(scenery.len() + n_scenery, true);
        self.world.install_expansion_npcs(&npcs, &facings, &scenery);
        if let Some((_, _, facing)) = seat
            && let Some(player) = self.world.actors.first_mut()
        {
            player.move_state.render_26 = (facing & 0x0FFF) as i16;
        }
        self.world.recentre_field_window_on_player();
        // A quiet arrival (the workbench preview's entry) comes straight up
        // on the map: no fade out of black, no pad hold.
        if self.quiet_expansion_arrivals {
            self.world.retire_map_install_tail();
        }
        // The place-name banner: the loader's balloon, carrying the map's
        // display name where a retail scene's MAN carries its own.
        if !self.quiet_expansion_arrivals
            && let Some(banner) =
                crate::place_name_banner::man_load_banner(def.name.as_bytes(), true)
        {
            self.world.cutscene.text_balloon = Some(banner);
        }
        // The map's music (its `bgm`, its `[audio]` music or the zone at
        // the seat) starts from the world's soundscape step on the next tick
        // (`World::tick_expansion_audio`), which sees the map as new.
        // The pack's saved flags answer which `once` triggers have fired.
        self.world.expansion.quests.sync_pack(&pack);
        let flags = &self.world.expansion.quests.progress.flags;
        let active = ActiveMap::new(
            map_id,
            prepared.live_def.clone(),
            prepared.grid.clone(),
            seat_tile,
            |f| flags.is_set(f),
        );
        let mut active = active;
        active.particle_sheet = prepared.particle_sheet;
        active.foam_cluts = prepared.foam_cluts;
        active.examine_spots = prepared.examine.clone();
        self.world.expansion.map = Some(active);
        // The map's fog pool and its gate (no-op without `[fog]`).
        self.world.arm_expansion_fog();
        // NPCs whose `present` gate is shut are off the map this visit.
        self.world.expansion_hide_absent_npcs();
        // Quests see the map as the scene entered.
        self.world
            .expansion_notify(QuestEvent::SceneEntered(map_id.to_string()));
        // The first arrival cutscene whose gate holds and that is unseen (or
        // repeats) plays once the field is free.
        if seat.is_none()
            && !self.quiet_expansion_arrivals
            && let Some(c) = def.enter_cutscenes.iter().find(|e| {
                (e.repeat
                    || !self
                        .world
                        .expansion
                        .quests
                        .progress
                        .flags
                        .is_set(&legaia_expansion_format::cutscene::seen_flag(&e.cutscene)))
                    && self.world.expansion_prerequisites_hold(&e.requires)
            })
        {
            self.world.expansion_play_cutscene(&c.cutscene);
        }
        log::info!(
            "expansion: entered map '{map_id}' over '{base_name}' at spawn {:?} {:?}",
            point.id,
            point.tile
        );
        #[cfg(not(target_arch = "wasm32"))]
        log::info!(
            "expansion: map '{map_id}' entered in {:.1} ms ({})",
            started.elapsed().as_secs_f64() * 1e3,
            if was_ready {
                "prepared ahead"
            } else if was_pending {
                "waited for its preparation"
            } else {
                "built on entry"
            }
        );
        #[cfg(target_arch = "wasm32")]
        let _ = (was_ready, was_pending);
        // The maps this one's exits lead to start preparing now, so the
        // step through an exit swaps in a ready map.
        self.expansion_preload.request_neighbours(&pack, map_id);
        Ok(())
    }

    /// Enter the pack map the running mode instance is played on
    /// (`World::pack_mode_wants_map`) without closing the mode seat: the
    /// seat is lifted off the world across the map entry, put back with the
    /// world in `SceneMode::Expansion`, and set to return to the field of
    /// that map. A map that fails to enter is logged and not tried again,
    /// and the mode keeps drawing as its top-down screen.
    ///
    /// Run from [`SceneHost::tick`] after the world stepped, so a seat that
    /// `World::enter_pack_mode` or the picker opened this frame is on its map
    /// by the next.
    pub fn sync_pack_mode_map(&mut self) -> Option<SceneTickEvent> {
        if let Some(event) = self.sync_pack_mode_return() {
            return Some(event);
        }
        if let Some(scene) = self.world.pack_mode_wants_scene() {
            return self.enter_pack_mode_scene(&scene);
        }
        let (map, spawn) = self.world.pack_mode_wants_map()?;
        if self.failed_pack_mode_map.as_deref() == Some(map.as_str()) {
            return None;
        }
        let seat = self.world.expansion.mode_seat.take();
        // A networked night's podium asks from the field and stays there.
        let was = self.world.mode;
        let entered = self.enter_expansion_map(&map, &spawn);
        self.world.expansion.mode_seat = seat;
        if was == legaia_engine_mode::mode::SceneMode::Expansion {
            self.world.give_screen_to_pack_mode();
        }
        if let Err(e) = entered {
            log::warn!("expansion: mode map '{map}' did not enter: {e:#}");
            self.failed_pack_mode_map = Some(map);
            return None;
        }
        if let Some(seat) = self.world.expansion.mode_seat.as_deref_mut() {
            seat.return_mode = legaia_engine_mode::mode::SceneMode::Field;
        }
        // The seat closes onto the map's spawn, not the scene it left.
        self.world.remember_pack_mode_player();
        let name = self
            .scene
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_default();
        Some(SceneTickEvent::SceneEntered { name })
    }

    /// Enter retail scene `scene` the running instance is run on (a race on
    /// a kingdom overworld, `World::pack_mode_wants_scene`) under the mode
    /// seat, as [`Self::sync_pack_mode_map`] does for a pack map. The seat
    /// notes where the party stood ([`ModeReturnPlace`]) the first time it
    /// leaves for another scene, and the world hands that back when the
    /// seat closes ([`Self::sync_pack_mode_return`]).
    fn enter_pack_mode_scene(&mut self, scene: &str) -> Option<SceneTickEvent> {
        if self.failed_pack_mode_map.as_deref() == Some(scene) {
            return None;
        }
        let mut seat = self.world.expansion.mode_seat.take()?;
        if seat.return_place.is_none() && !self.world.active_scene_label.is_empty() {
            seat.return_place = Some(ModeReturnPlace {
                scene: self.world.active_scene_label.clone(),
                pack_map: self
                    .world
                    .expansion
                    .map
                    .as_ref()
                    .map(|m| (m.map_id.clone(), String::new())),
                mode: seat.return_mode,
                pose: seat.player_return,
            });
        }
        let entered = self.enter_retail_scene(scene);
        self.world.expansion.mode_seat = Some(seat);
        self.world.give_screen_to_pack_mode();
        if let Err(e) = entered {
            log::warn!("expansion: mode scene '{scene}' did not enter: {e:#}");
            self.failed_pack_mode_map = Some(scene.to_string());
            return None;
        }
        Some(SceneTickEvent::SceneEntered {
            name: scene.to_string(),
        })
    }

    /// A retail scene through its own entry: the overworld's for a kingdom
    /// map, the field's for the rest.
    fn enter_retail_scene(&mut self, scene: &str) -> Result<()> {
        if legaia_engine_scene::scene::is_world_map_scene(scene) {
            self.enter_world_map_scene(scene)
        } else {
            self.enter_field_scene(scene, 0)
        }
    }

    /// Take the party back where a closed mode seat found it
    /// (`ExpansionState::mode_return`): the pack map or retail scene it
    /// stood in, its pose there and the mode it was in.
    fn sync_pack_mode_return(&mut self) -> Option<SceneTickEvent> {
        // A seat still open (a party night's next round) keeps the party
        // where it is; the way back waits for it to close.
        if self.world.expansion.mode_seat.is_some() {
            return None;
        }
        let place = self.world.expansion.mode_return.take()?;
        let entered = match &place.pack_map {
            Some((map, spawn)) => self.enter_expansion_map(map, spawn),
            None => self.enter_retail_scene(&place.scene),
        };
        if let Err(e) = entered {
            log::warn!(
                "expansion: the way back to '{}' did not enter: {e:#}",
                place.scene
            );
            return None;
        }
        if place.mode != legaia_engine_mode::mode::SceneMode::Expansion {
            self.world.mode = place.mode;
        }
        self.world.restore_player_pose(place.pose);
        let name = self
            .scene
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_default();
        Some(SceneTickEvent::SceneEntered { name })
    }

    /// Hand a fired trigger to its runtime: a battle or boss to the pack's
    /// fight path, a line to the pack dialogue runner, a challenge to the
    /// challenge arm, a mode to the mode seat, a rest point to the party
    /// restore, the rest to the quest tracker. A `once` trigger's flag goes up whether or not its content
    /// resolved, so a broken reference does not fire on every visit.
    fn run_map_trigger(&mut self, trigger: FiredTrigger) {
        let w = &mut self.world;
        match &trigger.event {
            MapEvent::Battle { formation } => {
                if !w.start_expansion_battle(formation) {
                    log::warn!("expansion: map trigger battle `{formation}` did not start");
                }
            }
            MapEvent::Boss { boss } => {
                if !w.start_expansion_boss(boss) {
                    log::warn!("expansion: map trigger boss `{boss}` did not start");
                }
            }
            MapEvent::Dialog { line } => {
                if let Err(e) = w.expansion_say(line) {
                    log::warn!("expansion: map trigger line `{line}`: {e:?}");
                }
            }
            MapEvent::Toast { line } => {
                if !w.expansion_toast_line(line) {
                    log::warn!("expansion: map trigger toast `{line}` did not resolve");
                }
            }
            MapEvent::Talk { npc } => w.expansion_talked(npc),
            MapEvent::StartQuest { quest } => {
                if !w.expansion_start_quest(quest) {
                    log::info!("expansion: map trigger quest `{quest}` did not start");
                }
            }
            MapEvent::SetFlag { flag } => w.expansion_notify(QuestEvent::FlagSet(flag.clone())),
            MapEvent::Counter { counter, add } => w.expansion_notify(QuestEvent::CounterAdd {
                counter: counter.clone(),
                add: *add,
            }),
            MapEvent::CardDealer { dealer } => {
                if !w.open_card_dealer(dealer) {
                    log::warn!("expansion: map trigger card dealer `{dealer}` did not open");
                }
            }
            MapEvent::Shop { shop } => {
                if !w.open_item_shop(shop) {
                    log::warn!("expansion: map trigger shop `{shop}` did not open");
                }
            }
            MapEvent::Challenge { challenge, start } => {
                if !w.expansion_take_challenge(challenge, *start) {
                    log::info!("expansion: map trigger challenge `{challenge}` did not arm");
                }
            }
            MapEvent::Mode { mode } => {
                w.sit_at_pack_mode(mode);
            }
            MapEvent::Rest { cost, save } => {
                w.expansion_rest(*cost, *save);
            }
            MapEvent::Cutscene { cutscene } => {
                if !w.expansion_play_cutscene(cutscene) {
                    log::warn!("expansion: map trigger cutscene `{cutscene}` did not play");
                }
            }
            MapEvent::Sound { sound } => {
                if !w.expansion_play_sound(sound) {
                    log::warn!("expansion: map trigger sound {sound} did not play");
                }
            }
        }
        if let Some(flag) = trigger.once_flag {
            self.world.expansion_notify(QuestEvent::FlagSet(flag));
        }
    }

    /// Run the triggers one tick fired, an idle answer last and only when
    /// nothing before it answered: a `talk` answers when a quest had a line
    /// or a cutscene for it, every other event by itself.
    fn run_map_triggers(&mut self, fired: Vec<FiredTrigger>) {
        let queued = self.world.expansion.quests.dialog.queued.len();
        let mut answered = false;
        for t in fired {
            if t.idle {
                let e = &self.world.expansion;
                let spoke = e.quests.dialog.queued.len() > queued;
                if answered || spoke || self.world.expansion_cutscene_active() {
                    continue;
                }
            }
            answered |= !matches!(t.event, MapEvent::Talk { .. });
            self.run_map_trigger(t);
        }
    }

    /// One tick of the active pack map: feed the player's tile to the map
    /// runtime, run the triggers it fired and take the exit it reports. `None` when no map is active or
    /// nothing left the map this tick.
    ///
    /// A retail exit with an arrival tile rides the named scene change
    /// (`World::pending_named_scene_transition`), so it parks behind the
    /// streaming hold and arrives exactly as a door's `0x3F` does. One with
    /// no tile, and a map-to-map exit, enter at once.
    pub(crate) fn step_expansion_map(&mut self) -> Result<Option<SceneTickEvent>> {
        if self.world.mode != legaia_engine_mode::mode::SceneMode::Field
            || self.world.scene_transition_hold.is_some()
        {
            return Ok(None);
        }
        // A cutscene that ended on a `warp` leaves once it is gone, on a
        // pack map or a retail scene alike.
        if !self.world.expansion_cutscene_active()
            && let Some((exit, then)) = self.world.expansion.cutscene.warp.take()
        {
            log::info!("expansion: cutscene warp -> {exit:?}");
            let left = self.take_expansion_exit(exit);
            // The scene carries on where the warp lands: queued, it starts
            // once the arrival's transition has cleared.
            if let Some(next) = then {
                self.world.expansion_play_cutscene(&next);
            }
            return left;
        }
        let Some(player) = self.world.actors.first() else {
            return Ok(None);
        };
        let (x, z) = (
            i32::from(player.move_state.world_x),
            i32::from(player.move_state.world_z),
        );
        let Some(mut active) = self.world.expansion.map.take() else {
            return Ok(None);
        };
        let tile = active.tile_at_world(x, z);
        // A cutscene owns the map while it plays: the player it walks
        // through a zone or onto an exit fires nothing, and no NPC patrols.
        if self.world.expansion_cutscene_active() {
            active.observe(tile);
            self.world.expansion.map = Some(active);
            return Ok(None);
        }
        let exit = active.step_gated(tile, |p| self.world.expansion_prerequisites_hold(p));
        self.world.expansion.map = Some(active);
        self.world.step_expansion_npc_patrols();
        let Some(active) = self.world.expansion.map.as_mut() else {
            return Ok(None);
        };
        let fired = active.take_events();
        let map_id = active.map_id.clone();
        self.run_map_triggers(fired);
        let Some(exit) = exit else {
            return Ok(None);
        };
        log::info!("expansion: map '{map_id}' exit -> {exit:?}");
        self.take_expansion_exit(exit)
    }

    /// Leave for `exit`: a map exit, or the `warp` a cutscene ended on.
    fn take_expansion_exit(&mut self, exit: ExitTarget) -> Result<Option<SceneTickEvent>> {
        match exit {
            ExitTarget::Retail {
                scene: DiscRef::Scene { name },
                tile: Some([tx, tz]),
                facing,
            } => {
                self.world.pending_named_scene_transition = Some((name, tx, tz, facing));
                Ok(None)
            }
            ExitTarget::Retail {
                scene: DiscRef::Scene { name },
                tile: None,
                ..
            } => {
                self.arm_picker_entry_seat(&name);
                self.enter_field_scene(&name, 0)?;
                Ok(Some(SceneTickEvent::SceneEntered { name }))
            }
            ExitTarget::Retail { scene, .. } => {
                log::warn!("expansion: exit target {scene:?} is not a scene; ignored");
                Ok(None)
            }
            ExitTarget::Map { map, spawn } => {
                self.enter_expansion_map(&map, &spawn)?;
                let name = self
                    .scene
                    .as_ref()
                    .map(|s| s.name.clone())
                    .unwrap_or_default();
                Ok(Some(SceneTickEvent::SceneEntered { name }))
            }
        }
    }
}

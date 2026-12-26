//! Per-scene field terrain: walkability grid, map-region block, zone table, floor-height LUT, object cells, elevation overrides and the region / tile trackers.
//!
//! One subsystem's state, held as a unit on the composite [`World`].
//! Fields keep their retail provenance notes.

/// One frame of the floor-height ladder's oscillators (field-VM op `0x4C`
/// nibble-9 sub-`0..2`, retail template `0x801F27EC` / tick `FUN_801DA930`):
/// each record steps and writes its own rung of `lut` (scratchpad frame,
/// `0x1F80035C`). A rung index past the LUT is retail writing off the end of
/// a 16-entry array, which the port declines to do.
///
/// The world's frame runs it over [`FieldTerrain::floor_tier_bobs`]; a
/// whole-map viewer runs it over the oscillators each room's own entry block
/// spawned ([`legaia_engine_scene_host::scene_live::LiveScene`]), so every room animates on the
/// one kernel.
pub fn step_floor_ladder(
    bobs: &mut [legaia_engine_field::field_actor_timers::FloorTierBob],
    lut: &mut [i16; 16],
    frame_delta: u8,
) {
    for bob in bobs.iter_mut() {
        if let Some(height) = bob.step(frame_delta)
            && let Some(rung) = lut.get_mut(bob.slot as usize)
        {
            *rung = height;
        }
    }
}

/// Per-scene field terrain: walkability grid, map-region block, zone table, floor-height LUT, object cells, elevation overrides and the region / tile trackers.
#[derive(Debug)]
pub struct FieldTerrain {
    /// Per-scene field collision / floor grid. Retail equivalent: the
    /// walkability map at `*(_DAT_1F8003EC) + 0x4000` that the locomotion
    /// collision check (`FUN_801cfe4c`) samples. One byte per 128-unit
    /// tile, `0x80`-byte rows, up to `0x80` rows (`0x4000` bytes). The
    /// **high nibble** holds 4 sub-cell wall bits (a `2x2` quadrant grid of
    /// `64x64` cells); the **low nibble** is a floor-elevation tier
    /// (unused by the wall check). Loaded at field entry from the per-scene
    /// `DATA\FIELD\<scene>.MAP` `+0x4000` region - that disc blob is the
    /// **base** grid, and the live retail grid byte-matches it with zero
    /// diffs. The field-VM `0x4C` outer-nibble-7 op then applies
    /// story-conditional wall *deltas* on top as the scene prescript runs;
    /// it does not author the grid from scratch.
    /// Empty until the first field scene is entered.
    pub collision_grid: Vec<u8>,
    /// Per-scene `.MAP` region-table block (the file's `+0x10000..+0x12000`
    /// region - retail `*(_DAT_1F8003EC) + 0x10000`). Scanned per tile by
    /// the [`legaia_engine_field::field_regions`] ports to rebuild [`legaia_engine_system::story_flag_state::StoryFlagState::extra_flags`]
    /// (the `_DAT_8007B8F4` mirror) and the scratch attribute box. Empty for
    /// scenes without a field map.
    pub map_region_block: Vec<u8>,
    /// Per-scene MAN section-3 zone table (the camera-region records the
    /// boot walk installs at the control block `_DAT_801C6EA4 + 0x4`):
    /// a count byte + 18-byte records, queried per tile by
    /// [`legaia_engine_field::field_regions::zone_query`]. Empty for scenes whose MAN has
    /// no section 3.
    pub zone_table: Vec<u8>,
    /// The scratchpad region-attribute block (`0x1F800384..87` +
    /// `0x1F80037C`) latched by the per-tile refresh; read by the zone
    /// query's kind-0 arm.
    pub region_attributes: legaia_engine_field::field_regions::RegionAttributes,
    /// The 18-byte zone record the player currently stands in (the camera-
    /// region payload `FUN_801DBC20` consumes), refreshed on tile crossing.
    /// `None` when no zone record matches (retail loads the default camera
    /// parameter set).
    pub(crate) zone_record: Option<[u8; legaia_engine_field::field_regions::ZONE_RECORD_STRIDE]>,
    /// The 16-entry floor-height LUT the collision grid's low nibble indexes
    /// (retail `DAT_1F80035C`, filled from the MAN header by `FUN_8003AEB0` as
    /// 16 negated `s16` elevation tiers). Resolved per-scene into here from
    /// [`legaia_engine_scene_host::scene_host::SceneAssets::field_floor_height_lut`]; consumed by
    /// [`crate::world::World::sample_field_floor_height`] (the port of `FUN_80019278`). All
    /// zero until a field scene supplies it.
    pub floor_height_lut: [i16; 16],
    /// The **MAN-header** copy of the same ladder (`*(_DAT_8007B898) + 2`,
    /// sixteen negated `short`s). The live rungs above are what op `0x4C`
    /// nibble-9 sub-`0..2` oscillators write; this copy is not. Sub-`E`'s
    /// whole-ladder install writes both (`0x801E24F8..0x801E2538`), so this
    /// is the scene's *installed* ladder without the oscillation. It is
    /// what the camera composer
    /// samples the floor through - `FUN_801DAB90` swaps it into scratchpad
    /// `0x1F80035C` around its `FUN_80019278` call and restores the live
    /// rungs afterwards, so a scripted floor bob never shakes the camera.
    /// See [`crate::world::World::sample_field_floor_height_static`].
    pub floor_height_lut_static: [i16; 16],
    /// The ladder the scene's MAN ships, negated: the header words as the
    /// asset dispatcher decodes them, before any `4C 9E` install rewrites
    /// the resident copy ([`Self::floor_height_lut_static`]). The return
    /// from a battle decodes the MAN afresh (`FUN_8001F05C`'s MAN arm), so
    /// the loader `FUN_8003AEB0` re-seats the live rungs from these words,
    /// not from the install; the scene system script's re-run installs again
    /// (`captures/w53-E/jou_return`, `jouinb_return`).
    pub floor_height_lut_header: [i16; 16],
    /// The ladder the scene-init sweep `FUN_8003A55C` spawned the **bound**
    /// placed objects against (scratchpad frame). A placed object is an actor
    /// whose Y is `ladder[nibble] + y_off` stored once into `+0x16` at spawn
    /// (`0x8003A62C..0x8003A64C`); its template (`0x80073E70`: handler
    /// `FUN_8003BC08`, flags `0x8082`) carries neither height-arm bit, so the
    /// per-frame driver never re-samples it, and the per-cell decoration
    /// sweep that does re-read the ladder skips every `flags & 4` record
    /// (`0x801F7580..0x801F758C`). So a ladder the scene's script installs
    /// after entry moves the terrain under a bound object, not the object.
    /// See [`crate::world::World::placed_floor_lut`].
    pub placed_spawn_lut: [i16; 16],
    /// The `.MAP` **object-grid** cell words (`+0x8000`, one `u16` per tile,
    /// `0x80 x 0x80`). [`crate::world::World::sample_field_floor_height`] tests each tile's
    /// [`legaia_engine_field::field_elevation::CELL_ELEVATION_OVERRIDE`] (`0x800`) bit to pick the
    /// floor model: bilinear corner-nibble surface, or the flat tile mean plus
    /// the tile's [`crate::world::FieldTerrain::elevation_overrides`] record (ramps / stairs).
    /// Empty until a field scene supplies it - then every tile reads as a
    /// plain bilinear tile, the pre-override behaviour.
    pub object_cells: Vec<u16>,
    /// The scene's CLUT-walk actors: one per entry of its CLUT-walk table
    /// (a field bundle's type-6 slot, a kingdom's slot 5). Retail's field
    /// init `FUN_801D6704` spawns one walker actor per entry onto list `0`
    /// (`FUN_80024CFC` off template `0x801F2704`, `0x801D6CA4..0x801D6CD4`),
    /// and each holds a pool slot for the scene's life: eight on a kingdom
    /// overworld, one in `garmel`. The engine steps the walkers on the host
    /// (`legaia_engine_scene::clut_walk_anim`), so the pool count
    /// ([`crate::world::World::actor_pool_top`]) takes them from here.
    pub clut_walk_actors: usize,
    /// Those actors' clocks beside the host's animator, for the frame price
    /// ([`crate::world::World::clut_walkers_due`]), and how many copied a
    /// cell on the last drawn frame.
    pub clut_walk_clocks: Vec<legaia_engine_scene::clut_walk_anim::ClutWalkerClock>,
    pub(crate) clut_walk_fired: u32,
    /// The frame steps the walkers owe the host, one per retail frame drawn
    /// since it last drained them
    /// ([`crate::world::World::take_clut_walk_steps`]). The walkers step in
    /// the draw walk (`FUN_8001ADA4` case `0xB`), so they run on every frame
    /// the field is drawn on, the map display's included, where nothing else
    /// on the lists ticks.
    pub(crate) clut_walk_steps: Vec<u8>,
    /// Where a retail state's walkers stand, for the host's animator to take
    /// before its next step ([`legaia_engine_scene::clut_walk_anim::ClutWalkAnim::seat`]).
    /// A harness seat, `None` in play.
    pub clut_walk_seat: Option<legaia_engine_scene::clut_walk_anim::ClutWalkSeat>,
    /// Vsyncs into the walkers' frame in a mode the field frame driver does
    /// not run.
    pub(crate) clut_walk_vsyncs: u8,
    /// Which object-grid cell bit this scene records its **standable floor**
    /// with - [`legaia_scene_formats::field_objects::CELL_WALK_VISIBLE`] (`0x1000`) for
    /// the scenes that set it, [`legaia_scene_formats::field_objects::CELL_VISIBLE`]
    /// (`0x2000`) for the ones that never do.
    ///
    /// Both bits are draw gates on the same `u16`; `0x1000` is the walk view's
    /// and `0x2000` the overhead one's. Most scenes set `0x1000` on every tile
    /// the party may stand on, but eighteen of the disc's field scenes (the
    /// Sol / Karisto `kor*` band, the Drake-castle `jouin*` interiors,
    /// `tunnela`, `jagaroom`, `noaru`, `juui2`, `dream`, `edkorout`, `edlast`)
    /// carry object grids with `0x2000` cells and **not one** `0x1000` cell.
    /// Gating the standable test on `0x1000` alone therefore reads those scenes
    /// as having no floor at all, which makes
    /// [`crate::world::World::resolve_cold_field_spawn`] inert there: every component is
    /// empty, so the retail seat is returned unresolved and `kor5` seats the
    /// player inside a wall.
    ///
    /// Retail never consults this grid to decide where the player may stand -
    /// standing is the collision grid's wall bits
    /// ([`crate::world::World::field_tile_is_wall`]) - so the bit is only ever the port's
    /// extra "is this inside the authored area" filter, and the filter has to
    /// use whichever bit the scene actually authored.
    ///
    /// Set by [`crate::world::World::load_field_object_cells`]; `CELL_WALK_VISIBLE` before
    /// any scene supplies a grid.
    pub(crate) floor_cell_bit: u16,
    /// The scene's kind-2 `.MAP` **elevation-override** records, primary
    /// (`+0x10000`) table followed by the fallback (`+0x12000`) one, so a
    /// linear first-match scan reproduces `FUN_801D5630`'s order. Consumed by
    /// [`crate::world::World::sample_field_floor_height`] on
    /// [`legaia_engine_field::field_elevation::CELL_ELEVATION_OVERRIDE`] tiles.
    pub elevation_overrides: Vec<legaia_engine_field::field_elevation::ElevationOverride>,
    /// Live floor-height-ladder oscillators (field-VM op `0x4C` nibble-9
    /// sub-`0..2`, retail template `0x801F27EC` / tick `FUN_801DA930`). Each
    /// drives one rung of [`crate::world::FieldTerrain::floor_height_lut`].
    pub floor_tier_bobs: Vec<legaia_engine_field::field_actor_timers::FloorTierBob>,
    /// The game frame a record's slice installed the first of
    /// [`Self::floor_tier_bobs`] that a record installed, `None` while every
    /// live oscillator came from the scene or the system script. The spawner
    /// `FUN_801DDE34` allocates each from the actor pool `_DAT_8007C34C`
    /// (template `0x801F27EC`), which links it at the tail of list `0`, so a
    /// record's oscillator sits behind the records for as long as it lives
    /// and the walk goes on past them to it (`World::glide_armed_after_walk`).
    pub floor_tier_bob_behind_records: Option<u64>,
    /// Property ramps on rungs of [`Self::floor_height_lut`], installed by the
    /// move VM's overlay sub-op `0x29` with a non-zero duration: the arm hands
    /// the SCUS pool installer `FUN_8003C5F0` the rung's address
    /// `0x1F80035C + slot * 2`, width `2`, the rung's current `lh` and the
    /// negated operand (`0x801D43F0..0x801D4428`), and the pool ticker
    /// `FUN_80036D80` lerps it frame by frame. Each ramp's `dest` is the rung.
    pub floor_ladder_ramps: legaia_engine_motion_vm::ambient_motion::RampScheduler,
    /// Player tile the region encounter reader last compared, sampled only
    /// on the actor game tick ([`legaia_engine_vm::frame_clock::FrameClock::game_tick_fired`]):
    /// retail's `FUN_801D9E1C` tile cache (the entity's `+0x8E` / `+0x8F`),
    /// which its caller `FUN_801DA51C` refreshes once per game tick.
    pub(crate) step_tile: Option<(i16, i16)>,
    /// Region-keyed random-encounter state for the current FIELD scene (the
    /// same [`legaia_engine_battle::region_encounter`] `FUN_801D9E1C` port the overworld
    /// uses, [`legaia_engine_field::world_map_entity_config::WorldMapState::region_tracker`]). When set,
    /// [`crate::world::World::on_field_step`] rolls against the player's *active region*
    /// (per-region rate increment + formation-range pick) and drives the
    /// trigger through the [`legaia_engine_battle::encounter::EncounterSession`]'s
    /// transition / grace SM, instead of the session's mean-rate tracker.
    /// `None` on scenes whose MAN has no encounter-region section (towns,
    /// or any engine that hasn't routed per-region data) - those fall back
    /// to the aggregated mean-rate `EncounterSession`.
    ///
    /// REF: FUN_801D9E1C
    pub region_tracker: Option<legaia_engine_battle::region_encounter::RegionEncounterTracker>,
    /// The scene's **windowed static-object list** and the `.MAP`
    /// object-descriptor region it is planned from - the actors the sub-area
    /// window sweep (`FUN_801D7B50`) keeps, re-planned on every camera
    /// re-centre by [`crate::world::World::recentre_field_window`].
    pub static_window: crate::world::StaticObjectWindow,
    /// The shipped `.MAP` wall grid and stair records, as the load installed
    /// them ([`Self::reload_map_edits`]).
    map_shipped: (
        Vec<u8>,
        Vec<legaia_engine_field::field_elevation::ElevationOverride>,
    ),
}

impl FieldTerrain {
    /// Latch the wall grid and the stair records as shipped. The scene load
    /// calls it once both are in, ahead of the entry script.
    pub fn latch_shipped_map(&mut self) {
        self.map_shipped = (
            self.collision_grid.clone(),
            self.elevation_overrides.clone(),
        );
    }

    /// Put the shipped wall grid and stair records back over what scripts
    /// painted. No-op before a scene latched any.
    pub(crate) fn reload_map_edits(&mut self) {
        if self.map_shipped.0.is_empty() {
            return;
        }
        self.collision_grid.clone_from(&self.map_shipped.0);
        self.elevation_overrides.clone_from(&self.map_shipped.1);
    }

    pub fn new() -> Self {
        Self {
            collision_grid: Vec::new(),
            map_region_block: Vec::new(),
            zone_table: Vec::new(),
            region_attributes: legaia_engine_field::field_regions::RegionAttributes::DEFAULT_FILL,
            zone_record: None,
            floor_height_lut: [0i16; 16],
            floor_height_lut_static: [0i16; 16],
            floor_height_lut_header: [0i16; 16],
            placed_spawn_lut: [0i16; 16],
            object_cells: Vec::new(),
            floor_cell_bit: legaia_scene_formats::field_objects::CELL_WALK_VISIBLE,
            elevation_overrides: Vec::new(),
            floor_tier_bobs: Vec::new(),
            floor_tier_bob_behind_records: None,
            floor_ladder_ramps: legaia_engine_motion_vm::ambient_motion::RampScheduler::new(),
            step_tile: None,
            region_tracker: None,
            static_window: Default::default(),
            map_shipped: Default::default(),
            clut_walk_actors: 0,
            clut_walk_clocks: Vec::new(),
            clut_walk_fired: 0,
            clut_walk_steps: Vec::new(),
            clut_walk_seat: None,
            clut_walk_vsyncs: 0,
        }
    }
}

impl Default for FieldTerrain {
    fn default() -> Self {
        Self::new()
    }
}

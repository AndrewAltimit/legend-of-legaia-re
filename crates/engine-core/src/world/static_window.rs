//! The scene's **windowed static-object list**: the actors the sub-area window
//! sweep `FUN_801D7B50` keeps, re-planned on every camera re-centre.
//!
//! Retail places a field scene's `.MAP` objects through two sweeps. The
//! scene-init sweep `FUN_8003A55C` creates the *bound* placements once, on the
//! actor list at the scene control block's `+0x0C`. The window sweep creates the
//! rest - the placements whose footprint-anchor tile lacks
//! [`legaia_engine_field::field_regions::CELL_BIND_OWNED`] - on its own list at `+0x24`
//! (`0x8007C36C`), and only those inside the region box the camera re-centre
//! latched. It runs from exactly two places, the re-centre routines
//! `FUN_80017DD4` (the scene-entry window install in `FUN_801D6704`) and
//! `FUN_80017EC8` (every mid-scene re-centre: a player `MOVE_TO`, the player
//! arm of `4C 51`, the kind-0 warp landing, the leader swap). Both call
//! `FUN_800180EC(tile_x, tile_z)` to latch the box at the re-centre tile first
//! (`0x80017E0C` / `0x80017F00`) and then `jal 0x801D7B50`. A player walking
//! across a region boundary without a re-centre keeps the old list.
//!
//! [`World::recentre_field_window`] is that pair. It keeps what the sweep needs
//! resident on [`crate::world::FieldTerrain::static_window`]: the `.MAP`
//! `+0x0000..0x4000` object-descriptor region (the one region the engine
//! otherwise drops after scene load), next to the live walk grid and object
//! cells the terrain already holds.
//!
//! What a host draws from it is decided by one kernel,
//! `legaia_engine_world_views::scene_staging::placed_draw_live`. With
//! [`StaticObjectWindow::retail_windowing`] set - the play hosts' default
//! (`OptionsState::retail_static_window`) - a window-owned placement draws only
//! while this list holds a drawn actor for it, which is retail's sub-area
//! pop-in; clear, the port draws every placement for the whole map (the list
//! still runs; the draw simply does not gate on it).
//!
//! REF: FUN_80017DD4, FUN_80017EC8 (the re-centre pair; their per-cell tile
//! emission is scope-ignored), FUN_800180EC, FUN_801D6704

use super::*;
use legaia_engine_field::field_regions::{self, RegionTable, WindowSpawn};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_scene::field_env::PlacedWindowKey;
use std::collections::HashSet;

/// The windowed static-object list and the resident bytes it is planned from.
#[derive(Debug, Clone, Default)]
pub struct StaticObjectWindow {
    /// The `.MAP` `+0x0000..0x4000` object-descriptor region (`0x200` records
    /// of `0x20` bytes), resident for the life of the scene - retail indexes it
    /// through `*(_DAT_1F8003EC)` on every rebuild. Empty outside a field scene.
    pub descriptors: Vec<u8>,
    /// The region box the list was last planned for, in the scratchpad's byte
    /// order (`0x1F800384..0x1F800387`: `[x0, z0, x1, z1]`, half-open). `None`
    /// until the first re-centre of the scene.
    pub window: Option<[u8; 4]>,
    /// The list itself - one [`WindowSpawn`] per actor on the `+0x24` head, in
    /// the sweep's own order.
    pub spawns: Vec<WindowSpawn>,
    /// The sweep's spawn counter `_DAT_8007B924`: zeroed on entry to every
    /// rebuild, `+1` per actor spawned.
    pub spawn_count: u32,
    /// Bumped on every rebuild, so a host can re-derive per-draw visibility
    /// only when the list actually changed.
    pub generation: u32,
    /// Retail windowing: gate window-owned placements on this list (the
    /// sub-area pop-in). Off on a bare `World`; both play hosts push
    /// `OptionsState::retail_static_window` (default on) onto it.
    pub retail_windowing: bool,
    /// The ladder (scratchpad frame) the last rebuild spawned its actors
    /// against: `FUN_801D7B50` stores `ladder[nibble] + y_off` into each
    /// actor's Y once (`0x801D7CF4..0x801D7D14`), and nothing re-samples it,
    /// so a window-owned object sits on the ladder of its last re-plan.
    /// `None` until the scene's first rebuild.
    pub spawn_lut: Option<[i16; 16]>,
    /// The drawn actors' identities, the set [`Self::draws`] answers from.
    drawn: HashSet<PlacedWindowKey>,
}

impl StaticObjectWindow {
    /// Whether the list holds a *drawn* actor (draw kind non-zero - see
    /// [`WindowSpawn::drawn`]) for the placement `key` names.
    pub fn draws(&self, key: &PlacedWindowKey) -> bool {
        self.drawn.contains(key)
    }

    /// Seat the drawn set directly, for a test of a reader.
    #[cfg(test)]
    pub(crate) fn set_drawn_for_test(&mut self, keys: impl IntoIterator<Item = PlacedWindowKey>) {
        self.drawn = keys.into_iter().collect();
    }

    /// Replace the list with a fresh plan (the free + respawn of one rebuild).
    fn replace(&mut self, window: [u8; 4], spawns: Vec<WindowSpawn>, lut: [i16; 16]) {
        self.spawn_lut = Some(lut);
        self.drawn = spawns
            .iter()
            .filter(|s| s.drawn())
            .map(PlacedWindowKey::of_spawn)
            .collect();
        self.spawn_count = spawns.len() as u32;
        self.spawns = spawns;
        self.window = Some(window);
        self.generation = self.generation.wrapping_add(1);
    }

    /// Drop the list and the resident descriptors (a scene with no field map).
    fn clear(&mut self) {
        self.descriptors.clear();
        self.window = None;
        self.spawn_lut = None;
        self.spawns.clear();
        self.drawn.clear();
        self.spawn_count = 0;
        self.generation = self.generation.wrapping_add(1);
    }
}

impl World {
    /// Install the scene's `.MAP` object-descriptor region (`+0x0000..0x4000`)
    /// as resident field state and drop the previous scene's list. An empty
    /// slice clears both.
    pub fn load_field_object_descriptors(&mut self, descriptors: &[u8]) {
        let w = &mut self.terrain.static_window;
        w.clear();
        let n = descriptors.len().min(field_regions::MAP_WALK_GRID_OFFSET);
        w.descriptors.extend_from_slice(&descriptors[..n]);
    }

    /// The logic half of retail's camera re-centre (`FUN_80017DD4` /
    /// `FUN_80017EC8`): latch the region box at `(tile_x, tile_z)` and re-plan
    /// the windowed static-object list inside it.
    ///
    /// The latch is `FUN_800180EC` at the re-centre tile - the same
    /// [`field_regions::refresh_region_attributes`] the per-tile refresh runs,
    /// writing the region-type mask and the scratch attribute block - and the
    /// re-plan is [`Self::rebuild_static_object_window`] over the box it just
    /// latched. The routines' remaining work (the scroll-origin words and the
    /// `32 x 32` per-cell emit through the empty stub `FUN_8002B96C`) is the
    /// render pass the engine's own field background replaces.
    ///
    /// Callers pass the tile the retail call site passes: the scene-entry
    /// install and the warp landing / leader swap use `world >> 7`, the
    /// `MOVE_TO` / `4C 51` player arms the operand bytes `& 0x7F`.
    ///
    /// This is the mid-scene re-centre `FUN_80017EC8`, which runs inside a
    /// field frame, so its work goes into that frame's price
    /// ([`World::note_field_recentre`]); the scene-entry install
    /// `FUN_80017DD4` runs inside the field init, which no frame pays for
    /// ([`Self::recentre_field_window_on_player`]).
    pub fn recentre_field_window(&mut self, tile_x: i32, tile_z: i32) {
        let freed = self.terrain.static_window.spawns.len() as u32;
        self.recentre_field_window_unpriced(tile_x, tile_z);
        let t = &self.terrain;
        if let Some([x0, z0, x1, z1]) = t.static_window.window {
            let paths = field_regions::window_sweep_paths(
                &t.static_window.descriptors,
                &t.object_cells,
                (x0, z0, x1, z1),
            );
            self.note_field_recentre(&paths, freed);
        }
    }

    /// Whether the region latch fills the box with the whole map whatever the
    /// table holds. That is the game modes `0xE` / `0xF`'s (`0x800181DC`), the
    /// map display's here. The overworld's walk frame is mode `3`, as a town's,
    /// and latches its table's box: `map01` stands on `[0, 0, 127, 126]`.
    ///
    /// REF: FUN_800180EC
    pub(crate) fn region_box_is_full_map(&self) -> bool {
        self.mode == SceneMode::WorldMap && self.world_map.map_display.is_some()
    }

    fn recentre_field_window_unpriced(&mut self, tile_x: i32, tile_z: i32) {
        let table = RegionTable::parse(&self.terrain.map_region_block);
        let world_map_mode = self.region_box_is_full_map();
        let (mask, attrs) = field_regions::refresh_region_attributes(
            table.as_ref(),
            tile_x,
            tile_z,
            world_map_mode,
        );
        if table.is_some() {
            self.flags.extra_flags = mask;
        }
        self.terrain.region_attributes = attrs;
        self.rebuild_static_object_window(attrs.box_bytes);
    }

    /// One window rebuild over `window` (`[x0, z0, x1, z1]`, the scratchpad box
    /// bytes): free the list and respawn it through
    /// [`field_regions::window_rebuild_spawns_resident`] against the resident
    /// descriptors, the live walk grid, the live object cells and the live
    /// floor-height ladder (`0x1F80035C`).
    ///
    /// Retail's two skip gates are not reachable at any engine call site:
    /// `_DAT_8007B8B8 != 0` is the warp-entry word, which the field initialiser
    /// clears before any mid-scene re-centre and which the engine's field entry
    /// never sets (it always enters cold), and `_DAT_8007B868 & 2` is the
    /// dev menu's `CLOSED` word, which a retail session holds at `0`. A scene
    /// with no resident descriptors keeps an empty list.
    pub fn rebuild_static_object_window(&mut self, window: [u8; 4]) {
        let t = &mut self.terrain;
        let spawns = if t.static_window.descriptors.is_empty() {
            Vec::new()
        } else {
            field_regions::window_rebuild_spawns_resident(
                &t.static_window.descriptors,
                &t.collision_grid,
                &t.object_cells,
                (window[0], window[1], window[2], window[3]),
                t.floor_height_lut,
            )
        };
        let lut = t.floor_height_lut;
        t.static_window.replace(window, spawns, lut);
    }

    /// Capture harness (`LEGAIA_SEAT_REGION_BOX`): latch a retail state's own
    /// walk-region box (scratchpad `0x1F800384..87`) and sweep the windowed
    /// list over it. Retail latches both at a re-centre and keeps them while
    /// the player walks on, so a state can hold a box no tile of its player's
    /// would latch, where a seed re-centres on the spot it seats him.
    /// `false` where the box is the one latched already.
    pub fn seat_region_box(&mut self, window: [u8; 4]) -> bool {
        if self.terrain.region_attributes.box_bytes == window {
            return false;
        }
        self.terrain.region_attributes.box_bytes = window;
        self.rebuild_static_object_window(window);
        for v in self.npcs.published_views_mut() {
            v.attr_box = window;
        }
        true
    }

    /// Capture harness (`LEGAIA_SEAT_WINDOW_ACTORS`): stand the list on the
    /// ladder a retail state's own list was spawned on. Each `(descriptor,
    /// position)` names one rung: its height less the descriptor's `y_off`
    /// (`0x801D7CF4..0x801D7D14`). A state holds the live rungs and not those,
    /// and a door record that moves the player and then installs a ladder
    /// (`4C 9E`) leaves the two apart. An actor a script has moved off its cell
    /// matches no spawn, and of several on one rung the height most share
    /// holds.
    pub fn seed_window_spawn_ladder(
        &mut self,
        actors: impl IntoIterator<Item = (u16, (i16, i16, i16))>,
    ) {
        let t = &mut self.terrain;
        let w = &mut t.static_window;
        let Some(lut) = w.spawn_lut.as_mut() else {
            return;
        };
        let mut seen: [Vec<i16>; 16] = Default::default();
        for (descriptor, (x, y, z)) in actors {
            let Some(spawn) = w
                .spawns
                .iter()
                .find(|s| (s.descriptor, s.world.0, s.world.2) == (descriptor, x, z))
            else {
                continue;
            };
            let (tx, tz) = spawn.tile;
            let rung = t
                .collision_grid
                .get(usize::from(tx) + usize::from(tz) * 0x80)
                .map_or(0, |b| usize::from(b & 0xF));
            let base = usize::from(descriptor) * field_regions::MAP_OBJECT_DESCRIPTOR_STRIDE;
            let Some(&[lo, hi]) = w.descriptors.get(base + 2..base + 4) else {
                continue;
            };
            seen[rung].push(y.wrapping_sub(i16::from_le_bytes([lo, hi])));
        }
        for (rung, heights) in lut.iter_mut().zip(&seen) {
            // One a script has raised in place stands off the rest.
            let count = |h: &i16| heights.iter().filter(|o| *o == h).count();
            if let Some(&h) = heights.iter().rev().max_by_key(|h| count(h)) {
                *rung = h;
            }
        }
    }

    /// Per-draw Y offsets (retail frame) of a placed layer baked against
    /// `scene_lut` (the MAN-header ladder), each under the ladder its actor
    /// was spawned on ([`Self::placed_floor_lut`]) - not the live rungs.
    /// `floors` are the draws' [`legaia_engine_scene::field_env::FloorAnchor`]s and `keys`
    /// their [`legaia_engine_scene::field_env::placed_window_key`]s, parallel (a missing key
    /// is a bound draw). The one kernel every host folds into its placed
    /// layer.
    pub fn placed_floor_offsets<'a>(
        &self,
        scene_lut: Option<[i16; 16]>,
        floors: impl IntoIterator<Item = &'a legaia_engine_scene::field_env::FloorAnchor>,
        keys: &[Option<PlacedWindowKey>],
    ) -> Vec<i32> {
        let bound = legaia_engine_scene::field_env::FloorWave::from_scene_and_world(
            scene_lut,
            &self.placed_floor_lut(None),
        );
        let windowed = legaia_engine_scene::field_env::FloorWave::from_scene_and_world(
            scene_lut,
            &self
                .terrain
                .static_window
                .spawn_lut
                .unwrap_or(self.terrain.placed_spawn_lut),
        );
        floors
            .into_iter()
            .enumerate()
            .map(|(i, floor)| {
                let wave = match keys.get(i) {
                    Some(Some(_)) => windowed,
                    _ => bound,
                };
                wave.map_or(0, |w| w.offset(floor))
            })
            .collect()
    }

    /// The floor-height ladder (scratchpad frame) a placed draw's actor was
    /// spawned against - what its drawn Y follows, since nothing re-samples a
    /// placed object's height after spawn
    /// ([`crate::world::FieldTerrain::placed_spawn_lut`]). `key` is the draw's
    /// [`legaia_engine_scene::field_env::placed_window_key`]: `None` for a bound placement
    /// (the scene-init sweep's ladder), `Some` for a window-owned one (the
    /// ladder of the window's last rebuild, falling back to the scene-init
    /// one before the first). A host folds
    /// `FloorWave::from_scene_and_world(scene_lut, &this)` into the placed
    /// layer instead of the live ladder; only the terrain / decoration cells
    /// and the walk ground follow the live rungs.
    ///
    /// REF: FUN_8003A55C, FUN_801D7B50
    pub fn placed_floor_lut(&self, key: Option<&PlacedWindowKey>) -> [i16; 16] {
        let t = &self.terrain;
        match key {
            Some(_) => t.static_window.spawn_lut.unwrap_or(t.placed_spawn_lut),
            None => t.placed_spawn_lut,
        }
    }

    /// Re-centre on the player's own position (`world >> 7`), the tile form
    /// the scene-entry install, the warp landing and the leader swap pass.
    pub fn recentre_field_window_on_player(&mut self) {
        let Some((x, z)) = self
            .player_actor_slot
            .and_then(|s| self.actors.get(s as usize))
            .map(|a| (a.move_state.world_x, a.move_state.world_z))
        else {
            return;
        };
        self.recentre_field_window_unpriced(i32::from(x) >> 7, i32::from(z) >> 7);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_field::field_regions::{CELL_BIND_OWNED, MAP_OBJECT_DESCRIPTOR_STRIDE};
    use legaia_engine_mode::mode::SceneMode;

    /// A world with one field scene's worth of resident state: descriptor 5
    /// (spawnable, drawn) on tile `(3, 4)` and descriptor 6 (spawnable, drawn)
    /// on tile `(40, 40)`, plus a region table whose one type-0 box covers only
    /// the first.
    fn world() -> World {
        let mut w = World::new();
        w.mode = SceneMode::Field;
        w.install_field_player(0);
        let mut desc = vec![0u8; 0x4000];
        for (d, flags) in [(5usize, 0x4u16 | 0x2), (6, 0x4 | 0x2), (7, 0x4)] {
            let b = d * MAP_OBJECT_DESCRIPTOR_STRIDE;
            desc[b + 0x12..b + 0x14].copy_from_slice(&flags.to_le_bytes());
        }
        w.load_field_object_descriptors(&desc);
        w.terrain.collision_grid = vec![0u8; 0x4000];
        w.terrain.object_cells = vec![0u16; 0x4000];
        w.terrain.object_cells[3 + 4 * 0x80] = 5;
        w.terrain.object_cells[40 + 40 * 0x80] = 6;
        w.terrain.object_cells[5 + 5 * 0x80] = 7;
        // Region block: body offset 0x20, one 8-byte record, type 0, box
        // [0, 10) x [0, 10) (stored `[x0, z1, x1, z0]`, latched `[+0, +3, +2,
        // +1]`).
        let mut block = vec![0u8; 0x40];
        block[0xE..0x10].copy_from_slice(&0x20i16.to_le_bytes());
        block[0x10..0x12].copy_from_slice(&1i16.to_le_bytes());
        block[0x20..0x25].copy_from_slice(&[0, 10, 10, 0, 0]);
        w.terrain.map_region_block = block;
        w
    }

    #[test]
    fn recentre_latches_the_box_and_plans_only_its_placements() {
        let mut w = world();
        w.recentre_field_window(3, 4);
        let sw = &w.terrain.static_window;
        assert_eq!(sw.window, Some([0, 0, 10, 10]));
        let tiles: Vec<_> = sw.spawns.iter().map(|s| s.tile).collect();
        assert_eq!(tiles, vec![(3, 4), (5, 5)]);
        assert_eq!(sw.spawn_count, 2);
        // A list spawned on another ladder stands on it: the rung under each
        // actor is its height less the descriptor's offset.
        assert_eq!(sw.spawn_lut, Some([0; 16]));
        let at = sw.spawns[0].world;
        w.seed_window_spawn_ladder([(5, (at.0, -200, at.2)), (5, (0, 77, 0))]);
        let sw = &w.terrain.static_window;
        assert_eq!(sw.spawn_lut.unwrap()[..2], [-200, 0]);
        assert_eq!(w.terrain.region_attributes.box_bytes, [0, 0, 10, 10]);
        // Outside every type-0/1 box the latch falls back to the full-map
        // default fill, and the list re-plans over the whole grid.
        let g = w.terrain.static_window.generation;
        w.recentre_field_window(60, 60);
        let sw = &w.terrain.static_window;
        assert_eq!(sw.window, Some([0, 0, 0x7F, 0x7F]));
        assert_eq!(sw.spawns.len(), 3);
        assert_ne!(sw.generation, g, "every rebuild bumps the generation");
    }

    #[test]
    fn a_draw_kind_zero_actor_is_listed_but_never_drawn() {
        let mut w = world();
        w.recentre_field_window(3, 4);
        let sw = &w.terrain.static_window;
        let kind0 = sw.spawns.iter().find(|s| s.tile == (5, 5)).unwrap();
        assert_eq!(kind0.template_kind, 0);
        assert!(!sw.draws(&PlacedWindowKey::of_spawn(kind0)));
        let kind5 = sw.spawns.iter().find(|s| s.tile == (3, 4)).unwrap();
        assert!(sw.draws(&PlacedWindowKey::of_spawn(kind5)));
    }

    #[test]
    fn the_rebuild_reads_the_live_cells_not_the_disc_bytes() {
        let mut w = world();
        // A live stamp of the ownership bit on the anchor tile moves the
        // placement to the init sweep.
        w.terrain.object_cells[3 + 4 * 0x80] |= CELL_BIND_OWNED;
        w.recentre_field_window(3, 4);
        assert!(
            w.terrain
                .static_window
                .spawns
                .iter()
                .all(|s| s.tile != (3, 4))
        );
    }

    #[test]
    fn a_warp_landing_replans_the_list_at_the_destination() {
        let mut w = world();
        w.recentre_field_window(60, 60);
        assert_eq!(w.terrain.static_window.window, Some([0, 0, 0x7F, 0x7F]));
        // Destination half-tiles (10, 12) seat the player at (704, 832), tile
        // (5, 6) - inside the one type-0 box.
        w.arm_field_warp((10, 12));
        while !matches!(
            w.tick_field_warp(),
            crate::world::FieldWarpTick::Landed { .. }
        ) {}
        let sw = &w.terrain.static_window;
        assert_eq!(sw.window, Some([0, 0, 10, 10]));
        assert!(sw.spawns.iter().all(|s| s.tile != (40, 40)));
    }

    #[test]
    fn loading_a_new_scene_drops_the_list() {
        let mut w = world();
        w.recentre_field_window(3, 4);
        w.load_field_object_descriptors(&[]);
        let sw = &w.terrain.static_window;
        assert!(sw.spawns.is_empty() && sw.window.is_none());
        w.recentre_field_window(3, 4);
        assert!(w.terrain.static_window.spawns.is_empty());
    }
}

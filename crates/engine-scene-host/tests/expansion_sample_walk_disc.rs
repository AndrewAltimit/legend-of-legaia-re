//! Disc-gated: the pad walks every sample-pack map, and nowhere it can get
//! to is a place it cannot get back from.
//!
//! `expansion_sample_reach_disc` floods the wall probe; this one moves the
//! player. From every tile the walk has reached, the player is seated where
//! it arrived and each direction is held for a tile and a half's worth of
//! ticks through `SceneHost::tick`, so wall skids, tier edges, standable
//! tops and characters' boxes all have their say. That gives a graph of
//! directed steps over the tiles, and three things are asked of it:
//!
//! - every spawn and every exit is walked onto, from the first spawn;
//! - from every tile reached, the first spawn is reached again: no pit, ledge
//!   or pocket keeps the player;
//! - the player never gets past the map's edge (the wall round a map stops
//!   it on the edge line itself).
//!
//! The maps' triggers, exits, cutscenes and encounters are taken off the copy
//! of the pack that is walked: they would take the pad away mid-step.
//! Skips when `LEGAIA_DISC_BIN` is unset.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use legaia_engine_mode::mode::SceneMode;
use legaia_engine_scene::expansion_map::tile_centre_world;
use legaia_engine_scene_host::scene_host::SceneHost;
use legaia_engine_system::input::PadButton;
use legaia_expansion_format::ExpansionPack;

/// Ticks a direction is held: past the middle of the next tile at a walk.
const HOLD: usize = 28;

fn sample_pack() -> ExpansionPack {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/sample");
    let files = legaia_expansion_format::read_files(std::path::Path::new(dir)).expect("read");
    ExpansionPack::from_files(&files).expect("the pack parses")
}

type Tile = (u16, u16);

#[test]
fn the_pad_walks_every_sample_map_and_back_again() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let pack = sample_pack();
    let mut quiet = pack.clone();
    for m in quiet.maps.values_mut() {
        m.triggers.clear();
        m.exits.clear();
        m.enter_cutscenes.clear();
        m.encounters.clear();
    }
    let only = std::env::var("LEGAIA_DIAG_WALK_MAP").ok();
    let mut host = SceneHost::open_disc(disc).expect("open the disc");
    host.quiet_expansion_arrivals = true;
    host.activate_expansion_pack(Arc::new(quiet))
        .expect("the sample pack activates");
    let mut wrong = Vec::new();
    for (id, def) in &pack.maps {
        if only.as_ref().is_some_and(|o| o != id) {
            continue;
        }
        host.enter_expansion_map(id, "")
            .unwrap_or_else(|e| panic!("{id}: {e:#}"));
        for _ in 0..60 {
            host.world.set_pad(0);
            host.tick().expect("tick");
        }
        let grid = host
            .world
            .expansion
            .map
            .as_ref()
            .expect("on the map")
            .grid
            .clone();
        let start = def.spawns.first().expect("a map has a spawn").tile;
        let start: Tile = (start[0], start[1]);
        let (sx, sz) = tile_centre_world(def, start.0, start.1);
        let mut arrived: BTreeMap<Tile, (i16, i16)> = BTreeMap::from([(start, (sx, sz))]);
        let mut back: BTreeMap<Tile, BTreeSet<Tile>> = BTreeMap::new();
        let mut queue = VecDeque::from([start]);
        while let Some(from) = queue.pop_front() {
            let (x, z) = arrived[&from];
            for pad in [
                PadButton::Up,
                PadButton::Down,
                PadButton::Left,
                PadButton::Right,
            ] {
                let y = host.world.sample_field_floor_height(x.into(), z.into());
                let ms = &mut host.world.actors[0].move_state;
                (ms.world_x, ms.world_z, ms.world_y) = (x, z, y as i16);
                let mut last = from;
                for _ in 0..HOLD {
                    host.world.set_pad(pad.mask());
                    host.tick().expect("tick");
                    assert_eq!(host.world.mode, SceneMode::Field, "{id}: left the field");
                    let ms = &host.world.actors[0].move_state;
                    let at = (ms.world_x, ms.world_z);
                    // The wall past the edge stops the player on the line.
                    let near = |v: i16| i32::from(v) - 1;
                    let Some(t) = def
                        .tile_at_world(&grid, at.0.into(), at.1.into())
                        .or_else(|| def.tile_at_world(&grid, near(at.0), near(at.1)))
                    else {
                        wrong.push(format!("{id}: {from:?} {pad:?} walked off to {at:?}"));
                        break;
                    };
                    if t != last {
                        back.entry(t).or_default().insert(last);
                        if let std::collections::btree_map::Entry::Vacant(e) = arrived.entry(t) {
                            e.insert(at);
                            queue.push_back(t);
                        }
                        last = t;
                    }
                }
                host.world.set_pad(0);
            }
        }
        for s in &def.spawns {
            if !arrived.contains_key(&(s.tile[0], s.tile[1])) {
                wrong.push(format!("{id}: spawn {} {:?} not walked onto", s.id, s.tile));
            }
        }
        for e in &def.exits {
            let on = |t: &&Tile| {
                (e.rect[0]..=e.rect[2]).contains(&t.0) && (e.rect[1]..=e.rect[3]).contains(&t.1)
            };
            if !arrived.keys().any(|t| on(&t)) {
                wrong.push(format!("{id}: exit {} {:?} not walked onto", e.id, e.rect));
            }
        }
        // Tiles with a way back to the first spawn: the steps, reversed.
        let mut home = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        while let Some(t) = queue.pop_front() {
            for f in back.get(&t).into_iter().flatten() {
                if home.insert(*f) {
                    queue.push_back(*f);
                }
            }
        }
        let stuck: Vec<&Tile> = arrived.keys().filter(|t| !home.contains(t)).collect();
        eprintln!(
            "{id}: {} tiles walked, {} with no way back",
            arrived.len(),
            stuck.len()
        );
        if !stuck.is_empty() {
            wrong.push(format!("{id}: no way back from {stuck:?}"));
        }
        assert!(
            arrived.len() > 16,
            "{id}: only {} tiles walked",
            arrived.len()
        );
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

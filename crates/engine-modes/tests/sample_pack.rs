//! The sample pack's `cards.toml` and `modes.toml` parse and every
//! instance converts into a session config.

use std::collections::BTreeSet;

use legaia_engine_modes::cards::duel::DuelConfig;
use legaia_engine_modes::cards::{CardBook, Collection};
use legaia_engine_modes::golf::GolfConfig;
use legaia_engine_modes::poker::PokerConfig;
use legaia_engine_modes::prop_hunt::PropHuntConfig;
use legaia_engine_modes::racing::RaceConfig;
use legaia_engine_modes::session::ModeRng;
use legaia_expansion_format::refs::DiscRef;

use crate::common::{sample_pack_cards, sample_pack_modes};

#[test]
fn sample_pack_cards_are_well_formed() {
    let s = sample_pack_cards();
    assert!(s.cards.len() >= 20, "{} cards", s.cards.len());
    let ids: BTreeSet<&str> = s.cards.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids.len(), s.cards.len(), "duplicate card id");
    for c in &s.cards {
        assert!(c.sides.iter().all(|&v| (1..=10).contains(&v)), "{}", c.id);
        assert!(matches!(c.art, Some(DiscRef::Monster { .. })), "{}", c.id);
        assert!(!c.name.is_empty() && !c.flavor.is_empty());
    }
    let book = CardBook::new(s.clone());
    let mut rng = ModeRng::new(1);
    let mut col = Collection::new();
    for b in &s.boosters {
        for id in &b.pool {
            assert!(ids.contains(id.as_str()), "booster {} names {id}", b.id);
        }
        for id in book.open_booster(&b.id, &mut rng).unwrap() {
            col.add(&id, 1);
        }
    }
    for r in &s.rewards {
        if let Some(b) = &r.booster {
            assert!(book.booster(b).is_some(), "reward names booster {b}");
        }
    }
    assert!(col.total() > 0);
}

#[test]
fn sample_pack_modes_convert_to_sessions() {
    let m = sample_pack_modes();
    let book = CardBook::new(sample_pack_cards());
    assert!(!m.poker.is_empty());
    let p = PokerConfig::from_table(&m.poker[0], 0);
    assert_eq!(p.seats.len(), 4);
    for t in &m.poker {
        let p = PokerConfig::from_table(t, 0);
        assert_eq!(p.seats.len(), usize::from(t.seats), "{}", t.id);
    }
    let deck: Vec<String> = book.section().cards[..5]
        .iter()
        .map(|c| c.id.clone())
        .collect();
    for d in &m.card_duels {
        DuelConfig::from_duel(d, &book, &deck, 0).unwrap_or_else(|e| panic!("{}: {e:?}", d.id));
    }
    let g = GolfConfig::from_course(&m.golf[0], &[], 0).unwrap();
    assert_eq!(g.holes.len(), 3);
    // A course or track that names a pack map builds from the map
    // (`sample_pack_map_courses_build_from_their_maps`).
    for c in m.golf.iter().filter(|c| c.map.is_none()) {
        let g = GolfConfig::from_course(c, &[], 0).unwrap_or_else(|e| panic!("{}: {e:?}", c.id));
        assert_eq!(g.holes.len(), c.holes.len(), "{}", c.id);
    }
    for r in m.races.iter().filter(|r| r.map.is_none()) {
        match &r.scene {
            Some(scene) => {
                let (cfg, frame) = RaceConfig::from_scene(r, scene, 0)
                    .unwrap_or_else(|e| panic!("{}: {e:?}", r.id));
                assert!(
                    frame.scene && !cfg.track.closed,
                    "{}: an overworld sprint",
                    r.id
                );
                assert_eq!(cfg.pickups.len(), r.pickups.len(), "{}", r.id);
            }
            None => {
                RaceConfig::from_def(r, 0).unwrap_or_else(|e| panic!("{}: {e:?}", r.id));
            }
        }
    }
    for a in &m.prop_hunt {
        let ph = PropHuntConfig::from_arena(a, 0).unwrap_or_else(|e| panic!("{}: {e:?}", a.id));
        for d in &ph.decoys {
            assert!(ph.arena.open(d.pos), "{}: decoy inside a wall", a.id);
        }
    }
}

/// Every sample-pack instance that names a tower map builds against the pack's
/// maps, as the mode seat builds it.
#[test]
fn sample_pack_map_courses_build_from_their_maps() {
    use legaia_engine_modes::active::{ActiveMode, BuildOptions};
    let pack = legaia_expansion_format::ExpansionPack::from_dir(&crate::common::pack_dir())
        .expect("the sample pack parses");
    let ids: Vec<&str> = (pack
        .modes
        .golf
        .iter()
        .filter(|c| c.map.is_some())
        .map(|c| c.id.as_str()))
    .chain(
        pack.modes
            .races
            .iter()
            .filter(|r| r.map.is_some())
            .map(|r| r.id.as_str()),
    )
    .collect();
    assert!(
        !ids.is_empty(),
        "the sample pack lays a course on its tower"
    );
    for id in ids {
        ActiveMode::build_with_maps(
            &pack.modes,
            &pack.cards,
            &pack.maps,
            id,
            3,
            &BuildOptions::default(),
        )
        .unwrap_or_else(|e| panic!("{id}: {e}"));
    }
}

/// Tower Game Night: every round resolves against the sample pack's instances and
/// builds (its map rounds on the tower's maps), for a night alone and for a
/// full room.
#[test]
fn genesis_game_night_builds_every_round() {
    use legaia_engine_modes::active::{ActiveMode, BuildOptions, ModeKind};
    use legaia_engine_modes::party::{PartyNight, round_section, solo_players};
    let pack = legaia_expansion_format::ExpansionPack::from_dir(&crate::common::pack_dir())
        .expect("the sample pack parses");
    let def = pack
        .modes
        .party_night("tower-game-night")
        .expect("the sample pack hosts a party night");
    let players = solo_players(def, "You");
    assert_eq!(players.len(), 4);
    assert_eq!(players[1].1, "Keeper Odalric");
    let night = PartyNight::new(def, &pack.modes, &players, 5).unwrap();
    assert_eq!(night.total_rounds(), 7);
    let kinds: BTreeSet<ModeKind> = night.infos.iter().map(|i| i.kind).collect();
    assert_eq!(kinds.len(), 5, "every kind of game: {kinds:?}");
    for seats in [2, 4] {
        for r in &night.rounds {
            let section = round_section(&pack.modes, r, seats).unwrap();
            ActiveMode::build_with_maps(
                &section,
                &pack.cards,
                &pack.maps,
                &r.mode,
                1,
                &BuildOptions::default(),
            )
            .unwrap_or_else(|e| panic!("{} for {seats}: {e}", r.mode));
        }
    }
}

#[test]
fn sample_pack_racers_carry_their_names() {
    use legaia_engine_modes::active::{ActiveMode, BuildOptions};
    let (m, c) = (sample_pack_modes(), sample_pack_cards());
    let race = ActiveMode::build(&m, &c, "drake-circuit", 1, &BuildOptions::default()).unwrap();
    let names: Vec<String> = (0..4).map(|s| race.seat_name(s)).collect();
    assert_eq!(names, ["You", "Lysa", "Brannoc", "Old Pell"]);
    // The race's event lines use the same names, not "Seat N".
    let mut race = race;
    let mut log = Vec::new();
    for _ in 0..60 * 120 {
        log.extend(race.tick(&[0; 4]));
    }
    assert!(log.iter().any(|l| l.starts_with("Lysa")), "{log:?}");
    assert!(!log.iter().any(|l| l.contains("Seat ")), "{log:?}");
    // A race naming no rivals falls back on the stock names, never "Seat N".
    let mut bare = m.clone();
    bare.races.iter_mut().for_each(|r| r.rivals.clear());
    let race = ActiveMode::build(&bare, &c, "spiral-circuit", 1, &BuildOptions::default()).unwrap();
    for s in 1..6 {
        assert!(
            !race.seat_name(s).starts_with("Seat"),
            "{}",
            race.seat_name(s)
        );
    }
}

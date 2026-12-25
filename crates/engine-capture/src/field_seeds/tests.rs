//! Unit tests for the field seeds' environment forms.

use super::*;

/// The walker seed survives its env form.
#[test]
fn walker_seeds_round_trip_through_their_env_form() {
    let w = vec![
        WalkerSeed {
            flat: 41,
            x: 3456,
            z: -12,
            heading: 0xC00,
        },
        WalkerSeed {
            flat: 7,
            x: 0,
            z: 16320,
            heading: 0,
        },
    ];
    assert_eq!(walkers_from_env(&walkers_env(&w)), w);
}

/// The morph-envelope seed survives its env form.
#[test]
fn morph_seeds_round_trip_through_their_env_form() {
    let m = vec![
        MorphSeed {
            lanes: vec![(5, 51, 51), (6, 4096, 81)],
            flat: 7,
            weights: vec![0x1000, 0x0C5A, 0],
            done_mask: 0x8000_0003,
            env: 0x5015,
        },
        MorphSeed {
            lanes: Vec::new(),
            flat: 0x45,
            weights: vec![0x10],
            done_mask: 0,
            env: 0x1000,
        },
    ];
    assert_eq!(morphs_from_env(&morphs_env(&m)), m);
}

#[test]
fn balloon_seeds_round_trip_through_their_env_form() {
    let mut b = legaia_engine_dialog::text_balloon::TextBalloon::spawn(b"Sol Broadway");
    b.timer = 55;
    b.parent_link = false;
    assert_eq!(balloon_from_env(&balloon_env(Some(&b))), Some(Some(b)));
    assert_eq!(balloon_from_env(&balloon_env(None)), Some(None));
    assert_eq!(balloon_from_env("12:x"), None);
}

#[test]
fn turning_part_seeds_round_trip_through_their_env_form() {
    let s = vec![
        legaia_engine_core::world::ambient::AmbientBankSeed {
            record_off: 0x2ED8,
            rot: [0, -237, 0],
        },
        legaia_engine_core::world::ambient::AmbientBankSeed {
            record_off: 4,
            rot: [-12, 0x7FF, 3],
        },
    ];
    assert_eq!(turning_parts_from_env(&turning_parts_env(&s)), s);
}

#[test]
fn sprite_arm_seeds_round_trip_through_their_env_form() {
    let s = vec![legaia_engine_core::world::ambient::SpriteArmSeed {
        record_off: 0x728,
        pos: [4224, -300, 9294],
        rot: [0, 0x7C0, -3],
        scale: 0x1000,
        colour: 0xC900_0000,
        level: 0x9B3,
        pose: vec![
            [1, 2, 3, 4, 5, 6, 7, 8],
            [0xF0, 0, 0x1F, 0, 0, 0x80, 0x40, 0x80],
        ],
        shape: None,
        columns: None,
        cell: Some([0x60, 0, 0x7F, 0x1F]),
    }];
    assert_eq!(sprite_arms_from_env(&sprite_arms_env(&s)), s);
    let ring = vec![legaia_engine_core::world::ambient::SpriteArmSeed {
        record_off: 0x45C,
        pos: [9536, -512, 7744],
        rot: [0, 0xA00, 0],
        scale: 0x1000,
        colour: 0xC900_0000,
        level: 1330,
        pose: Vec::new(),
        shape: Some([1508, 1508, -240, -40, 80]),
        columns: Some(94),
        cell: None,
    }];
    assert_eq!(sprite_arms_from_env(&sprite_arms_env(&ring)), ring);
    assert_eq!(sprite_arms_from_env(&sprite_arms_env(&s)), s);
}

#[test]
fn object_clip_seeds_round_trip_the_env() {
    let clips = vec![
        ObjectClipSeed {
            record: 0,
            clip: 2,
            cursor: 95,
            flags: 0x0108,
            rate: 8,
        },
        ObjectClipSeed {
            record: 17,
            clip: 1,
            cursor: -3,
            flags: 0x0015,
            rate: 16,
        },
    ];
    assert_eq!(object_clips_from_env(&object_clips_env(&clips)), clips);
    assert_eq!(object_clips_from_env("1:2:3;junk;4:5:6:7:8").len(), 1);
}

#[test]
fn dance_marker_rows_round_trip_through_the_environment() {
    let rows = [Some([16, 0, 33]), None, Some([20, 3, 34]), None];
    let env = dance_markers_env(&rows);
    assert_eq!(
        dance_markers_from_env(&env),
        vec![(0, [16, 0, 33]), (2, [20, 3, 34])]
    );
    assert!(dance_markers_from_env("1:2").is_empty());
}

#[test]
fn dance_prop_clips_round_trip_through_the_environment() {
    let env = dance_props_env(&[(1, 312), (4, 0)], 2);
    assert_eq!(env, "1:312:2;4:0:2");
    assert_eq!(dance_props_from_env(&env), vec![(1, 312, 2), (4, 0, 2)]);
    assert!(dance_props_from_env("1:2").is_empty());
}

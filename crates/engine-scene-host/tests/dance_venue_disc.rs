//! Disc-gated: the dance entry `FUN_801CEF54`'s venue, end to end.
//!
//! Every field of `dance::dance_scene_entry()` has one consumer on the entry
//! path, and this test reaches each through the real disc:
//!
//! * `stream_ids.0` / `scene_block_base` name the venue block (`other7`), which
//!   `DanceVenue::build` loads and resolves a draw list for;
//! * `stream_ids.1` bounds the block for a host without `CDNAME.TXT`
//!   (`venue_cdname_stub`) and names the SFX VAB (`venue_sfx_vab_index`);
//! * `face_stamps` / `face_stamp_mode` are the five blits applied to the venue
//!   VRAM;
//! * `dancer_spawn` / `camera_pair` / `camera_angles` / `gte_h` are the camera
//!   the dance frame resolves through;
//! * `view_window` and `scene_block_base` are staged over the walked-in scene
//!   by `sync_dance_venue` and restored on the way out, while the walked-in
//!   scene itself stays loaded;
//! * `cleared_dancer_slots` is the qualifier floor size the run is parsed for.
//!
//! The remaining four (`screen_width`, `ot_depth`, `work_buffer_bytes`,
//! `prim_buffer_bytes`) size libgpu display and heap buffers the renderer
//! replaces; they are asserted against the values the record's own unit tests
//! pin, not consumed.
//!
//! Skips when `LEGAIA_DISC_BIN` / `extracted/` are missing (`LEGAIA_EXTRACTED_DIR`
//! points at an extraction outside the checkout).

use std::path::PathBuf;

use legaia_engine_field::camera::Camera;
use legaia_engine_field::camera_frame::FieldCameraFrame;
use legaia_engine_minigame_scenes::dance_venue::{
    DanceVenue, DanceVenueEdge, sync_dance_venue, venue_camera, venue_cdname_stub,
    venue_sfx_vab_index,
};
use legaia_engine_minigames::dance::{DanceGame, DanceMode, dance_scene_entry};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_scene::scene::ProtIndex;
use legaia_engine_scene_host::scene_host::SceneHost;
use legaia_engine_world_views::camera_view::resolve_field_camera;

fn extracted_dir() -> Option<PathBuf> {
    let over = std::env::var_os("LEGAIA_EXTRACTED_DIR").map(PathBuf::from);
    over.into_iter()
        .chain(
            ["extracted", "../extracted", "../../extracted"]
                .into_iter()
                .map(PathBuf::from),
        )
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

fn gate() -> Option<PathBuf> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    extracted_dir().or_else(|| {
        eprintln!("[skip] extracted/ missing");
        None
    })
}

fn dance_overlay(index: &ProtIndex) -> Vec<u8> {
    let rec = legaia_overlay_images::static_overlay::overlay_map()
        .by_prot_index(legaia_minigame_formats::dance_chart::DANCE_OVERLAY_PROT_INDEX as u32)
        .expect("0980 in the static-overlay map");
    let bytes = index.entry_bytes_extended(rec.prot_index).expect("0980");
    legaia_overlay_images::static_overlay::as_loaded(&bytes, rec).expect("0980 loaded form")
}

#[test]
fn the_entry_record_loads_and_stamps_the_venue() {
    let Some(dir) = gate() else { return };
    let index = ProtIndex::open_extracted(&dir).expect("prot index");
    let overlay = dance_overlay(&index);
    let e = dance_scene_entry();

    let venue = DanceVenue::build(&index, Some(&overlay)).expect("venue builds");
    assert_eq!(
        venue.scene.name,
        legaia_minigame_formats::dance_cast::DANCE_SCENE_NAME
    );
    assert_eq!(
        index.block_range(&venue.scene.name).map(|r| r.0),
        Some(u32::from(e.scene_block_base)),
        "the block the record names is the block the scene loader frames"
    );
    assert_eq!(e.stream_ids.0, u32::from(e.scene_block_base));
    assert!(!venue.draws.is_empty(), "the hall resolves placed geometry");
    // The hall carries tilted placements (its video walls): a host that bakes
    // the draw list with yaw alone stands them inside the back wall.
    let tilted = venue
        .draws
        .iter()
        .filter(|d| d.draw.rot_x & 0x0FFF != 0 || d.draw.rot_z & 0x0FFF != 0)
        .count();
    eprintln!("[ran] venue draws: {} ({tilted} tilted)", venue.draws.len());
    assert!(tilted > 0, "the venue's video walls are tilted placements");
    // The plain floor actors with a clip (the spotlight beams and their
    // fixtures) leave the static list and pose on the run's clock:
    // `minigame_dance_retail_go_out` holds clips `1`, `2` and `4`, thirty
    // frames each, on one cursor.
    assert!(
        !venue.props.is_empty(),
        "the hall's beams are animated props"
    );
    assert!(venue.draws.iter().all(|d| d.draw.anim_id == 0));
    let mut clips: Vec<u8> = venue.props.iter().map(|p| p.draw.anim_id).collect();
    clips.sort_unstable();
    clips.dedup();
    assert_eq!(clips, [1, 2, 4]);
    let bank = legaia_engine_minigame_scenes::dance_venue::dance_clip_bank(&index).expect("bank");
    let mut clock = legaia_engine_minigames::dance::HallProps::from_bank(&bank);
    let beam = venue.props.iter().find(|p| p.draw.anim_id == 2).unwrap();
    let rest = venue.prop_offsets(&beam.draw, Some(&clock));
    for _ in 0..13 {
        clock.tick(3);
    }
    assert_eq!(clock.clip(2).map(|c| (c.frames, c.cursor)), Some((30, 312)));
    let posed = venue.prop_offsets(&beam.draw, Some(&clock));
    assert!(rest.is_some() && posed.is_some());
    assert_ne!(rest, posed, "the beam turns over its clip");
    assert!(venue.hud_staged, "the HUD page reaches the venue VRAM");
    assert_eq!(venue.faces_stamped, 5, "all five entry blits land");
    assert_eq!(venue.camera, venue_camera(&e));

    // Each stamp's eye cell is a copy of its pose's source cell: re-read the
    // last stamp per rig (a later blit on the same rig wins).
    for s in venue.face_stamps.iter().rev() {
        let rig = &legaia_minigame_formats::dance_art::FACE_RIGS[s.rig];
        let frames = legaia_minigame_formats::dance_art::parse_face_frames(&overlay, rig).unwrap();
        let f = frames[usize::from(s.pose).min(frames.len() - 1)];
        let (sx, sy) = (
            rig.base.0 + u16::from(f[0] >> 2),
            rig.base.1 + u16::from(f[1]),
        );
        let src_nonzero = (0..rig.eyes.h).any(|r| {
            (0..rig.eyes.w_hw).any(|c| {
                venue
                    .resources
                    .vram
                    .pixel((sx + c) as usize, (sy + r) as usize)
                    != 0
            })
        });
        assert!(src_nonzero, "rig {} source cell is resident", s.rig);
    }

    // The browser pages' path: PROT bytes plus the record's two-define stub.
    let prot = std::fs::read(dir.join("PROT.DAT")).expect("PROT.DAT");
    let stub = ProtIndex::from_bytes(prot, Some(&venue_cdname_stub(&e))).expect("stub index");
    let stub_venue = DanceVenue::build(&stub, Some(&overlay)).expect("stub venue");
    assert_eq!(stub_venue.scene.name, venue.scene.name);
    assert_eq!(stub_venue.draws.len(), venue.draws.len());
    let (a, b) = (
        venue.resources.vram.as_bytes(),
        stub_venue.resources.vram.as_bytes(),
    );
    let differ = a.iter().zip(b).filter(|(x, y)| x != y).count();
    let first = a.iter().zip(b).position(|(x, y)| x != y);
    eprintln!(
        "[ran] venue vram: {differ} byte(s) differ, first at {:?}",
        first.map(|o| ((o / 2) % 1024, o / 2048))
    );
    assert_eq!(differ, 0, "the stub-framed venue uploads the same VRAM");
    assert!(
        stub.entry_bytes(venue_sfx_vab_index(&e)).is_ok(),
        "the audio bank the record names is readable"
    );
}

#[test]
fn entering_the_dance_stages_the_venue_and_leaving_restores_the_scene() {
    let Some(dir) = gate() else { return };
    let mut host = SceneHost::open_extracted(&dir).expect("host");
    host.enter_field_scene("town01", 0).expect("town01");
    let mut camera = Camera::new();
    camera.reset_globals_for_scene_entry();
    let walked_in = host.scene.as_ref().map(|s| s.name.clone());
    let block_base = host.world.battle.map_id;
    let window = camera.zone.view_window;
    let e = dance_scene_entry();

    let overlay = dance_overlay(&host.index);
    let game = DanceGame::from_overlay_for_mode(&overlay, DanceMode::Qualifier)
        .expect("dance chart parses");
    assert_eq!(e.cleared_dancer_slots, DanceMode::Qualifier.cast_size());
    host.world.enter_dance(game);
    assert_eq!(
        sync_dance_venue(
            host.world.mode,
            &mut host.world.minigames,
            &mut host.world.battle.map_id,
            &mut camera,
        ),
        Some(DanceVenueEdge::Staged)
    );
    assert_eq!(host.world.battle.map_id, u32::from(e.scene_block_base));
    let (x0, z0, x1, z1) = e.view_window;
    assert_eq!(camera.zone.view_window, [x0, z0, x1, z1]);
    match resolve_field_camera(&host.world, &camera, None, [0.0, 0.0]) {
        FieldCameraFrame::Venue(v) => assert_eq!(v, venue_camera(&e)),
        other => panic!("the dance frames through the venue camera, got {other:?}"),
    }
    // The walked-in scene is never unloaded under the dance.
    assert_eq!(host.scene.as_ref().map(|s| s.name.clone()), walked_in);

    host.world.exit_dance();
    assert_eq!(
        sync_dance_venue(
            host.world.mode,
            &mut host.world.minigames,
            &mut host.world.battle.map_id,
            &mut camera,
        ),
        Some(DanceVenueEdge::Restored)
    );
    assert_eq!(host.world.battle.map_id, block_base);
    assert_eq!(camera.zone.view_window, window);
    assert_eq!(host.scene.as_ref().map(|s| s.name.clone()), walked_in);
    assert_ne!(host.world.mode, SceneMode::Dance);
    assert!(!matches!(
        resolve_field_camera(&host.world, &camera, None, [0.0, 0.0]),
        FieldCameraFrame::Venue(_)
    ));
}

/// The camera keyframe track `FUN_801CF470` runs off the overlay's key
/// tables (`0x801D4440` / `0x801D4488`) and pose records (`0x801D43A0`):
/// decoded off the disc, it opens on the entry's own pose and the staged
/// dance camera then follows it beat by beat.
#[test]
fn the_dance_camera_follows_the_overlay_keyframe_track() {
    use legaia_engine_minigame_scenes::dance_venue::venue_camera_at;
    use legaia_engine_minigames::dance::{DANCE_CAMERA_SEGMENT, DanceCameraPose, DanceCameraTrack};
    let Some(dir) = gate() else { return };
    let mut host = SceneHost::open_extracted(&dir).expect("host");
    host.enter_field_scene("town01", 0).expect("town01");
    let overlay = dance_overlay(&host.index);
    let e = dance_scene_entry();
    let track = DanceCameraTrack::from_overlay(&overlay).expect("the track decodes");
    // Both tables open on pose 0, and pose 0 is the entry's stores
    // (angles `0x801CF29C..0x801CF2AC`, eye trio at `0x800840B8`).
    let entry = DanceCameraPose {
        angles: [
            e.camera_angles.0 as i16,
            e.camera_angles.1 as i16,
            e.camera_angles.2 as i16,
        ],
        eye: [0, e.camera_pair.0 as i32, e.camera_pair.1 as i32],
    };
    for mode in [DanceMode::Qualifier, DanceMode::Finals, DanceMode::FreePlay] {
        assert_eq!(track.key_pose(mode, 0), Some(entry), "{mode:?} key 0");
        // Every key the cycle reaches decodes, and the track does move.
        assert!((1..13).all(|k| track.key_pose(mode, k).is_some()));
        assert!((1..13).any(|k| track.key_pose(mode, k) != Some(entry)));
    }
    // The two tables diverge: the finals and free play fly a different path.
    assert!(
        (1..13).any(
            |k| track.key_pose(DanceMode::Qualifier, k) != track.key_pose(DanceMode::Finals, k)
        )
    );

    let game = DanceGame::from_overlay_for_mode(&overlay, DanceMode::Qualifier)
        .expect("dance chart parses");
    let mut camera = Camera::new();
    camera.reset_globals_for_scene_entry();
    host.world.enter_dance(game);
    let frame = |host: &SceneHost, camera: &Camera| match resolve_field_camera(
        &host.world,
        camera,
        None,
        [0.0, 0.0],
    ) {
        FieldCameraFrame::Venue(v) => v,
        other => panic!("the dance frames through the venue camera, got {other:?}"),
    };
    // Staging frame = the tick's first, one of the hall's game frames: key 0
    // at weight 0, the entry pose.
    host.world.minigames.dance_hall_frame = true;
    sync_dance_venue(
        host.world.mode,
        &mut host.world.minigames,
        &mut host.world.battle.map_id,
        &mut camera,
    );
    assert_eq!(frame(&host, &camera), venue_camera(&e));
    let counters = |host: &SceneHost| {
        host.world
            .minigames
            .dance
            .as_ref()
            .unwrap()
            .camera_track()
            .unwrap()
            .counters()
    };
    assert_eq!(counters(&host), (0, DANCE_CAMERA_SEGMENT));
    // The track steps once a game frame, every third vsync, by the hall's
    // delta of three; the vsyncs between hold the pose.
    let step = legaia_engine_minigames::dance::HALL_FRAME_STEP as i32;
    let period = legaia_engine_minigames::dance::BEAT_PERIOD as i32;
    let mut vsyncs = 1;
    let mut frames = 0;
    for beat in 1..=2 {
        while vsyncs < 1 + beat * period {
            let hall = vsyncs % step == 0;
            host.world.minigames.dance_hall_frame = hall;
            let before = frame(&host, &camera);
            sync_dance_venue(
                host.world.mode,
                &mut host.world.minigames,
                &mut host.world.battle.map_id,
                &mut camera,
            );
            if hall {
                frames += 1;
            } else {
                assert_eq!(
                    frame(&host, &camera),
                    before,
                    "vsync {vsyncs}: the pose holds"
                );
            }
            vsyncs += 1;
        }
        let v = frame(&host, &camera);
        let pose = host
            .world
            .minigames
            .dance
            .as_ref()
            .unwrap()
            .camera_pose()
            .unwrap();
        assert_eq!(v, venue_camera_at(&e, pose), "beat {beat}");
        // The segment timer: `0x151` on the staging frame, less the delta a
        // frame, reloaded the frame it would go negative.
        let (key, timer) = counters(&host);
        let per_segment = DANCE_CAMERA_SEGMENT / step + 1;
        assert_eq!(key, frames / per_segment, "beat {beat}");
        assert_eq!(
            timer,
            DANCE_CAMERA_SEGMENT - step * (frames % per_segment),
            "beat {beat}"
        );
        let (from, to) = (
            track.key_pose(DanceMode::Qualifier, key as usize).unwrap(),
            track
                .key_pose(DanceMode::Qualifier, key as usize + 1)
                .unwrap(),
        );
        // The float model of the half-cosine ease.
        let idx = f64::from(((DANCE_CAMERA_SEGMENT - timer) << 10) / DANCE_CAMERA_SEGMENT);
        let w = 0.5 * (1.0 - (std::f64::consts::PI * idx / 1024.0).cos());
        for i in 0..3 {
            let want = f64::from(from.eye[i]) + f64::from(to.eye[i] - from.eye[i]) * w;
            assert!(
                (f64::from(pose.eye[i]) - want).abs() <= 2.0,
                "beat {beat} eye[{i}]: {} vs {want}",
                pose.eye[i]
            );
        }
        eprintln!(
            "beat {beat}: vsync {vsyncs}, key {key}, timer {timer}, eye {:?}, angles {:?}",
            pose.eye, pose.angles
        );
        assert_ne!(v, venue_camera(&e), "beat {beat}: the camera moved");
    }
}

/// The hall's smoke columns are placed objects whose record leaves the
/// camera's yaw out (`+0x52 = 0x100` on four actors of
/// `minigame_dance_retail_go_out`): they keep one angle to the lens as it
/// swings, and the actor walk drops one whole when the eye flies through it.
#[test]
fn the_smoke_columns_turn_with_the_camera_and_leave_at_the_eye() {
    let Some(dir) = gate() else { return };
    let index = ProtIndex::open_extracted(&dir).expect("prot index");
    let overlay = dance_overlay(&index);
    let venue = DanceVenue::build(&index, Some(&overlay)).expect("venue builds");
    let turning =
        |d: &&legaia_engine_minigame_scenes::dance_venue::VenueDraw| d.draw.view_skip != 0;
    let smoke: Vec<_> = venue.draws.iter().filter(turning).collect();
    let mut at: Vec<_> = smoke
        .iter()
        .map(|d| (d.draw.world_x, d.draw.world_y, d.draw.world_z))
        .collect();
    at.sort_unstable();
    assert_eq!(
        at,
        [
            (5952, 128, 12544),
            (5952, 128, 13056),
            (6400, 128, 12544),
            (6400, 128, 13056)
        ]
    );
    assert!(smoke.iter().all(|d| d.placed && d.draw.view_skip == 0x100));
    assert_eq!(venue.props.iter().filter(turning).count(), 0);
    assert_eq!(
        venue
            .markers
            .iter()
            .filter(|m| m.venue_draw.draw.view_skip != 0)
            .count(),
        0
    );

    let facing = venue.camera;
    let mut swung = venue.camera;
    swung.yaw += 0.7;
    let mut inside = venue.camera;
    inside.focus = [5952.0, 128.0, 12544.0];
    inside.tr_eye = [0.0, 0.0, 26.0];
    let edge = |v: &legaia_engine_camera::psx_camera::FieldCameraView,
                p: &legaia_engine_minigame_scenes::dance_venue::VenuePlacement| {
        let (a, b) = (
            v.eye_space(p.world([0.0; 3])),
            v.eye_space(p.world([256.0, 0.0, 0.0])),
        );
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
    };
    for d in &smoke {
        let (a, b) = (
            edge(&facing, &d.placement_from(&facing)),
            edge(&swung, &d.placement_from(&swung)),
        );
        assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1.0), "{a:?} {b:?}");
        let still = edge(&swung, &d.placement());
        assert!((0..3).any(|i| (a[i] - still[i]).abs() > 20.0));
        assert!(!d.placement_from(&facing).near_culled(&facing));
    }
    // `26 * 6 = 156`, under the walk's `0xA0`.
    let here = smoke
        .iter()
        .find(|d| (d.draw.world_x, d.draw.world_z) == (5952, 12544));
    assert!(here.unwrap().placement_from(&inside).near_culled(&inside));
    inside.tr_eye[2] = 27.0;
    assert!(!here.unwrap().placement_from(&inside).near_culled(&inside));
}

/// The camera track's far poses carry the eye back through the stage-entrance
/// curtain (the two-panel placed prop at `(0x1800, 0, 0x2F60)`), and retail's
/// frame shows the stage clear throughout the pull-back: from that close,
/// every curtain quad spans more than the GPU's `1023 x 511`-pixel limit, and
/// the GPU refuses it. `psx_gpu_visible_indices` is that refusal; this pins it
/// on the real hall.
#[test]
fn the_far_camera_poses_leave_the_curtain_to_the_gpu_limit() {
    use legaia_engine_minigame_scenes::dance_venue::{psx_gpu_visible_indices, psx_screen_xy};
    use legaia_engine_minigames::dance::DanceCameraTrack;
    let Some(dir) = gate() else { return };
    let index = ProtIndex::open_extracted(&dir).expect("prot index");
    let overlay = dance_overlay(&index);
    let venue = DanceVenue::build(&index, Some(&overlay)).expect("venue builds");
    let track = DanceCameraTrack::from_overlay(&overlay).expect("track parses");
    let e = dance_scene_entry();

    // Bake every draw into world space, remembering the curtain's triangles.
    // The curtain binds clip `4`, so it stands among the animated props, at
    // its rest pose here.
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut curtain: Vec<[u32; 3]> = Vec::new();
    for vd in venue.draws.iter().chain(&venue.props) {
        let d = vd.draw;
        let rtmd = &venue.resources.tmds[d.res_tmd];
        let offsets = (d.anim_id != 0)
            .then(|| venue.frame0_bone_offsets(d.anim_id, rtmd.tmd.objects.len()))
            .flatten();
        let (vp, vi) = match &offsets {
            Some(o) => {
                let m = legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot(&rtmd.tmd, &rtmd.raw, o);
                (m.positions, m.indices)
            }
            None => {
                let m = legaia_tmd::mesh::tmd_to_vram_mesh(&rtmd.tmd, &rtmd.raw);
                (m.positions, m.indices)
            }
        };
        // The few tilted fixtures (a pitch / roll) sit high on the walls, far
        // from the curtain; the yaw-only bake leaves them out.
        if (d.rot_x, d.rot_z) != (0, 0) {
            continue;
        }
        let (s, c) = (f32::from(d.rot_y & 0xFFF) * std::f32::consts::TAU / 4096.0).sin_cos();
        let base = positions.len() as u32;
        positions.extend(vp.iter().map(|p| {
            [
                p[0] * c + p[2] * s + d.world_x as f32,
                p[1] + d.world_y as f32,
                -p[0] * s + p[2] * c + d.world_z as f32,
            ]
        }));
        let is_curtain = (d.world_x, d.world_y, d.world_z) == (0x1800, 0, 0x2F60)
            && vp.iter().any(|p| p[1] < -400.0);
        for t in vi.as_chunks::<3>().0 {
            let t = [t[0] + base, t[1] + base, t[2] + base];
            indices.extend_from_slice(&t);
            if is_curtain {
                curtain.push(t);
            }
        }
    }
    assert!(!curtain.is_empty(), "the curtain prop is in the hall");

    // A triangle reaches the frame when its screen box overlaps 320 x 240
    // (a near panel covers the screen with every corner off it).
    let on_screen = |v: &legaia_engine_camera::psx_camera::FieldCameraView, t: &[u32]| {
        let s: Vec<[i64; 2]> = t
            .iter()
            .map(|&i| psx_screen_xy(v, positions[i as usize]))
            .collect();
        let lo = |a: usize| s.iter().map(|c| c[a]).min().unwrap();
        let hi = |a: usize| s.iter().map(|c| c[a]).max().unwrap();
        lo(0) < 320 && hi(0) >= 0 && lo(1) < 240 && hi(1) >= 0
    };
    // Key 1 is the far pose (`eye z = 0x1810`).
    let far = legaia_engine_minigame_scenes::dance_venue::venue_camera_at(
        &e,
        track.key_pose(DanceMode::Qualifier, 1).unwrap(),
    );
    assert!(
        far.eye()[2] < 0x2F60 as f32,
        "the far eye is behind the curtain"
    );
    // Without the GPU limit the curtain is in the frame (the defect this
    // pins against).
    assert!(
        curtain.iter().any(|t| on_screen(&far, t)),
        "the unfiltered curtain covers the far frame"
    );
    let kept = psx_gpu_visible_indices(&far, &positions, [0.0; 3], &indices);
    let kept_curtain = kept
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|t| curtain.contains(t))
        .filter(|t| on_screen(&far, t.as_slice()))
        .count();
    assert_eq!(kept_curtain, 0, "no curtain triangle reaches the far frame");
    // The stage itself stays: most of the hall is drawn.
    assert!(
        kept.len() * 10 > indices.len() * 7,
        "kept {} of {} indices",
        kept.len(),
        indices.len()
    );
    eprintln!(
        "[ran] far pose: {} of {} hall triangles drawn, {} curtain triangles",
        kept.len() / 3,
        indices.len() / 3,
        curtain.len()
    );
}

/// The hall's choreography bank times every descriptor clip, and a judge
/// move outlasts the note latch the rules used to time it with - so a move
/// plays to its last frame before the dancer is judged again.
#[test]
fn the_choreography_bank_times_every_judge_move() {
    let Some(dir) = gate() else { return };
    let index = ProtIndex::open_extracted(&dir).expect("prot index");
    let overlay = dance_overlay(&index);
    let bank =
        legaia_engine_minigame_scenes::dance_venue::dance_clip_bank(&index).expect("bank loads");
    let cast = legaia_minigame_formats::dance_cast::parse(&overlay).expect("cast parses");
    let mut game = DanceGame::from_overlay_for_mode(&overlay, DanceMode::Qualifier).expect("run");
    game.attach_clip_bank(&bank);
    let latch_ticks = (legaia_engine_minigames::dance::NOTE_LATCH_TIMER
        / legaia_engine_minigames::dance::NOTE_LATCH_DECAY) as u32
        + 1;
    let mut timed = 0;
    for kind in cast.kinds.iter().take(4) {
        for mv in &kind.moves {
            let Some(len) = game.clip_len(mv) else {
                continue;
            };
            assert!(len > latch_ticks, "move {} plays {len} ticks", mv.anim_id);
            timed += 1;
        }
    }
    assert!(timed >= 40, "only {timed} judge moves timed");
    eprintln!("[ran] {timed} judge moves timed off the bank");
}

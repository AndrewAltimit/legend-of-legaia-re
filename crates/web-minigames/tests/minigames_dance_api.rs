//! Disc-gated coverage for the dance minigame's **presentation** API on
//! `LegaiaMinigames` (`dance_presentation.rs`) - the same surface the site's
//! minigames page drives, exercised natively so a schema break fails before
//! a browser ever sees it.
//!
//! Skips silently when `LEGAIA_DISC_BIN` is unset.

use std::path::PathBuf;

use legaia_web_minigames::LegaiaMinigames;

fn prot_dat() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN")?;
    // `LEGAIA_EXTRACTED_DIR` points at an extraction outside the checkout.
    let over = std::env::var_os("LEGAIA_EXTRACTED_DIR").map(|d| PathBuf::from(d).join("PROT.DAT"));
    over.into_iter()
        .chain(
            ["extracted/PROT.DAT", "../../extracted/PROT.DAT"]
                .into_iter()
                .map(PathBuf::from),
        )
        .find(|f| f.is_file())
}

#[test]
fn dance_presentation_api_decodes() {
    let Some(prot) = prot_dat() else {
        eprintln!("[skip] LEGAIA_DISC_BIN or extracted/PROT.DAT missing");
        return;
    };
    let bytes = std::fs::read(&prot).expect("read PROT.DAT");
    let mut mg = LegaiaMinigames::new();
    let status = mg.load_disc(bytes).expect("load_disc");
    assert!(
        status.contains(r#""art":true"#),
        "dance art should decode: {status}"
    );

    assert!(mg.dance_art_ready());

    // The HUD page decodes through the row-500 palettes the widgets name.
    for pal in [0usize, 5, 6, 8, 13, 14] {
        let page = mg.dance_hud_page_rgba(pal);
        assert_eq!(page.len(), 256 * 256 * 4, "palette {pal}");
        assert!(page.as_chunks::<4>().0.iter().any(|p| p[3] != 0));
    }

    // 34 widget records; spot-check the traced digit-font row.
    let widgets = mg.dance_widgets_json();
    let rows = widgets.matches("{\"u\":").count();
    assert_eq!(rows, 34, "widget table rows: {widgets}");

    // The traced layout parses and names the retail anchors.
    let layout = mg.dance_layout_json();
    for needle in [
        r#""screen":[320,240]"#,
        r#""screen_offset":[0,4]"#,
        r#""xs":[64,160,256]"#,
        r#""x":120,"y":192"#,
    ] {
        assert!(layout.contains(needle), "layout missing {needle}: {layout}");
    }

    // Face windows: Noa (rig 0, her field atlas) + the pack strips, every
    // pose non-empty.
    let meta = mg.dance_face_meta_json();
    assert!(meta.contains(r#""ok":true"#));
    for dancer in 0..3 {
        for pose in 0..4 {
            let face = mg.dance_face_rgba(dancer, pose);
            assert!(
                !face.is_empty() && face.as_chunks::<4>().0.iter().any(|p| p[3] != 0),
                "face {dancer} pose {pose} empty"
            );
        }
    }

    // The floor cast: Noa (kind 0, her field mesh) in the centre plus the two
    // dedicated dancer NPCs of the qualifier floor (kinds 2 and 3, the
    // dance-hall scene module's meshes), each with real geometry and the
    // scene's choreography clips.
    assert!(
        status.contains(r#""body":true"#),
        "dance cast should decode: {status}"
    );
    assert!(mg.dance_body_ready());
    assert_eq!(mg.dance_body_count(), 3, "three dancers on the floor");
    // The centre dancer is the human (Noa, kind 0); the AI dancers are the
    // scene NPCs the overlay's qualifier spawn table names (kinds 2 / 3 =
    // face-strip rigs 2 / 3), NOT party members.
    let human = mg.dance_body_human_index();
    assert_eq!(human, 1, "Noa dances centre on the qualifier floor");
    assert_eq!(
        mg.dance_body_kind(human),
        0,
        "centre dancer is kind 0 (Noa)"
    );
    assert_eq!(mg.dance_body_kind(0), 2, "left dancer is the rig-2 NPC");
    assert_eq!(mg.dance_body_kind(2), 3, "right dancer is the rig-3 NPC");
    for dancer in 0..mg.dance_body_count() {
        let pos = mg.dance_body_positions(dancer);
        assert!(!pos.is_empty(), "dancer {dancer} has no vertices");
        assert!(pos.len().is_multiple_of(3));
        let verts = pos.len() / 3;
        let idx = mg.dance_body_indices(dancer);
        assert!(
            !idx.is_empty() && idx.len().is_multiple_of(3),
            "dancer {dancer} idx"
        );
        assert!(idx.iter().all(|&i| (i as usize) < verts));
        let oids = mg.dance_body_object_ids(dancer);
        assert_eq!(oids.len(), verts, "dancer {dancer} object ids parallel");
        assert_eq!(mg.dance_body_uvs(dancer).len(), verts * 2);
        assert_eq!(mg.dance_body_cba_tsb(dancer).len(), verts * 2);
        assert_eq!(mg.dance_body_flat_rgba(dancer).len(), verts * 4);
        let parts = mg.dance_body_part_count(dancer);
        assert!(parts > 1, "dancer {dancer} is a multi-object rig");
        // Every clip slot (idle, the dance-groove loop, and the 11
        // judge-triggered moves) decodes with real dimensions, bones matching
        // the dancer's rig, and a pose stream padded to the mesh's parts.
        for clip in 0..13u32 {
            let dims = mg.dance_body_anim_dims(dancer, clip);
            assert_eq!(dims.len(), 2);
            assert!(
                dims[0] > 0 && dims[1] > 0,
                "dancer {dancer} clip {clip} dims: {dims:?}"
            );
            assert_eq!(
                dims[0],
                mg.dance_body_part_count(dancer),
                "dancer {dancer} clip {clip} bones match the rig"
            );
            let frames = mg.dance_body_pose_frames(dancer, clip, parts);
            assert_eq!(
                frames.len() as u32,
                dims[1] * parts * 6,
                "dancer {dancer} clip {clip} pose stream shape"
            );
            // A dance clip must actually move: some (frame, bone) transform
            // must differ from frame 0's.
            if dims[1] > 1 {
                let stride = (parts * 6) as usize;
                assert!(
                    frames
                        .chunks(stride)
                        .skip(1)
                        .any(|f| f != &frames[..stride]),
                    "dancer {dancer} clip {clip} is static"
                );
            }
        }
    }

    // The cast map the page drives the clips from.
    let cast = mg.dance_cast_json();
    for needle in [
        r#""human":1"#,
        r#""kind":0"#,
        r#""kind":2"#,
        r#""kind":3"#,
        r#""seq_square":[4,6,8]"#,
        r#""seq_circle":[5,7,9]"#,
        r#""beat":[10,11,12]"#,
    ] {
        assert!(cast.contains(needle), "cast missing {needle}: {cast}");
    }
    // The field VRAM the bodies sample is the full 1 MB PSX framebuffer.
    assert_eq!(mg.dance_body_vram().len(), 1024 * 512 * 2);

    // The dance hall itself: the other7 scene's placement + terrain layers
    // bake to one static mesh in the dancer frame (human spawn = origin).
    let env_pos = mg.dance_env_positions();
    assert!(!env_pos.is_empty(), "hall env baked");
    assert!(env_pos.len().is_multiple_of(3));
    let env_verts = env_pos.len() / 3;
    let env_idx = mg.dance_env_indices();
    assert!(!env_idx.is_empty() && env_idx.len().is_multiple_of(3));
    assert!(env_idx.iter().all(|&i| (i as usize) < env_verts));
    assert_eq!(mg.dance_env_uvs().len(), env_verts * 2);
    assert_eq!(mg.dance_env_cba_tsb().len(), env_verts * 2);
    assert_eq!(mg.dance_env_flat_rgba().len(), env_verts * 4);
    // PSX mode's stream takes the raised records' colours through the weight-1
    // cue: a channel above 0x80 loses one, and nothing else moves.
    let (flat, cued) = (mg.dance_env_flat_rgba(), mg.dance_env_flat_rgba_cued());
    assert_eq!(cued.len(), flat.len());
    assert!(
        cued.iter()
            .zip(&flat)
            .enumerate()
            .all(|(i, (c, f))| { c == f || (i % 4 != 3 && *f > 0x80 && *c == f - 1) })
    );
    assert_ne!(cued, flat, "the hall raises some record's colour word");
    // The stage must surround the origin: geometry on every side of the
    // human spawn, the walkable floor near y = 0, and the ceiling above
    // (negative y in the retail Y-down frame).
    let (mut xs, mut ys, mut zs) = ((0f32, 0f32), (0f32, 0f32), (0f32, 0f32));
    for v in env_pos.as_chunks::<3>().0 {
        xs = (xs.0.min(v[0]), xs.1.max(v[0]));
        ys = (ys.0.min(v[1]), ys.1.max(v[1]));
        zs = (zs.0.min(v[2]), zs.1.max(v[2]));
    }
    assert!(
        xs.0 < -300.0 && xs.1 > 300.0,
        "hall spans the origin in x: {xs:?}"
    );
    assert!(
        zs.0 < -300.0 && zs.1 > 200.0,
        "hall spans the origin in z: {zs:?}"
    );
    assert!(
        ys.0 < -300.0 && ys.1 > 50.0,
        "hall spans floor + ceiling: {ys:?}"
    );
    // Some of the hall's prims are ABE (the spotlight glows / smoke) - the
    // page's additive pass keys off TSB bit 15.
    assert!(
        mg.dance_env_cba_tsb()
            .iter()
            .skip(1)
            .step_by(2)
            .any(|&t| t & 0x8000 != 0),
        "hall carries ABE prims"
    );

    // SFX: the cue bank (PROT 1228 + the TOC-tail entry 1231) and the traced
    // cue ids all decode to PCM.
    let sfx = mg.dance_sfx_json();
    assert!(sfx.contains("\"id\":528"), "miss cue 0x210 present: {sfx}");
    for cue in [0x210u16, 0x202, 0x203, 0x205, 0x201] {
        let pcm = mg.dance_sfx_pcm(cue);
        assert!(!pcm.is_empty(), "cue {cue:#X} PCM empty");
        assert!(mg.dance_sfx_rate(cue) > 0);
    }

    // The direct-keyed hit stings (program 1, paired tones).
    for r in 0..3u8 {
        for layer in 0..2u8 {
            assert!(
                !mg.dance_sting_pcm(r, layer).is_empty(),
                "sting {r}/{layer} empty"
            );
        }
    }

    // BGM pair resolves; a short render produces non-silent stereo PCM.
    assert!(mg.dance_bgm_ready_json().contains(r#""ok":true"#));
    let pcm = mg.dance_bgm_pcm_i16(false, 2.0);
    assert_eq!(pcm.len(), 2 * 2 * 44100);
    assert!(pcm.iter().any(|&s| s != 0), "BGM rendered silent");
}

/// The **actor-record surface** `site/js/minigame-dance.js` draws its
/// engine-spawned sprite parts from (`drawEngineParts`), plus the dancer
/// clip-gate rows beside them.
///
/// This is the browser half of the wire the engine-core test
/// `dance_minigame_real::real_dance_cast_populates_the_dancer_actor_records`
/// covers: the page never sees `DanceGame`, only this JSON, so a schema break
/// or an empty pool has to fail here.
#[test]
fn dance_actor_records_reach_the_page() {
    let Some(prot) = prot_dat() else {
        eprintln!("[skip] LEGAIA_DISC_BIN or extracted/PROT.DAT missing");
        return;
    };
    let bytes = std::fs::read(&prot).expect("read PROT.DAT");
    let mut mg = LegaiaMinigames::new();
    mg.load_disc(bytes).expect("load_disc");

    // No run: the surface is well-formed and empty, not absent.
    let idle: serde_json::Value = serde_json::from_str(&mg.dance_actors_json()).unwrap();
    assert_eq!(idle["dancers"].as_array().unwrap().len(), 0);
    assert_eq!(idle["parts"].as_array().unwrap().len(), 0);

    let entry_vp = mg.dance_venue_vp(4.0 / 3.0);
    assert!(mg.dance_start(false), "the qualifier run arms");
    // The run's camera keyframe track opens on the entry's pose and moves
    // with `dance_tick` (`FUN_801CF470`'s camera block).
    if mg.dance_body_ready() {
        assert_eq!(mg.dance_venue_vp(4.0 / 3.0), entry_vp, "pose 0 = the entry");
        // (Nothing below depends on starting at beat 0: the part-spawn hunt
        // plays on for thousands of frames.)
        for _ in 0..30 {
            mg.dance_tick(1);
        }
        assert_ne!(
            mg.dance_venue_vp(4.0 / 3.0),
            entry_vp,
            "the dance camera holds still"
        );
    }
    let v: serde_json::Value = serde_json::from_str(&mg.dance_actors_json()).unwrap();
    let dancers = v["dancers"].as_array().unwrap();
    assert_eq!(dancers.len(), 3, "the qualifier floor is three dancers");
    for d in dancers {
        // `FUN_801d0190` binds the kind's idle clip into `+0x5C`, so the gate
        // `FUN_801d4098` fires for every spawned dancer.
        assert!(d["clip"].as_i64().unwrap() > 0, "a clip is bound: {d}");
        assert_eq!(d["clip_driver"], serde_json::Value::Bool(true));
    }
    assert!(
        dancers
            .iter()
            .any(|d| d["x"].as_i64() != Some(0) || d["z"].as_i64() != Some(0)),
        "the floor positions come off the disc's spawn table, not the origin"
    );

    // Nothing is in the part pool until the human closes a direction chain.
    assert!(v["parts"].as_array().unwrap().is_empty());
    let mut spawned = false;
    for _ in 0..4000 {
        let st: serde_json::Value = serde_json::from_str(&mg.dance_state_json()).unwrap();
        if let Some(sym) = st["judged"].as_u64()
            && sym != 0
        {
            mg.dance_press(sym as u8);
        }
        mg.dance_tick(1);
        let v: serde_json::Value = serde_json::from_str(&mg.dance_actors_json()).unwrap();
        let parts = v["parts"].as_array().unwrap().clone();
        if parts.is_empty() {
            continue;
        }
        spawned = true;
        assert_eq!(parts.len(), 3, "the banner and its two stars");
        for p in &parts {
            // The emit dispatch has already applied its `>> 3`, so these are
            // stage pixels: the banner row is 0x90 and the three sprites
            // straddle screen centre.
            assert_eq!(p["y"], 0x90);
            let x = p["x"].as_i64().unwrap();
            assert!((0x60..=0xE0).contains(&x), "on-screen x, got {x}");
            assert_eq!(p["shadow"], serde_json::Value::Bool(true));
            // The sprite id doubles as the widget id the page draws.
            let s = p["sprite"].as_u64().unwrap();
            assert!(s == 0xB || s == 0x16, "banner or star, got {s}");
        }
        break;
    }
    assert!(spawned, "a scoring judge spawns the banner parts");
}

/// The marker block (the step-marker tiles and the animated hall props) is cut
/// by the GPU's span rule under the run's camera, as the hall itself is: the
/// stage-entrance curtain is a prop, and from behind it spans the whole
/// frame on the camera track's far poses. The page used to cut only the
/// hall, and drew the curtain over everything for those frames while the
/// native window refused it (`host-pair.mjs --scene dance`).
#[test]
fn the_marker_block_is_cut_like_the_hall() {
    let Some(prot) = prot_dat() else {
        eprintln!("[skip] LEGAIA_DISC_BIN or extracted/PROT.DAT missing");
        return;
    };
    let bytes = std::fs::read(&prot).expect("read PROT.DAT");
    let mut mg = LegaiaMinigames::new();
    mg.load_disc(bytes).expect("load_disc");
    let full = mg.dance_marker_indices();
    assert!(!full.is_empty(), "the hall carries a marker block");
    assert!(mg.dance_start(false), "a run starts");
    let triples: std::collections::HashSet<[u32; 3]> =
        full.as_chunks::<3>().0.iter().copied().collect();
    let mut kept = std::collections::BTreeSet::new();
    for _ in 0..1200 {
        mg.dance_tick(1);
        mg.dance_marker_step(1);
        let vis = mg.dance_marker_visible_indices();
        assert!(vis.len() <= full.len());
        assert_eq!(vis.len() % 3, 0);
        // A subset of the block's own triangles, never a new one.
        assert!(vis.as_chunks::<3>().0.iter().all(|t| triples.contains(t)));
        kept.insert(vis.len());
    }
    // The cut follows the camera track: it refuses triangles, and not one
    // fixed set of them.
    assert!(
        kept.iter().all(|&n| n < full.len()),
        "{kept:?} of {}",
        full.len()
    );
    assert!(
        kept.len() > 1,
        "the kept set never moved with the camera: {kept:?}"
    );
}

/// The standalone page's dance frame judges through `dance_tick_pressing`,
/// the export that hands the press to the play hosts' kernel
/// (`DanceGame::advance_vsync`); `dance_press` after the tick judged ahead of
/// the game frame's advance, up to a frame early. Disc-free.
#[test]
fn the_dance_page_judges_on_the_game_frame() {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/_content/minigames.html");
    let src = std::fs::read_to_string(&p).expect("read minigames.html");
    let frame = src
        .find("function danceFrame()")
        .map(|i| &src[i..])
        .expect("danceFrame");
    let frame = &frame[..frame.find("\n  }\n").expect("danceFrame end")];
    assert!(
        frame.contains("danceTickPressing("),
        "the frame ticks through danceTickPressing"
    );
    assert!(
        !frame.contains("api.dance_tick(1)"),
        "no bare tick in the frame"
    );
    let tick = src
        .find("function danceTickPressing(")
        .map(|i| &src[i..])
        .expect("danceTickPressing");
    assert!(tick.contains("api.dance_tick_pressing(1, sym)"));
}

/// The play page's record path draws the hall and the marker block as the
/// native window does, each record's own corners under its placement: the
/// records tile both blocks' vertices in runs, and each record's local
/// corners under its `clean` matrix land on the world bake the span cut and
/// the standalone page read (the bake turns by `f32` angles, the matrix by
/// the q3.12 one, so they agree to a fraction of a unit).
#[test]
fn the_hall_records_place_their_local_corners_on_the_bake() {
    let Some(prot) = prot_dat() else {
        eprintln!("[skip] LEGAIA_DISC_BIN or extracted/PROT.DAT missing");
        return;
    };
    let bytes = std::fs::read(&prot).expect("read PROT.DAT");
    let mut mg = LegaiaMinigames::new();
    mg.load_disc(bytes).expect("load_disc");
    let (ox, oy, oz) = mg.dance_origin().expect("the cast decodes");
    let world = mg.dance_marker_positions();
    let blocks = [
        (
            mg.dance_env_positions(),
            mg.dance_env_local_positions(),
            mg.dance_env_records(),
        ),
        (
            world,
            mg.dance_marker_local_positions(),
            mg.dance_marker_records(),
        ),
    ];
    for (world, local, records) in blocks {
        assert!(!records.is_empty());
        assert_eq!(world.len(), local.len());
        assert_eq!(records.len() % 36, 0);
        let mut owner = vec![false; world.len() / 3];
        for r in records.as_chunks::<36>().0 {
            let (first, count) = (r[0] as usize, r[1] as usize);
            let m = &r[20..36];
            for v in first..first + count {
                assert!(!owner[v], "vertex {v} in two records");
                owner[v] = true;
                let p = &local[v * 3..v * 3 + 3];
                let placed: [f32; 3] = std::array::from_fn(|row| {
                    m[row] * p[0] + m[4 + row] * p[1] + m[8 + row] * p[2] + m[12 + row]
                });
                let baked = [
                    world[v * 3] + ox,
                    world[v * 3 + 1] + oy,
                    world[v * 3 + 2] + oz,
                ];
                for c in 0..3 {
                    // A collapsed span sits on its own first corner in both.
                    assert!(
                        (placed[c] - baked[c]).abs() < 2.0,
                        "vertex {v}: {placed:?} vs {baked:?}"
                    );
                }
            }
        }
        assert!(owner.iter().all(|&o| o), "a vertex in no record");
    }
}

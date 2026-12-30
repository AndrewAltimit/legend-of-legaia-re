//! Headless smoke tests: the app state builds without a window, and - with
//! `LEGAIA_DISC_BIN` set - loads the real disc, lists the PROT entries and
//! drives every preview's model and exporter once.

use std::path::PathBuf;

use legaia_disc_audit::categorize::Class;
use legaia_explorer::extract_job::{ExtractJob, Outcome};
use legaia_explorer::raster::{self, Camera, Model, Shading};
use legaia_explorer::{Explorer, export};

fn scratch(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("explorer-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn disc() -> Option<PathBuf> {
    let p = std::env::var_os("LEGAIA_DISC_BIN")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)?;
    assert!(p.exists(), "LEGAIA_DISC_BIN={} does not exist", p.display());
    Some(p)
}

#[test]
fn state_builds_without_a_window() {
    let dir = scratch("state");
    let mut s = Explorer::new(Some(dir.join("settings.json")));
    assert!(s.library.is_none() && s.blocks.is_empty() && s.selected.is_none());
    assert!(!s.poll());
    // A path that is not a disc is refused at once, with a message.
    s.open(&dir.join("missing.bin"));
    assert!(s.error.is_some() && s.loading().is_none());
    // Settings persist across instances.
    s.settings.skip_png = true;
    s.save_settings();
    assert!(
        Explorer::new(Some(dir.join("settings.json")))
            .settings
            .skip_png
    );
}

/// A disc whose game program is damaged opens for browsing, and Play says why
/// it stays off, as the game's launcher refuses that disc.
#[test]
fn a_damaged_game_program_turns_play_off() {
    use legaia_explorer::launch::playable_disc;
    use legaia_explorer::library::Library;
    use std::io::{Read, Seek, SeekFrom, Write};
    let Some(disc) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let lib = Library::open(&disc).unwrap();
    assert_eq!(playable_disc(&lib), Ok(disc.clone()));
    let exe = lib
        .iso_files
        .iter()
        .find(|f| f.path == "SCUS_942.54")
        .unwrap();
    let copy = scratch("damaged").join("damaged.bin");
    std::fs::copy(&disc, &copy).unwrap();
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&copy)
        .unwrap();
    let head = u64::from(exe.lba) * 2352 + 24;
    let mut magic = [0u8; 8];
    f.seek(SeekFrom::Start(head)).unwrap();
    f.read_exact(&mut magic).unwrap();
    assert_eq!(&magic, b"PS-X EXE");
    f.seek(SeekFrom::Start(head)).unwrap();
    f.write_all(&[0; 8]).unwrap();
    drop(f);
    let why = playable_disc(&Library::open(&copy).unwrap()).unwrap_err();
    std::fs::remove_file(&copy).unwrap();
    assert!(why.contains("SCUS_942.54 on this disc is damaged"), "{why}");
}

/// A dropped expansion pack or memory card is named for what it is (they
/// belong to the game's launcher), and of several dropped paths the window
/// opens the one that can be a source, the `.cue` over its `.bin`.
#[test]
fn dropped_packs_and_cards_are_named_and_a_source_is_picked() {
    use legaia_explorer::{library, pick_drop};
    let dir = scratch("drops");
    let pack_dir = dir.join("my-pack");
    std::fs::create_dir_all(&pack_dir).unwrap();
    std::fs::write(pack_dir.join("pack.toml"), "").unwrap();
    for (p, word) in [
        (dir.join("story.lxpack"), "expansion pack"),
        (pack_dir.clone(), "expansion pack"),
        (pack_dir.join("pack.toml"), "expansion pack"),
        (dir.join("epsxe.MCR"), "memory card"),
        (dir.join("duck.gme"), "memory card"),
    ] {
        std::fs::write(&p, b"").ok();
        let e = library::validate(&p).unwrap_err().to_string();
        assert!(e.contains(word), "{}: {e}", p.display());
    }
    assert!(library::not_a_source(&dir.join("Legaia.bin")).is_none());
    let bin = dir.join("Legaia.bin");
    let cue = dir.join("Legaia.cue");
    let card = dir.join("card.mcr");
    assert_eq!(pick_drop(&[card.clone(), bin.clone()]), Some(&bin));
    assert_eq!(pick_drop(&[bin.clone(), cue.clone()]), Some(&cue));
    assert_eq!(pick_drop(std::slice::from_ref(&card)), Some(&card));
    assert_eq!(pick_drop(&[]), None);
}

/// A disc image cut short by a copy says so, whether the cut falls inside the
/// disc's file list or among its files, and the whole image passes the same
/// check. The copies are scratch files, removed with the test's folder.
#[test]
fn an_image_cut_short_is_named_incomplete() {
    let Some(bin) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set; skipping cut-short test");
        return;
    };
    legaia_explorer::library::validate(&bin).expect("the whole disc passes");
    let dir = scratch("cut-short");
    let bytes = std::fs::read(&bin).unwrap();
    // 8 MiB stops before the file list ends; nine tenths is past it.
    for (len, expect) in [
        (8 * 1024 * 1024, "the file ends too early"),
        (bytes.len() / 10 * 9, "holds only"),
    ] {
        let copy = dir.join("cut.bin");
        std::fs::write(&copy, &bytes[..len]).unwrap();
        let err = match legaia_explorer::library::validate(&copy) {
            Ok(_) => panic!("{len} bytes: a cut image is refused"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains(expect), "{len} bytes: {err}");
        assert!(err.contains("copying or downloading"), "{err}");
        assert!(!err.contains("failed to fill"), "{err}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The model tab's texture-source default reads coverage. Two `town01`
/// scene_tmd_stream entries each carry two TIMs: PROT 6's cover every CLUT
/// and texel its mesh reads (it opens on the entry), PROT 7's miss a few
/// prims (it opens on the scene's VRAM).
#[test]
fn texture_coverage_separates_self_contained_meshes_from_scene_meshes() {
    let Some(bin) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set; skipping texture-coverage test");
        return;
    };
    let out = scratch("coverage");
    let mut s = Explorer::new(Some(out.join("settings.json")));
    s.open_blocking(&bin).expect("load disc");
    let lib = s.library.clone().unwrap();
    let mut coverage = |index: u32| {
        let pos = lib.position_of(index).expect("entry");
        let a = s.select_blocking(pos).expect("analyse");
        assert!(!a.tims.is_empty(), "PROT {index} carries TIMs of its own");
        let m = Model::from_tmd(a.tmd_bytes(&a.tmds[0])).expect("mesh builds");
        m.texture_coverage(&a.vram())
    };
    // PROT 7: three triangles read a page the scene uploads.
    let (covered, textured) = coverage(7);
    assert!(
        textured > 0 && covered < textured,
        "PROT 7: {covered}/{textured}"
    );
    // PROT 6: its two TIMs hold everything its mesh reads.
    let (covered, textured) = coverage(6);
    assert!(
        textured > 0 && covered == textured,
        "PROT 6: {covered}/{textured}"
    );
}

/// PROT 6 (`town01`'s dark-sky shell and island) draws almost black with
/// retail shading although its own TIMs cover every page it reads: its sky
/// dome is untextured gouraud authored `(0, 0, 0)` at every corner and most
/// of the island's colour words sit near black over a dim palette. The
/// model tab says so (`dark_baked_share`), and the Lit aid still shows its
/// shape. PROT 7, the daytime twin with a blue dome, carries none.
#[test]
fn a_mesh_baked_black_on_the_disc_is_named_and_lit_shows_its_shape() {
    let Some(bin) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set; skipping baked-dark test");
        return;
    };
    let out = scratch("baked-dark");
    let mut s = Explorer::new(Some(out.join("settings.json")));
    s.open_blocking(&bin).expect("load disc");
    let lib = s.library.clone().unwrap();
    let mut probe = |index: u32| {
        let a = s
            .select_blocking(lib.position_of(index).expect("entry"))
            .expect("analyse");
        let m = Model::from_tmd(a.tmd_bytes(&a.tmds[0])).expect("mesh builds");
        let near_black = |shading| {
            let img = raster::render(&m, &a.vram(), Camera::default(), shading, 160, 120);
            let px: Vec<_> = img
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] != 0)
                .map(|p| p[0].max(p[1]).max(p[2]) < 16)
                .collect();
            (px.iter().filter(|&&b| b).count(), px.len().max(1))
        };
        // The asset viewer measures the raw TMD; both tools read one number.
        let bytes = a.tmd_bytes(&a.tmds[0]);
        let whole = legaia_tmd::mesh::tmd_dark_baked_share(
            &legaia_tmd::parse(bytes).expect("parse"),
            bytes,
        );
        assert!((whole - m.dark_baked_share()).abs() < 1e-6, "PROT {index}");
        (
            m.dark_baked_share(),
            near_black(Shading::Textured),
            near_black(Shading::Lit),
        )
    };
    let (dark6, (tex_black, tex_drawn), (lit_black, _)) = probe(6);
    assert!(
        dark6 >= legaia_tmd::mesh::MOSTLY_DARK_SHARE,
        "PROT 6 dark share {dark6}"
    );
    assert!(
        tex_black * 2 > tex_drawn,
        "PROT 6 draws mostly black with retail shading ({tex_black}/{tex_drawn})"
    );
    assert_eq!(lit_black, 0, "the Lit aid floors black prims to a grey");
    let (dark7, _, _) = probe(7);
    assert!(dark7 < 0.05, "PROT 7 dark share {dark7}");
}

#[test]
fn extraction_of_a_missing_image_fails_cleanly() {
    let dir = scratch("missing");
    let mut job = ExtractJob::start(legaia_extract::Options {
        bin: dir.join("nope.bin"),
        out: dir.join("out"),
        ..Default::default()
    });
    assert!(matches!(job.join(), Some(Outcome::Failed(_))));
}

#[test]
fn real_disc_lists_prot_entries_and_previews() {
    let Some(bin) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set; skipping explorer disc smoke test");
        return;
    };
    let out = scratch("disc");
    let mut s = Explorer::new(Some(out.join("settings.json")));
    s.open_blocking(&bin).expect("load disc");
    let lib = s.library.clone().unwrap();
    assert_eq!(lib.entries.len(), 1233, "PROT.DAT entry count");
    assert!(lib.cdname.is_some(), "CDNAME.TXT read off the disc");
    assert!(
        lib.iso_files
            .iter()
            .any(|f| f.path.eq_ignore_ascii_case("SCUS_942.54"))
    );
    assert!(s.blocks.len() > 50, "entries group under CDNAME blocks");
    // The tree groups by the retail block, not the +2-shifted filename
    // label: extraction 0874 (the field character pack) is player_data's
    // first entry, 0870 is befect_data's (docs/formats/cdname.md).
    let block_of = |index: u32| {
        let pos = lib.position_of(index).unwrap();
        s.blocks
            .iter()
            .find(|b| b.entries.contains(&pos))
            .map(|b| (b.name.as_str(), b.entries[0] == pos))
            .unwrap()
    };
    assert_eq!(block_of(874), ("player_data", true));
    assert_eq!(block_of(870), ("befect_data", true));
    assert_eq!(block_of(873).0, "befect_data");
    assert_eq!(block_of(1).0, "town01");
    assert_eq!(
        lib.label(874),
        Some("befect_data"),
        "the filename label stays as extracted"
    );
    assert_eq!(
        s.blocks.iter().map(|b| b.entries.len()).sum::<usize>(),
        1233
    );
    assert_eq!(s.settings.last_source.as_deref(), Some(bin.as_path()));
    assert_eq!(
        s.settings.recent.first(),
        Some(&bin),
        "opened disc is recent"
    );

    // One entry of each preview kind, found by class / content.
    let mut tim = None;
    let mut tmd = None;
    let mut vab = None;
    for pos in 0..lib.entries.len() {
        if tim.is_some() && tmd.is_some() && vab.is_some() {
            break;
        }
        let bytes = lib.entry_bytes(pos).unwrap();
        let class = legaia_disc_audit::categorize::classify(&bytes).class;
        if tim.is_none()
            && legaia_container_formats::tim_scan::scan_entry(&bytes)
                .hits
                .iter()
                .any(|(src, _)| *src == legaia_container_formats::tim_scan::Source::Raw)
        {
            tim = Some(pos);
        }
        if tmd.is_none() && class == Class::SceneTmdStream {
            tmd = Some(pos);
        }
        if vab.is_none() && !psx_vab::find_vabs(&bytes).is_empty() {
            vab = Some(pos);
        }
    }

    let a = s.select_blocking(tim.expect("a TIM entry")).unwrap();
    assert!(!a.tims.is_empty());
    let png = out.join("tim.png");
    export::tim_png(&a, &a.tims[0], 0, &png).unwrap();
    assert!(std::fs::metadata(&png).unwrap().len() > 0);

    let a = s.select_blocking(tmd.expect("a scene-mesh entry")).unwrap();
    let t = a.tmds.first().expect("TMD found").clone();
    let model = Model::from_tmd(a.tmd_bytes(&t)).expect("drawable TMD");
    let rgba = raster::render(&model, &a.vram(), Camera::default(), Shading::Lit, 160, 120);
    let bg = [0u8, 0, 0, 0];
    assert!(
        rgba.as_chunks::<4>().0.iter().any(|p| *p != bg),
        "the rasteriser drew something"
    );
    export::tmd_obj(&a, &t, &out.join("m.obj")).unwrap();
    export::tmd_glb(&a, &t, None, &out.join("m.glb")).unwrap();
    assert_eq!(&std::fs::read(out.join("m.glb")).unwrap()[..4], b"glTF");

    let a = s.select_blocking(vab.expect("a VAB entry")).unwrap();
    let v = &a.vabs[0];
    let i = (0..v.report.vag_samples.len())
        .find(|&i| v.report.vag_samples[i].size > 0)
        .expect("a non-empty sample");
    export::vag_wav(&a, v, i, &out.join("s.wav")).unwrap();
    assert_eq!(&std::fs::read(out.join("s.wav")).unwrap()[..4], b"RIFF");

    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn real_disc_extraction_cancels() {
    let Some(bin) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set; skipping explorer extraction-cancel test");
        return;
    };
    let out = scratch("cancel");
    let mut job = ExtractJob::start(legaia_extract::Options {
        bin,
        out: out.join("x"),
        skip_verify: true,
        ..Default::default()
    });
    job.cancel();
    assert_eq!(job.join(), Some(Outcome::Cancelled));
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn real_disc_battle_actors_and_scene_textures() {
    let Some(bin) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set; skipping explorer actor test");
        return;
    };
    let out = scratch("actors");
    let mut s = Explorer::new(Some(out.join("settings.json")));
    s.open_blocking(&bin).expect("load disc");
    let lib = s.library.clone().unwrap();
    let bg = [0u8, 0, 0, 0];
    let drawn = |rgba: &[u8]| rgba.as_chunks::<4>().0.iter().filter(|p| **p != bg).count();

    // Monsters: named rows, a textured, posed mesh with clips.
    let rows = legaia_explorer::actors::monster_rows(&lib).expect("monster rows");
    assert!(rows.len() > 100, "monster archive rows: {}", rows.len());
    // Names read as the font draws them: the `$N` variant suffix is the
    // level mark, and the element escape is a badge, not text.
    assert!(rows.iter().any(|r| r.name.ends_with(" Lv2")));
    assert!(
        rows.iter()
            .all(|r| !r.name.contains('$') && !r.name.contains('^'))
    );
    assert!(rows.iter().any(|r| r.badge == Some("Fire")));
    if lib.is_usa() {
        // The stats a world-map Gobu Gobu fights with in a retail battle.
        let gobu = rows.iter().find(|r| r.name == "Gobu Gobu").expect("gobu");
        assert_eq!(gobu.facts.scripted, Some(false));
        assert_eq!(gobu.facts.stats[1..5], [17, 25, 24, 12]);
        assert!(rows.iter().any(|r| r.facts.drop.is_some()));
        assert!(rows.iter().any(|r| r.facts.steal.is_some()));
        assert!(rows.iter().any(|r| r.facts.mentions("tail fire")));
    }
    let m = legaia_explorer::actors::monster(&lib, rows[0].id).expect("first monster");
    assert!(!m.clips.is_empty(), "{} has clips", m.label);
    let img = raster::render(
        &m.model,
        &m.vram,
        Camera::default(),
        Shading::Textured,
        200,
        200,
    );
    assert!(drawn(&img) > 500, "{} drew textured pixels", m.label);
    let _ = psx_tim::write_png(&out.join("monster.png"), 200, 200, &img);
    let glb = legaia_explorer::actors::monster_glb(&lib, rows[0].id).expect("monster glb");
    assert_eq!(&glb[..4], b"glTF");

    // A place put together: Rim Elm seen from above covers the view, and
    // moving over it changes what is drawn.
    let rim = legaia_explorer::place::build(&lib.index, "town01").expect("town01");
    assert!(rim.pieces > 100, "{} pieces", rim.pieces);
    let mut cam = Camera {
        pitch: 0.85,
        zoom: 0.5,
        ..Camera::default()
    };
    let shot = |cam| raster::render(&rim.model, &rim.vram, cam, Shading::Textured, 200, 200);
    let first = shot(cam);
    assert!(drawn(&first) > 4000, "{} pixels", drawn(&first));
    cam.slide(40.0, 0.0, 200.0, rim.model.radius);
    assert_ne!(shot(cam), first);
    let glb = legaia_explorer::place::glb(&lib.index, "town01").expect("town01 glb");
    assert_eq!(&glb[..4], b"glTF");
    assert!(legaia_explorer::place::build(&lib.index, "no_such_place").is_err());

    // Green Slime (id 7): the shell is semi-transparent (ABE, ABR 0), so
    // the ball inside shows through it - in retail's battle render and here.
    // The same frame with the semi bits cleared hides the ball.
    let slime = legaia_explorer::actors::monster(&lib, 7).expect("Green Slime");
    let semi = slime
        .model
        .cba_tsb
        .iter()
        .filter(|ct| raster::semi_mode(ct[1]) == Some(0))
        .count();
    assert!(semi > slime.model.positions.len() / 2, "shell is ABR 0");
    let blended = raster::render(
        &slime.model,
        &slime.vram,
        Camera::default(),
        Shading::Textured,
        200,
        200,
    );
    let mut opaque = slime.model;
    for ct in &mut opaque.cba_tsb {
        ct[1] &= !legaia_tmd::mesh::TSB_SEMI_TRANSPARENT_BIT;
    }
    let solid = raster::render(
        &opaque,
        &slime.vram,
        Camera::default(),
        Shading::Textured,
        200,
        200,
    );
    let _ = psx_tim::write_png(&out.join("green_slime.png"), 200, 200, &blended);
    let _ = psx_tim::write_png(&out.join("green_slime_opaque.png"), 200, 200, &solid);
    // Where the ball shows, the frame turns from the shell's green toward
    // the ball's red-yellow.
    let redder = blended
        .as_chunks::<4>()
        .0
        .iter()
        .zip(solid.as_chunks::<4>().0)
        .filter(|(b, s)| i32::from(b[0]) > i32::from(s[0]) + 24)
        .count();
    assert!(
        redder > 100,
        "the ball shows through the shell: {redder} px"
    );
    // The `.glb` carries the shell on a BLEND material too.
    let glb = legaia_explorer::actors::monster_glb(&lib, 7).expect("slime glb");
    let (root, _) = legaia_actor_formats::gltf_color::glb_probe::split(&glb).unwrap();
    assert!(
        root["materials"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["name"] == "legaia_semi_abr0" && m["alphaMode"] == "BLEND"),
        "{}",
        root["materials"]
    );
    let glb = legaia_explorer::actors::character_glb(&lib, 0, [0; 5]).expect("character glb");
    assert_eq!(&glb[..4], b"glTF");

    // Party: every character assembles with its default loadout.
    let cats = legaia_explorer::actors::character_catalogs(&lib).expect("catalogs");
    assert_eq!(cats.len(), 4);
    for c in &cats {
        assert_eq!(c.sections.len(), 5, "{}: five equipment sections", c.name);
        let a = legaia_explorer::actors::character(&lib, c.cslot, [0; 5]).expect("assemble");
        assert!(!a.clips.is_empty(), "{}: clip bank", c.name);
        // Vahn, Noa and Gala carry their Tactical Arts as named clips.
        let arts = a
            .clips
            .iter()
            .filter(|k| k.label.starts_with("Art: "))
            .count();
        if c.cslot < 3 {
            assert!(arts >= 15, "{}: {arts} art clips", c.name);
        }
        let img = raster::render(
            &a.model,
            &a.vram,
            Camera::default(),
            Shading::Textured,
            200,
            200,
        );
        assert!(drawn(&img) > 500, "{} drew textured pixels", c.name);
        let _ = psx_tim::write_png(&out.join(format!("{}.png", c.name)), 200, 200, &img);
    }

    // Scene context: town01's environment pack (entry 4) holds no TIMs of
    // its own; the scene VRAM textures it.
    let pos = lib.position_of(4).unwrap();
    let a = s.select_blocking(pos).unwrap();
    assert!(a.tims.is_empty() && !a.tmds.is_empty());
    let sv = legaia_explorer::scene_vram::build(&lib, 4, a.class).expect("scene vram");
    assert!(sv.tims > 0, "scene {} uploaded TIMs", sv.scene);
    // The play host's two layers: the field-character atlas and the
    // effect-texture pool.
    assert_eq!(sv.layers.len(), 2, "{:?}", sv.layers);
    assert!(
        sv.layers.iter().all(|l| !l.contains("skipped")),
        "{:?}",
        sv.layers
    );
    let model = Model::from_tmd(a.tmd_bytes(&a.tmds[0])).unwrap();
    let own = raster::render(
        &model,
        &a.vram(),
        Camera::default(),
        Shading::Textured,
        200,
        200,
    );
    let scene = raster::render(
        &model,
        &sv.vram,
        Camera::default(),
        Shading::Textured,
        200,
        200,
    );
    assert!(
        drawn(&scene) > drawn(&own),
        "scene VRAM textures more of the mesh"
    );
    let _ = psx_tim::write_png(&out.join("scene.png"), 200, 200, &scene);
}

/// The people of a place: each draws from the place's own textures, the
/// clip-bearing ones move, the talkers' words are read, and one exports.
#[test]
fn real_disc_people_of_a_place() {
    use legaia_explorer::people;
    use legaia_explorer::raster::{self, Camera, Shading};
    let Some(bin) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set; skipping explorer people test");
        return;
    };
    let lib = legaia_explorer::Library::open(&bin).expect("open disc");
    let places = people::places(&lib);
    assert!(places.len() > 50, "{} places", places.len());
    let rim = places.iter().find(|p| p.id == "town01").expect("Rim Elm");
    let cast = people::cast(&lib, rim.id).expect("town01 cast");
    assert!(cast.people.len() > 20, "{} people", cast.people.len());
    let talkers = cast.people.iter().filter(|p| !p.talk.is_empty()).count();
    assert!(talkers > 10, "{talkers} talkers");
    let mut moving = 0;
    for p in &cast.people {
        let a = cast
            .actor(p)
            .unwrap_or_else(|e| panic!("{}: {e:#}", p.label));
        moving += usize::from(a.clips.iter().any(|c| c.frames.len() > 1));
        let (covered, textured) = a.model.texture_coverage(&a.vram);
        assert_eq!(covered, textured, "{}: a triangle has no texture", p.label);
        let img = raster::render(
            &a.model,
            &a.vram,
            Camera::default(),
            Shading::Textured,
            120,
            120,
        );
        let drawn = img.as_chunks::<4>().0.iter().filter(|c| c[3] != 0).count();
        assert!(drawn > 100, "{}: {drawn} pixels", p.label);
        let named = cast.person(p.slot).map(|q| &q.about);
        assert_eq!(named, Some(&p.about), "a slot names one person");
    }
    assert!(moving > 10, "{moving} people move");
    let glb = cast.glb(&cast.people[0]).expect("glb");
    assert_eq!(&glb[..4], b"glTF");
    // No place in the list fails to open.
    use rayon::prelude::*;
    let failed: Vec<String> = places
        .par_iter()
        .filter_map(|p| Some(format!("{}: {:#}", p.id, people::cast(&lib, p.id).err()?)))
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

/// Every song the list names performs: it has sound in it and an end.
#[test]
fn real_disc_songs_perform() {
    let Some(bin) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set; skipping explorer music test");
        return;
    };
    let lib = legaia_explorer::Library::open(&bin).expect("open disc");
    let songs = legaia_explorer::music::songs(&lib);
    assert!(songs.len() >= 70, "{} songs", songs.len());
    let theme = songs
        .iter()
        .find(|s| s.matches("rim elm theme"))
        .expect("Rim Elm's theme is named");
    let last = songs.last().unwrap();
    for s in [theme, &songs[0], last] {
        let t0 = std::time::Instant::now();
        let t = legaia_explorer::music::render(&lib, s.entry)
            .unwrap_or_else(|e| panic!("{}: {e:#}", s.title));
        let secs = t.duration_secs();
        eprintln!("{}: {secs:.1} s in {:?}", s.title, t0.elapsed());
        assert!((1.0..600.0).contains(&secs), "{}: {secs} s", s.title);
        assert!(t.pcm.iter().any(|p| p.abs() > 500), "{} is silent", s.title);
    }
}

#[test]
fn real_disc_search_and_streamed_media() {
    let Some(bin) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set; skipping explorer media test");
        return;
    };
    let out = scratch("media");
    let mut s = Explorer::new(Some(out.join("settings.json")));
    s.open_blocking(&bin).expect("load disc");
    let lib = s.library.clone().unwrap();

    // Search: CDNAME label, retail block and index forms all match.
    let pos = lib.position_of(865).unwrap();
    let block = lib.label(865).unwrap().to_string();
    for q in ["865", "0865", "0x361", "battle", "BATTLE 865"] {
        assert!(s.entry_matches(pos, &block, q, None), "query {q:?}");
    }
    assert!(!s.entry_matches(pos, &block, "town01", None));
    // A scene's display name finds its block: "rim elm" is town01.
    let town = lib.position_of(5).unwrap();
    let town_block = lib.label(5).unwrap().to_string();
    assert_eq!(legaia_explorer::place_name(&town_block), Some("Rim Elm"));
    assert!(s.entry_matches(town, &town_block, "rim elm", None));
    assert!(!s.entry_matches(pos, &block, "rim elm", None));

    // CD-XA: the first file's channels decode at their own subheader rate.
    let xa = lib
        .iso_files
        .iter()
        .find(|f| {
            legaia_explorer::media::kind_of(&f.path) == Some(legaia_explorer::media::MediaKind::Xa)
        })
        .expect("an XA file");
    let chans = legaia_explorer::media::xa_channels(&bin, xa).expect("demux");
    assert!(!chans.is_empty(), "{} has channels", xa.path);
    let t = legaia_explorer::media::decode_channel(&chans[0]).expect("decode");
    assert!(t.duration_secs() > 1.0 && t.pcm.iter().any(|&s| s != 0));
    legaia_explorer::media::write_wav(&out.join("xa.wav"), &t.pcm, t.channels, t.sample_rate)
        .expect("wav");

    // STR: the smallest movie assembles frames that decode, at 15 fps, with
    // a soundtrack.
    let mv = lib
        .iso_files
        .iter()
        .filter(|f| {
            legaia_explorer::media::kind_of(&f.path) == Some(legaia_explorer::media::MediaKind::Str)
        })
        .min_by_key(|f| f.size)
        .expect("a movie");
    let m = legaia_explorer::media::str_movie(&bin, mv).expect("demux movie");
    assert!(
        m.frames.len() > 30,
        "{}: {} frames",
        mv.path,
        m.frames.len()
    );
    assert!((m.frame_period_secs() - 1.0 / 15.0).abs() < 1e-3);
    assert!(m.audio.is_some(), "{} soundtrack", mv.path);
    let (w, h) = m.size();
    let rgba = m.frames[m.frames.len() / 2]
        .decode_rgba()
        .expect("frame decodes");
    assert_eq!(rgba.len(), (w * h * 4) as usize);
}

/// Equipment names come from the opened build's own executable: the USA
/// read through `from_exe` is the same table as `from_scus`, and a PAL disc
/// (`LEGAIA_PAL_DISC_BIN`, optional) names its items, accents included.
#[test]
fn equipment_names_per_build() {
    use legaia_game_tables::item_names::ItemNameTable;
    let Some(bin) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set; skipping equipment-name test");
        return;
    };
    let usa = legaia_explorer::Library::open(&bin).expect("load USA disc");
    let scus = usa.executable().expect("SCUS");
    assert_eq!(
        ItemNameTable::from_exe(&scus, "SCUS_942.54"),
        ItemNameTable::from_scus(&scus)
    );
    let Some(pal) = std::env::var_os("LEGAIA_PAL_DISC_BIN")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
    else {
        eprintln!("[skip] LEGAIA_PAL_DISC_BIN not set; USA half only");
        return;
    };
    // The same options go unnamed on both builds (the table's empty slots).
    let unnamed = |lib: &legaia_explorer::Library| -> Vec<String> {
        legaia_explorer::actors::character_catalogs(lib)
            .expect("catalogs")
            .iter()
            .flat_map(|c| c.sections.iter().flat_map(|(_, ids)| ids.iter()))
            .filter(|(id, n)| *id != 0 && n.starts_with("id "))
            .map(|(_, n)| n.clone())
            .collect()
    };
    let lib = legaia_explorer::Library::open(&pal).expect("load PAL disc");
    assert_eq!(
        unnamed(&lib),
        unnamed(&usa),
        "PAL options named as on the USA disc"
    );
    let exe = lib.executable().expect("PAL executable");
    let table = ItemNameTable::from_exe(&exe, lib.exe.as_deref().unwrap()).expect("PAL table");
    assert!(
        (0..=255u8).any(|i| table.name(i).is_some_and(|n| !n.is_ascii())),
        "some PAL item name carries an accented letter"
    );
}

/// The Overview tab's plain words: every kind has a sentence, and the
/// contents line counts in words, singular where one.
#[test]
fn overview_speaks_plainly() {
    use legaia_explorer::{ContentCounts, contents_plain, kind_blurb, kind_of_class};
    for class in [
        "scene_asset_table",
        "tim_pack",
        "mips_overlay",
        "no_such_class",
    ] {
        let blurb = kind_blurb(kind_of_class(class));
        assert!(blurb.ends_with('.'), "{class}: {blurb}");
        assert!(
            !blurb.contains("TIM") && !blurb.contains("TMD"),
            "{class}: {blurb}"
        );
    }
    let counts = ContentCounts {
        tims: 18,
        tmds: 1,
        dialog: 232,
        ..Default::default()
    };
    assert_eq!(
        contents_plain(&counts),
        ["18 textures", "1 3D model", "232 lines of dialog"]
    );
    assert!(contents_plain(&ContentCounts::default()).is_empty());
}

/// A first run offers the USA dump (the disc Play boots) ahead of another
/// region's named earlier in the folder.
#[test]
fn first_run_offer_prefers_the_usa_dump() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for f in [
        "Legend of Legaia (France).cue",
        "Legend of Legaia (USA).cue",
        "Legend of Legaia (USA).bin",
    ] {
        std::fs::write(root.join(f), b"x").unwrap();
    }
    let found = legaia_app_theme::folder_list::find_dumps(&[root.to_path_buf()], 8);
    assert_eq!(
        legaia_explorer::launch::pick_offer(found),
        Some(root.join("Legend of Legaia (USA).cue"))
    );
    assert_eq!(legaia_explorer::launch::pick_offer(Vec::new()), None);
}

/// A scene bundle's Script tab: every MAN record disassembled, the
/// scene-entry system script first, nearly every byte read as an
/// instruction, and a text segment carrying its dialog line.
#[test]
fn real_disc_scene_scripts_disassemble() {
    let Some(bin) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN not set; skipping scene-script test");
        return;
    };
    let out = scratch("scripts");
    let mut s = Explorer::new(Some(out.join("settings.json")));
    s.open_blocking(&bin).expect("load disc");
    let lib = s.library.clone().unwrap();
    let town = s
        .blocks
        .iter()
        .find(|b| b.name == "town01")
        .expect("the town01 block")
        .entries
        .clone();
    let a = town
        .into_iter()
        .map(|pos| s.select_blocking(pos).unwrap())
        .find(|a| !a.scripts.is_empty())
        .expect("town01's scene bundle carries its MAN scripts");
    let first = &a.scripts[0];
    assert_eq!(first.label(), "Scene entry (system script)");
    assert!(
        a.scripts.iter().any(|r| r.partition == 1 && r.record > 0),
        "the placed actors' scripts"
    );
    let lines: usize = a.scripts.iter().map(|r| r.lines.len()).sum();
    let errors: usize = a.scripts.iter().map(|r| r.errors()).sum();
    eprintln!(
        "[scripts] {} records, {lines} lines, {errors} unread",
        a.scripts.len()
    );
    assert!(
        lines > 500,
        "a town's scripts run to hundreds of instructions"
    );
    assert!(
        errors * 20 < lines,
        "the disassembler reads nearly every byte ({errors} of {lines} unread)"
    );
    assert!(
        a.scripts
            .iter()
            .flat_map(|r| &r.lines)
            .any(|l| l.dialog.is_some()),
        "a text segment shows the dialog line it carries"
    );
    // The Script tab names a given item and follows a jump: GiveItem carries
    // its item id, and a jump lands on an instruction of its own record.
    assert!(
        a.scripts
            .iter()
            .flat_map(|r| &r.lines)
            .any(|l| l.text.starts_with("GiveItem") && l.item.is_some()),
        "a GiveItem names its item"
    );
    let (mut jumps, mut landed) = (0usize, 0usize);
    for r in &a.scripts {
        for t in r.lines.iter().flat_map(|l| &l.jumps) {
            jumps += 1;
            landed += usize::from(r.lines.iter().any(|l| l.pc == *t));
        }
    }
    eprintln!("[scripts] {landed} of {jumps} jumps land on an instruction start");
    assert!(jumps > 50, "a town's scripts branch ({jumps} jumps)");
    assert!(
        landed * 10 >= jumps * 9,
        "nearly every jump lands on an instruction ({landed} of {jumps})"
    );
    let text = legaia_explorer::analyze::scene_scripts(&[], &[]);
    assert!(text.is_empty(), "no MAN, no scripts");
    let _ = lib;
    let _ = std::fs::remove_dir_all(&out);
}

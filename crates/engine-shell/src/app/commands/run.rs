//! Real boot/session subcommands (`play`, `save`, `load`, `config`).
//!
//! Mechanical split from `commands.rs` (behavior-preserving).

use super::*;
use legaia_engine_save_state::WorldSaveState;

#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_play(
    scene: &str,
    extracted_root: &std::path::Path,
    disc: Option<&std::path::Path>,
    frames: u64,
    enable_audio: bool,
    frame_ms: u64,
    str_file: Option<&Path>,
    cutscene_map_path: Option<&Path>,
) -> Result<()> {
    // Resolve the cutscene map (explicit `--cutscene-map` override or the
    // heuristic default) and, when neither `--str-file` nor `--disc` was
    // given, auto-resolve a `--scene op*` / `--scene edteien` request to its
    // paired FMV on disk. Shared with the windowed `play` path.
    let (_cutscene_map, auto_str) = crate::host_setup::resolve_cutscene_map_and_str(
        cutscene_map_path,
        scene,
        extracted_root,
        str_file,
        disc,
    )?;
    let resolved_str: Option<&Path> = str_file.or(auto_str.as_deref());

    // If a STR file was supplied (explicitly or auto-resolved), pre-decode
    // it headlessly and log the frame count. This is phase 1 for
    // `op*`/`ed*` in-engine cutscene scenes where an FMV precedes the
    // dialogue-overlay scene proper. The scene ticking (phase 2) runs
    // unconditionally after this block.
    if let Some(str_path) = resolved_str {
        let decoded = decode_str_frame_count(str_path)
            .with_context(|| format!("read STR file {}", str_path.display()))?;
        println!(
            "play: pre-decoded {} STR frames from {}",
            decoded,
            str_path.display()
        );
    }

    let mut session =
        crate::host_setup::open_boot_session(scene, enable_audio, extracted_root, disc)?;
    if let Some(audio) = session.audio.as_ref() {
        // The options file's master volume, as the play window applies it.
        use legaia_engine_audio::AudioSink;
        let opts = legaia_engine_menus::options::OptionsState::load_or_default(
            std::path::Path::new(crate::launcher::OPTIONS_FILE),
        );
        audio.set_master_volume(opts.master_volume);
    }
    println!(
        "play: scene='{}' frames={} audio={} (entries={}, MES={}, VAB={}, SEQ={})",
        scene,
        if frames == 0 {
            "∞".into()
        } else {
            frames.to_string()
        },
        if session.audio.is_some() { "on" } else { "off" },
        session
            .host
            .scene
            .as_ref()
            .map(|s| s.entries.len())
            .unwrap_or(0),
        if session
            .host
            .assets
            .as_ref()
            .map(|a| a.mes.is_some())
            .unwrap_or(false)
        {
            "yes"
        } else {
            "no"
        },
        session
            .host
            .assets
            .as_ref()
            .map(|a| a.vab_entries.len())
            .unwrap_or(0),
        session
            .host
            .assets
            .as_ref()
            .map(|a| a.seq_entries.len() + a.seq_in_stream_entries.len())
            .unwrap_or(0),
    );

    let mut transitions = 0u64;
    let mut bgm_events = 0u64;
    let mut last_log = 0u64;
    let mut tick_count = 0u64;
    while frames == 0 || tick_count < frames {
        let event = session.tick()?;
        match event {
            SceneTickEvent::SceneEntered { name } => {
                transitions += 1;
                println!("frame {}: entered scene '{}'", tick_count, name);
            }
            SceneTickEvent::UnknownMapId { map_id } => {
                println!(
                    "frame {}: scene_transition({}) had no mapped scene",
                    tick_count, map_id
                );
            }
            SceneTickEvent::Stepped => {}
        }
        // Field -> Cutscene -> Field flow: when the field VM's FMV-trigger op
        // flips the world into the cutscene mode (game mode 26 / StrInit), play
        // the resolved `MV*.STR` here (headless MDEC decode) and tell the world
        // playback finished so the field resumes. The STR overlay owns the
        // frame in retail; the world keeps the field VM suspended until then.
        if let Some(fmv_id) = session.host.world.active_fmv() {
            match session.host.world.active_fmv_str_filename() {
                Some(rel) => {
                    let path = extracted_root.join(rel);
                    match decode_str_frame_count(&path) {
                        Ok(n) => println!(
                            "frame {tick_count}: cutscene fmv_id={fmv_id} {rel} ({n} frames)"
                        ),
                        Err(_) => println!(
                            "frame {tick_count}: cutscene fmv_id={fmv_id} {rel} (not extracted; skipped)"
                        ),
                    }
                }
                None => {
                    println!("frame {tick_count}: cutscene fmv_id={fmv_id} (cut path; skipped)")
                }
            }
            session.host.world.finish_cutscene();
            // Retail's post-play control transfer (`FUN_801CEA3C`'s second
            // `switch`), performed by the one shared kernel every host calls -
            // NOT re-derived here. The edge it drains is
            // `World::take_finished_fmv`, so this cannot double-apply with the
            // windowed / browser hosts' own calls.
            if let Some(outcome) = session.apply_pending_fmv_handoff() {
                println!("frame {tick_count}: {outcome}");
            }
        }
        if let Some(bgm) = session.bgm.as_ref()
            && bgm.last_started.is_some()
        {
            bgm_events = bgm_events.max(1);
        }
        if tick_count - last_log >= 60 {
            last_log = tick_count;
            log::info!(
                "frame {}: world.frame={}, transitions={}, bgm_started={}",
                tick_count,
                session.host.world.frame,
                transitions,
                bgm_events
            );
        }
        if frame_ms > 0 {
            std::thread::sleep(Duration::from_millis(frame_ms));
        }
        tick_count += 1;
    }
    println!(
        "exit: ticked {} frames, world.frame={}, transitions={}",
        tick_count, session.host.world.frame, transitions
    );
    Ok(())
}

pub(crate) fn cmd_save(
    extracted_root: &std::path::Path,
    disc: Option<&std::path::Path>,
    save_dir: &std::path::Path,
    slot: u8,
    party_size: usize,
) -> Result<()> {
    use legaia_engine_core::world::World;
    use legaia_engine_menu_runtime::menu_runtime::MenuRuntime;
    use legaia_save::{CharacterRecord, Party};

    let _ = (extracted_root, disc);
    let mut world = World::default();
    let members = (0..party_size).map(|_| CharacterRecord::zeroed()).collect();
    world.load_party(Party { members });
    world.flags.story_flags = 0;
    world.party.money = 0;
    let runtime = MenuRuntime::new(save_dir.to_path_buf());
    let path = runtime.save_to_slot(&mut world, slot)?;
    let sf = world.save_full();
    println!(
        "saved slot {} to {} (party={}, story_flags={:#010X}, money={}, inventory={})",
        slot,
        path.display(),
        sf.party.members.len(),
        sf.ext.story_flags,
        sf.ext.money,
        sf.ext.inventory.len()
    );
    Ok(())
}

/// Seed `world` from one block of a PSX memory-card image, and name what was
/// loaded for the summary line.
///
/// The container is whatever [`legaia_save::emu::detect`] recognises - a raw
/// `.mcr` / `.mcd`, a DexDrive `.gme`, a single-save `.mcs` - and every block
/// address goes through the [`legaia_save::emu::CardView`] it returns, so a
/// wrapper header is not this path's problem. `block` is the card's own block
/// number (block 0 is the directory); with none given the lowest block the
/// card files a save in is taken, which is the only block a `.mcs` has.
///
/// The windowed save screen mounts the same containers through the same
/// detection (its `MountedCard`); the window tree is module-private to this
/// binary so the two cannot share the type, but both address blocks through
/// the view rather than re-deriving a layout.
fn load_card_block(
    world: &mut legaia_engine_core::world::World,
    card_path: &std::path::Path,
    block: Option<u8>,
) -> Result<String> {
    let bytes = std::fs::read(card_path)
        .with_context(|| format!("read memory-card image {}", card_path.display()))?;
    let view = legaia_save::emu::detect(&bytes)
        .with_context(|| format!("mount memory-card image {}", card_path.display()))?;
    let block = match block {
        Some(block) => block,
        None => view
            .saves(&bytes)
            .with_context(|| format!("walk the directory of {}", card_path.display()))?
            .into_iter()
            .find(|s| s.has_sc_magic)
            .map(|s| s.block)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "{} files no save block; pass --block to read one anyway",
                    card_path.display()
                )
            })?,
    };
    let Some(sc) = view.sc_block(&bytes, block) else {
        anyhow::bail!("card block {block} is out of range (1..=15; block 0 is the directory)");
    };
    let sf = legaia_save::SaveFile::from_retail_sc_block(sc, legaia_save::RETAIL_SC_PARTY_RECORDS)
        .with_context(|| format!("lift card block {block} as a save"))?;
    // A claimed block with no character records is someone else's save, not a
    // Legaia one - the load screen captions that cell rather than offering it,
    // and loading it here would seed an empty world under a success line.
    if sf.party.members.is_empty() {
        anyhow::bail!("card block {block} carries no character records");
    }
    world.load_full(sf);
    Ok(format!("block {block} from {}", card_path.display()))
}

pub(crate) fn cmd_load(
    save_dir: &std::path::Path,
    slot: u8,
    card: Option<&std::path::Path>,
    block: Option<u8>,
) -> Result<()> {
    use legaia_engine_core::world::World;
    use legaia_engine_menu_runtime::menu_runtime::MenuRuntime;

    let mut world = World::default();
    // One summary line whichever carrier the save came out of: the save
    // directory's LGSF slot file, or a block on a real memory card.
    let source = match card {
        Some(card) => load_card_block(&mut world, card, block)?,
        None => {
            let runtime = MenuRuntime::new(save_dir.to_path_buf());
            let path = runtime.load_from_slot(&mut world, slot)?;
            format!("slot {slot} from {}", path.display())
        }
    };
    println!(
        "loaded {} (party={}, story_flags={:#010X}, money={}, inventory={}, actors={})",
        source,
        world.party.roster.members.len(),
        world.flags.story_flags,
        world.party.money,
        world.party.inventory.len(),
        world.actors.iter().filter(|a| a.active).count()
    );
    Ok(())
}

pub(crate) fn cmd_config(cmd: ConfigCmd) -> Result<()> {
    use legaia_engine_system::input::Mapping;
    match cmd {
        ConfigCmd::Show { config_file } => {
            let mapping = Mapping::load_or_default(&config_file);
            let mut pairs: Vec<_> = mapping.bindings.iter().collect();
            pairs.sort_by_key(|(k, _)| k.as_str());
            println!("input mapping ({})", config_file.display());
            for (key, btn) in &pairs {
                println!("  {key:<12} → {btn}");
            }
        }
        ConfigCmd::Set {
            binding,
            config_file,
        } => {
            let Some((key, btn)) = binding.split_once('=') else {
                anyhow::bail!("--binding must be KEY=BUTTON (e.g. Z=Cross)");
            };
            // A name no key press reaches (`Tab`, a lower-case `z`) would be
            // saved and then never work: refuse it, naming the keys that do.
            let Some(key) = legaia_engine_system::input::canonical_key_name(key) else {
                let names: Vec<&str> = legaia_engine_system::input::KEY_NAME_DOM_CODES
                    .iter()
                    .map(|(n, _)| *n)
                    .collect();
                anyhow::bail!(
                    "'{}' is not a key the game can bind; valid names: {}",
                    key.trim(),
                    names.join(" ")
                );
            };
            let key = key.to_string();
            let btn = btn.trim().to_string();
            // Validate that the button name is known.
            if legaia_engine_system::input::PadButton::from_name(&btn).is_none() {
                anyhow::bail!(
                    "unknown pad button '{}'; valid names: Select L3 R3 Start Up Right Down Left L2 R2 L1 R1 Triangle Circle Cross Square",
                    btn
                );
            }
            let mut mapping = Mapping::load_or_default(&config_file);
            mapping.bindings.insert(key.clone(), btn.clone());
            mapping.save(&config_file)?;
            println!("binding saved: {key} → {btn} ({})", config_file.display());
        }
        ConfigCmd::Reset { config_file } => {
            Mapping::default().save(&config_file)?;
            println!("bindings reset to the defaults ({})", config_file.display());
        }
        ConfigCmd::DumpCutsceneMap { out } => {
            let map = legaia_engine_scene::scene::CutsceneMap::from_heuristic();
            let toml_doc = map.to_toml_string();
            if out.as_os_str() == "-" {
                print!("{toml_doc}");
            } else {
                std::fs::write(&out, &toml_doc)
                    .with_context(|| format!("write {}", out.display()))?;
                println!(
                    "wrote {} cutscene-map entry/entries → {}",
                    map.len(),
                    out.display()
                );
            }
        }
    }
    Ok(())
}

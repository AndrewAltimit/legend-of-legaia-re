//! The disc half: coordinates resolved against the player's disc, and the
//! headless engine run that loads a built pack and plays it.

use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;
use legaia_expansion_format::ExpansionPack;

pub use legaia_web_expansion::catalog::DiscCatalog;

/// The disc-backed resolver the validator checks every coordinate through
/// (the workbench's own, `legaia_web_expansion::catalog::DiscCatalog`).
pub fn disc_resolver(disc: &Path) -> Result<DiscCatalog> {
    let image = std::fs::read(disc).with_context(|| format!("reading {}", disc.display()))?;
    DiscCatalog::open(&image)
        .with_context(|| format!("{} is not a readable Legend of Legaia disc", disc.display()))
}

/// One thing the run tried.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Check {
    pub what: String,
    pub ok: bool,
    pub detail: String,
}

/// Boot the engine on `disc` (Rim Elm, no audio), activate `pack`, enter
/// every map at every spawn, and play every cutscene to its end (paging
/// dialogue with Cross, at most `frames` frames each, on its own map when
/// it names one). A fight or a warp a cutscene ends on is reported, and
/// the session is opened afresh for the next check. A pack with a
/// `party.toml` keeps its party pass in `party_cache` (the project's
/// `build/party-cache`), so the reopenings do not pay for it again.
pub fn run_pack(
    pack: Arc<ExpansionPack>,
    disc: &Path,
    frames: u32,
    party_cache: Option<&Path>,
) -> Result<Vec<Check>> {
    let cfg = BootConfig {
        scene: "town01".into(),
        enable_audio: false,
    };
    let open = || -> Result<NativeSession> {
        let mut s = NativeSession::open_disc_with_party(disc, &cfg, &pack.party, true, party_cache)
            .context("booting the engine on the disc")?;
        s.host
            .activate_expansion_pack(pack.clone())
            .context("activating the pack")?;
        // A New Game standing in Rim Elm after the opening, as the play
        // page's scene pick does.
        let opts = FieldLiveOpts {
            live_loop: false,
            player_battle: false,
            battle_bgm: None,
        };
        s.start_new_game(&opts)
            .context("the New Game did not enter")?;
        s.host.world.abandon_opening_chain();
        s.enter_field_live("town01", &opts)
            .context("entering Rim Elm")?;
        Ok(s)
    };
    let mut checks = Vec::new();
    let mut s = open()?;
    checks.push(Check {
        what: "activate".into(),
        ok: true,
        detail: format!("{} {} activated", pack.manifest.id, pack.manifest.version),
    });
    // A party.toml rewrote the boot files: the new game's names are the ones
    // it asked for (or the worn siblings').
    if pack.party.is_active() {
        let names: Vec<String> = (0..3)
            .map(|i| s.host.world.party_name(i).to_string())
            .collect();
        let want: Vec<String> = pack
            .party
            .names()
            .iter()
            .zip(pack.party.worn().unwrap_or_default())
            .map(|(n, id)| {
                n.map(str::to_string).unwrap_or_else(|| {
                    match id {
                        162 => "Gi",
                        163 => "Che",
                        _ => "Lu",
                    }
                    .to_string()
                })
            })
            .collect();
        checks.push(Check {
            what: "party".into(),
            ok: names == want,
            detail: format!("the new game's party is {}", names.join(", ")),
        });
    }
    // Cross pressed one frame in eight (an edge each time), counted across
    // calls so a frame-at-a-time loop still pages.
    let mut clock = 0u32;
    let mut settle = |s: &mut NativeSession, n: u32, press: bool| -> Result<()> {
        for _ in 0..n {
            clock = clock.wrapping_add(1);
            let pad = if press && clock.is_multiple_of(8) {
                PadButton::Cross.mask()
            } else {
                0
            };
            s.host.world.set_pad(pad);
            s.tick()?;
        }
        Ok(())
    };
    for (map_id, def) in &pack.maps {
        let spawns: Vec<String> = if def.spawns.is_empty() {
            vec![String::new()]
        } else {
            def.spawns.iter().map(|p| p.id.clone()).collect()
        };
        for spawn in spawns {
            let what = format!(
                "map {map_id} spawn {}",
                if spawn.is_empty() { "(first)" } else { &spawn }
            );
            let r = s
                .host
                .enter_expansion_map(map_id, &spawn)
                .and_then(|()| settle(&mut s, 30, false));
            let (ok, detail) = match r {
                Ok(()) if s.host.active_expansion_map().is_some() => (true, "entered".into()),
                Ok(()) => (
                    false,
                    format!(
                        "entered, then left for {} within 30 frames",
                        s.host.world.active_scene_label
                    ),
                ),
                Err(e) => (false, format!("{e:#}")),
            };
            checks.push(Check { what, ok, detail });
            if s.host.world.mode != SceneMode::Field {
                s = open()?;
            }
        }
    }
    for (id, def) in &pack.cutscenes.cutscenes {
        if let Some(m) = &def.map {
            if let Err(e) = s.host.enter_expansion_map(m, "") {
                checks.push(Check {
                    what: format!("cutscene {id}"),
                    ok: false,
                    detail: format!("its map {m} did not load: {e:#}"),
                });
                continue;
            }
            settle(&mut s, 10, false)?;
        }
        if !s.host.world.start_expansion_cutscene(id) {
            checks.push(Check {
                what: format!("cutscene {id}"),
                ok: false,
                detail: "the engine refused to start it".into(),
            });
            continue;
        }
        let mut ran = 0;
        while ran < frames && s.host.world.expansion_cutscene_active() {
            settle(&mut s, 1, true)?;
            ran += 1;
        }
        let (ok, detail) = if s.host.world.expansion_cutscene_active() {
            (
                false,
                format!("still running after {frames} frames (paging dialogue with Cross)"),
            )
        } else {
            // What it ended on takes hold after the run is gone: a warp in
            // a frame or two, a fight once its transition has played.
            let before = place(&s);
            settle(&mut s, 400, false)?;
            let after = place(&s);
            let end = if after == before {
                format!("stays {after}")
            } else {
                format!("then {after}")
            };
            (true, format!("finished in {ran} frames, {end}"))
        };
        checks.push(Check {
            what: format!("cutscene {id}"),
            ok,
            detail,
        });
        // A fight or a warp leaves the pack's field; start clean for the
        // next check.
        if s.host.world.mode != SceneMode::Field
            || s.host.world.expansion_cutscene_active()
            || def.map.is_some() && s.host.active_expansion_map() != def.map.as_deref()
        {
            s = open()?;
        }
    }
    Ok(checks)
}

/// Where the session stands, in words (and the cutscene playing there).
fn place(s: &NativeSession) -> String {
    let playing = s
        .host
        .world
        .expansion
        .cutscene
        .run
        .as_ref()
        .map(|r| format!(", playing {}", r.id))
        .unwrap_or_default();
    let at = match s.host.world.mode {
        SceneMode::Field => match s.host.active_expansion_map() {
            Some(m) => format!("on map {m}"),
            None => format!("in scene {}", s.host.world.active_scene_label),
        },
        SceneMode::Battle => "in a battle".into(),
        other => format!("in {other:?}"),
    };
    at + &playing
}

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
/// it names one), once per branch of its menus: the first options first,
/// then every other option of each menu met, at most `branches` plays a
/// cutscene. A fight or a warp a cutscene ends on is reported, and the
/// session is opened afresh for the next check and for every branch. A pack with a
/// `party.toml` keeps its party pass in `party_cache` (the project's
/// `build/party-cache`), so the reopenings do not pay for it again.
pub fn run_pack(
    pack: Arc<ExpansionPack>,
    disc: &Path,
    frames: u32,
    branches: usize,
    party_cache: Option<&Path>,
) -> Result<RunReport> {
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
                .and_then(|()| settle(&mut s, 30));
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
    let mut coverage = Coverage::default();
    for (id, def) in &pack.cutscenes.cutscenes {
        // The branches still to walk, as the option to take at each menu
        // (a menu past the path takes its first option). The first run
        // takes every first option, on the session as it stands; every
        // other branch starts from a fresh one, so what an earlier branch
        // set (a flag, a started quest) does not steer it.
        let mut todo: Vec<Vec<usize>> = vec![Vec::new()];
        let mut walked = 0usize;
        coverage.cutscenes += 1;
        while let Some(path) = todo.pop() {
            if walked == branches.max(1) {
                coverage.unwalked += todo.len() + 1;
                break;
            }
            if walked > 0 {
                s = open()?;
            }
            walked += 1;
            let what = if path.is_empty() {
                format!("cutscene {id}")
            } else {
                format!("cutscene {id} [{}]", branch_label(&path))
            };
            let played = match play_cutscene(&mut s, id, def.map.as_deref(), frames, &path)? {
                Ok(p) => p,
                Err(detail) => {
                    checks.push(Check {
                        what,
                        ok: false,
                        detail,
                    });
                    break;
                }
            };
            // Every other option of each menu past the path is a branch of
            // its own, bounded in depth.
            for (k, &n) in played.menus.iter().enumerate().skip(path.len()) {
                coverage.menus += 1;
                coverage.options += n;
                if k >= MAX_MENU_DEPTH {
                    coverage.unwalked += n.saturating_sub(1);
                    continue;
                }
                for alt in (1..n).rev() {
                    let mut next = played.taken[..k].to_vec();
                    next.push(alt);
                    todo.push(next);
                }
            }
            if path.is_empty() && !played.menus.is_empty() {
                coverage.branching += 1;
            }
            coverage.branches += 1;
            let detail = match &played.end {
                None => format!("still running after {frames} frames (paging dialogue with Cross)"),
                Some(end) => format!(
                    "finished in {} frames{}, {end}",
                    played.ran,
                    if played.taken.is_empty() {
                        String::new()
                    } else {
                        format!(" (options {})", branch_label(&played.taken))
                    }
                ),
            };
            checks.push(Check {
                what,
                ok: played.end.is_some(),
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
    }
    Ok(RunReport { checks, coverage })
}

/// How deep in a cutscene's menus `run` branches: a menu past this many
/// takes its first option only.
const MAX_MENU_DEPTH: usize = 8;

/// The options a branch takes, 1-based for a person: `1 2`.
fn branch_label(path: &[usize]) -> String {
    path.iter()
        .map(|c| (c + 1).to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// What one play of a cutscene saw.
struct Played {
    /// Frames it ran.
    ran: u32,
    /// Where it left the session, once it finished; `None` when it was
    /// still running after the frame budget.
    end: Option<String>,
    /// The option count of each menu it opened, in order.
    menus: Vec<usize>,
    /// The option it took at each.
    taken: Vec<usize>,
}

/// Play cutscene `id` (on `map` when it names one) to its end, paging
/// dialogue with Cross and taking option `path[k]` at its `k`th menu (the
/// first option past the path). `Ok(Err(why))` when it could not start.
fn play_cutscene(
    s: &mut NativeSession,
    id: &str,
    map: Option<&str>,
    frames: u32,
    path: &[usize],
) -> Result<std::result::Result<Played, String>> {
    if let Some(m) = map {
        if let Err(e) = s.host.enter_expansion_map(m, "") {
            return Ok(Err(format!("its map {m} did not load: {e:#}")));
        }
        settle(s, 10)?;
    }
    if !s.host.world.start_expansion_cutscene(id) {
        return Ok(Err("the engine refused to start it".into()));
    }
    let mut pad = MenuPad::new(path);
    let mut ran = 0;
    while ran < frames && s.host.world.expansion_cutscene_active() {
        let p = pad.next(s);
        s.host.world.set_pad(p);
        s.tick()?;
        ran += 1;
    }
    let end = if s.host.world.expansion_cutscene_active() {
        None
    } else {
        // What it ended on takes hold after the run is gone: a warp in a
        // frame or two, a fight once its transition has played.
        let before = place(s);
        settle(s, 400)?;
        let after = place(s);
        Some(if after == before {
            format!("stays {after}")
        } else {
            format!("then {after}")
        })
    };
    Ok(Ok(Played {
        ran,
        end,
        menus: pad.menus,
        taken: pad.taken,
    }))
}

/// `n` frames with the pad released.
fn settle(s: &mut NativeSession, n: u32) -> Result<()> {
    for _ in 0..n {
        s.host.world.set_pad(0);
        s.tick()?;
    }
    Ok(())
}

/// The pad a cutscene play holds: Cross one frame in eight (an edge each
/// time) to page dialogue, and at a menu Down until the cursor is on the
/// branch's option, then Cross.
struct MenuPad<'a> {
    path: &'a [usize],
    clock: u32,
    /// A menu was open on the last frame.
    in_menu: bool,
    menus: Vec<usize>,
    taken: Vec<usize>,
}

impl<'a> MenuPad<'a> {
    fn new(path: &'a [usize]) -> Self {
        Self {
            path,
            clock: 0,
            in_menu: false,
            menus: Vec::new(),
            taken: Vec::new(),
        }
    }

    fn next(&mut self, s: &NativeSession) -> u16 {
        self.clock = self.clock.wrapping_add(1);
        let press = self.clock.is_multiple_of(8);
        let menu = s
            .host
            .world
            .dialog
            .inline
            .as_ref()
            .filter(|d| d.menu_active());
        let Some(d) = menu else {
            self.in_menu = false;
            return if press { PadButton::Cross.mask() } else { 0 };
        };
        if !self.in_menu {
            self.in_menu = true;
            let n = d.picker().map_or(1, |p| p.n.max(1));
            let want = self
                .path
                .get(self.menus.len())
                .copied()
                .unwrap_or(0)
                .min(n - 1);
            self.menus.push(n);
            self.taken.push(want);
        }
        if !press || !d.picker_takes_input() {
            return 0;
        }
        let want = self.taken.last().copied().unwrap_or(0);
        if d.picker_cursor() == want {
            PadButton::Cross.mask()
        } else {
            PadButton::Down.mask()
        }
    }
}

/// What `run` walked of the pack's cutscenes' branches.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Coverage {
    /// Cutscenes played.
    pub cutscenes: usize,
    /// Of them, the ones that opened a menu.
    pub branching: usize,
    /// Plays, one per branch walked.
    pub branches: usize,
    /// Menus met, counted once per branch that reached them first.
    pub menus: usize,
    /// Their options.
    pub options: usize,
    /// Branches left unwalked: past the per-cutscene bound or the menu
    /// depth.
    pub unwalked: usize,
}

impl Coverage {
    /// One line for a person.
    pub fn line(&self) -> String {
        format!(
            "{} cutscene(s), {} with menus; {} branch(es) walked over {} menu(s) of {} option(s){}",
            self.cutscenes,
            self.branching,
            self.branches,
            self.menus,
            self.options,
            if self.unwalked > 0 {
                format!(
                    "; {} branch(es) not walked (raise --branches)",
                    self.unwalked
                )
            } else {
                String::new()
            }
        )
    }
}

/// What [`run_pack`] found.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RunReport {
    pub checks: Vec<Check>,
    pub coverage: Coverage,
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

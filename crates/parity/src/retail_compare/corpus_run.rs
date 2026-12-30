//! Running the whole corpus: per-state seed, run, score and image capture,
//! and the corpus-level summary.

use super::*;

/// Corpus-level numbers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CorpusSummary {
    pub states: usize,
    pub seeded: usize,
    pub seed_failed: usize,
    /// Class -> count, over every state.
    pub classes: BTreeMap<String, usize>,
    /// Channel -> `(mean score, states measured)` over the seeded states
    /// made on a retail disc. This is the headline.
    pub channels: BTreeMap<String, (f64, usize)>,
    /// Mean of per-state scores over the seeded retail-disc states.
    pub mean_state_score: f64,
    /// Seeded states made on a patched disc (`resident_patch`).
    pub patched: usize,
    /// The same channel means over the patched-disc states, kept apart: a
    /// difference there may be the patch's, not the engine's.
    pub patched_channels: BTreeMap<String, (f64, usize)>,
    /// Mean of per-state scores over the seeded patched-disc states.
    pub patched_mean_state_score: f64,
}

pub fn summarise(reports: &[StateReport]) -> CorpusSummary {
    let mut s = CorpusSummary {
        states: reports.len(),
        ..Default::default()
    };
    let mut sums: BTreeMap<String, (f64, usize)> = BTreeMap::new();
    let mut state_sum = 0.0;
    let mut retail_scored = 0usize;
    let mut patched_sums: BTreeMap<String, (f64, usize)> = BTreeMap::new();
    let mut patched_state_sum = 0.0;
    for r in reports {
        *s.classes
            .entry(
                serde_json::to_value(r.class)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default(),
            )
            .or_default() += 1;
        if r.class.seedable() {
            if r.unseeded.is_empty() {
                s.seeded += 1;
            } else if r.unseeded.starts_with(BATTLE_NOT_SEEDABLE)
                || r.unseeded.starts_with(MENU_NOT_SEEDABLE)
            {
                // A battle capture whose RAM names why it cannot be seeded
                // (the fight still loading, an empty cell) is a classified
                // instrument limit, not a failure of the seeding path.
            } else {
                s.seed_failed += 1;
            }
        } else if r.class == StateClass::Minigame {
            // A minigame state is seeded per minigame and phase
            // ([`super::minigame_run`]); one without a path names why, which
            // is an instrument limit, while a path that ran and failed is a
            // failure.
            if r.unseeded.is_empty() {
                s.seeded += 1;
            } else if r.unseeded.starts_with("seeding failed") {
                s.seed_failed += 1;
            }
        }
        if let Some(sc) = r.score {
            let (sums, state_sum) = if r.resident_patch.is_some() {
                s.patched += 1;
                (&mut patched_sums, &mut patched_state_sum)
            } else {
                retail_scored += 1;
                (&mut sums, &mut state_sum)
            };
            *state_sum += sc;
            for (k, v) in &r.channels {
                let e = sums.entry(k.clone()).or_default();
                e.0 += v;
                e.1 += 1;
            }
        }
    }
    let means = |sums: BTreeMap<String, (f64, usize)>| -> BTreeMap<String, (f64, usize)> {
        sums.into_iter()
            .map(|(k, (sum, n))| (k, (round3(sum / n as f64), n)))
            .collect()
    };
    let mean = |sum: f64, n: usize| if n == 0 { 0.0 } else { round3(sum / n as f64) };
    s.channels = means(sums);
    s.patched_channels = means(patched_sums);
    s.mean_state_score = mean(state_sum, retail_scored);
    s.patched_mean_state_score = mean(patched_state_sum, s.patched);
    s
}

/// Options for one corpus run.
pub struct RunOptions<'a> {
    pub extracted: &'a Path,
    pub library: &'a Path,
    pub manifest: &'a ScenarioManifest,
    /// When set, render each seeded state through `play-window` with this
    /// binary and score the frame.
    pub engine_exe: Option<&'a Path>,
    /// Where side-by-side PNGs and engine captures go (gitignored).
    pub out_dir: Option<&'a Path>,
    /// Only states whose label contains this substring; a comma separates
    /// several alternatives (any one matching keeps the state).
    pub filter: Option<&'a str>,
    /// Save application order (see [`SeedOrder`]).
    pub order: SeedOrder,
    /// Worker threads the states run on; `0` and `1` run them on this thread.
    pub jobs: usize,
    /// Directory of the per-state result cache
    /// ([`crate::retail_compare_cache`]), when the run may reuse results.
    pub cache: Option<&'a Path>,
    /// One line on stderr as each state finishes.
    pub progress: bool,
}

/// One state's wall clock, for `timings.json`. Kept out of [`StateReport`] so
/// the report stays a pure function of the state and the binary.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateTiming {
    pub label: String,
    pub seconds: f64,
    /// Served from the result cache ([`crate::retail_compare_cache`]) rather
    /// than measured.
    pub cached: bool,
}

/// The states `filter` keeps, in corpus order. A scenario another state
/// supersedes (`superseded_by`), or one that only starts a film (`film_only`),
/// runs only when the filter names it exactly.
pub(super) fn filtered_corpus(opts: &RunOptions<'_>) -> Vec<CorpusEntry> {
    let set_aside = |label: &str| {
        opts.manifest
            .scenarios
            .iter()
            .any(|s| s.label == label && (s.superseded_by.is_some() || s.film_only.is_some()))
    };
    let named_exactly = |label: &str| {
        opts.filter.is_some_and(|f| {
            f.split(',')
                .filter_map(|alt| alt.strip_prefix('='))
                .any(|exact| exact == label)
        })
    };
    enumerate_corpus(opts.manifest, opts.library)
        .into_iter()
        .filter(|entry| !set_aside(&entry.label) || named_exactly(&entry.label))
        .filter(|entry| {
            opts.filter.is_none_or(|f| {
                f.split(',')
                    .filter(|alt| !alt.is_empty())
                    .any(|alt| match alt.strip_prefix('=') {
                        // `=label` names one state exactly (a label that is a
                        // prefix of its siblings', as the Gaza park states are),
                        // by any of the labels its file carries: a film asked
                        // for by a file's second label (`s3_rimelm_freeroam`,
                        // the file `first_town_interactive` names first) ran
                        // no state and wrote no film.
                        Some(exact) => {
                            entry.label == exact || entry.aliases.iter().any(|a| a == exact)
                        }
                        None => entry.label.contains(alt),
                    })
            })
        })
        .collect()
}

/// Run the whole corpus.
pub fn run_corpus(opts: &RunOptions<'_>) -> Result<Vec<StateReport>> {
    Ok(run_corpus_timed(opts)?.0)
}

/// [`run_corpus`] with each state's wall clock.
///
/// With `opts.jobs > 1` the states run on that many worker threads, and the
/// reports still come back in corpus order. A state is independent of every
/// other: its seed is its own session, its image child its own process, and
/// each file either writes is named for the label. The shared files are the
/// exception and are handled here: states with one label run one after the
/// other in one work item, since they share those names, and the resident-disc
/// extraction takes a lock.
pub fn run_corpus_timed(opts: &RunOptions<'_>) -> Result<(Vec<StateReport>, Vec<StateTiming>)> {
    let scus = std::fs::read(opts.extracted.join("SCUS_942.54"))
        .with_context(|| format!("read {}/SCUS_942.54", opts.extracted.display()))?;
    let cdname = legaia_prot::cdname::parse(&opts.extracted.join("CDNAME.TXT"))?;
    let entries = filtered_corpus(opts);
    let cache = match opts.cache {
        Some(root) => Some(crate::retail_compare_cache::ResultCache::open(root, opts)?),
        None => None,
    };
    let resident_lock = std::sync::Mutex::new(());
    let run = |entry: &CorpusEntry| -> (StateReport, StateTiming) {
        let t0 = std::time::Instant::now();
        let key = cache.as_ref().and_then(|c| c.key(entry));
        let hit = cache.as_ref().and_then(|c| c.fetch(&key, entry, opts));
        let (report, cached) = match hit {
            Some(report) => (report, true),
            None => {
                let report = run_entry(opts, entry, &scus, &cdname, &resident_lock);
                if let Some(c) = &cache {
                    c.store(&key, entry, &report, opts);
                }
                (report, false)
            }
        };
        let timing = StateTiming {
            label: entry.label.clone(),
            seconds: t0.elapsed().as_secs_f64(),
            cached,
        };
        if opts.progress {
            eprintln!(
                "retail-compare: {} {:.1}s{}",
                entry.label,
                timing.seconds,
                if cached { " (cached)" } else { "" }
            );
        }
        (report, timing)
    };
    // One work item per label, in the order its first state appears.
    let mut items: Vec<Vec<usize>> = Vec::new();
    let mut item_of: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, entry) in entries.iter().enumerate() {
        let n = *item_of.entry(entry.label.as_str()).or_insert_with(|| {
            items.push(Vec::new());
            items.len() - 1
        });
        items[n].push(i);
    }
    let done = crate::parallel::parallel_map(&items, opts.jobs, |item| {
        item.iter()
            .map(|&i| (i, run(&entries[i])))
            .collect::<Vec<_>>()
    });
    let mut done: Vec<_> = done.into_iter().flatten().collect();
    done.sort_by_key(|(i, _)| *i);
    Ok(done.into_iter().map(|(_, row)| row).unzip())
}

/// One state from the top: its resident disc if it names one, then
/// [`run_one`].
fn run_entry(
    opts: &RunOptions<'_>,
    entry: &CorpusEntry,
    scus: &[u8],
    cdname: &legaia_prot::cdname::IndexMap,
    resident_lock: &std::sync::Mutex<()>,
) -> StateReport {
    crate::retail_compare_image::set_capture_emulator(entry.emulator);
    // A state made on a known patched image runs the engine on that
    // image's files (`resident_disc`); one whose image is not on this
    // machine runs on the retail disc and says so.
    let resident = entry.resident_disc.as_deref().map(|name| {
        let dirs = super::resident_disc::resident_disc_dirs();
        let image = super::resident_disc::locate_resident_disc(name, &dirs)
            .with_context(|| format!("{name} not found in {dirs:?}"))?;
        let cache = opts
            .out_dir
            .map(|d| d.join("resident-discs"))
            .context("no report directory to extract into")?;
        let root = {
            let _one_at_a_time = resident_lock.lock().unwrap_or_else(|e| e.into_inner());
            super::resident_disc::extract_resident_disc(&image, &cache)?
        };
        let scus = std::fs::read(root.join("SCUS_942.54"))?;
        let cdname = legaia_prot::cdname::parse(&root.join("CDNAME.TXT"))?;
        anyhow::Ok((root, scus, cdname))
    });
    let mut report = match &resident {
        Some(Ok((root, scus, cdname))) => {
            let opts = RunOptions {
                extracted: root,
                ..*opts
            };
            run_one(&opts, entry, scus, cdname)
        }
        _ => run_one(opts, entry, scus, cdname),
    };
    if let (Some(name), Some(r)) = (&entry.resident_disc, &resident) {
        report.detail.insert(
            "resident_disc".into(),
            match r {
                Ok(_) => format!("engine ran the capture's own image {name}"),
                Err(e) => {
                    report.resident_disc_missing = Some(format!("{e:#}"));
                    format!("engine ran the retail disc: {e:#}")
                }
            },
        );
    }
    report
}

pub(super) fn run_one(
    opts: &RunOptions<'_>,
    entry: &CorpusEntry,
    scus: &[u8],
    cdname: &legaia_prot::cdname::IndexMap,
) -> StateReport {
    let mut report = StateReport {
        label: entry.label.clone(),
        emulator: entry.emulator.to_string(),
        fingerprint: entry.fingerprint.chars().take(16).collect(),
        scene: String::new(),
        game_mode: 0,
        class: StateClass::Other,
        unseeded: String::new(),
        channels: BTreeMap::new(),
        detail: BTreeMap::new(),
        score: None,
        image: None,
        resident_patch: entry.resident_patch.clone(),
        resident_disc_missing: None,
    };
    let mut retail = match read_retail(entry, scus) {
        Ok(r) => r,
        Err(e) => {
            report.unseeded = format!("unreadable state: {e:#}");
            return report;
        }
    };
    retail.settle_on_loaded_scene(cdname);
    if let Some(note) = retail.seat_source_staging(entry, scus) {
        report.detail.insert("staging_source".into(), note);
    }
    if let Some(note) = retail.seat_cast_start(entry, scus) {
        report.detail.insert("cast_start_source".into(), note);
    }
    if let Some(note) = retail.seat_cast_ground(entry, scus) {
        report.detail.insert("cast_ground_source".into(), note);
    }
    if let Some(pending) = &retail.pending_scene {
        report.detail.insert(
            "pending_scene".into(),
            format!(
                "label reads {pending} but define {} ({}) is loaded; scored as {}",
                retail.loaded_define, retail.scene, retail.scene
            ),
        );
    }
    report.scene = retail.scene.clone();
    report.game_mode = retail.game_mode;
    report.class = retail.class;
    if retail.class == StateClass::Minigame {
        super::minigame_run::run_minigame(opts, entry, &retail, cdname, &mut report);
        return report;
    }
    if retail.class == StateClass::Cutscene {
        super::movie_run::run_movie(opts, entry, &retail, &mut report);
        return report;
    }
    if retail.game_mode == super::LOGOS_MODE {
        logos_run(opts, entry, &retail, &mut report);
        return report;
    }
    if !retail.class.seedable() {
        report.unseeded = retail.class.unseeded_reason().to_string();
        return report;
    }
    if retail.class == StateClass::Battle {
        if retail.seat_battle_on_region(opts.extracted)
            && let Some(seat) = retail.save.as_ref().and_then(|s| s.ext_v2.field_position)
        {
            report.detail.insert(
                "seat".into(),
                format!(
                    "no position snapshot; seated at {seat:?}, the tile nearest the entry \
                     operand {:?} whose regions read mask {:#X}",
                    retail.entry_operand, retail.region_mask
                ),
            );
        }
        run_battle(opts, entry, &retail, &mut report);
        return report;
    }
    if let Some(Err(why)) = &retail.menu {
        report.unseeded = format!("{MENU_NOT_SEEDABLE}{why}");
        return report;
    }
    // A title front-end screen short of the card grid: no field and no
    // card, so the child boots its own front end and is driven to it.
    if let Some(Ok(menu)) = &retail.menu
        && let Some(screen) = menu.title_screen
    {
        let (presses, tick) = title_screen_drive(screen);
        // No card contents show short of the grid, but the port's title
        // greys CONTINUE on a rack with no save (a port guard retail does
        // not have), so the drive onto CONTINUE needs the capture's card.
        let card = match &entry.memory_card {
            Some(Ok(p)) => Some(p.as_path()),
            Some(Err(name)) => {
                report.unseeded = format!(
                    "{MENU_NOT_SEEDABLE}title screen's memory card {name} is not in the library"
                );
                return report;
            }
            None => None,
        };
        let port_two = matches!(screen, TitleScreen::CardCheck { port: 1, .. });
        title_front_run(
            opts,
            entry,
            &retail,
            card,
            port_two,
            &presses,
            tick,
            false,
            &mut report,
        );
        return report;
    }
    // A card screen shows a memory card's contents: the engine mounts the
    // card the capture ran with, or the state is not seeded.
    let mut card: Option<&Path> = None;
    if let Some(Ok(menu)) = &retail.menu
        && (menu.card_grid || menu.title_continue)
    {
        card = match &entry.memory_card {
            Some(Ok(p)) => Some(p.as_path()),
            Some(Err(name)) => {
                report.unseeded = format!(
                    "{MENU_NOT_SEEDABLE}card screen's memory card {name} is not in the library"
                );
                return report;
            }
            None => {
                report.unseeded =
                    format!("{MENU_NOT_SEEDABLE}card screen whose scenario names no `memory_card`");
                return report;
            }
        };
        if menu.title_continue {
            title_front_run(
                opts,
                entry,
                &retail,
                Some(card.unwrap_or(Path::new(""))),
                false,
                TITLE_CONTINUE_PRESSES,
                TITLE_CONTINUE_CAPTURE_TICK,
                true,
                &mut report,
            );
            return report;
        }
        retail.memory_card = card.map(Path::to_path_buf);
    }
    if matches!(retail.class, StateClass::Field) {
        let beats = scene_man(opts.extracted, &retail.scene)
            .map(|man| {
                beat_move_targets(&man, |flat, c1| {
                    let inside = retail.scripts.running.iter().any(|s| s.flat_index == flat);
                    !inside
                        && retail
                            .save
                            .as_ref()
                            .is_some_and(|s| c1.iter().any(|&f| super::system_flag_held(s, f)))
                })
            })
            .unwrap_or_default();
        retail.scripted_seats = scripted_seats(&beats, &retail.actor_facings);
        retail.scripted_seats.extend(spawn_history_seats(
            opts.extracted,
            &retail,
            &entry.spawned_under_flags,
        ));
        retail.scripted_headings = scripted_heading_seats(&beats, &retail.actor_facings);
        if std::env::var_os("LEGAIA_DIAG_NO_PLACEMENT_SEATS").is_some() {
            retail.scripted_seats.clear();
            retail.scripted_headings.clear();
        }
    }
    retail.entry_flags = super::npc_census::entry_flags(&entry.label);
    let mut engine = match run_engine_with(opts.extracted, &retail, opts.order) {
        Ok(e) => e,
        Err(e) => {
            report.unseeded = format!("seeding failed: {e:#}");
            return report;
        }
    };
    // A state its scenario says was reached through a door takes its track
    // from the engine's own run of that door, as the audio sweep does.
    if engine.bgm_id != Some(retail.bgm_id)
        && let Some(door) = &entry.arrival
        && let Ok((id, held)) = arrival_bgm(opts.extracted, &retail, door)
    {
        (engine.bgm_id, engine.bgm_held) = (id, held);
    }
    super::npc_census::write(opts.extracted, &entry.label, &retail, &engine);
    // The rewound seat on the composer's own floor under the walk.
    retail.reseat_walk_rewind_on_floors(engine.walk_floors, engine.walk_older_step);
    let mut panel: Option<f64> = None;
    let image = match (
        opts.engine_exe,
        &retail.frame,
        retail.player,
        retail.seed_save().as_ref(),
    ) {
        (Some(exe), Some(rf), seat, Some(save))
            if matches!(retail.menu, Some(Ok(_)))
                && crate::retail_compare_image::luma(rf)
                    >= crate::retail_compare_image::DARK_LUMA =>
        {
            let Some(Ok(menu)) = &retail.menu else {
                unreachable!()
            };
            menu_image(
                opts,
                exe,
                entry,
                &retail,
                MenuFrame { menu, card },
                seat,
                save,
                rf,
                &mut report,
                &mut panel,
            )
        }
        (Some(_), Some(rf), _, _)
            if crate::retail_compare_image::luma(rf) < crate::retail_compare_image::DARK_LUMA =>
        {
            report.detail.insert(
                "image".into(),
                "not scored: retail frame is a fade (near-black)".into(),
            );
            None
        }
        (Some(exe), Some(rf), Some([x, _, z]), Some(save)) => {
            // A capture the headless seed reached by its script phase is
            // framed at that phase too: the child runs the same gate and
            // captures the frame it holds, with the deadline as its bound.
            let gate = engine.script.filter(|p| p.met_at.is_some()).and(
                crate::retail_compare_script::displayed_script_gate_from_retail(&retail.scripts),
            );
            let frame = match gate {
                Some(g) => {
                    let mut env = vec![("LEGAIA_SCRIPT_GATE", g.to_env())];
                    // The seed's presses are one-tick edges, as the menu
                    // and card drives' are: past the retail pad pipeline
                    // (`WorldToggles::immediate_pad`) a one-vsync tap is
                    // never read, and the gate's record never reaches its
                    // phase by the deadline. A harness seat.
                    env.push(("LEGAIA_DIAG_IMMEDIATE_PAD", "1".to_string()));
                    // Retail's voice line is off the drive: the unpriced
                    // replay does not wait for its own.
                    if retail.xa_drive_left == Some(0) {
                        env.push(("LEGAIA_SEAT_XA_SPENT", "1".to_string()));
                    }
                    // A gate on a clip latch (the player's or another
                    // actor's) is met on the RAM's cursor, and a text gate mid-page on the RAM's pager
                    // phase, neither with a wait to take the lag off: the
                    // child takes the frame `display_lag` ticks back, while
                    // the record it replays already ran.
                    if g.takes_displayed_frame() {
                        env.push((
                            "LEGAIA_CAPTURE_DISPLAY_LAG",
                            retail.scripts.display_lag.to_string(),
                        ));
                    }
                    // The crawl lines show the RAM's frame, not the displayed
                    // one the gate stands the scene on
                    // (`retail_has_sprite_widget`): the child runs them on to
                    // the record's own wait in retail's RAM.
                    if retail.sprite_widgets
                        && let Some(s) = retail.scripts.running.first()
                    {
                        env.push(("LEGAIA_SEAT_SPRITE_WAIT", s.wait.max(0).to_string()));
                        env.push((
                            "LEGAIA_SEAT_SPRITES",
                            legaia_engine_effects::screen_fx::SpriteSeat::list_to_env(
                                &super::displayed_sprite_seats(
                                    &retail.sprite_seats,
                                    retail.scripts.display_lag,
                                ),
                            ),
                        ));
                    }
                    env.extend(retail.seat_env(opts.out_dir, &entry.label));
                    // The gate record's own face legs are the replay's: on a
                    // frame taken the lag back, a leg that landed inside the
                    // lag still turns, so its landed heading is not seated
                    // ([`scripted_seats::record_face_flats`]) unless the
                    // sidecar recorded the displayed pass's.
                    if g.takes_displayed_frame() && !retail.scripted_headings.is_empty() {
                        let replayed = scene_man(opts.extracted, &retail.scene)
                            .map(|man| record_face_flats(&man, g.flat_index))
                            .unwrap_or_default();
                        let kept = retail.displayed_headings(Some(&replayed));
                        env.retain(|(k, _)| *k != "LEGAIA_SEAT_HEADINGS");
                        if !kept.is_empty() {
                            env.push((
                                "LEGAIA_SEAT_HEADINGS",
                                legaia_engine_capture::field_seeds::walkers_env(&kept),
                            ));
                        }
                    }
                    if let Some(n) = retail.still_countdown() {
                        env.push(("LEGAIA_HUD_COUNTDOWN", n.to_string()));
                    }
                    if let Some(b) = &retail.camera_block {
                        env.push(("LEGAIA_SEAT_CAMERA_BLOCK", camera_block_env(b)));
                    }
                    if let Some([fx, fz]) = retail.seat_focus {
                        env.push(("LEGAIA_SEAT_FOCUS", format!("{fx},{fz}")));
                    }
                    crate::retail_compare_image::engine_frame_with(
                        exe,
                        opts.extracted,
                        &retail.scene,
                        Some(retail.image_seat.map_or((x, z), |s| (s[0], s[1]))),
                        &[],
                        &env,
                        legaia_engine_capture::script_gate::SCRIPT_GATE_DEADLINE,
                        opts.out_dir,
                        &entry.label,
                        crate::retail_compare_image::FrameEntry::Resume(save),
                    )
                }
                None => crate::retail_compare_image::engine_frame(
                    exe,
                    opts.extracted,
                    &retail.scene,
                    retail.image_seat.map_or(x, |s| s[0]),
                    retail.image_seat.map_or(z, |s| s[1]),
                    opts.out_dir,
                    &entry.label,
                    save,
                    retail.still_countdown(),
                    retail.camera_block.as_ref(),
                    retail.seat_focus,
                    &retail.seat_env(opts.out_dir, &entry.label),
                ),
            };
            match frame {
                Ok(ef) => {
                    let score = crate::retail_compare_image::score(rf, &ef);
                    if let Some(dir) = opts.out_dir {
                        let _ = crate::retail_compare_image::write_side_by_side(
                            &dir.join(format!("{}.png", entry.label)),
                            rf,
                            &ef,
                        );
                    }
                    Some(score)
                }
                Err(e) => {
                    report
                        .detail
                        .insert("image".into(), format!("engine frame failed: {e:#}"));
                    None
                }
            }
        }
        _ => None,
    };
    let (mut ch, det) = compare(&retail, &engine, image.clone());
    report.detail.extend(det);
    if let Some(p) = panel {
        ch.insert(CARD_PANEL_CHANNEL.into(), round3(p));
    }
    report.score = state_score(&ch);
    report.channels = ch;
    report.image = image;
    report
}

/// The channel [`crate::retail_compare_image::panel_score`] scores a card
/// screen's info panel on. Image-derived, so a run without a display leaves
/// it unmeasured like `image` ([`IMAGE_CHANNELS`]).
pub const CARD_PANEL_CHANNEL: &str = "card_panel";

/// The channels only a run with a display measures.
pub const IMAGE_CHANNELS: &[&str] = &["image", CARD_PANEL_CHANNEL];

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// What a pause-menu frame drives to: the screen, and the card a card
/// screen mounts in port 1.
pub(super) struct MenuFrame<'a> {
    pub menu: &'a RetailMenu,
    pub card: Option<&'a Path>,
}

/// A save directory for the `play-window` child holding `card` as its port-1
/// card (`memcard1.mcr`, the file the window mounts in port 1), copied so a
/// Save the drive commits cannot write the library's image.
fn card_save_dir(out_dir: Option<&Path>, label: &str, card: &Path) -> Result<PathBuf> {
    let dir = crate::retail_compare_image::work_dir(out_dir).join(format!("{label}-card"));
    std::fs::create_dir_all(&dir)?;
    std::fs::copy(card, dir.join("memcard1.mcr"))
        .with_context(|| format!("copy memory card {}", card.display()))?;
    Ok(dir)
}

/// Pad edges that take `play-window --boot-ui` from a cold start to the
/// title's Continue grid on the port-1 card: skip the publisher logos,
/// `Down` onto CONTINUE once the menu has washed in, `Cross`, then
/// `Cross` on the `SLOT 1` pill. The child is tick-locked, so the ticks are
/// the same every run; each sits a beat after its screen takes input.
pub const TITLE_CONTINUE_PRESSES: &str = "100:Down,160:Cross,760:Down,820:Cross,900:Cross";
/// Tick the title Continue frame is taken at: the grid is up and still by
/// then ([`TITLE_CONTINUE_PRESSES`]' last confirm plus the card check, see
/// `pause_menu_drive::CARD_READ_SETTLE_TICKS`).
pub const TITLE_CONTINUE_CAPTURE_TICK: u64 = 1400;

/// The tick [`TitleScreen::CardCheck`]'s drive commits its pill on.
pub const CARD_CHECK_COMMIT_TICK: u64 = 940;
/// Vsyncs between a commit and the card screen's frame count starting
/// (`load_slot2_now_checking`: `0x25` frames `40` vsyncs after `Cross`).
pub const CARD_CHECK_COUNT_LAG: u64 = 3;

/// The title front-end screens short of the card grid, driven by the first
/// edges of [`TITLE_CONTINUE_PRESSES`] and captured a beat before the next
/// edge would leave the screen: the menu on NEW GAME, on CONTINUE (`760:Down`), and the pill row CONTINUE opens
/// (`820:Cross`; `900:Cross` would read the card).
pub fn title_screen_drive(screen: TitleScreen) -> (String, u64) {
    const TO_MENU: &str = "100:Down,160:Cross";
    match screen {
        TitleScreen::Menu { row: 0 } => (TO_MENU.into(), 750),
        TitleScreen::Menu { .. } => (format!("{TO_MENU},760:Down"), 810),
        TitleScreen::Pill => (format!("{TO_MENU},760:Down,820:Cross"), 890),
        // The pill row, onto the committed card's pill, `Cross`, and the
        // card screen's own frame count past the commit.
        TitleScreen::CardCheck { port, frames } => {
            let pick = if port == 1 { ",880:Down" } else { "" };
            (
                format!("{TO_MENU},760:Down,820:Cross{pick},{CARD_CHECK_COMMIT_TICK}:Cross"),
                CARD_CHECK_COMMIT_TICK + u64::from(frames) + CARD_CHECK_COUNT_LAG,
            )
        }
    }
}

/// The engine tick the boot logo state is taken at: inside the SCEA logo's
/// hold at full level (`publisher_logos::RETAIL_SEQUENCE`: its 35 black
/// settle frames and 16-frame fade-in come first, then 131 held frames), the
/// stretch the `publisher_logos` capture stands in (cold-boot vsync 450, 72
/// vsyncs past mode `0x11`). Every frame of the hold is the same picture.
pub const LOGOS_CAPTURE_TICK: u64 = 120;

/// The boot logo pass (`READ` mode `0x11`): no world to seed, so the engine
/// boots its own front end (`--boot-ui`) and the state scores the frame at
/// [`LOGOS_CAPTURE_TICK`]. In the accuracy mode that frame is the pass's own
/// 640x480 display, compared pixel for pixel with retail's
/// ([`crate::retail_compare_image::HIRES_TALL_H`]).
fn logos_run(
    opts: &RunOptions<'_>,
    entry: &CorpusEntry,
    retail: &RetailObs,
    report: &mut StateReport,
) {
    // No press: the pad script names one past the capture tick.
    let presses = format!("{}:Circle", LOGOS_CAPTURE_TICK + 1000);
    title_front_run(
        opts,
        entry,
        retail,
        None,
        false,
        &presses,
        LOGOS_CAPTURE_TICK,
        false,
        report,
    );
}

/// A title-family screen: the menu, its pill row, or the Continue grid over
/// the title. There is no field to seed - the engine boots its own front end
/// (with the capture's card in port 1 for the grid, an empty save directory
/// otherwise) and is driven to the screen - so the state scores the image
/// channels only; the grid adds its info panel ([`CARD_PANEL_CHANNEL`]).
#[allow(clippy::too_many_arguments)]
fn title_front_run(
    opts: &RunOptions<'_>,
    entry: &CorpusEntry,
    retail: &RetailObs,
    card: Option<&Path>,
    card_in_port_two: bool,
    presses: &str,
    tick: u64,
    card_panel: bool,
    report: &mut StateReport,
) {
    let (Some(exe), Some(rf)) = (opts.engine_exe, &retail.frame) else {
        report.detail.insert(
            "image".into(),
            "not scored: a title screen scores its frame only, and this run has none".into(),
        );
        return;
    };
    let (card, port_two) = if card_in_port_two {
        (None, card)
    } else {
        (card, None)
    };
    let dir = match card {
        Some(card) => card_save_dir(opts.out_dir, &entry.label, card),
        None => {
            let dir = crate::retail_compare_image::work_dir(opts.out_dir)
                .join(format!("{}-card", entry.label));
            std::fs::create_dir_all(&dir)
                .map(|_| dir)
                .map_err(Into::into)
        }
    };
    let dir = match dir {
        Ok(d) => d,
        Err(e) => {
            report.unseeded = format!("seeding failed: {e:#}");
            return;
        }
    };
    let mut extra = vec![
        "--boot-ui".to_string(),
        "--save-dir".to_string(),
        dir.display().to_string(),
        "--pad-script".to_string(),
        presses.to_string(),
    ];
    // A card the capture read from port 2 mounts there (`--card`), copied
    // beside the save directory so nothing the drive does reaches the
    // library's image.
    if let Some(card) = port_two {
        let copy = dir.join("port2.mcr");
        if let Err(e) = std::fs::copy(card, &copy) {
            report.unseeded = format!("seeding failed: copy memory card {}: {e}", card.display());
            return;
        }
        extra.extend(["--card".to_string(), copy.display().to_string()]);
    }
    match crate::retail_compare_image::engine_frame_with(
        exe,
        opts.extracted,
        &retail.scene,
        None,
        &extra,
        // The card drive's presses are one-tick edges too.
        &[("LEGAIA_DIAG_IMMEDIATE_PAD", "1".to_string())],
        tick,
        opts.out_dir,
        &entry.label,
        crate::retail_compare_image::FrameEntry::Door(&[]),
    ) {
        Ok(ef) => {
            if let Some(dir) = opts.out_dir {
                let _ = crate::retail_compare_image::write_side_by_side(
                    &dir.join(format!("{}.png", entry.label)),
                    rf,
                    &ef,
                );
            }
            let score = crate::retail_compare_image::score(rf, &ef);
            report.channels.insert("image".into(), round3(score.within));
            if card_panel {
                let panel = crate::retail_compare_image::panel_score(
                    rf,
                    &ef,
                    crate::retail_compare_image::CARD_INFO_PANEL,
                );
                report
                    .channels
                    .insert(CARD_PANEL_CHANNEL.into(), round3(panel));
            }
            report.score = state_score(&report.channels);
            report.image = Some(score);
        }
        Err(e) => {
            report
                .detail
                .insert("image".into(), format!("engine frame failed: {e:#}"));
        }
    }
}

/// The pause-menu frame through `play-window`: the card-load resume and seat
/// a field state takes, then the same pad edges the headless drive presses
/// ([`pause_menu_presses`]) as a `--pad-script`, captured once the drive has
/// settled.
#[allow(clippy::too_many_arguments)]
pub(super) fn menu_image(
    opts: &RunOptions<'_>,
    exe: &Path,
    entry: &CorpusEntry,
    retail: &RetailObs,
    frame: MenuFrame<'_>,
    seat: Option<[i16; 3]>,
    save: &legaia_save::SaveFile,
    rf: &Frame,
    report: &mut StateReport,
    panel: &mut Option<f64>,
) -> Option<ImageScore> {
    let menu = frame.menu;
    let first = crate::retail_compare_image::CAPTURE_TICK;
    let script = pause_menu_presses(menu)
        .iter()
        .map(|(t, b)| format!("{}:{b:?}", first + t))
        .collect::<Vec<_>>()
        .join(",");
    let mut extra = Vec::new();
    if !script.is_empty() {
        extra.extend(["--pad-script".to_string(), script]);
    }
    if let Some(card) = frame.card {
        match card_save_dir(opts.out_dir, &entry.label, card) {
            Ok(dir) => extra.extend(["--save-dir".to_string(), dir.display().to_string()]),
            Err(e) => {
                report
                    .detail
                    .insert("image".into(), format!("engine frame failed: {e:#}"));
                return None;
            }
        }
    }
    let mut env: Vec<(&str, String)> = if retail.save_allowed {
        vec![("LEGAIA_SEAT_SAVE_ALLOWED", "1".to_string())]
    } else {
        Vec::new()
    };
    // The drive's presses are one-tick edges, as the headless drive's are
    // (`pause_menu_drive` sets the world's pad word directly): the child takes
    // them on the tick they are scripted, past the retail pad pipeline
    // (`WorldToggles::immediate_pad`). A harness seat (lane W).
    env.push(("LEGAIA_DIAG_IMMEDIATE_PAD", "1".to_string()));
    // The cursor sprites' bob phase on the displayed frame.
    if let Some(t) = retail.cursor_timers {
        env.push((
            "LEGAIA_SEAT_CURSOR_TIMERS",
            t.map(|v| v.to_string()).join(","),
        ));
    }
    // The play counter the displayed frame read: the play time and the list
    // triangles' blink.
    if let Some(v) = retail.play_counter {
        env.push(("LEGAIA_SEAT_PLAY_CLOCK", v.to_string()));
    }
    // The map display's pointer turns from the moment the display opens.
    if !retail.turning_parts.is_empty() {
        env.push((
            "LEGAIA_SEAT_TURNING_PARTS",
            legaia_engine_capture::field_seeds::turning_parts_env(&retail.turning_parts),
        ));
    }
    if let Some(block) = menu.prize_block {
        env.push(("LEGAIA_SEAT_PRIZE", format!("{first}:{block}")));
    }
    if let Some(instr) = &menu.shop_instr {
        let hex: String = instr.iter().map(|b| format!("{b:02x}")).collect();
        env.push(("LEGAIA_SEAT_SHOP", format!("{first}:{hex}")));
    }
    match crate::retail_compare_image::engine_frame_with(
        exe,
        opts.extracted,
        &retail.scene,
        seat.map(|[x, _, z]| (x, z)),
        &extra,
        &env,
        first + pause_menu_drive_ticks(menu),
        opts.out_dir,
        &entry.label,
        crate::retail_compare_image::FrameEntry::Resume(save),
    ) {
        Ok(ef) => {
            if let Some(dir) = opts.out_dir {
                let _ = crate::retail_compare_image::write_side_by_side(
                    &dir.join(format!("{}.png", entry.label)),
                    rf,
                    &ef,
                );
            }
            if menu.card_grid {
                *panel = Some(crate::retail_compare_image::panel_score(
                    rf,
                    &ef,
                    crate::retail_compare_image::CARD_INFO_PANEL,
                ));
            }
            Some(crate::retail_compare_image::score(rf, &ef))
        }
        Err(e) => {
            report
                .detail
                .insert("image".into(), format!("engine frame failed: {e:#}"));
            None
        }
    }
}

/// A scene's decompressed MAN, for the seeds that read its scripts.
pub(super) fn scene_man(extracted: &Path, scene: &str) -> Option<Vec<u8>> {
    let index = legaia_engine_scene::scene::ProtIndex::open_extracted(extracted).ok()?;
    let scene = legaia_engine_scene::scene::Scene::load(&index, scene).ok()?;
    scene.field_man_payload(&index).ok().flatten()
}

//! `legaia-engine retail-compare`: run the retail comparison corpus and write
//! the human report. The logic is [`crate::retail_compare`]; this is the
//! argument surface and the file output.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::retail_compare::{
    Baseline, IMAGE_CHANNELS, RunOptions, SmokeFrame, markdown_report, resolve_dirs,
    run_corpus_timed, summarise,
};
use crate::retail_compare_image::FrameRender;

/// Seed the engine from every seedable retail save state in the library and
/// score it against retail per channel (scene, mode, position, footing,
/// camera, BGM, party, flags, inventory, and - with `--images` - the
/// displayed frame). Writes `report.md` + `report.json` (+ side-by-side PNGs)
/// under `--out`, which must be a gitignored directory: the PNGs carry
/// retail pixels. See `docs/tooling/retail-compare.md`.
#[derive(clap::Args, Debug)]
pub struct RetailCompareArgs {
    /// Save-state library (default: `$LEGAIA_SAVES_LIBRARY`, else
    /// `saves/library`).
    #[arg(long)]
    pub library: Option<PathBuf>,
    /// Extracted disc (default: `$LEGAIA_EXTRACTED_DIR`, else `extracted`).
    #[arg(long)]
    pub extracted_root: Option<PathBuf>,
    /// Scenario manifest (default: `scripts/scenarios.toml`).
    #[arg(long)]
    pub manifest: Option<PathBuf>,
    /// Report directory (gitignored).
    #[arg(long, default_value = "captures/retail-compare")]
    pub out: PathBuf,
    /// Also render each seeded state through `play-window` (needs a
    /// display) and score the frame.
    #[arg(long, default_value_t = false)]
    pub images: bool,
    /// Only states whose label contains this substring.
    #[arg(long)]
    pub filter: Option<String>,
    /// Diagnostic: apply the whole retail save before the scene entry as
    /// well as after, entering through `enter_scene_live` with no resume
    /// landing (the default is the engine's own card-load order: story
    /// flags, the landing, then the whole save).
    #[arg(long, default_value_t = false)]
    pub flags_first: bool,
    /// Write the committed score baseline to this path (no pixels, no RAM).
    #[arg(long)]
    pub write_baseline: Option<PathBuf>,
    /// Check the run against this baseline and exit non-zero on any drop.
    #[arg(long)]
    pub check_baseline: Option<PathBuf>,
    /// How the image child draws its frame. `psx` (the default) is the
    /// accuracy metric the baseline holds; `clean` and `enhanced` are the
    /// smoke tier, checked with `--smoke-check` and never written to or
    /// checked against the ratchet.
    #[arg(long, value_enum, default_value_t = FrameRender::Psx)]
    pub render: FrameRender,
    /// Smoke tier: report every frame of a state this baseline scores that
    /// reads as broken against its accuracy frame, and exit non-zero on any
    /// (see `Baseline::smoke_breaks`). Needs `--smoke-reference`.
    #[arg(long, requires = "smoke_reference")]
    pub smoke_check: Option<PathBuf>,
    /// An accuracy run's output directory (`--images`, same engine): the frames
    /// `--smoke-check` measures against.
    #[arg(long)]
    pub smoke_reference: Option<PathBuf>,
    /// Have each image child draw its captured tick in the smoke tier's modes
    /// too, into `<out>/clean` and `<out>/enhanced`: the pictures two further
    /// runs with `--render` would write, for the price of two draws.
    #[arg(long, requires = "images")]
    pub looks: bool,
    /// Check the frames the run at `--smoke-reference` drew with `--looks` in
    /// the mode `--render` names, and run no state. Refused when that run did
    /// not finish or was another engine's.
    #[arg(long, requires = "smoke_check")]
    pub drawn: bool,
    /// Capture-coverage census: read every corpus state's scene, class and
    /// on-screen battle action plus the disc's monster / spell / formation
    /// lists, write them as JSON to this path and exit without seeding the
    /// engine ([`crate::retail_coverage`], `docs/tooling/capture-coverage.md`).
    #[arg(long)]
    pub census: Option<PathBuf>,
    /// Plan the retail recordings of the NPC cast sweep: the port enters every
    /// scene of the library under every story it holds, writes the casts it
    /// finds as CSV to this path and exits (`scripts/ci/npc-casts.py`,
    /// `docs/tooling/npc-casts.md`). `--filter` names scenes here.
    #[arg(long)]
    pub plan_casts: Option<PathBuf>,
    /// States run at once, each on a worker thread with its own image child.
    /// `report.json` is the same at any count; states with one label run in
    /// turn. Default 1.
    #[arg(long, default_value_t = 1)]
    pub jobs: usize,
    /// Reuse (and fill) per-state results under this directory, keyed on the
    /// binary, the disc, the state and the environment
    /// ([`crate::retail_compare_cache`]). Refused with the
    /// ratchet flags, but for `--check-baseline` with `--reuse`.
    #[arg(long)]
    pub cache: Option<PathBuf>,
    /// Let `--check-baseline` take a state from `--cache` when every input of its
    /// result is what it was: a check between two merges. A baseline is still
    /// never written from one.
    #[arg(long, requires = "cache")]
    pub reuse: bool,
    /// One line on stderr as each state finishes.
    #[arg(long, default_value_t = false)]
    pub progress: bool,
}

pub fn run(args: RetailCompareArgs) -> Result<()> {
    if args.drawn {
        return check_drawn_looks(&args);
    }
    let (m, l, e) = resolve_dirs();
    let manifest_path = args.manifest.or(m).context("no scripts/scenarios.toml")?;
    let library = args.library.or(l).context("no save library")?;
    let extracted = args.extracted_root.or(e).context("no extracted disc")?;
    let manifest = psx_ram_image::ScenarioManifest::from_path(&manifest_path)?;
    if let Some(p) = &args.census {
        let c = crate::retail_coverage::census(
            &extracted,
            &library,
            &manifest,
            args.filter.as_deref(),
            args.jobs,
        )?;
        std::fs::write(p, serde_json::to_string_pretty(&c)?)?;
        println!(
            "retail-compare census: {} states {:?}, {} monsters, {} spells, {} scenes -> {}",
            c.states.len(),
            crate::retail_coverage::class_counts(&c),
            c.disc.monsters.len(),
            c.disc.spells.len(),
            c.disc.scenes.len(),
            p.display()
        );
        return Ok(());
    }
    if let Some(p) = &args.plan_casts {
        let plan = crate::retail_compare::plan_casts(
            &extracted,
            &library,
            &manifest,
            args.filter.as_deref(),
            args.jobs,
        )?;
        std::fs::write(p, &plan)?;
        println!(
            "retail-compare cast plan: {} entries -> {}",
            plan.lines().count() - 1,
            p.display()
        );
        return Ok(());
    }
    // The ratchet holds the accuracy mode's scores only: a smoke-tier render
    // neither writes nor checks it.
    anyhow::ensure!(
        args.render == FrameRender::Psx
            || (args.write_baseline.is_none() && args.check_baseline.is_none()),
        "--render {:?} is the smoke tier: use --smoke-check, not the baseline ratchet",
        args.render
    );
    // The ratchet only ever takes a fresh measurement.
    anyhow::ensure!(
        args.cache.is_none()
            || (args.write_baseline.is_none()
                && (args.reuse || args.check_baseline.is_none())
                && args.smoke_check.is_none()
                && !args.looks),
        "--cache is for iterating: a baseline write always measures, and a check unless --reuse"
    );
    crate::retail_compare_image::set_frame_render(args.render);
    let exe = std::env::current_exe()?;
    std::fs::create_dir_all(&args.out)?;
    let out = std::fs::canonicalize(&args.out)?;
    if args.looks {
        anyhow::ensure!(
            args.render == FrameRender::Psx,
            "--looks draws the smoke tier beside the accuracy mode: leave --render out"
        );
        clear_looks(&out)?;
        crate::retail_compare_image::draw_looks();
    }
    let (reports, timings) = run_corpus_timed(&RunOptions {
        extracted: &extracted,
        library: &library,
        manifest: &manifest,
        engine_exe: args.images.then_some(exe.as_path()),
        out_dir: Some(&out),
        filter: args.filter.as_deref(),
        order: if args.flags_first {
            crate::retail_compare::SeedOrder::FlagsFirst
        } else {
            crate::retail_compare::SeedOrder::Resume
        },
        jobs: args.jobs,
        cache: args.cache.as_deref(),
        progress: args.progress,
    })?;
    // Beside the report rather than in it: `report.json` is a pure function
    // of the states and the binary.
    std::fs::write(
        out.join("timings.json"),
        serde_json::to_string_pretty(&timings)?,
    )?;
    let summary = summarise(&reports);
    std::fs::write(out.join("report.md"), markdown_report(&reports, &summary))?;
    std::fs::write(
        out.join("report.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "summary": summary,
            "states": reports,
        }))?,
    )?;
    if args.looks {
        std::fs::write(out.join(LOOKS_STAMP), engine_stamp()?)?;
    }
    println!(
        "retail-compare: {} states, {} seeded ({} on a patched disc), mean state score {:.3} \
         retail -> {}",
        summary.states,
        summary.seeded,
        summary.patched,
        summary.mean_state_score,
        out.join("report.md").display()
    );
    let cached = timings.iter().filter(|t| t.cached).count();
    if cached > 0 {
        println!(
            "  {cached} of {} state(s) reused from the cache",
            timings.len()
        );
    }
    for (ch, (mean, n)) in &summary.channels {
        println!("  {ch:<10} {mean:.3} over {n}");
    }
    for (ch, (mean, n)) in &summary.patched_channels {
        println!("  patched {ch:<10} {mean:.3} over {n}");
    }
    if let Some(p) = args.write_baseline {
        // A filtered or display-less run measures a subset, so it updates
        // the states it seeded and keeps the rest of an existing baseline
        // rather than rewriting the file from the subset; a seeded state's
        // channel set is this run's, plus the image channel a display-less
        // run did not score.
        let prior: Option<Baseline> = std::fs::read_to_string(&p)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        let unmeasured: &[&str] = if args.images { &[] } else { IMAGE_CHANNELS };
        let failed_frames: BTreeSet<&str> = reports
            .iter()
            .filter(|r| r.frame_failed())
            .map(|r| r.label.as_str())
            .collect();
        for label in &failed_frames {
            eprintln!("[frame-failed] {label}: no frame was made; its image score is kept");
        }
        let b = Baseline::from_reports(&reports).merged_over(prior, unmeasured, &failed_frames);
        std::fs::write(&p, serde_json::to_string_pretty(&b)? + "\n")?;
        println!("wrote baseline {}", p.display());
    }
    if let Some(p) = args.check_baseline {
        let b: Baseline = serde_json::from_str(&std::fs::read_to_string(&p)?)?;
        let allow: &[&str] = if args.images { &[] } else { IMAGE_CHANNELS };
        let regs = b.regressions(&reports, allow);
        for r in &regs {
            eprintln!("[regression] {r}");
        }
        for r in b.patched_drift(&reports, allow) {
            eprintln!("[patched-drift] {r}");
        }
        for r in b.fallback_skips(&reports) {
            eprintln!("[skip] {r}");
        }
        for r in b.misfiled(&reports) {
            eprintln!("[misfiled] {r}");
        }
        anyhow::ensure!(
            regs.is_empty(),
            "{} score(s) dropped below the baseline",
            regs.len()
        );
        println!("baseline {} holds", p.display());
    }
    if let Some(p) = args.smoke_check {
        anyhow::ensure!(args.images, "--smoke-check scores frames: pass --images");
        let reference = args
            .smoke_reference
            .as_deref()
            .context("--smoke-check needs --smoke-reference")?;
        smoke_check(&p, &reports, args.render, reference, &out)?;
    }
    Ok(())
}

/// Written beside a finished `--looks` run's report: the engine that drew it.
const LOOKS_STAMP: &str = "looks.txt";

/// This engine's binary, as a digest.
fn engine_stamp() -> Result<String> {
    use sha2::Digest as _;
    let exe = std::fs::read(std::env::current_exe()?)?;
    Ok(sha2::Sha256::digest(exe)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Remove an earlier run's stamp and look pictures, so none of them can be
/// read as this run's.
fn clear_looks(out: &Path) -> Result<()> {
    let _ = std::fs::remove_file(out.join(LOOKS_STAMP));
    for (_, name) in crate::retail_compare_image::LOOKS {
        let Ok(files) = std::fs::read_dir(out.join(name)) else {
            continue;
        };
        for f in files.flatten() {
            if f.path().extension().is_some_and(|x| x == "png") {
                std::fs::remove_file(f.path())?;
            }
        }
    }
    Ok(())
}

/// `--drawn`: the smoke check over a finished `--looks` run's frames.
fn check_drawn_looks(args: &RetailCompareArgs) -> Result<()> {
    let (Some(baseline), Some(run)) = (&args.smoke_check, &args.smoke_reference) else {
        anyhow::bail!("--drawn needs --smoke-check and --smoke-reference");
    };
    let (_, name) = crate::retail_compare_image::LOOKS
        .into_iter()
        .find(|(mode, _)| *mode == args.render)
        .context("--drawn checks --render clean or enhanced")?;
    let stamp = std::fs::read_to_string(run.join(LOOKS_STAMP)).unwrap_or_default();
    anyhow::ensure!(
        !stamp.is_empty(),
        "{} holds no finished --looks run",
        run.display()
    );
    anyhow::ensure!(
        stamp == engine_stamp()?,
        "{} was drawn by another engine: run it again",
        run.display()
    );
    #[derive(serde::Deserialize)]
    struct Report {
        states: Vec<crate::retail_compare::StateReport>,
    }
    let report: Report = serde_json::from_str(&std::fs::read_to_string(run.join("report.json"))?)?;
    println!(
        "retail-compare: {} states drawn {name} beside the accuracy run in {}",
        report.states.len(),
        run.display()
    );
    smoke_check(baseline, &report.states, args.render, run, &run.join(name))
}

/// Hold the frames in `out` against the accuracy frames in `reference`.
fn smoke_check(
    baseline: &Path,
    reports: &[crate::retail_compare::StateReport],
    render: FrameRender,
    reference: &Path,
    out: &Path,
) -> Result<()> {
    let b: Baseline = serde_json::from_str(&std::fs::read_to_string(baseline)?)?;
    let frame_of = |label: &str| -> Option<SmokeFrame> {
        let name = format!("{label}.png");
        let (accuracy, a_size) =
            crate::retail_compare_image::engine_panel_rgba_sized(&reference.join(&name))?;
        let (frame, f_size) =
            crate::retail_compare_image::engine_panel_rgba_sized(&out.join(&name))?;
        SmokeFrame::measure_sized(&accuracy, a_size, &frame, f_size)
    };
    let breaks = b.smoke_breaks(reports, &frame_of);
    for r in &breaks {
        eprintln!("[smoke-break] {r}");
    }
    anyhow::ensure!(
        breaks.is_empty(),
        "{} frame(s) in render mode {:?} read as broken against the accuracy frames",
        breaks.len(),
        render
    );
    println!(
        "smoke tier {:?} holds against the accuracy frames in {}",
        render,
        reference.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser as _;

    #[derive(clap::Parser)]
    struct Cli {
        #[command(flatten)]
        args: RetailCompareArgs,
    }

    fn drawn(run: &Path, baseline: &Path, render: &str) -> Result<()> {
        let args = Cli::try_parse_from([
            "retail-compare".as_ref(),
            "--images".as_ref(),
            "--drawn".as_ref(),
            "--render".as_ref(),
            render.as_ref(),
            "--smoke-check".as_ref(),
            baseline.as_os_str(),
            "--smoke-reference".as_ref(),
            run.as_os_str(),
        ])?;
        super::run(args.args)
    }

    /// The smoke check reads a `--looks` run only when it finished and this
    /// engine drew it.
    #[test]
    fn drawn_looks_are_refused_without_this_engines_stamp() {
        let dir = tempfile::tempdir().unwrap();
        let (run, baseline) = (dir.path(), dir.path().join("baseline.json"));
        let b = serde_json::to_string(&Baseline::from_reports(&[])).unwrap();
        std::fs::write(&baseline, b).unwrap();
        std::fs::write(run.join("report.json"), r#"{"states": []}"#).unwrap();

        let said = |r: Result<()>| r.unwrap_err().to_string();
        assert!(said(drawn(run, &baseline, "clean")).contains("no finished --looks run"));
        std::fs::write(run.join(LOOKS_STAMP), "0123").unwrap();
        assert!(said(drawn(run, &baseline, "clean")).contains("another engine"));
        std::fs::write(run.join(LOOKS_STAMP), engine_stamp().unwrap()).unwrap();
        drawn(run, &baseline, "clean").unwrap();
        assert!(said(drawn(run, &baseline, "psx")).contains("clean or enhanced"));

        // A run that starts takes the last one's stamp and pictures away.
        std::fs::create_dir(run.join("clean")).unwrap();
        std::fs::write(run.join("clean/a.png"), "").unwrap();
        clear_looks(run).unwrap();
        assert!(!run.join("clean/a.png").exists());
        assert!(said(drawn(run, &baseline, "clean")).contains("no finished --looks run"));
    }
}

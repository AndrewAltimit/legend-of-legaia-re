//! `legaia-mod`: the modding SDK's command line. Scaffold a mod project,
//! check it with file:line diagnostics, build it into an `.lxpack`, unpack
//! a pack back into editable source, emit JSON Schemas, and (with the
//! player's disc) resolve and run it headless in the engine.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand};
use legaia_expansion_format::bundle::{read_bundle, write_bundle};
use legaia_expansion_format::refs::DiscResolver;
use legaia_expansion_format::{ExpansionPack, PackFiles, read_dir_files};
use legaia_mod_sdk::build::{BuildOutput, build};
use legaia_mod_sdk::diag::counts;
use legaia_mod_sdk::project::Project;
use legaia_mod_sdk::{reference, schema, templates, unpack};

#[derive(Parser)]
#[command(
    name = "legaia-mod",
    version = legaia_release_version::VERSION,
    about = "Build Legend of Legaia port mods from text: expansion-pack TOML plus event scripts.",
    after_help = "Guide: docs/guides/modding-sdk.md. Every diagnostic is `file:line:column: severity: message [field]`; `--json` prints them as JSON."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Start a project from a template (`--list` shows them).
    New {
        /// The directory to create (must be absent or empty).
        dir: Option<PathBuf>,
        /// `minimal`, `event`, `party` or `tuning`.
        #[arg(long, default_value = "minimal")]
        template: String,
        /// The pack id (`[a-z0-9_-]`); defaults to the directory name.
        #[arg(long)]
        id: Option<String>,
        /// The display name; defaults to the id.
        #[arg(long)]
        name: Option<String>,
        /// List the templates and exit.
        #[arg(long)]
        list: bool,
    },
    /// Check a project (or a built `.lxpack`) and print every problem.
    Validate {
        #[arg(default_value = ".")]
        project: PathBuf,
        /// Check every disc coordinate against this disc image (`.bin`).
        #[arg(long)]
        disc: Option<PathBuf>,
        /// Warnings fail too.
        #[arg(long)]
        strict: bool,
        /// Print the diagnostics as JSON.
        #[arg(long)]
        json: bool,
        /// Also check the pack beside another pack (an `.lxpack` or a pack
        /// folder) it is meant to play with: the set's load order and every
        /// clash, including two packs changing the same game data under
        /// different ids. Repeat for more packs.
        #[arg(long = "with", value_name = "PACK")]
        with: Vec<PathBuf>,
    },
    /// Compile, check and bundle a project into an `.lxpack`.
    Build {
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The bundle to write; defaults to `<out>/<id>-<version>.lxpack`.
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Also write the built pack tree (plain TOML) to this directory.
        #[arg(long)]
        emit_dir: Option<PathBuf>,
        #[arg(long)]
        disc: Option<PathBuf>,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        json: bool,
    },
    /// Turn an `.lxpack` (or a pack folder) into an editable project, with
    /// its cutscenes as event script.
    Unpack {
        pack: PathBuf,
        /// The project directory to write (must be absent or empty).
        #[arg(short, long)]
        out: PathBuf,
        /// Keep cutscenes.toml as TOML instead of event script.
        #[arg(long)]
        keep_toml: bool,
    },
    /// Write a JSON Schema for every project file.
    Schema {
        /// Directory to write into (`<project>/schema` by convention).
        #[arg(short, long, default_value = "schema")]
        out: PathBuf,
    },
    /// Print a reference: `events` (the script verbs) or `files` (every
    /// source file's keys).
    Reference {
        #[arg(default_value = "events")]
        topic: String,
    },
    /// Load the built pack into the engine against your disc, headless:
    /// enter every map at every spawn and play every cutscene down every
    /// branch of its menus, and report what did not resolve or did not
    /// finish, and how many branches were walked.
    Run {
        #[arg(default_value = ".")]
        project: PathBuf,
        /// The disc image (`.bin`); `LEGAIA_DISC_BIN` when omitted.
        #[arg(long, env = "LEGAIA_DISC_BIN")]
        disc: PathBuf,
        /// Frames a cutscene may take before it counts as stuck.
        #[arg(long, default_value_t = 3600)]
        frames: u32,
        /// Plays a cutscene may take, one per branch of its menus.
        #[arg(long, default_value_t = 32)]
        branches: usize,
        #[arg(long)]
        json: bool,
    },
    /// Apply the project's `[disc_patch]` (a character mod) to a copy of
    /// your disc with `legaia-patcher`.
    PatchDisc {
        #[arg(default_value = ".")]
        project: PathBuf,
        #[arg(long)]
        disc: PathBuf,
        /// Where the PPF and the patched image go; never beside the disc.
        #[arg(long)]
        out_dir: PathBuf,
        /// Print the patcher command instead of running it.
        #[arg(long)]
        print: bool,
    },
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli.cmd) {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}

fn run(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::New {
            dir,
            template,
            id,
            name,
            list,
        } => new_cmd(dir, &template, id, name, list),
        Cmd::Validate {
            project,
            disc,
            strict,
            json,
            with,
        } => {
            let mut out = load_and_build(&project, disc.as_deref())?;
            if !with.is_empty() && out.pack.is_some() {
                let others = with
                    .iter()
                    .map(|p| legaia_expansion_format::read_files(p))
                    .collect::<Result<Vec<_>>>()?;
                out.diagnostics
                    .extend(legaia_mod_sdk::build::check_set(&out.files, others));
            }
            report(&project, &out, json);
            ensure!(out.ok(strict), "{} failed validation", project.display());
            Ok(())
        }
        Cmd::Build {
            project,
            out,
            emit_dir,
            disc,
            strict,
            json,
        } => build_cmd(&project, out, emit_dir, disc.as_deref(), strict, json),
        Cmd::Unpack {
            pack,
            out,
            keep_toml,
        } => unpack_cmd(&pack, &out, keep_toml),
        Cmd::Schema { out } => schema_cmd(&out),
        Cmd::Reference { topic } => {
            match topic.as_str() {
                "events" => print!("{}", reference::events_markdown()),
                "files" => print!("{}", reference::files_markdown()),
                other => bail!("no reference `{other}`; use `events` or `files`"),
            }
            Ok(())
        }
        Cmd::Run {
            project,
            disc,
            frames,
            branches,
            json,
        } => run_cmd(&project, &disc, frames, branches, json),
        Cmd::PatchDisc {
            project,
            disc,
            out_dir,
            print,
        } => patch_cmd(&project, &disc, &out_dir, print),
    }
}

/// Read a project directory, or a built `.lxpack` as one.
fn load(path: &Path) -> Result<Project> {
    if path.is_dir() {
        return Project::open(path);
    }
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let files = read_bundle(&bytes).with_context(|| format!("reading {}", path.display()))?;
    Ok(Project::from_files(files))
}

fn resolver(disc: Option<&Path>) -> Result<Option<legaia_mod_sdk::run::DiscCatalog>> {
    disc.map(legaia_mod_sdk::run::disc_resolver).transpose()
}

fn load_and_build(project: &Path, disc: Option<&Path>) -> Result<BuildOutput> {
    let p = load(project)?;
    let cat = resolver(disc)?;
    Ok(build(&p, cat.as_ref().map(|c| c as &dyn DiscResolver)))
}

fn report(project: &Path, out: &BuildOutput, json: bool) {
    let (e, w) = counts(&out.diagnostics);
    if json {
        let v = serde_json::json!({
            "project": project.display().to_string(),
            "errors": e,
            "warnings": w,
            "diagnostics": out.diagnostics,
        });
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
        return;
    }
    for d in &out.diagnostics {
        eprintln!("{d}");
    }
    println!("{}: {e} error(s), {w} warning(s)", project.display());
}

fn build_cmd(
    project: &Path,
    out: Option<PathBuf>,
    emit_dir: Option<PathBuf>,
    disc: Option<&Path>,
    strict: bool,
    json: bool,
) -> Result<()> {
    ensure!(
        project.is_dir(),
        "{} is not a project directory",
        project.display()
    );
    let p = Project::open(project)?;
    let cat = resolver(disc)?;
    let built = build(&p, cat.as_ref().map(|c| c as &dyn DiscResolver));
    report(project, &built, json);
    ensure!(built.ok(strict), "{} did not build", project.display());
    let pack = built.pack.as_ref().expect("ok");
    let bundle = write_bundle(&built.files)?;
    let dest = out.unwrap_or_else(|| {
        project.join(&p.config.build.out).join(format!(
            "{}-{}.lxpack",
            pack.manifest.id, pack.manifest.version
        ))
    });
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&dest, &bundle).with_context(|| format!("writing {}", dest.display()))?;
    if let Some(dir) = emit_dir {
        write_tree(&dir, &built.files, true)?;
    }
    if !json {
        println!(
            "{}: {} files, {} bytes",
            dest.display(),
            built.files.len(),
            bundle.len()
        );
    }
    Ok(())
}

fn write_tree(dir: &Path, files: &PackFiles, replace: bool) -> Result<()> {
    if dir.exists() && !replace {
        ensure!(
            dir.read_dir()?.next().is_none(),
            "{} exists and is not empty",
            dir.display()
        );
    }
    for (path, bytes) in files {
        let dest = dir.join(path);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&dest, bytes).with_context(|| format!("writing {}", dest.display()))?;
    }
    Ok(())
}

fn new_cmd(
    dir: Option<PathBuf>,
    template: &str,
    id: Option<String>,
    name: Option<String>,
    list: bool,
) -> Result<()> {
    if list {
        for t in templates::TEMPLATES {
            println!("{:<8} {}", t.name, t.summary);
        }
        return Ok(());
    }
    let Some(dir) = dir else {
        bail!("name the directory to create: `legaia-mod new <dir> --template <name>`");
    };
    let Some(t) = templates::template(template) else {
        let names: Vec<&str> = templates::TEMPLATES.iter().map(|t| t.name).collect();
        bail!("no template `{template}`; use one of {}", names.join(", "));
    };
    let id = id.unwrap_or_else(|| {
        dir.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect()
    });
    ensure!(
        legaia_expansion_format::manifest::is_valid_pack_id(&id),
        "`{id}` is not a pack id: lowercase letters, digits, `_` and `-`, at most 48"
    );
    let name = name.unwrap_or_else(|| id.clone());
    let mut files = PackFiles::new();
    for (path, text) in t.files {
        files.insert(
            path.to_string(),
            templates::instantiate(path, text, &id, &name).into_bytes(),
        );
    }
    for (path, bytes) in t.assets {
        files.insert(path.to_string(), bytes.to_vec());
    }
    for s in schema::schemas() {
        files.insert(
            format!("schema/{}", s.name),
            serde_json::to_string_pretty(&s.schema)?.into_bytes(),
        );
    }
    files.insert("AGENTS.md".into(), templates::AGENTS_MD.as_bytes().to_vec());
    files.insert(".gitignore".into(), b"/build/\n/schema/\n".to_vec());
    write_tree(&dir, &files, false)?;
    println!(
        "{}: a `{}` project ({id}). Next: `legaia-mod validate {}`",
        dir.display(),
        t.name,
        dir.display()
    );
    Ok(())
}

fn unpack_cmd(pack: &Path, out: &Path, keep_toml: bool) -> Result<()> {
    let files = if pack.is_dir() {
        read_dir_files(pack)?
            .into_iter()
            .filter(|(p, _)| legaia_expansion_format::is_known_path(p))
            .collect()
    } else {
        let bytes = std::fs::read(pack).with_context(|| format!("reading {}", pack.display()))?;
        read_bundle(&bytes).with_context(|| format!("reading {}", pack.display()))?
    };
    let u = unpack::unpack(files, !keep_toml)?;
    write_tree(out, &u.files, false)?;
    println!(
        "{}: {} files; {} cutscene(s) as event script, {} kept as TOML",
        out.display(),
        u.files.len(),
        u.scripted.len(),
        u.kept.len()
    );
    for k in &u.kept {
        println!("  kept in cutscenes.toml: {k}");
    }
    Ok(())
}

fn schema_cmd(out: &Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    for s in schema::schemas() {
        let dest = out.join(s.name);
        std::fs::write(&dest, serde_json::to_string_pretty(&s.schema)?)
            .with_context(|| format!("writing {}", dest.display()))?;
        println!("{:<16} {}", s.file, dest.display());
    }
    Ok(())
}

fn patch_cmd(project: &Path, disc: &Path, out_dir: &Path, print: bool) -> Result<()> {
    let p = Project::open(project)?;
    let Some(patch) = p.config.disc_patch.as_ref().filter(|d| !d.is_empty()) else {
        bail!("{} declares no [disc_patch] in mod.toml", project.display());
    };
    let problems = patch.check();
    ensure!(problems.is_empty(), "mod.toml: {}", problems.join("; "));
    let disc_dir = disc
        .canonicalize()
        .ok()
        .and_then(|d| d.parent().map(Path::to_path_buf));
    std::fs::create_dir_all(out_dir)?;
    ensure!(
        out_dir.canonicalize().ok() != disc_dir,
        "--out-dir is the disc's own directory; pick a scratch directory (an emulator applies a .ppf sitting beside an image)"
    );
    let id = Project::open(project)
        .ok()
        .and_then(|p| ExpansionPack::from_files(&p.pack).ok())
        .map(|p| p.manifest.id)
        .unwrap_or_else(|| "mod".into());
    let ppf = out_dir.join(format!("{id}.ppf"));
    let image = out_dir.join(format!("{id}.bin"));
    let args = patch.patcher_args(
        &disc.display().to_string(),
        &ppf.display().to_string(),
        &image.display().to_string(),
    );
    let patcher = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("legaia-patcher")))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("legaia-patcher"));
    if print {
        let quote = |a: &str| {
            if a.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_./,=:".contains(c))
            {
                a.to_string()
            } else {
                format!("'{}'", a.replace('\'', "'\\''"))
            }
        };
        let line: Vec<String> = args.iter().map(|a| quote(a)).collect();
        println!(
            "{} {}",
            quote(&patcher.display().to_string()),
            line.join(" ")
        );
        return Ok(());
    }
    let status = std::process::Command::new(&patcher)
        .args(&args)
        .status()
        .with_context(|| {
            format!(
                "running {} (build it with `cargo build --release -p legaia-patcher`)",
                patcher.display()
            )
        })?;
    ensure!(status.success(), "the patcher failed");
    println!(
        "patched image: {}\nplay it with the pack: legaia-engine play-window --disc {} --expansion {}",
        image.display(),
        image.display(),
        project.display()
    );
    Ok(())
}

fn run_cmd(project: &Path, disc: &Path, frames: u32, branches: usize, json: bool) -> Result<()> {
    let built = load_and_build(project, Some(disc))?;
    if !built.ok(false) {
        report(project, &built, json);
        bail!(
            "{} does not build against this disc; fix the errors first",
            project.display()
        );
    }
    let pack = Arc::new(built.pack.clone().expect("ok"));
    let cache = project
        .is_dir()
        .then(|| project.join("build").join("party-cache"));
    let report =
        legaia_mod_sdk::run::run_pack(pack.clone(), disc, frames, branches, cache.as_deref())?;
    let checks = &report.checks;
    let failed = checks.iter().filter(|c| !c.ok).count();
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "pack": pack.manifest.id,
                "failed": failed,
                "checks": checks,
                "coverage": report.coverage,
            }))?
        );
    } else {
        for c in checks {
            println!(
                "{} {}: {}",
                if c.ok { "ok  " } else { "FAIL" },
                c.what,
                c.detail
            );
        }
        println!("coverage: {}", report.coverage.line());
        println!(
            "{}: {} check(s), {failed} failed",
            project.display(),
            checks.len()
        );
    }
    ensure!(failed == 0, "{failed} check(s) failed");
    Ok(())
}

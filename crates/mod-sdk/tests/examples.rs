//! The committed example mods build clean, the templates are those
//! examples, the sample pack round-trips through unpack and build, and a
//! broken project's diagnostics land on the right lines. With
//! `LEGAIA_DISC_BIN` set, the examples also resolve against the disc and
//! run headless in the engine.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use legaia_expansion_format::{ExpansionPack, PackFiles, read_dir_files};
use legaia_mod_sdk::build::build;
use legaia_mod_sdk::diag::Diagnostic;
use legaia_mod_sdk::project::Project;
use legaia_mod_sdk::{templates, unpack};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

const EXAMPLES: &[&str] = &["harbor-quest", "delilas-road", "hard-mode"];

fn example(name: &str) -> Project {
    Project::open(&repo().join("packs/examples").join(name)).expect("example opens")
}

fn show(d: &[Diagnostic]) -> String {
    d.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_example_builds_without_errors_or_warnings() {
    for name in EXAMPLES {
        let out = build(&example(name), None);
        // Every warning is a defect (a missing cover included).
        assert!(
            out.pack.is_some() && out.diagnostics.is_empty(),
            "{name}:\n{}",
            show(&out.diagnostics)
        );
        let pack = out.pack.expect("built");
        // What the build wrote parses back to the pack it built.
        assert_eq!(
            ExpansionPack::from_files(&out.files).expect("built files parse"),
            pack
        );
        // No script reaches the bundle.
        assert!(
            out.files
                .keys()
                .all(|p| !p.ends_with(".event") && p != "mod.toml")
        );
    }
}

#[test]
fn the_harbor_events_compile_into_the_pack() {
    let out = build(&example("harbor-quest"), None);
    let pack = out.pack.expect("built");
    assert_eq!(pack.cutscenes.cutscenes.len(), 5);
    let map = &pack.maps["harbor"];
    let master = map.npcs.iter().find(|n| n.id == "harbor_master").unwrap();
    assert_eq!(master.cutscene.as_deref(), Some("harbor_master_talk"));
    assert_eq!(map.triggers.len(), 2, "the ambush and the boat");
    assert_eq!(
        pack.quests
            .quest("harbor_bell")
            .unwrap()
            .complete_cutscene
            .as_deref(),
        Some("harbor_reward")
    );
    assert!(pack.dialog.lines.contains_key("harbor_master_talk_1"));
}

#[test]
fn the_party_example_declares_its_disc_patch() {
    let p = example("delilas-road");
    let d = p.config.disc_patch.expect("a disc patch");
    assert!(d.check().is_empty());
    let args = d
        .patcher_args("disc.bin", "out/x.ppf", "out/x.bin")
        .join(" ");
    assert!(args.contains("--delilas-party gi,lu,che"), "{args}");
}

#[test]
fn each_template_is_its_example() {
    for (tname, dir) in [
        ("event", "harbor-quest"),
        ("party", "delilas-road"),
        ("tuning", "hard-mode"),
    ] {
        let t = templates::template(tname).expect("template");
        let on_disk = read_dir_files(&repo().join("packs/examples").join(dir)).unwrap();
        let on_disk: Vec<&String> = on_disk
            .keys()
            .filter(|p| !p.starts_with("build/") && !p.starts_with("schema/"))
            .collect();
        let mut compiled: Vec<&str> = t
            .files
            .iter()
            .map(|(p, _)| *p)
            .chain(t.assets.iter().map(|(p, _)| *p))
            .collect();
        compiled.sort_unstable();
        assert_eq!(
            on_disk.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            compiled,
            "template `{tname}` lists every file of packs/examples/{dir}"
        );
        // Each carries its cover, and the cover is the example's.
        let cover = repo()
            .join("packs/examples")
            .join(dir)
            .join("assets/cover.png");
        assert_eq!(
            t.assets,
            &[("assets/cover.png", &std::fs::read(cover).unwrap()[..])]
        );
    }
    // A minimal project builds.
    let t = templates::template("minimal").unwrap();
    let files: PackFiles = t
        .files
        .iter()
        .map(|(p, s)| {
            (
                p.to_string(),
                templates::instantiate(p, s, "fresh", "Fresh").into_bytes(),
            )
        })
        .collect();
    let out = build(&Project::from_files(files), None);
    assert!(!out.has_errors(), "{}", show(&out.diagnostics));
    assert_eq!(out.pack.unwrap().manifest.id, "fresh");
}

#[test]
fn the_sample_pack_unpacks_to_script_and_builds_back_the_same() {
    let files: PackFiles = read_dir_files(&repo().join("packs/sample"))
        .unwrap()
        .into_iter()
        .filter(|(p, _)| legaia_expansion_format::is_known_path(p))
        .collect();
    let original = ExpansionPack::from_files(&files).unwrap();
    let u = unpack::unpack(files, true).unwrap();
    assert!(u.kept.is_empty(), "kept as TOML: {:?}", u.kept);
    assert!(!u.files.contains_key("cutscenes.toml"));
    assert!(u.files.contains_key(unpack::UNPACKED_EVENTS));
    let out = build(&Project::from_files(u.files), None);
    assert!(!out.has_errors(), "{}", show(&out.diagnostics));
    assert_eq!(out.pack.unwrap(), original);
}

#[test]
fn diagnostics_land_on_the_line_that_wrote_them() {
    let mut files = PackFiles::new();
    files.insert(
        "pack.toml".into(),
        b"id = \"t\"\nname = \"T\"\nversion = \"0.1.0\"\nauthors = [\"a\"]\ndescription = \"d\"\nlicense = \"MIT\"\n".to_vec(),
    );
    files.insert(
        "quests.toml".into(),
        b"[[quests]]\nid = \"q\"\ntitle = \"Q\"\n\n[[quests]]\nid = \"r\"\ngiver = \"nobody\"\nobjectives = [{ kind = \"defeat_formation\", formation = \"missing\" }]\n"
            .to_vec(),
    );
    files.insert(
        "events/a.event".into(),
        b"cutscene c {\n    say hello_line\n    battle nowhere\n}\n".to_vec(),
    );
    let out = build(&Project::from_files(files.clone()), None);
    let find = |needle: &str| {
        out.diagnostics
            .iter()
            .find(|d| d.message.contains(needle) || d.field.contains(needle))
            .unwrap_or_else(|| panic!("no `{needle}` in\n{}", show(&out.diagnostics)))
    };
    let d = find("missing");
    assert_eq!((d.file.as_str(), d.line), ("quests.toml", Some(8)));
    let d = find("nowhere");
    assert_eq!((d.file.as_str(), d.line), ("events/a.event", Some(3)));
    let d = find("hello_line");
    assert_eq!((d.file.as_str(), d.line), ("events/a.event", Some(2)));

    // A parse error names its own file and line.
    files.insert(
        "battle.toml".into(),
        b"[monsters.x]\nbase = 1\nhp = \n".to_vec(),
    );
    let out = build(&Project::from_files(files.clone()), None);
    let d = out
        .diagnostics
        .iter()
        .find(|d| d.file == "battle.toml")
        .unwrap_or_else(|| panic!("{}", show(&out.diagnostics)));
    assert_eq!(d.line, Some(3), "{d}");
    // A script error stops the build at its line.
    files.remove("battle.toml");
    files.insert(
        "events/a.event".into(),
        b"cutscene c {\n    wiat 10\n}\n".to_vec(),
    );
    let out = build(&Project::from_files(files), None);
    assert!(out.pack.is_none());
    assert_eq!(
        out.diagnostics[0].to_string().split(": ").next(),
        Some("events/a.event:2")
    );
}

// ---------------------------------------------------------------------
// Disc-gated.

fn disc() -> Option<PathBuf> {
    match std::env::var_os("LEGAIA_DISC_BIN") {
        Some(d) => Some(PathBuf::from(d)),
        None => {
            eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
            None
        }
    }
}

#[test]
fn every_example_resolves_against_the_disc() {
    let Some(disc) = disc() else { return };
    let cat = legaia_mod_sdk::run::disc_resolver(&disc).expect("disc opens");
    for name in EXAMPLES {
        let out = build(&example(name), Some(&cat));
        assert!(
            out.pack.is_some() && out.diagnostics.is_empty(),
            "{name}:\n{}",
            show(&out.diagnostics)
        );
    }
}

#[test]
fn every_example_runs_headless_in_the_engine() {
    let Some(disc) = disc() else { return };
    for name in ["delilas-road", "hard-mode"] {
        let pack = Arc::new(build(&example(name), None).pack.expect("built"));
        let checks = legaia_mod_sdk::run::run_pack(pack, &disc, 3600, 32, None)
            .expect("run")
            .checks;
        assert!(checks.iter().all(|c| c.ok), "{name}: {checks:#?}");
    }
    let out = build(&example("harbor-quest"), None);
    let pack = Arc::new(out.pack.expect("built"));
    let report = legaia_mod_sdk::run::run_pack(pack, &disc, 3600, 32, None).expect("run");
    let checks = report.checks;
    let failed: Vec<String> = checks
        .iter()
        .filter(|c| !c.ok)
        .map(|c| format!("{}: {}", c.what, c.detail))
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
    let detail = |id: &str| {
        checks
            .iter()
            .find(|c| c.what == format!("cutscene {id}"))
            .map(|c| c.detail.clone())
            .unwrap_or_default()
    };
    // The boat's warp lands in Rim Elm; the ambush ends in its fight.
    assert!(
        detail("boat_home").ends_with("then in scene town01"),
        "{checks:#?}"
    );
    assert!(
        detail("dock_ambush").ends_with("then in a battle"),
        "{checks:#?}"
    );
    // Every cutscene was played, and each menu down every option: the
    // harbour master's refusal and the boat's "No." are branches of their
    // own.
    assert_eq!(
        checks
            .iter()
            .filter(|c| c.what.starts_with("cutscene ") && !c.what.contains('['))
            .count(),
        5,
        "{checks:#?}"
    );
    assert!(
        detail("boat_home [2]").ends_with("stays on map harbor"),
        "{checks:#?}"
    );
    assert!(
        detail("harbor_master_talk [2]").contains("(options 2)"),
        "{checks:#?}"
    );
    let c = &report.coverage;
    assert_eq!((c.cutscenes, c.branching), (5, 2), "{c:?}");
    assert_eq!(
        (c.branches, c.menus, c.options, c.unwalked),
        (7, 2, 4, 0),
        "{c:?}"
    );
}

#[test]
fn the_guide_carries_the_generated_reference_and_agent_rules() {
    let guide = std::fs::read_to_string(repo().join("docs/guides/modding-sdk.md")).unwrap();
    let between = |a: &str, b: &str| {
        let s = guide.find(a).expect(a) + a.len();
        let e = guide.find(b).expect(b);
        guide[s..e].trim().to_string()
    };
    assert_eq!(
        between("<!-- events:begin -->", "<!-- events:end -->"),
        legaia_mod_sdk::reference::events_markdown().trim(),
        "regenerate the table with `legaia-mod reference events`"
    );
    let agents = templates::AGENTS_MD.split_once("\n\n").unwrap().1.trim();
    assert_eq!(
        between("<!-- agents:begin -->", "<!-- agents:end -->"),
        agents,
        "the guide's agent rules are templates::AGENTS_MD"
    );
}

/// Disc-gated: the native party pass carries the voices `patch-disc` does.
/// The XA files it rewrites come back as the overlay; the battle grunt bank
/// (XA30, channel 0 = Vahn's slot) staged through it is no longer Vahn's
/// retail grunt; and the second boot reads the pass from the cache.
#[test]
fn the_party_pass_carries_the_sibling_voices_and_caches() {
    let Some(disc) = disc() else { return };
    let party = example("delilas-road");
    let party = build(&party, None).pack.expect("built").party;
    let image = std::fs::read(&disc).unwrap();
    let cache = std::env::temp_dir().join(format!("legaia-mod-party-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cache);
    let pc = legaia_engine_session::party_override::PartyCache {
        root: cache.clone(),
    };
    let t = std::time::Instant::now();
    let (boot, cached) = pc.get_or_apply(image.clone(), &party).expect("the pass");
    let first = t.elapsed();
    assert!(!cached);
    for f in ["XA30.XA", "XA21.XA"] {
        assert!(
            boot.xa.file(f).is_some(),
            "{f} rewritten: {:?}",
            boot.xa.files.keys()
        );
    }
    let retail =
        legaia_engine_session::native::read_battle_xa_clip_bank(&disc).expect("retail bank");
    let swapped =
        legaia_engine_session::native::read_battle_xa_clip_bank_with(&disc, Some(&boot.xa))
            .expect("party bank");
    let pcm = |b: &legaia_engine_audio::XaClipBank| b.clip(0x1D, 0).map(|c| c.pcm.clone());
    assert_ne!(
        pcm(&retail),
        pcm(&swapped),
        "Vahn's XA30 grunt slot carries the sibling's"
    );
    let t = std::time::Instant::now();
    let (again, cached) = pc.get_or_apply(image, &party).expect("cached");
    assert!(cached, "the second boot reads the cache");
    assert_eq!(again.prot, boot.prot);
    assert_eq!(again.xa, boot.xa);
    eprintln!("party pass: {first:?} first, {:?} cached", t.elapsed());
    let _ = std::fs::remove_dir_all(&cache);
}

/// `validate --with`: a pack that overrides the sample pack's `chitei2`
/// encounters under no shared id is refused beside it, the error placed on
/// its own `battle.toml`; requiring the sample turns it into an override.
#[test]
fn a_set_check_finds_a_clash_by_target() {
    let sample = read_dir_files(&repo().join("packs/sample")).expect("sample reads");
    let pack = |requires: &str| {
        let mut f = PackFiles::new();
        f.insert(
            "pack.toml".into(),
            format!("id = \"cave\"\nname = \"Cave\"\nversion = \"1.0.0\"\n{requires}").into_bytes(),
        );
        f.insert(
            "battle.toml".into(),
            b"[[encounters]]\nscene = \"chitei2\"\nretail_weight = 1\nformations = []\n".to_vec(),
        );
        f
    };
    let d = legaia_mod_sdk::build::check_set(&pack(""), vec![sample.clone()]);
    let clash = d
        .iter()
        .find(|d| d.message.contains("the encounters of scene \"chitei2\""))
        .unwrap_or_else(|| panic!("{}", show(&d)));
    assert!(clash.is_error() && clash.file == "battle.toml", "{clash}");
    let d = legaia_mod_sdk::build::check_set(&pack("requires = [\"sample\"]\n"), vec![sample]);
    assert!(d.iter().all(|d| !d.is_error()), "{}", show(&d));
    assert!(
        d.iter().any(|d| d
            .message
            .contains("cave (battle.toml [[encounters]]) replaces sample")),
        "{}",
        show(&d)
    );
}

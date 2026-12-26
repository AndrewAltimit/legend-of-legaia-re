//! Building a project: compile its event scripts, apply their hooks, check
//! the result with the pack validator, and put every problem back on the
//! file and line it was written on.

use std::collections::BTreeSet;

use legaia_expansion_format::map::{EnterCutscene, MapEvent, TriggerZone};
use legaia_expansion_format::refs::DiscResolver;
use legaia_expansion_format::validate::{self, Severity as VSeverity};
use legaia_expansion_format::{ExpansionPack, PackFiles};

use crate::diag::{Diagnostic, Severity, toml_position};
use crate::event::{Compiled, HookKind, Origin, compile};
use crate::locate::locate;
use crate::project::{Project, first_line};

/// What a build produced.
#[derive(Debug, Clone, Default)]
pub struct BuildOutput {
    /// The built pack tree (only the layout's files), when the build got
    /// as far as one.
    pub files: PackFiles,
    /// The parsed, merged pack.
    pub pack: Option<ExpansionPack>,
    /// Every problem, errors first in file order.
    pub diagnostics: Vec<Diagnostic>,
}

impl BuildOutput {
    /// Whether the build has errors.
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }

    /// Whether the pack built and has no errors (with `strict`, no
    /// warnings either).
    pub fn ok(&self, strict: bool) -> bool {
        self.pack.is_some() && !self.has_errors() && !(strict && !self.diagnostics.is_empty())
    }
}

/// A field path of a built file and the source line that wrote it.
type OriginMap = Vec<(String, String, Origin)>;

/// Build `project`. `resolver` checks every disc coordinate against a real
/// disc; without one coordinates are range-checked only.
pub fn build(project: &Project, resolver: Option<&dyn DiscResolver>) -> BuildOutput {
    let mut out = BuildOutput {
        diagnostics: project.notes.clone(),
        ..Default::default()
    };
    let mut compiled = Compiled::default();
    for (path, text) in &project.events {
        for e in compile(path, text, &mut compiled) {
            out.diagnostics.push(Diagnostic::error(
                e.origin.file,
                Some(e.origin.line),
                e.message,
            ));
        }
    }
    let src = &project.pack;
    if !parse_each(src, &mut out.diagnostics) || out.has_errors() {
        sort(&mut out.diagnostics);
        return out;
    }
    let mut pack = match ExpansionPack::from_files(src) {
        Ok(p) => p,
        Err(e) => {
            out.diagnostics
                .push(Diagnostic::error("pack.toml", None, format!("{e:#}")));
            return out;
        }
    };
    let mut origins: OriginMap = compiled.origins.clone();
    let mut touched = BTreeSet::new();
    merge(&mut pack, &compiled, &mut touched, &mut out.diagnostics);
    apply_hooks(
        &mut pack,
        &compiled,
        &mut touched,
        &mut origins,
        &mut out.diagnostics,
    );
    if out.has_errors() {
        sort(&mut out.diagnostics);
        return out;
    }
    let mut files = src.clone();
    match pack.to_files() {
        Ok(generated) => {
            for path in &touched {
                if let Some(bytes) = generated.get(path) {
                    files.insert(path.clone(), bytes.clone());
                }
            }
        }
        Err(e) => {
            out.diagnostics.push(Diagnostic::error(
                "pack.toml",
                None,
                format!("the merged pack does not serialise: {e:#}"),
            ));
            return out;
        }
    }
    for issue in validate::validate_files(&files, resolver) {
        out.diagnostics.push(place(&issue, src, &origins));
    }
    sort(&mut out.diagnostics);
    out.files = files;
    out.pack = Some(pack);
    out
}

fn sort(d: &mut [Diagnostic]) {
    d.sort_by_key(|x| (!x.is_error(), x.file.clone(), x.line.unwrap_or(0)));
}

/// Parse every TOML file on its own beside `pack.toml`, so a parse error
/// names its own file and line. Returns whether all of them parse.
fn parse_each(src: &PackFiles, diags: &mut Vec<Diagnostic>) -> bool {
    let Some(manifest) = src.get("pack.toml") else {
        diags.push(Diagnostic::error(
            "pack.toml",
            None,
            "pack.toml is missing: every pack starts with one (`legaia-mod new` writes it)",
        ));
        return false;
    };
    let one = |path: &str| {
        let mut f = PackFiles::new();
        f.insert("pack.toml".into(), manifest.clone());
        if path != "pack.toml" {
            f.insert(path.into(), src[path].clone());
        }
        ExpansionPack::from_files(&f)
    };
    let report = |path: &str, e: anyhow::Error, diags: &mut Vec<Diagnostic>| {
        let msg = format!("{e:#}");
        let mut d = Diagnostic::error(path, None, first_line(&msg));
        if let Some((l, c)) = toml_position(&msg) {
            d.line = Some(l);
            d.column = Some(c);
        } else {
            d.message = msg;
        }
        diags.push(d);
    };
    if let Err(e) = one("pack.toml") {
        report("pack.toml", e, diags);
        return false;
    }
    let mut ok = true;
    for path in src
        .keys()
        .filter(|p| p.ends_with(".toml") && *p != "pack.toml")
    {
        if let Err(e) = one(path) {
            report(path, e, diags);
            ok = false;
        }
    }
    ok
}

fn merge(
    pack: &mut ExpansionPack,
    c: &Compiled,
    touched: &mut BTreeSet<String>,
    diags: &mut Vec<Diagnostic>,
) {
    let origin_of = |path: &str, field: String| {
        c.origins
            .iter()
            .find(|(p, f, _)| p == path && *f == field)
            .map(|(_, _, o)| o.clone())
    };
    for (id, def) in &c.cutscenes {
        if pack.cutscenes.cutscenes.contains_key(id) {
            let o = origin_of("cutscenes.toml", format!("cutscenes.{id}"));
            diags.push(at(
                o,
                format!("cutscene `{id}` is also defined in cutscenes.toml; one of them has to go"),
            ));
            continue;
        }
        pack.cutscenes.cutscenes.insert(id.clone(), def.clone());
        touched.insert("cutscenes.toml".into());
    }
    for (id, line) in &c.lines {
        if pack.dialog.lines.contains_key(id) {
            let o = origin_of("dialog.toml", format!("lines.{id}"));
            diags.push(at(
                o,
                format!(
                    "the generated line `{id}` is also a dialog.toml line; name this one with `id=`"
                ),
            ));
            continue;
        }
        pack.dialog.lines.insert(id.clone(), line.clone());
        touched.insert("dialog.toml".into());
    }
}

fn at(o: Option<Origin>, message: String) -> Diagnostic {
    match o {
        Some(o) => Diagnostic::error(o.file, Some(o.line), message),
        None => Diagnostic::error("events", None, message),
    }
}

fn apply_hooks(
    pack: &mut ExpansionPack,
    c: &Compiled,
    touched: &mut BTreeSet<String>,
    origins: &mut OriginMap,
    diags: &mut Vec<Diagnostic>,
) {
    for h in &c.hooks {
        let err = |m: String| Diagnostic::error(h.origin.file.clone(), Some(h.origin.line), m);
        let cs = h.cutscene.clone();
        match &h.kind {
            HookKind::Talk { npc } => {
                let found = pack.maps.iter_mut().find_map(|(mid, m)| {
                    m.npcs
                        .iter_mut()
                        .enumerate()
                        .find(|(_, n)| n.id == *npc)
                        .map(|(i, n)| (mid.clone(), i, n))
                });
                let Some((mid, i, n)) = found else {
                    diags.push(err(format!("`on talk {npc}`: no map has an NPC `{npc}`")));
                    continue;
                };
                if let Some(other) = &n.cutscene
                    && *other != cs
                {
                    diags.push(err(format!(
                        "NPC `{npc}` already plays cutscene `{other}` (maps/{mid}.toml); an NPC plays one"
                    )));
                    continue;
                }
                n.cutscene = Some(cs);
                let path = format!("maps/{mid}.toml");
                origins.push((
                    path.clone(),
                    format!("npcs[{i}].cutscene"),
                    h.origin.clone(),
                ));
                touched.insert(path);
            }
            HookKind::Arrive {
                map,
                repeat,
                requires,
            } => {
                let Some(m) = pack.maps.get_mut(map) else {
                    diags.push(err(format!("`on arrive`: no map `{map}` in this pack")));
                    continue;
                };
                let i = m.enter_cutscenes.len();
                m.enter_cutscenes.push(EnterCutscene {
                    cutscene: cs,
                    requires: requires.clone(),
                    repeat: *repeat,
                });
                let path = format!("maps/{map}.toml");
                origins.push((
                    path.clone(),
                    format!("enter_cutscenes[{i}]"),
                    h.origin.clone(),
                ));
                touched.insert(path);
            }
            HookKind::Zone {
                map,
                id,
                rect,
                once,
                press,
                requires,
            } => {
                let Some(m) = pack.maps.get_mut(map) else {
                    diags.push(err(format!("`on zone`: no map `{map}` in this pack")));
                    continue;
                };
                let i = m.triggers.len();
                m.triggers.push(TriggerZone {
                    id: id.clone(),
                    rect: *rect,
                    event: MapEvent::Cutscene { cutscene: cs },
                    once: *once,
                    press: *press,
                    idle: false,
                    requires: requires.clone(),
                });
                let path = format!("maps/{map}.toml");
                origins.push((path.clone(), format!("triggers[{i}]"), h.origin.clone()));
                touched.insert(path);
            }
            HookKind::QuestStart { quest } | HookKind::QuestComplete { quest } => {
                let start = matches!(h.kind, HookKind::QuestStart { .. });
                let Some((i, q)) = pack
                    .quests
                    .quests
                    .iter_mut()
                    .enumerate()
                    .find(|(_, q)| q.id == *quest)
                else {
                    diags.push(err(format!("no quests.toml quest `{quest}`")));
                    continue;
                };
                let (slot, key) = if start {
                    (&mut q.start_cutscene, "start_cutscene")
                } else {
                    (&mut q.complete_cutscene, "complete_cutscene")
                };
                if let Some(other) = slot
                    && *other != cs
                {
                    diags.push(err(format!(
                        "quest `{quest}` already has {key} `{other}`; a quest plays one"
                    )));
                    continue;
                }
                *slot = Some(cs);
                origins.push((
                    "quests.toml".into(),
                    format!("quests[{i}].{key}"),
                    h.origin.clone(),
                ));
                touched.insert("quests.toml".into());
            }
        }
    }
}

/// Whether `field` is `prefix` or lies under it.
fn under(field: &str, prefix: &str) -> bool {
    field == prefix
        || field
            .strip_prefix(prefix)
            .is_some_and(|r| r.starts_with('.') || r.starts_with('['))
}

/// A validator issue placed on its source: the script line that wrote the
/// field, else the TOML line, else the file.
fn place(issue: &validate::Issue, src: &PackFiles, origins: &OriginMap) -> Diagnostic {
    let severity = match issue.severity {
        VSeverity::Error => Severity::Error,
        VSeverity::Warning => Severity::Warning,
    };
    let mut d = Diagnostic {
        severity,
        file: issue.path.clone(),
        line: None,
        column: None,
        field: issue.field.clone(),
        message: issue.message.clone(),
    };
    if !issue.field.is_empty() {
        let best = origins
            .iter()
            .filter(|(p, f, _)| *p == issue.path && under(&issue.field, f))
            .max_by_key(|(_, f, _)| f.len());
        if let Some((_, _, o)) = best {
            d.file = o.file.clone();
            d.line = Some(o.line);
            return d;
        }
        if let Some(text) = src
            .get(&issue.path)
            .and_then(|b| std::str::from_utf8(b).ok())
            && let Some((l, c)) = locate(text, &issue.field)
        {
            d.line = Some(l);
            d.column = Some(c);
        }
    } else if let Some((l, c)) = toml_position(&issue.message) {
        d.line = Some(l);
        d.column = Some(c);
    }
    d
}

/// Check a built pack beside other packs it is meant to play with
/// (`legaia-mod validate --with`): [`legaia_expansion_format::stack::compose`]
/// over the set, the built pack listed first. A problem that refuses the
/// set is an error, an override it plays with a warning. A clash that
/// involves the built pack is placed on its own file; the rest on `pack
/// set`.
pub fn check_set(own: &PackFiles, others: Vec<PackFiles>) -> Vec<Diagnostic> {
    use legaia_expansion_format::stack::{ClashOutcome, compose};
    let own_id = ExpansionPack::from_files(own)
        .map(|p| p.manifest.id)
        .unwrap_or_default();
    let mut set = vec![own.clone()];
    set.extend(others);
    let report = match compose(set) {
        Ok((_, r)) | Err(r) => r,
    };
    let mut out = Vec::new();
    let mut worded = BTreeSet::new();
    for c in &report.clashes {
        let line = c.line();
        worded.insert(line.clone());
        let file = if c.later == own_id {
            c.later_file.clone()
        } else if c.earlier == own_id {
            c.earlier_file.clone()
        } else {
            "pack set".to_string()
        };
        out.push(match c.outcome {
            ClashOutcome::Refused => Diagnostic::error(file, None, line),
            _ => Diagnostic::warning(file, None, line),
        });
    }
    for e in report.errors.iter().filter(|e| !worded.contains(*e)) {
        out.push(Diagnostic::error("pack set", None, e.clone()));
    }
    for w in report.warnings.iter().filter(|w| !worded.contains(*w)) {
        out.push(Diagnostic::warning("pack set", None, w.clone()));
    }
    out
}

//! Pack validation: id syntax, cross-references, and the no-Sony-bytes
//! rule.
//!
//! [`validate`] runs over a parsed [`ExpansionPack`]; [`validate_files`]
//! runs over the raw file tree first (layout, file names, parse errors) and
//! then over the parsed pack. Both return every issue found rather than
//! stopping at the first, so the workbench can list them all.
//!
//! # How a section adds its checks
//!
//! Each content section implements [`SectionRules`]. Validation runs in two
//! passes over every section: [`SectionRules::declare`] registers the
//! content ids the section defines ([`Checker::declare`]), then
//! [`SectionRules::check`] checks its fields and names what it references
//! ([`Checker::reference`] for pack content, [`Checker::disc_ref`] for disc
//! coordinates). References resolve after both passes, so a quest may name a
//! boss defined in `battle.toml` regardless of section order.
//!
//! The empty `impl SectionRules` lines at the bottom of this file are
//! placeholders: a section that grows checks moves its impl into its own
//! module and deletes the line here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::manifest::{
    MAX_COVER_LEN, MAX_SHORT_NAME_LEN, MIN_SCHEMA_VERSION, PackDep, SCHEMA_VERSION, SUPPORTED_DISC,
    dep_id, is_valid_content_id, is_valid_pack_id, is_valid_semver,
};
use crate::refs::{DiscRef, DiscResolver};
use crate::{ExpansionPack, PackFiles};

/// How bad an issue is. An `Error` stops the engine loading the pack; a
/// `Warning` does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
}

/// One validation finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub severity: Severity,
    /// The pack file the issue is in (`pack.toml`, `assets/hero.png`).
    pub path: String,
    /// Where in that file, as a dotted field path (`monsters.boss.hp`);
    /// empty when the issue is about the whole file.
    pub field: String,
    pub message: String,
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sev = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        if self.field.is_empty() {
            write!(f, "{sev}: {}: {}", self.path, self.message)
        } else {
            write!(f, "{sev}: {} [{}]: {}", self.path, self.field, self.message)
        }
    }
}

/// Does `issues` contain an error.
pub fn has_errors(issues: &[Issue]) -> bool {
    issues.iter().any(|i| i.severity == Severity::Error)
}

/// The checks a content section contributes. Both passes default to
/// nothing.
pub trait SectionRules {
    /// Pass 1: register the content ids this section defines.
    fn declare(&self, _cx: &mut Checker<'_>) {}
    /// Pass 2: check the section's own fields and record its references.
    fn check(&self, _cx: &mut Checker<'_>) {}
}

/// A content reference waiting for every section's declarations.
struct PendingRef {
    kind: &'static str,
    id: String,
    path: String,
    field: String,
}

/// The validation context a section's rules write into. It knows which file
/// is being checked, so a section reports by field only.
pub struct Checker<'a> {
    pack: &'a ExpansionPack,
    file: String,
    found: Found,
}

/// What the rules have written so far.
#[derive(Default)]
struct Found {
    issues: Vec<Issue>,
    /// kind -> local id -> the file that declared it.
    declared: BTreeMap<&'static str, BTreeMap<String, String>>,
    pending: Vec<PendingRef>,
    disc_refs: Vec<(String, String, DiscRef)>,
    /// `(file, field, scene, mesh index)`: geometry-pack indices to check
    /// against the scene's pack once a resolver is supplied.
    geometry_refs: Vec<(String, String, String, u16)>,
    /// Every declaration and reference as `(kind, id, file, field)`, kept
    /// for [`declarations_and_references`].
    trace: Vec<(&'static str, String, String, String)>,
    /// `(file, field, scene, stage index)`: battle stages to check against
    /// the block's stage streams once a resolver is supplied.
    stage_refs: Vec<(String, String, String, u8)>,
}

impl<'a> Checker<'a> {
    fn new(pack: &'a ExpansionPack) -> Self {
        Self {
            pack,
            file: String::new(),
            found: Found::default(),
        }
    }

    /// The pack under validation.
    pub fn pack(&self) -> &'a ExpansionPack {
        self.pack
    }

    /// The file currently being checked.
    pub fn file(&self) -> &str {
        &self.file
    }

    fn push(&mut self, severity: Severity, path: &str, field: &str, message: String) {
        self.found.issues.push(Issue {
            severity,
            path: path.to_string(),
            field: field.to_string(),
            message,
        });
    }

    /// Report an error at `field` of the current file.
    pub fn error(&mut self, field: &str, message: impl Into<String>) {
        let file = self.file.clone();
        self.push(Severity::Error, &file, field, message.into());
    }

    /// Report a warning at `field` of the current file.
    pub fn warning(&mut self, field: &str, message: impl Into<String>) {
        let file = self.file.clone();
        self.push(Severity::Warning, &file, field, message.into());
    }

    /// The pack-qualified form of a local content id (`sample:tower`).
    pub fn qualified(&self, id: &str) -> String {
        format!("{}:{id}", self.pack.manifest.id)
    }

    /// Register content id `id` of `kind` (`monster`, `quest`, `card`, ...)
    /// as defined at `field`. Checks the id's syntax and that no other
    /// definition of the same kind uses it. Declared ids are local; the
    /// pack id is their namespace.
    pub fn declare(&mut self, kind: &'static str, id: &str, field: &str) {
        self.found
            .trace
            .push((kind, id.to_string(), self.file.clone(), field.to_string()));
        if id.contains(':') {
            self.error(
                field,
                format!(
                    "{kind} id {id:?} is pack-qualified; define it unqualified (the pack id namespaces it)"
                ),
            );
            return;
        }
        if !is_valid_content_id(id) {
            self.error(
                field,
                format!("{kind} id {id:?} is not [a-z0-9_], at most 48 characters"),
            );
            return;
        }
        let file = self.file.clone();
        match self
            .found
            .declared
            .entry(kind)
            .or_default()
            .entry(id.to_string())
        {
            std::collections::btree_map::Entry::Occupied(prev) => {
                let prev = prev.get().clone();
                self.error(
                    field,
                    format!("{kind} id {id:?} is already defined in {prev}"),
                );
            }
            std::collections::btree_map::Entry::Vacant(v) => {
                v.insert(file);
            }
        }
    }

    /// Record that `field` names content `id` of `kind`. A bare id (or one
    /// qualified with this pack's own id) must be declared somewhere in the
    /// pack; `other:id` must name a pack listed in `requires`, and is
    /// resolved by the engine once that pack is loaded.
    pub fn reference(&mut self, kind: &'static str, id: &str, field: &str) {
        self.found
            .trace
            .push((kind, id.to_string(), self.file.clone(), field.to_string()));
        self.found.pending.push(PendingRef {
            kind,
            id: id.to_string(),
            path: self.file.clone(),
            field: field.to_string(),
        });
    }

    /// Record a disc coordinate at `field`: range-checked now, and handed to
    /// a [`DiscResolver`] when one is supplied.
    pub fn disc_ref(&mut self, field: &str, r: &DiscRef) {
        if let Err(e) = r.check_range() {
            self.error(field, e);
        } else {
            self.found
                .disc_refs
                .push((self.file.clone(), field.to_string(), r.clone()));
        }
    }

    /// Record that `field` names mesh `index` of scene `scene`'s environment
    /// geometry pack: checked against the pack's length when the resolver
    /// knows it ([`DiscResolver::scene_geometry_len`]).
    pub fn geometry_index(&mut self, field: &str, scene: &str, index: u16) {
        self.found.geometry_refs.push((
            self.file.clone(),
            field.to_string(),
            scene.to_string(),
            index,
        ));
    }

    /// Record that `field` names battle stage `index` of scene `scene`
    /// (`None` = the scene's own pick): checked against the block's stage
    /// streams when the resolver knows them
    /// ([`DiscResolver::battle_stage_count`]).
    pub fn battle_stage(&mut self, field: &str, scene: &str, index: Option<u8>) {
        self.found.stage_refs.push((
            self.file.clone(),
            field.to_string(),
            scene.to_string(),
            index.unwrap_or(0),
        ));
    }

    fn resolve_references(&mut self) {
        let own = self.pack.manifest.id.clone();
        let requires: BTreeSet<&str> = self
            .pack
            .manifest
            .requires
            .iter()
            .map(|r| dep_id(r))
            .collect();
        let pending = std::mem::take(&mut self.found.pending);
        for p in pending {
            let local = match p.id.split_once(':') {
                Some((pack, id)) if pack == own => id,
                Some((pack, _)) => {
                    if !requires.contains(pack) {
                        self.push(
                            Severity::Error,
                            &p.path,
                            &p.field,
                            format!(
                                "{} {:?} names pack {pack:?}, which is not in pack.toml `requires`",
                                p.kind, p.id
                            ),
                        );
                    }
                    continue;
                }
                None => p.id.as_str(),
            };
            let found = self
                .found
                .declared
                .get(p.kind)
                .is_some_and(|ids| ids.contains_key(local));
            if !found {
                self.push(
                    Severity::Error,
                    &p.path,
                    &p.field,
                    format!("{} {:?} is not defined in this pack", p.kind, p.id),
                );
            }
        }
    }

    fn resolve_disc(&mut self, resolver: &dyn DiscResolver) {
        let refs = std::mem::take(&mut self.found.disc_refs);
        for (path, field, r) in refs {
            if let Err(e) = resolver.resolve(&r) {
                self.push(Severity::Error, &path, &field, format!("{r}: {e}"));
            }
        }
        for (path, field, scene, index) in std::mem::take(&mut self.found.geometry_refs) {
            if let Some(len) = resolver.scene_geometry_len(&scene)
                && usize::from(index) >= len
            {
                self.push(
                    Severity::Error,
                    &path,
                    &field,
                    format!("scene `{scene}`'s geometry pack has {len} meshes; mesh {index} is past the last"),
                );
            }
        }
        // Resting placement needs the meshes' shapes, which only a disc
        // gives (warnings).
        for (name, def) in &self.pack.maps {
            let Some(base) = def.base.scene_name() else {
                continue;
            };
            let shapes =
                |m: &crate::map::PropMesh, r: [f32; 3], s: f32| resolver.mesh_shape(base, m, r, s);
            for issue in crate::map_rest::rest_issues(def, &shapes) {
                self.push(
                    Severity::Warning,
                    &format!("maps/{name}.toml"),
                    &issue.at,
                    issue.to_string(),
                );
            }
        }
        for (path, field, scene, index) in std::mem::take(&mut self.found.stage_refs) {
            match resolver.battle_stage_count(&scene) {
                Some(0) => self.push(
                    Severity::Error,
                    &path,
                    &field,
                    format!("scene `{scene}` carries no battle stage"),
                ),
                Some(n) if usize::from(index) >= n => self.push(
                    Severity::Error,
                    &path,
                    &field,
                    format!(
                        "scene `{scene}` carries {n} battle stages; index {index} is past the last"
                    ),
                ),
                _ => {}
            }
        }
    }
}

/// Validate a parsed pack with no disc: everything but disc-backed
/// resolution.
pub fn validate(pack: &ExpansionPack) -> Vec<Issue> {
    validate_with(pack, None)
}

/// Validate a parsed pack, resolving every [`DiscRef`] through `resolver`
/// when one is supplied.
pub fn validate_with(pack: &ExpansionPack, resolver: Option<&dyn DiscResolver>) -> Vec<Issue> {
    let mut job = ValidateJob::default();
    while job.step(pack, resolver) {}
    job.into_issues()
}

/// [`validate_with`] a part at a time, for a host whose frames share the
/// thread: the same checks in the same order.
#[derive(Default)]
pub(crate) struct ValidateJob {
    found: Found,
    /// Steps run: the pack as a whole, then its sections one by one, then
    /// what needs every one of them.
    at: usize,
}

impl ValidateJob {
    /// Run the next part, over the same pack every time. `true` while more is
    /// left.
    pub(crate) fn step(
        &mut self,
        pack: &ExpansionPack,
        resolver: Option<&dyn DiscResolver>,
    ) -> bool {
        let mut cx = Checker::new(pack);
        cx.found = std::mem::take(&mut self.found);
        let sections = sections(pack);
        match self.at {
            0 => {
                cx.file = "pack.toml".into();
                check_manifest(&mut cx);
                for (path, bytes) in &pack.assets {
                    check_asset(&mut cx, &format!("assets/{path}"), bytes);
                }
                check_asset_budget(&mut cx);
                check_ui_layout(&mut cx);
                for name in pack.maps.keys() {
                    cx.file = format!("maps/{name}.toml");
                    cx.declare("map", name, "");
                }
                for (file, rules) in &sections {
                    cx.file.clone_from(file);
                    rules.declare(&mut cx);
                }
            }
            n if n <= sections.len() => {
                let (file, rules) = &sections[n - 1];
                cx.file.clone_from(file);
                rules.check(&mut cx);
            }
            n if n == sections.len() + 1 => {
                cx.resolve_references();
                if let Some(resolver) = resolver {
                    cx.resolve_disc(resolver);
                }
            }
            // The progression lints over the reference model (warnings only).
            _ => cx.found.issues.extend(crate::flow::lint(pack)),
        }
        let last = self.at == sections.len() + 2;
        self.found = cx.found;
        self.at += 1;
        !last
    }

    /// What the parts run so far found.
    pub(crate) fn into_issues(self) -> Vec<Issue> {
        self.found.issues
    }
}

/// Every content id the section rules declare or reference, as `(kind,
/// id, file, field)`: what the validator resolves. The reference model
/// ([`crate::xref`]) is checked against it, so the two cannot drift apart.
pub fn declarations_and_references(
    pack: &ExpansionPack,
) -> Vec<(&'static str, String, String, String)> {
    let mut cx = Checker::new(pack);
    for name in pack.maps.keys() {
        cx.file = format!("maps/{name}.toml");
        cx.declare("map", name, "");
    }
    let sections = sections(pack);
    for (file, rules) in &sections {
        cx.file.clone_from(file);
        rules.declare(&mut cx);
    }
    for (file, rules) in &sections {
        cx.file.clone_from(file);
        rules.check(&mut cx);
    }
    cx.found.trace
}

/// Validate a raw pack tree: file layout and names, parsing, then
/// everything [`validate_with`] checks.
pub fn validate_files(files: &PackFiles, resolver: Option<&dyn DiscResolver>) -> Vec<Issue> {
    let mut issues = layout_issues(files);
    match ExpansionPack::from_files(files) {
        Ok(pack) => issues.extend(validate_with(&pack, resolver)),
        Err(e) => issues.push(Issue {
            severity: Severity::Error,
            path: "pack.toml".into(),
            field: String::new(),
            message: format!("{e:#}"),
        }),
    }
    issues
}

/// The names of a raw pack tree's files against the pack layout.
pub(crate) fn layout_issues(files: &PackFiles) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut issue = |severity, path: &str, message: String| {
        issues.push(Issue {
            severity,
            path: path.to_string(),
            field: String::new(),
            message,
        })
    };
    for path in files.keys() {
        if !crate::bundle::is_valid_path(path) {
            issue(Severity::Error, path, "not a valid pack path".into());
        } else if let Some(why) = disc_file_name(path) {
            issue(Severity::Error, path, why);
        } else if let Some(why) = code_file_name(path) {
            issue(Severity::Error, path, why);
        } else if !crate::is_known_path(path) {
            issue(
                Severity::Warning,
                path,
                "not part of the pack layout; the loader ignores it".into(),
            );
        }
    }
    issues
}

/// The checks that decide whether a pack tree may be trusted at all, run on
/// import before anything is parsed: every path well-formed and neither a
/// disc file nor a program, every asset an allowed type with that type's
/// signature and no disc bytes, and the size budgets. A pack that fails one
/// is refused outright; everything else [`validate_files`] reports is left
/// for the editor to fix.
pub fn trust_issues(files: &PackFiles) -> Vec<Issue> {
    let empty = ExpansionPack::default();
    let mut cx = Checker::new(&empty);
    let mut assets_total = 0usize;
    for (path, bytes) in files {
        let why = if !crate::bundle::is_valid_path(path) {
            Some("not a valid pack path".to_string())
        } else {
            disc_file_name(path).or_else(|| code_file_name(path))
        };
        if let Some(why) = why {
            cx.push(Severity::Error, path, "", why);
        } else if path.starts_with("assets/") {
            assets_total += bytes.len();
            check_asset(&mut cx, path, bytes);
        }
    }
    if assets_total > MAX_ASSETS_TOTAL {
        cx.push(
            Severity::Error,
            "assets/",
            "",
            format!("assets total {assets_total} bytes, over the {MAX_ASSETS_TOTAL}-byte budget"),
        );
    }
    cx.found.issues
}

fn sections(pack: &ExpansionPack) -> Vec<(String, &dyn SectionRules)> {
    let mut out: Vec<(String, &dyn SectionRules)> = vec![
        ("battle.toml".into(), &pack.battle),
        ("progression.toml".into(), &pack.progression),
        ("quests.toml".into(), &pack.quests),
        ("dialog.toml".into(), &pack.dialog),
        ("cards.toml".into(), &pack.cards),
        ("cutscenes.toml".into(), &pack.cutscenes),
        ("modes.toml".into(), &pack.modes),
        ("items.toml".into(), &pack.items),
        ("audio.toml".into(), &pack.audio),
        ("arts.toml".into(), &pack.arts),
        ("spells.toml".into(), &pack.spells),
        ("party.toml".into(), &pack.party),
    ];
    for (name, map) in &pack.maps {
        out.push((format!("maps/{name}.toml"), map));
    }
    out
}

fn check_manifest(cx: &mut Checker<'_>) {
    // Copy the `&'a` pack out so reading the manifest does not borrow `cx`.
    let pack = cx.pack;
    let m = &pack.manifest;
    if !is_valid_pack_id(&m.id) {
        cx.error(
            "id",
            format!(
                "pack id {:?} is not [a-z0-9_-], at most 48 characters",
                m.id
            ),
        );
    }
    if m.name.trim().is_empty() {
        cx.error("name", "the pack has no display name");
    }
    if !is_valid_semver(&m.version) {
        cx.error(
            "version",
            format!("version {:?} is not semver (MAJOR.MINOR.PATCH)", m.version),
        );
    }
    match m.schema {
        s if (MIN_SCHEMA_VERSION..=SCHEMA_VERSION).contains(&s) => {}
        s if s > SCHEMA_VERSION => cx.error(
            "schema",
            format!(
                "schema {s} is newer than this build reads ({SCHEMA_VERSION}); update the engine"
            ),
        ),
        s => cx.error("schema", format!("schema {s} is not supported")),
    }
    if m.schema < 2 {
        for (field, used) in [
            ("cover", m.cover.is_some()),
            ("min_engine", m.min_engine.is_some()),
        ] {
            if used {
                cx.warning(
                    field,
                    format!("`{field}` is a schema 2 key; set `schema = 2` so older engines refuse the pack instead of tripping on it"),
                );
            }
        }
    }
    if m.schema < 3 && m.short_name.is_some() {
        cx.warning(
            "short_name",
            "`short_name` is a schema 3 key; set `schema = 3` so older engines refuse the pack instead of tripping on it",
        );
    }
    if let Some(short) = &m.short_name {
        let n = short.trim().chars().count();
        if n == 0 {
            cx.error(
                "short_name",
                "short_name is empty; remove it to use the name",
            );
        } else if n > MAX_SHORT_NAME_LEN || short.contains(['\n', '\r']) {
            cx.error(
                "short_name",
                format!(
                    "short_name {short:?} is not one line of at most {MAX_SHORT_NAME_LEN} characters"
                ),
            );
        }
    }
    if let Some(v) = &m.min_engine {
        if !is_valid_semver(v) {
            cx.error(
                "min_engine",
                format!("min_engine {v:?} is not semver (MAJOR.MINOR.PATCH)"),
            );
        } else if let Err(why) = m.compatibility() {
            cx.error("min_engine", why.to_string());
        }
    }
    check_cover(cx, m.cover.as_deref());
    if m.disc != SUPPORTED_DISC {
        cx.error(
            "disc",
            format!(
                "disc {:?} is not supported; coordinates are into {SUPPORTED_DISC}",
                m.disc
            ),
        );
    }
    if m.description.trim().is_empty() {
        cx.warning("description", "the pack has no description");
    }
    if m.authors.is_empty() {
        cx.warning("authors", "the pack names no authors");
    }
    if m.license.trim().is_empty() {
        cx.warning(
            "license",
            "the pack states no licence; others cannot know if they may share it",
        );
    }
    if let Some(h) = &m.homepage
        && !(h.starts_with("https://") || h.starts_with("http://"))
    {
        cx.warning("homepage", format!("homepage {h:?} is not an http(s) URL"));
    }
    check_id_list(cx, "tags", &m.tags, &m.id);
    check_dep_list(cx, "requires", &m.requires, &m.id);
    check_dep_list(cx, "conflicts", &m.conflicts, &m.id);
    // A conflict with a range may exclude only some versions of a required
    // pack (`requires = ["base@^2"]`, `conflicts = ["base@<2"]`); one with
    // no range contradicts the requirement outright.
    for r in &m.requires {
        let id = dep_id(r);
        if m.conflicts
            .iter()
            .any(|c| dep_id(c) == id && !c.contains('@'))
        {
            cx.error(
                "conflicts",
                format!("{id:?} is listed in both `requires` and `conflicts`"),
            );
        }
    }
}

/// `requires` / `conflicts`: each a well-formed [`PackDep`], not the pack
/// itself, each pack once.
fn check_dep_list(cx: &mut Checker<'_>, field: &str, deps: &[String], own: &str) {
    let mut seen = BTreeSet::new();
    for (i, text) in deps.iter().enumerate() {
        let at = format!("{field}[{i}]");
        match PackDep::parse(text) {
            Err(why) => cx.error(&at, why),
            Ok(d) if d.id == own => cx.error(&at, "a pack cannot name itself"),
            Ok(d) => {
                if !seen.insert(d.id.clone()) {
                    cx.warning(&at, format!("{:?} is listed twice", d.id));
                }
            }
        }
    }
}

/// The manifest's cover: a PNG the pack carries under `assets/`, no larger
/// than [`MAX_COVER_LEN`]. A pack with no cover is warned about, since the
/// play page's library and the launcher show one.
fn check_cover(cx: &mut Checker<'_>, cover: Option<&str>) {
    let Some(path) = cover else {
        cx.warning(
            "cover",
            "the pack has no cover image; libraries show a placeholder",
        );
        return;
    };
    let Some(rel) = path.strip_prefix("assets/") else {
        return cx.error(
            "cover",
            format!("cover {path:?} is not under assets/ (write it from the pack root, assets/cover.png)"),
        );
    };
    if extension(path).as_deref() != Some("png") {
        return cx.error("cover", format!("cover {path:?} is not a .png"));
    }
    match cx.pack.assets.get(rel) {
        None => cx.error("cover", format!("cover {path:?} is not in the pack")),
        Some(b) if b.len() > MAX_COVER_LEN => cx.error(
            "cover",
            format!(
                "cover is {} bytes, over the {MAX_COVER_LEN}-byte cover limit",
                b.len()
            ),
        ),
        Some(_) => {}
    }
}

fn check_id_list(cx: &mut Checker<'_>, field: &str, ids: &[String], own: &str) {
    let mut seen = BTreeSet::new();
    for (i, id) in ids.iter().enumerate() {
        let at = format!("{field}[{i}]");
        if !is_valid_pack_id(id) {
            cx.error(
                &at,
                format!("{id:?} is not [a-z0-9_-], at most 48 characters"),
            );
        } else if field != "tags" && id == own {
            cx.error(&at, "a pack cannot name itself");
        } else if !seen.insert(id.as_str()) {
            cx.warning(&at, format!("{id:?} is listed twice"));
        }
    }
}

// ---------------------------------------------------------------------------
// The no-Sony-bytes rule.
// ---------------------------------------------------------------------------

/// Largest single file under `assets/`.
pub const MAX_ASSET_LEN: usize = 8 << 20;
/// Largest total of every file under `assets/`.
pub const MAX_ASSETS_TOTAL: usize = 64 << 20;

/// The file types a pack may carry under `assets/`: the modder's own art,
/// models, sound and text, in formats the disc does not use.
pub const ASSET_EXTENSIONS: &[&str] = &["png", "gltf", "glb", "ogg", "wav", "txt", "md", "toml"];

/// Exact file names (any case) of disc files and images.
const DISC_FILE_NAMES: &[&str] = &[
    "prot.dat",
    "dmy.dat",
    "scus_942.54",
    "system.cnf",
    "cdname.txt",
];

/// Extensions of disc images and of the disc's own formats.
const DISC_EXTENSIONS: &[&str] = &[
    "bin", "iso", "cue", "img", "ccd", "sub", "mdf", "mds", "chd", "ecm", "pbp", "str", "xa",
    "dat", "exe", "tim", "tmd", "vab", "vag", "seq", "lzs", "man", "mes", "anm", "mdt", "dpk",
    "spk", "pch",
];

/// Extensions of programs, scripts and documents that can run one. A pack is
/// data only: nothing in it is ever executed, so carrying one is a mistake
/// at best and a lure at worst.
pub const CODE_EXTENSIONS: &[&str] = &[
    "js", "mjs", "cjs", "ts", "wasm", "html", "htm", "xhtml", "svg", "xml", "sh", "bash", "zsh",
    "bat", "cmd", "ps1", "vbs", "py", "pyc", "rb", "pl", "lua", "php", "jar", "class", "dll", "so",
    "dylib", "com", "scr", "msi", "app", "apk", "elf", "lnk", "desktop", "url",
];

/// Why `path` is named like a program or script, if it is.
pub fn code_file_name(path: &str) -> Option<String> {
    let ext = extension(path)?;
    CODE_EXTENSIONS.contains(&ext.as_str()).then(|| {
        format!(".{ext} is a program, script or scriptable document; a pack is data only and carries none")
    })
}

fn extension(path: &str) -> Option<String> {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase())
}

/// Why `path` is named like a disc file or disc image, if it is.
pub fn disc_file_name(path: &str) -> Option<String> {
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    if DISC_FILE_NAMES.contains(&name.as_str()) {
        return Some(format!(
            "{name} is a retail disc file; a pack names disc content by coordinate, never by copy"
        ));
    }
    let ext = extension(path)?;
    DISC_EXTENSIONS
        .contains(&ext.as_str())
        .then(|| format!(".{ext} is a disc image or retail disc format; packs may not carry one"))
}

/// If `bytes` look like a retail disc format, which one.
pub fn sniff_disc_format(bytes: &[u8]) -> Option<&'static str> {
    const SECTOR_SYNC: [u8; 12] = [
        0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0,
    ];
    let word = bytes
        .get(..4)
        .map(|b| u32::from_le_bytes(b.try_into().expect("4 bytes")));
    match word {
        Some(0x0000_0010) => return Some("a PSX TIM image"),
        Some(0x8000_0002) => return Some("a Legaia TMD model"),
        Some(0x0000_0041) => return Some("a PSX TMD model"),
        _ => {}
    }
    let head: &[(&[u8], &str)] = &[
        (b"pBAV", "a VAB sound bank"),
        (b"pQES", "a SEQ sequence"),
        (b"VAGp", "a VAG sample"),
        (b"PS-X EXE", "a PS-X executable"),
        (&SECTOR_SYNC, "a raw CD sector"),
    ];
    if let Some((_, what)) = head.iter().find(|(m, _)| bytes.starts_with(m)) {
        return Some(what);
    }
    if bytes.get(0x8001..0x8006) == Some(b"CD001") || bytes.get(1..6) == Some(b"CD001") {
        return Some("an ISO 9660 image");
    }
    // Long markers are distinctive enough to look for anywhere, which
    // catches a disc file appended to or embedded in an otherwise valid one.
    let embedded: &[(&[u8], &str)] = &[
        (b"PS-X EXE", "an embedded PS-X executable"),
        (&SECTOR_SYNC, "an embedded raw CD sector"),
    ];
    embedded
        .iter()
        .find(|(m, _)| bytes.windows(m.len()).any(|w| w == *m))
        .map(|(_, what)| *what)
}

/// Does `bytes` have the signature of an asset of type `ext`.
fn matches_type(ext: &str, bytes: &[u8]) -> bool {
    match ext {
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "glb" => bytes.starts_with(b"glTF") && bytes.get(4..8) == Some(&2u32.to_le_bytes()),
        "ogg" => bytes.starts_with(b"OggS"),
        "wav" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE"),
        "gltf" => std::str::from_utf8(bytes).is_ok_and(|t| t.trim_start().starts_with('{')),
        "txt" | "md" | "toml" => std::str::from_utf8(bytes).is_ok_and(|t| !t.contains('\0')),
        _ => false,
    }
}

fn check_asset(cx: &mut Checker<'_>, path: &str, bytes: &[u8]) {
    let mut err = |message: String| {
        cx.push(Severity::Error, path, "", message);
    };
    if let Some(why) = disc_file_name(path) {
        return err(why);
    }
    let Some(ext) = extension(path).filter(|e| ASSET_EXTENSIONS.contains(&e.as_str())) else {
        return err(format!(
            "assets may only be {}",
            ASSET_EXTENSIONS
                .iter()
                .map(|e| format!(".{e}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    };
    if bytes.len() > MAX_ASSET_LEN {
        return err(format!(
            "{} bytes is over the {MAX_ASSET_LEN}-byte asset limit",
            bytes.len()
        ));
    }
    if let Some(what) = sniff_disc_format(bytes) {
        return err(format!(
            "the bytes are {what}; a pack carries no disc data - name it with a DiscRef instead"
        ));
    }
    if !matches_type(&ext, bytes) {
        err(format!("the bytes are not a .{ext} file"));
    }
}

/// The widescreen layout file (`assets/ui_layout.toml`): every key the
/// engine would not read, as a warning, since the engine loads the file
/// anyway (an unknown key inside a group or rule) or leaves it out with a
/// line in its log (an unknown preset or group, or TOML that does not
/// parse). Neither stops the pack from loading.
fn check_ui_layout(cx: &mut Checker<'_>) {
    use crate::ui_layout_keys::{UI_LAYOUT_ASSET, layout_key_issues};
    let Some(bytes) = cx.pack.assets.get(UI_LAYOUT_ASSET) else {
        return;
    };
    let text = String::from_utf8_lossy(bytes);
    let path = format!("assets/{UI_LAYOUT_ASSET}");
    for i in layout_key_issues(&text) {
        cx.push(Severity::Warning, &path, &i.field, i.message);
    }
}

fn check_asset_budget(cx: &mut Checker<'_>) {
    let total: usize = cx.pack.assets.values().map(Vec::len).sum();
    if total > MAX_ASSETS_TOTAL {
        cx.push(
            Severity::Error,
            "assets/",
            "",
            format!("assets total {total} bytes, over the {MAX_ASSETS_TOTAL}-byte budget"),
        );
    }
}

/// `modes.toml`'s duel and poker tables: a duel played at a table names a map the
/// pack has, a table tile on it and NPCs of that map. Run from the
/// section's rules (`modes.rs`).
pub(crate) fn check_duel_tables(modes: &crate::modes::ModeSection, cx: &mut Checker<'_>) {
    {
        for (i, d) in modes.card_duels.iter().enumerate() {
            let at = format!("card_duels[{i}]");
            let Some(t) = &d.table else {
                continue;
            };
            let Some(map_id) = &d.map else {
                cx.warning(
                    &format!("{at}.table"),
                    "a table needs `map`; the duel plays as its 2D screen",
                );
                continue;
            };
            let Some(map) = cx.pack().maps.get(map_id) else {
                cx.error(
                    &format!("{at}.map"),
                    format!("the pack has no map {map_id:?}"),
                );
                continue;
            };
            if let Ok(g) = map.tile_grid()
                && (usize::from(t.tile[0]) >= g.width || usize::from(t.tile[1]) >= g.height)
            {
                cx.error(
                    &format!("{at}.table.tile"),
                    format!("tile {:?} is off map {map_id:?}", t.tile),
                );
            }
            if t.facing >= 8 {
                cx.error(&format!("{at}.table.facing"), "a compass sector is 0..8");
            }
            if t.board < 48 || t.height > 400 {
                cx.warning(
                    &format!("{at}.table"),
                    "the board is under 48 units or the top over 400 units high",
                );
            }
            let seats = t
                .opponent
                .iter()
                .map(|n| ("opponent".to_string(), n))
                .chain(
                    t.spectators
                        .iter()
                        .enumerate()
                        .map(|(k, n)| (format!("spectators[{k}]"), n)),
                );
            for (seat, n) in seats {
                check_table_seat(cx, &at, &seat, map_id, map, n);
            }
            check_table_hide(cx, &at, map_id, map, &t.hide, t.draw_table);
        }
        for (i, p) in modes.poker.iter().enumerate() {
            let at = format!("poker[{i}]");
            let Some(t) = &p.table else {
                continue;
            };
            let Some(map_id) = &p.map else {
                cx.warning(
                    &format!("{at}.table"),
                    "a table needs `map`; the game plays as its 2D screen",
                );
                continue;
            };
            let Some(map) = cx.pack().maps.get(map_id) else {
                cx.error(
                    &format!("{at}.map"),
                    format!("the pack has no map {map_id:?}"),
                );
                continue;
            };
            if let Ok(g) = map.tile_grid()
                && (usize::from(t.tile[0]) >= g.width || usize::from(t.tile[1]) >= g.height)
            {
                cx.error(
                    &format!("{at}.table.tile"),
                    format!("tile {:?} is off map {map_id:?}", t.tile),
                );
            }
            if t.facing >= 8 {
                cx.error(&format!("{at}.table.facing"), "a compass sector is 0..8");
            }
            if t.players.len() + 1 > usize::from(p.seats.max(2)) {
                cx.warning(
                    &format!("{at}.table.players"),
                    "more players than the table's other seats; the rest stand by",
                );
            }
            let seats = t
                .players
                .iter()
                .enumerate()
                .map(|(k, n)| (format!("players[{k}]"), n))
                .chain(
                    t.spectators
                        .iter()
                        .enumerate()
                        .map(|(k, n)| (format!("spectators[{k}]"), n)),
                );
            for (seat, n) in seats {
                check_table_seat(cx, &at, &seat, map_id, map, n);
            }
            check_table_hide(cx, &at, map_id, map, &t.hide, t.draw_table);
        }
    }
}

/// One NPC at a mode table: it is an NPC of the table's map, and its `sit`
/// clip seats it - a spectator has no chair, and a clip the posture table
/// ([`crate::npc_postures`]) measures as not seated would stand or crouch
/// in the chair.
fn check_table_seat(
    cx: &mut Checker<'_>,
    at: &str,
    seat: &str,
    map_id: &str,
    map: &crate::map::MapDef,
    n: &crate::modes::DuelSeatNpc,
) {
    use crate::npc_postures::{Posture, table};
    let Some(def) = map.npcs.iter().find(|m| m.id == n.npc) else {
        cx.error(
            &format!("{at}.table.{seat}.npc"),
            format!("map {map_id:?} has no NPC {:?}", n.npc),
        );
        return;
    };
    check_reaction_clips(cx, at, seat, def, n);
    let Some(sit) = n.sit else {
        return;
    };
    let field = format!("{at}.table.{seat}.sit");
    if seat.starts_with("spectators") {
        cx.warning(&field, "a spectator watches standing; `sit` is ignored");
        return;
    }
    let Some(DiscRef::Npc { scene, index }) = &def.model else {
        return;
    };
    let Some(row) = table().get(scene, *index) else {
        return;
    };
    match row.posture(Some(sit)) {
        Some(Posture::Seated) => {}
        p => {
            let seated = row.clips(Posture::Seated);
            let list = if seated.is_empty() {
                "none - pick another placement to seat".to_string()
            } else {
                seated
                    .iter()
                    .map(u8::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            cx.warning(
                &field,
                format!(
                    "clip {sit} is {} for `{scene}` placement {index}, not seated; seated clips: \
                     {list}",
                    p.map_or("not a clip its model plays", |p| p.word())
                ),
            );
        }
    }
}

/// The clips a table NPC reacts with (`think`, `cheer`, `slump`, `fold`,
/// `all_in`): each must be a clip the NPC's model plays (the posture
/// table, [`crate::npc_postures`]), and in the NPC's own pose - a seated
/// NPC's reaction plays in its chair, so it is a seated clip; a standing
/// one's is not, nor a walk cycle that would march it in place.
fn check_reaction_clips(
    cx: &mut Checker<'_>,
    at: &str,
    seat: &str,
    def: &crate::map::NpcDef,
    n: &crate::modes::DuelSeatNpc,
) {
    use crate::npc_postures::{Posture, table};
    let Some(DiscRef::Npc { scene, index }) = &def.model else {
        return;
    };
    let Some(row) = table().get(scene, *index) else {
        return;
    };
    let seated = n.sit.is_some() && !seat.starts_with("spectators");
    let reactions = [
        ("think", n.think),
        ("cheer", n.cheer),
        ("slump", n.slump),
        ("fold", n.fold),
        ("all_in", n.all_in),
    ];
    for (name, clip) in reactions {
        let Some(clip) = clip else {
            continue;
        };
        let field = format!("{at}.table.{seat}.{name}");
        let want = if seated { "seated" } else { "standing" };
        match row.posture(Some(clip)) {
            None => cx.warning(
                &field,
                format!("clip {clip} is not a clip `{scene}` placement {index} plays"),
            ),
            Some(Posture::Seated) if seated => {}
            Some(Posture::Standing) if !seated => {}
            Some(p) => cx.warning(
                &field,
                format!(
                    "clip {clip} is {} for `{scene}` placement {index}; this NPC reacts {want}",
                    p.word()
                ),
            ),
        }
    }
}

/// A mode table's `hide` list: each names a prop of the table's map, once.
/// A decoration cannot hide (its tile's cell bakes it with the others), so
/// naming one is an error that says so. Hiding props while drawing no table
/// of its own leaves the cards on nothing: a warning.
fn check_table_hide(
    cx: &mut Checker<'_>,
    at: &str,
    map_id: &str,
    map: &crate::map::MapDef,
    hide: &[String],
    draw_table: bool,
) {
    for (k, id) in hide.iter().enumerate() {
        let field = format!("{at}.table.hide[{k}]");
        if hide[..k].contains(id) {
            cx.warning(&field, format!("{id:?} is listed twice"));
        } else if map.props.iter().any(|p| !p.id.is_empty() && p.id == *id) {
            continue;
        } else if map.decor.iter().any(|d| !d.id.is_empty() && d.id == *id) {
            cx.error(
                &field,
                format!(
                    "{id:?} is a decoration of map {map_id:?}; decorations bake into their \
                     tile's cell and cannot hide - make it a [[props]] entry"
                ),
            );
        } else {
            cx.error(&field, format!("map {map_id:?} has no prop {id:?}"));
        }
    }
    if !hide.is_empty() && !draw_table {
        cx.warning(
            &format!("{at}.table.draw_table"),
            "props are hidden but the table draws none of its own (`draw_table = false`)",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::PackManifest;
    use crate::modes;

    fn good_pack() -> ExpansionPack {
        let mut manifest = PackManifest::new("test", "Test", "0.1.0");
        manifest.description = "d".into();
        manifest.authors = vec!["me".into()];
        manifest.license = "CC0-1.0".into();
        manifest.cover = Some("assets/cover.png".into());
        let mut pack = ExpansionPack {
            manifest,
            ..Default::default()
        };
        pack.assets
            .insert("cover.png".into(), b"\x89PNG\r\n\x1a\n".to_vec());
        pack
    }

    #[test]
    fn a_ui_layout_key_the_engine_ignores_is_a_warning_not_an_error() {
        let mut pack = good_pack();
        pack.assets.insert(
            "ui_layout.toml".into(),
            b"[[wide_large.battle.rules]]\nname = \"left\"\nscal = 1.25\n".to_vec(),
        );
        let issues = validate(&pack);
        assert!(errors(&issues).is_empty(), "{issues:?}");
        let w: Vec<_> = issues
            .iter()
            .filter(|i| i.path == "assets/ui_layout.toml")
            .collect();
        assert_eq!(w.len(), 1, "{issues:?}");
        assert_eq!(w[0].severity, Severity::Warning);
        assert_eq!(w[0].field, "wide_large.battle.rules[0].scal");
        // A clean file says nothing.
        pack.assets.insert(
            "ui_layout.toml".into(),
            b"[[wide_large.battle.rules]]\nname = \"left\"\nscale = 1.25\n".to_vec(),
        );
        assert!(
            validate(&pack)
                .iter()
                .all(|i| i.path != "assets/ui_layout.toml")
        );
    }

    fn errors(issues: &[Issue]) -> Vec<String> {
        issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .map(ToString::to_string)
            .collect()
    }

    /// A battle or progression problem names the field it is about, so the
    /// workbench can go to it.
    #[test]
    fn section_problems_name_their_field() {
        let mut p = good_pack();
        p.battle = toml::from_str(
            r#"
[monsters.ogre]
base = { kind = "monster", id = 12 }
element = 9

[formations.pair]
monsters = ["ogre"]

[[formations.pair.waves]]
monsters = ["ghost"]

[bosses.big]
formation = "nope"
"#,
        )
        .unwrap();
        p.progression = toml::from_str(
            r#"
[[level_rewards]]
level = 1
items = []
"#,
        )
        .unwrap();
        let fields: Vec<(String, String)> = validate(&p)
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| (i.path, i.field))
            .collect();
        for want in [
            ("battle.toml", "monsters.ogre.element"),
            ("battle.toml", "formations.pair.waves[0].monsters[0]"),
            ("battle.toml", "bosses.big.formation"),
            ("progression.toml", "level_rewards[0]"),
        ] {
            assert!(
                fields.iter().any(|(p, f)| p == want.0 && f == want.1),
                "{want:?} not in {fields:?}"
            );
        }
    }

    #[test]
    fn a_clean_pack_has_no_issues() {
        assert_eq!(validate(&good_pack()), vec![]);
    }

    #[test]
    fn party_night_rules() {
        let mut p = good_pack();
        p.modes = toml::from_str(
            r#"
[[golf]]
id = "links"
[[golf.holes]]
rows = ['#####', '#T.O#', '#####']

[[races]]
id = "ring"
points = [[0, 0], [100, 0], [100, 100]]

[[party_nights]]
id = "night"
[[party_nights.rounds]]
mode = "links"
holes = [1]
[[party_nights.rounds]]
mode = "ring"
laps = 1
"#,
        )
        .unwrap();
        assert_eq!(errors(&validate(&p)), Vec::<String>::new());
        let n = &mut p.modes.party_nights[0];
        n.rounds[0].holes = vec![2];
        n.rounds[1].hands = Some(3);
        n.rounds.push(crate::modes::PartyRound {
            mode: "nope".into(),
            wager: 80,
            ..Default::default()
        });
        n.prizes.push(crate::modes::PartyPrize {
            place: 1,
            boosters: vec!["ghost".into()],
            ..Default::default()
        });
        let e = errors(&validate(&p));
        for needle in [
            "holes[0]",
            "rounds[1].hands",
            "rounds[2].mode",
            "no booster",
        ] {
            assert!(e.iter().any(|l| l.contains(needle)), "{needle}: {e:?}");
        }
    }

    #[test]
    fn manifest_errors() {
        let mut p = good_pack();
        p.manifest.id = "Bad Id".into();
        p.manifest.version = "1.0".into();
        p.manifest.schema = SCHEMA_VERSION + 1;
        p.manifest.disc = "SLES-02375".into();
        p.manifest.requires = vec!["base".into(), "Bad".into()];
        p.manifest.conflicts = vec!["base".into()];
        let e = errors(&validate(&p));
        for field in [
            "[id]",
            "[version]",
            "[schema]",
            "[disc]",
            "[requires[1]]",
            "[conflicts]",
        ] {
            assert!(e.iter().any(|m| m.contains(field)), "{field} in {e:?}");
        }
    }

    #[test]
    fn identity_rules() {
        let mut p = good_pack();
        p.manifest.cover = Some("assets/cover.png".into());
        p.manifest.min_engine = Some(crate::manifest::ENGINE_VERSION.into());
        p.assets
            .insert("cover.png".into(), b"\x89PNG\r\n\x1a\n".to_vec());
        p.manifest.requires = vec!["base@^1.2".into()];
        p.manifest.conflicts = vec!["base@<1.2".into(), "rival".into()];
        let issues = validate(&p);
        assert!(errors(&issues).is_empty(), "{issues:#?}");

        p.manifest.cover = Some("cover.png".into());
        p.manifest.min_engine = Some("99.0.0".into());
        p.manifest.requires = vec!["base@^x".into()];
        p.manifest.conflicts = vec!["base".into()];
        let e = errors(&validate(&p));
        for want in ["[cover]", "[min_engine]", "[requires[0]]"] {
            assert!(e.iter().any(|m| m.contains(want)), "{want} in {e:#?}");
        }
        p.manifest.requires = vec!["base".into()];
        let e = errors(&validate(&p));
        assert!(e.iter().any(|m| m.contains("both")), "{e:#?}");

        p.manifest.cover = Some("assets/missing.png".into());
        assert!(
            errors(&validate(&p))
                .iter()
                .any(|m| m.contains("not in the pack"))
        );
    }

    #[test]
    fn schema_one_packs_still_validate() {
        let mut p = good_pack();
        p.manifest.schema = 1;
        assert!(errors(&validate(&p)).is_empty());
        p.manifest.min_engine = Some("0.0.1".into());
        let issues = validate(&p);
        assert!(errors(&issues).is_empty());
        assert!(
            issues
                .iter()
                .any(|i| i.field == "min_engine" && i.severity == Severity::Warning)
        );
    }

    #[test]
    fn short_name_rules() {
        let mut p = good_pack();
        p.manifest.name = "Legend of Legaia: A Very Long Subtitle".into();
        assert_eq!(p.manifest.short_label(), p.manifest.name);
        p.manifest.short_name = Some("Subtitle".into());
        let issues = validate(&p);
        assert!(errors(&issues).is_empty(), "{issues:#?}");
        assert_eq!(p.manifest.short_label(), "Subtitle");
        for bad in ["  ", "A short name that runs on too long", "Two\nlines"] {
            p.manifest.short_name = Some(bad.into());
            let e = errors(&validate(&p));
            assert!(
                e.iter().any(|m| m.contains("[short_name]")),
                "{bad:?}: {e:#?}"
            );
        }
        p.manifest.short_name = Some("Subtitle".into());
        p.manifest.schema = 2;
        let issues = validate(&p);
        assert!(errors(&issues).is_empty());
        assert!(
            issues
                .iter()
                .any(|i| i.field == "short_name" && i.severity == Severity::Warning)
        );
    }

    #[test]
    fn code_files_are_refused_anywhere() {
        let mut files = PackFiles::new();
        files.insert(
            "pack.toml".into(),
            b"id = \"t\"\nname = \"T\"\nversion = \"0.1.0\"\n".to_vec(),
        );
        for p in [
            "install.sh",
            "assets/ui/menu.html",
            "assets/logo.svg",
            "run.BAT",
        ] {
            files.insert(p.into(), b"x".to_vec());
        }
        let issues = validate_files(&files, None);
        for p in [
            "install.sh",
            "assets/ui/menu.html",
            "assets/logo.svg",
            "run.BAT",
        ] {
            assert!(
                issues.iter().any(|i| i.path == p
                    && i.severity == Severity::Error
                    && i.message.contains("data only")),
                "{p}: {issues:#?}"
            );
        }
    }

    #[test]
    fn missing_metadata_only_warns() {
        let p = ExpansionPack {
            manifest: PackManifest::new("test", "Test", "0.1.0"),
            ..Default::default()
        };
        let issues = validate(&p);
        assert!(!has_errors(&issues));
        // description, authors, license and cover.
        assert_eq!(issues.len(), 4, "{issues:?}");
    }

    #[test]
    fn fake_tim_and_tmd_assets_are_rejected() {
        let mut p = good_pack();
        let mut tim = vec![0x10, 0, 0, 0, 0x08, 0, 0, 0];
        tim.resize(64, 0);
        p.assets.insert("art/hero.png".into(), tim);
        let mut tmd = 0x8000_0002u32.to_le_bytes().to_vec();
        tmd.resize(64, 0);
        p.assets.insert("models/hero.glb".into(), tmd);
        p.assets
            .insert("sfx/bank.wav".into(), b"pBAV\0\0\0\0".to_vec());
        p.assets.insert("raw.tim".into(), vec![0x10, 0, 0, 0]);
        p.assets.insert("bonus.zip".into(), b"PK\x03\x04".to_vec());
        let e = errors(&validate(&p));
        assert_eq!(e.len(), 5, "{e:#?}");
        assert!(
            e.iter()
                .any(|m| m.contains("hero.png") && m.contains("TIM"))
        );
        assert!(
            e.iter()
                .any(|m| m.contains("hero.glb") && m.contains("TMD"))
        );
        assert!(
            e.iter()
                .any(|m| m.contains("bank.wav") && m.contains("VAB"))
        );
        assert!(
            e.iter()
                .any(|m| m.contains("raw.tim") && m.contains(".tim"))
        );
        assert!(
            e.iter()
                .any(|m| m.contains("bonus.zip") && m.contains("may only be"))
        );
    }

    #[test]
    fn real_modder_assets_pass() {
        let mut p = good_pack();
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&[0; 32]);
        p.assets.insert("art/a.png".into(), png);
        p.assets.insert("notes.md".into(), b"# notes".to_vec());
        let mut wav = b"RIFF\x24\0\0\0WAVEfmt ".to_vec();
        wav.resize(44, 0);
        p.assets.insert("sfx/a.wav".into(), wav);
        assert_eq!(validate(&p), vec![]);
    }

    #[test]
    fn embedded_and_oversized_assets_are_rejected() {
        let mut p = good_pack();
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(b"....PS-X EXE....");
        p.assets.insert("a.png".into(), png);
        let mut big = b"\x89PNG\r\n\x1a\n".to_vec();
        big.resize(MAX_ASSET_LEN + 1, 0);
        p.assets.insert("b.png".into(), big);
        let e = errors(&validate(&p));
        assert!(
            e.iter()
                .any(|m| m.contains("a.png") && m.contains("executable"))
        );
        assert!(e.iter().any(|m| m.contains("b.png") && m.contains("limit")));
    }

    #[test]
    fn disc_named_files_are_refused_anywhere() {
        let mut files = PackFiles::new();
        files.insert(
            "pack.toml".into(),
            b"id = \"t\"\nname = \"T\"\nversion = \"0.1.0\"\nauthors = [\"a\"]\ndescription = \"d\"\nlicense = \"CC0-1.0\"\n".to_vec(),
        );
        for p in [
            "PROT.DAT",
            "extra/SCUS_942.54",
            "Legaia.BIN",
            "x/MV1.STR",
            "XA1.XA",
        ] {
            files.insert(p.into(), vec![0]);
        }
        files.insert("notes/todo.txt".into(), b"x".to_vec());
        let issues = validate_files(&files, None);
        assert_eq!(errors(&issues).len(), 5, "{issues:#?}");
        assert!(
            issues
                .iter()
                .any(|i| i.path == "notes/todo.txt" && i.severity == Severity::Warning)
        );
    }

    #[test]
    fn a_duel_table_names_its_map_and_its_npcs() {
        let mut pack = good_pack();
        let mut duel = modes::CardDuel {
            id: "d".into(),
            map: Some("room".into()),
            table: Some(modes::DuelTable {
                tile: [1, 1],
                facing: 9,
                opponent: Some(modes::DuelSeatNpc {
                    npc: "nobody".into(),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        pack.modes.card_duels.push(duel.clone());
        let e = errors(&validate(&pack));
        assert!(e.iter().any(|m| m.contains("no map")), "{e:?}");
        let map: crate::map::MapDef = toml::from_str(
            "name = \"r\"\n[tiles]\nrows = [\"...\", \"...\"]\n[tiles.legend]\n\".\" = { label = \"floor\" }\n[[npcs]]\nid = \"rival\"\ntile = [0, 0]\n",
        )
        .unwrap();
        pack.maps.insert("room".into(), map);
        let e = errors(&validate(&pack));
        assert!(e.iter().any(|m| m.contains("compass")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("no NPC")), "{e:?}");
        if let Some(t) = duel.table.as_mut() {
            t.facing = 2;
            t.tile = [7, 0];
            t.opponent.as_mut().unwrap().npc = "rival".into();
        }
        pack.modes.card_duels = vec![duel.clone()];
        let e = errors(&validate(&pack));
        assert!(e.iter().any(|m| m.contains("off map")), "{e:?}");
        duel.table.as_mut().unwrap().tile = [2, 1];
        pack.modes.card_duels = vec![duel];
        let e = errors(&validate(&pack));
        assert!(!e.iter().any(|m| m.contains("card_duels")), "{e:?}");
    }

    /// `sit` seats a table NPC: a clip the posture table measures as seated
    /// passes, a standing one warns with the seated list, and a spectator's
    /// is ignored with a warning.
    #[test]
    fn a_table_npc_sits_on_a_seated_clip() {
        let mut pack = good_pack();
        // town01 placement 43: standing 36, seated 34 (data/npc_postures.toml).
        let map: crate::map::MapDef = toml::from_str(
            "name = \"r\"\n[tiles]\nrows = [\"...\", \"...\"]\n[tiles.legend]\n\".\" = { label = \"floor\" }\n[[npcs]]\nid = \"rival\"\nmodel = { kind = \"npc\", scene = \"town01\", index = 43 }\ntile = [0, 0]\n",
        )
        .unwrap();
        pack.maps.insert("room".into(), map);
        let duel = |sit: u8, spectator: bool| {
            let n = modes::DuelSeatNpc {
                npc: "rival".into(),
                sit: Some(sit),
                ..Default::default()
            };
            modes::CardDuel {
                id: "d".into(),
                map: Some("room".into()),
                table: Some(modes::DuelTable {
                    tile: [1, 1],
                    opponent: (!spectator).then(|| n.clone()),
                    spectators: if spectator { vec![n] } else { Vec::new() },
                    ..Default::default()
                }),
                ..Default::default()
            }
        };
        let sit_issues = |pack: &ExpansionPack| -> Vec<String> {
            validate(pack)
                .iter()
                .filter(|i| i.field.ends_with(".sit"))
                .map(ToString::to_string)
                .collect()
        };
        pack.modes.card_duels = vec![duel(34, false)];
        assert!(sit_issues(&pack).is_empty(), "{:?}", sit_issues(&pack));
        pack.modes.card_duels = vec![duel(36, false)];
        let w = sit_issues(&pack);
        assert!(
            w.len() == 1 && w[0].contains("standing") && w[0].contains("34"),
            "{w:?}"
        );
        pack.modes.card_duels = vec![duel(34, true)];
        let w = sit_issues(&pack);
        assert!(w.len() == 1 && w[0].contains("spectator"), "{w:?}");
    }

    /// A table NPC's reaction clips play in its own pose: a seated NPC
    /// reacts with seated clips, a standing one with standing clips, and a
    /// clip its model does not play warns.
    #[test]
    fn a_table_npc_reacts_in_its_own_pose() {
        let mut pack = good_pack();
        // town01 placement 43: standing 36 / 37, seated 34 / 35, walking 44.
        let map: crate::map::MapDef = toml::from_str(
            "name = \"r\"\n[tiles]\nrows = [\"...\", \"...\"]\n[tiles.legend]\n\".\" = { label = \"floor\" }\n[[npcs]]\nid = \"rival\"\nmodel = { kind = \"npc\", scene = \"town01\", index = 43 }\ntile = [0, 0]\n",
        )
        .unwrap();
        pack.maps.insert("room".into(), map);
        let duel = |sit: Option<u8>, cheer: u8, slump: u8| modes::CardDuel {
            id: "d".into(),
            map: Some("room".into()),
            table: Some(modes::DuelTable {
                tile: [1, 1],
                opponent: Some(modes::DuelSeatNpc {
                    npc: "rival".into(),
                    sit,
                    cheer: Some(cheer),
                    slump: Some(slump),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        let issues = |pack: &ExpansionPack| -> Vec<String> {
            validate(pack)
                .iter()
                .filter(|i| i.field.ends_with(".cheer") || i.field.ends_with(".slump"))
                .map(ToString::to_string)
                .collect()
        };
        pack.modes.card_duels = vec![duel(Some(34), 35, 34)];
        assert!(issues(&pack).is_empty(), "{:?}", issues(&pack));
        pack.modes.card_duels = vec![duel(None, 36, 37)];
        assert!(issues(&pack).is_empty(), "{:?}", issues(&pack));
        pack.modes.card_duels = vec![duel(Some(34), 36, 35)];
        let w = issues(&pack);
        assert!(
            w.len() == 1 && w[0].contains("cheer") && w[0].contains("seated"),
            "{w:?}"
        );
        pack.modes.card_duels = vec![duel(None, 44, 200)];
        let w = issues(&pack);
        assert!(
            w.len() == 2 && w[0].contains("walking") && w[1].contains("not a clip"),
            "{w:?}"
        );
    }

    #[test]
    fn a_table_hides_props_of_its_map_only() {
        let mut pack = good_pack();
        let map: crate::map::MapDef = toml::from_str(
            "name = \"r\"\n[tiles]\nrows = [\"...\", \"...\"]\n[tiles.legend]\n\".\" = { label = \"floor\" }\n[[props]]\nid = \"plank\"\nmesh = { object = 1 }\ntile = [1, 1]\n[[decor]]\nid = \"rug\"\nmesh = { object = 2 }\ntile = [1, 1]\n",
        )
        .unwrap();
        pack.maps.insert("room".into(), map);
        let poker = |hide: &[&str], draw_table: bool| modes::PokerTable {
            id: "p".into(),
            map: Some("room".into()),
            table: Some(modes::PokerTableLayout {
                tile: [1, 1],
                hide: hide.iter().map(|s| s.to_string()).collect(),
                draw_table,
                ..Default::default()
            }),
            ..Default::default()
        };
        pack.modes.poker = vec![poker(&["plank"], true)];
        let issues = validate(&pack);
        assert!(
            !issues.iter().any(|i| i.field.contains("hide")),
            "{issues:?}"
        );
        pack.modes.poker = vec![poker(&["plank", "nothing", "rug"], true)];
        let e = errors(&validate(&pack));
        assert!(e.iter().any(|m| m.contains("no prop \"nothing\"")), "{e:?}");
        assert!(e.iter().any(|m| m.contains("cannot hide")), "{e:?}");
        pack.modes.poker = vec![poker(&["plank"], false)];
        let issues = validate(&pack);
        assert!(
            issues
                .iter()
                .any(|i| i.severity == Severity::Warning && i.field.ends_with("draw_table")),
            "{issues:?}"
        );
    }

    #[test]
    fn parse_errors_become_issues() {
        let mut files = PackFiles::new();
        files.insert("pack.toml".into(), b"id = ".to_vec());
        assert!(has_errors(&validate_files(&files, None)));
        assert!(has_errors(&validate_files(&PackFiles::new(), None)));
    }

    /// Exercise the two-pass registry with a section defined only here.
    #[test]
    fn registry_resolves_across_sections() {
        struct Defines;
        impl SectionRules for Defines {
            fn declare(&self, cx: &mut Checker<'_>) {
                cx.declare("boss", "tower_king", "bosses[0]");
                cx.declare("boss", "tower_king", "bosses[1]");
                cx.declare("boss", "base:other", "bosses[2]");
                cx.declare("boss", "Bad", "bosses[3]");
            }
        }
        struct Uses;
        impl SectionRules for Uses {
            fn check(&self, cx: &mut Checker<'_>) {
                cx.reference("boss", "tower_king", "a");
                cx.reference("boss", "test:tower_king", "b");
                cx.reference("boss", "missing", "c");
                cx.reference("boss", "base:thing", "d");
                cx.reference("boss", "stranger:thing", "e");
                cx.disc_ref("f", &DiscRef::Monster { id: 0 });
                cx.disc_ref("g", &DiscRef::Monster { id: 5 });
            }
        }
        struct NoMonsterFive;
        impl DiscResolver for NoMonsterFive {
            fn resolve(&self, r: &DiscRef) -> Result<(), String> {
                match r {
                    DiscRef::Monster { id: 5 } => Err("absent".into()),
                    _ => Ok(()),
                }
            }
        }
        let mut pack = good_pack();
        pack.manifest.requires = vec!["base".into()];
        let mut cx = Checker::new(&pack);
        let sections: [(&str, &dyn SectionRules); 2] = [("q.toml", &Uses), ("b.toml", &Defines)];
        for (f, s) in sections {
            cx.file = f.into();
            s.declare(&mut cx);
        }
        for (f, s) in sections {
            cx.file = f.into();
            s.check(&mut cx);
        }
        cx.resolve_references();
        cx.resolve_disc(&NoMonsterFive);
        let fields: Vec<String> = cx
            .found
            .issues
            .iter()
            .map(|i| format!("{}:{}", i.path, i.field))
            .collect();
        assert_eq!(
            fields,
            [
                "b.toml:bosses[1]",
                "b.toml:bosses[2]",
                "b.toml:bosses[3]",
                "q.toml:f",
                "q.toml:c",
                "q.toml:e",
                "q.toml:g",
            ]
        );
    }

    #[test]
    fn a_battle_stage_index_is_checked_against_the_blocks_stage_streams() {
        struct Stages;
        impl DiscResolver for Stages {
            fn resolve(&self, _r: &DiscRef) -> Result<(), String> {
                Ok(())
            }
            fn battle_stage_count(&self, scene: &str) -> Option<usize> {
                match scene {
                    "town01" => Some(4),
                    "nostage" => Some(0),
                    _ => None,
                }
            }
        }
        let pack = good_pack();
        let mut cx = Checker::new(&pack);
        cx.file = "battle.toml".into();
        cx.battle_stage("a", "town01", Some(3));
        cx.battle_stage("b", "town01", Some(4));
        cx.battle_stage("c", "nostage", None);
        cx.battle_stage("d", "unknown", Some(9));
        cx.resolve_disc(&Stages);
        let fields: Vec<&str> = cx.found.issues.iter().map(|i| i.field.as_str()).collect();
        assert_eq!(fields, ["b", "c"]);
    }
}

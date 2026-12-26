//! Several packs played as one: the load order of a pack set and the one
//! file tree the engine activates for it.
//!
//! The runtime holds one active pack ([one active
//! pack](../../../docs/formats/expansion-pack.md#one-active-pack)), so a set of
//! packs is layered here, at the file level, before anything activates:
//! [`compose`] orders the set by its `requires` graph, refuses a set that
//! cannot play together (a missing requirement, a cycle, an active
//! `conflicts` entry), and merges the members' trees into one [`PackFiles`]
//! that [`crate::ExpansionPack::from_files`] and the validator read like any
//! pack. A set of one pack is returned unchanged.
//!
//! The merge follows the layering rules of the format page:
//!
//! | What two packs both carry | Result |
//! |---|---|
//! | A content id (a table under a section key: `[lines.x]`, `[sounds.x]`), an array entry with the same `id`, a map file, an asset with other bytes | A conflict, unless the later pack `requires` the earlier: then the later wins, with a warning |
//! | A setting (a value, or a section table of values such as `[xp_curve]`) | The later pack in load order wins whole, with a warning naming the pack it overrides |
//! | Arrays of tables (`[[cards]]`, `[[rewards]]`) | Kept side by side, in load order |
//! | A party override (`party.toml`) | One per set: the last carrier in load order gives it, and each one dropped is named |
//! | The same game data under different ids: one scene's `[[encounters]]`, an art on the same arrows, overlapping entrances in one scene | A [`Clash`] by target: refused, unless the later pack `requires` the earlier (then its encounters replace the earlier's, entrances are both kept, an art input still refuses) |
//!
//! A reference qualified with a member's id (`base:thing`, or a pack's own
//! `sample:thing`) is rewritten to the bare id, since every member's content
//! sits in one namespace once merged. The merged manifest is the first
//! pack's (in load order) with the set's names and authors, and no
//! `requires` / `conflicts` (checked here), so a save made with the set keeps
//! its progress under the first pack's id. [`SET_FILE`] lists the members, so
//! a save under any member's id is the set's ([`crate::ExpansionPack::member_version`])
//! whatever order the packs are in.

use std::collections::{BTreeMap, BTreeSet};

use toml::{Table, Value};

use crate::manifest::{PackDep, PackManifest};
use crate::{PackFiles, SECTION_FILES};

/// The section a pack's party override lives in: whole-file, one per set.
const PARTY_FILE: &str = "party.toml";

/// The file [`compose`] writes the set's members into. Only a merged tree has
/// one: `compose` drops a pack's own.
pub const SET_FILE: &str = "stack.toml";

/// [`SET_FILE`]'s contents.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SetFile {
    #[serde(default)]
    pub(crate) members: Vec<SetMember>,
}

/// One pack of a set.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SetMember {
    pub id: String,
    pub version: String,
}

/// What [`compose`] found: the load order, and why the set cannot play (or
/// what one pack overrides of another).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StackReport {
    /// The member pack ids, in load order.
    pub order: Vec<String>,
    /// Problems that refuse the set.
    pub errors: Vec<String>,
    /// Overrides the set plays with: a setting or an entry a later pack
    /// replaces.
    pub warnings: Vec<String>,
    /// Two members aiming at the same game data under different ids
    /// ([`Clash`]); each is also worded in `errors` or `warnings`.
    pub clashes: Vec<Clash>,
}

/// Two members of a set that change the same thing in the game under
/// different ids or files: the clash a by-id merge cannot see.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Clash {
    /// What both change, worded for a player (`the encounters of scene
    /// "town01"`).
    pub target: String,
    /// The pack earlier in load order, its entry, and the file holding it.
    pub earlier: String,
    pub earlier_entry: String,
    pub earlier_file: String,
    /// The pack later in load order, its entry, and the file holding it.
    pub later: String,
    pub later_entry: String,
    pub later_file: String,
    /// What the set does about it.
    pub outcome: ClashOutcome,
}

/// How a [`Clash`] resolves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ClashOutcome {
    /// The set cannot play: the later pack does not require the earlier.
    Refused,
    /// The later pack requires the earlier and its entry replaces it.
    LaterWins,
    /// The later pack requires the earlier and both are kept (the engine
    /// takes whichever it meets first).
    BothKept,
}

impl Clash {
    /// The clash as one line, the way `errors` / `warnings` word it.
    pub fn line(&self) -> String {
        match self.outcome {
            ClashOutcome::Refused => format!(
                "{} ({}) and {} ({}) both change {}",
                self.earlier, self.earlier_entry, self.later, self.later_entry, self.target
            ),
            ClashOutcome::LaterWins => format!(
                "{} ({}) replaces {} ({}) for {}",
                self.later, self.later_entry, self.earlier, self.earlier_entry, self.target
            ),
            ClashOutcome::BothKept => format!(
                "{} ({}) and {} ({}) both change {}; both are kept",
                self.earlier, self.earlier_entry, self.later, self.later_entry, self.target
            ),
        }
    }
}

impl StackReport {
    /// No error: the set plays.
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }
}

struct Member {
    manifest: PackManifest,
    files: PackFiles,
    /// The member's position in the order the player listed the set.
    listed: usize,
}

/// Order `packs` (each a pack's file tree, listed in the player's order) by
/// `requires` and merge them into one tree. Returns the merged tree with the
/// report, or the report alone when the set cannot play.
pub fn compose(packs: Vec<PackFiles>) -> Result<(PackFiles, StackReport), StackReport> {
    let mut report = StackReport::default();
    let mut members = Vec::new();
    for (listed, files) in packs.into_iter().enumerate() {
        match read_manifest(&files) {
            Ok(manifest) => members.push(Member {
                manifest,
                files,
                listed,
            }),
            Err(e) => report.errors.push(format!("pack {}: {e}", listed + 1)),
        }
    }
    if !report.errors.is_empty() {
        return Err(report);
    }
    if members.len() == 1 {
        let mut m = members.pop().expect("one member");
        m.files.remove(SET_FILE);
        report.order.push(m.manifest.id.clone());
        return Ok((m.files, report));
    }
    let order = match load_order(&members, &mut report) {
        Some(o) => o,
        None => return Err(report),
    };
    let members: Vec<Member> = {
        let mut slots: Vec<Option<Member>> = members.into_iter().map(Some).collect();
        order
            .iter()
            .map(|&i| slots[i].take().expect("each once"))
            .collect()
    };
    report.order = members.iter().map(|m| m.manifest.id.clone()).collect();
    let ids: BTreeSet<String> = report.order.iter().cloned().collect();
    let mut merged = merge(&members, &ids, &mut report);
    target_clashes(&members, &mut merged, &mut report);
    if report.errors.is_empty() {
        Ok((merged, report))
    } else {
        Err(report)
    }
}

fn read_manifest(files: &PackFiles) -> Result<PackManifest, String> {
    let bytes = files.get("pack.toml").ok_or("pack.toml is missing")?;
    let text = std::str::from_utf8(bytes).map_err(|_| "pack.toml is not UTF-8".to_string())?;
    toml::from_str(text).map_err(|e| format!("pack.toml: {e}"))
}

/// The `requires` graph's topological order, ties broken by the listed
/// order; `None` (with the reasons in `report`) when a requirement is
/// missing or the wrong version, a pack is listed twice, the graph has a
/// cycle, or a member's `conflicts` names another member.
fn load_order(members: &[Member], report: &mut StackReport) -> Option<Vec<usize>> {
    let by_id: BTreeMap<&str, usize> = members
        .iter()
        .enumerate()
        .map(|(i, m)| (m.manifest.id.as_str(), i))
        .collect();
    if by_id.len() != members.len() {
        let mut seen = BTreeSet::new();
        for m in members {
            if !seen.insert(m.manifest.id.as_str()) {
                report
                    .errors
                    .push(format!("pack {} is listed twice", m.manifest.id));
            }
        }
        return None;
    }
    let mut deps: Vec<Vec<usize>> = vec![Vec::new(); members.len()];
    for (i, m) in members.iter().enumerate() {
        for text in &m.manifest.requires {
            let Ok(dep) = PackDep::parse(text) else {
                continue;
            };
            match by_id.get(dep.id.as_str()) {
                Some(&j) if dep.matches(&members[j].manifest.id, &members[j].manifest.version) => {
                    deps[i].push(j)
                }
                Some(&j) => report.errors.push(format!(
                    "{} needs {dep}; {} {} is in the set",
                    m.manifest.id, members[j].manifest.id, members[j].manifest.version
                )),
                None => report.errors.push(format!(
                    "{} needs {dep}, which is not in the set",
                    m.manifest.id
                )),
            }
        }
        for text in &m.manifest.conflicts {
            let Ok(dep) = PackDep::parse(text) else {
                continue;
            };
            if let Some(&j) = by_id.get(dep.id.as_str())
                && j != i
                && dep.matches(&members[j].manifest.id, &members[j].manifest.version)
            {
                report.errors.push(format!(
                    "{} conflicts with {} {}; they cannot play together",
                    m.manifest.id, members[j].manifest.id, members[j].manifest.version
                ));
            }
        }
    }
    if !report.errors.is_empty() {
        return None;
    }
    // Kahn's algorithm, always taking the earliest-listed ready pack.
    let mut placed = vec![false; members.len()];
    let mut order = Vec::with_capacity(members.len());
    while order.len() < members.len() {
        let next = (0..members.len())
            .filter(|&i| !placed[i] && deps[i].iter().all(|&j| placed[j]))
            .min_by_key(|&i| members[i].listed);
        match next {
            Some(i) => {
                placed[i] = true;
                order.push(i);
            }
            None => {
                let stuck: Vec<&str> = (0..members.len())
                    .filter(|&i| !placed[i])
                    .map(|i| members[i].manifest.id.as_str())
                    .collect();
                report.errors.push(format!(
                    "the packs {} require each other in a cycle",
                    stuck.join(", ")
                ));
                return None;
            }
        }
    }
    Some(order)
}

/// Does `later` require `earlier` (directly).
fn requires(later: &PackManifest, earlier: &str) -> bool {
    later
        .requires
        .iter()
        .any(|r| crate::manifest::dep_id(r) == earlier)
}

/// Who set a merged value: the member's index in load order.
type Owners = BTreeMap<String, usize>;

fn merge(members: &[Member], ids: &BTreeSet<String>, report: &mut StackReport) -> PackFiles {
    let mut out = PackFiles::new();
    // A party override rewrites the game's boot files, and there is one
    // party: the last member in load order that carries `party.toml` gives
    // it, the others' are dropped, and the report names each one dropped.
    let carriers: Vec<usize> = (0..members.len())
        .filter(|&k| members[k].files.contains_key(PARTY_FILE))
        .collect();
    let party_from = carriers.last().copied();
    if let Some(&last) = carriers.last() {
        for &k in &carriers[..carriers.len() - 1] {
            report.warnings.push(format!(
                "only one party applies: {}'s {PARTY_FILE} replaces {}'s",
                members[last].manifest.id, members[k].manifest.id
            ));
        }
    }
    // Section files, merged as TOML values.
    for &section in SECTION_FILES {
        let mut acc = Table::new();
        let mut owners = Owners::new();
        let mut any = false;
        for (k, m) in members.iter().enumerate() {
            let Some(bytes) = m.files.get(section) else {
                continue;
            };
            if section == PARTY_FILE && Some(k) != party_from {
                continue;
            }
            let parsed = std::str::from_utf8(bytes)
                .map_err(|_| "not UTF-8".to_string())
                .and_then(|t| t.parse::<Table>().map_err(|e| e.to_string()));
            let mut table = match parsed {
                Ok(t) => t,
                Err(e) => {
                    report
                        .errors
                        .push(format!("{}: {section}: {e}", m.manifest.id));
                    continue;
                }
            };
            any = true;
            unqualify_table(&mut table, ids);
            merge_table(&mut acc, table, 0, section, k, members, &mut owners, report);
        }
        if any {
            out.insert(
                section.to_string(),
                toml::to_string(&acc).unwrap_or_default().into_bytes(),
            );
        }
    }
    // Maps and assets: one file per path.
    let mut file_owner: BTreeMap<String, usize> = BTreeMap::new();
    for (k, m) in members.iter().enumerate() {
        for (path, bytes) in &m.files {
            let is_map = path.starts_with("maps/");
            if !is_map && !path.starts_with("assets/") {
                continue;
            }
            let bytes = if is_map {
                match std::str::from_utf8(bytes)
                    .ok()
                    .and_then(|t| t.parse::<Table>().ok())
                {
                    Some(mut t) => {
                        unqualify_table(&mut t, ids);
                        toml::to_string(&t).unwrap_or_default().into_bytes()
                    }
                    None => bytes.clone(),
                }
            } else {
                bytes.clone()
            };
            match file_owner.get(path) {
                None => {
                    file_owner.insert(path.clone(), k);
                    out.insert(path.clone(), bytes);
                }
                Some(_) if out.get(path) == Some(&bytes) => {}
                // The set shows the first pack's cover, so another pack's is
                // no content, and nearly every pack names its own the same.
                Some(_) if m.manifest.cover.as_ref() == Some(path) => {}
                Some(&j) if j > 0 && members[j].manifest.cover.as_ref() == Some(path) => {
                    file_owner.insert(path.clone(), k);
                    out.insert(path.clone(), bytes);
                }
                Some(&j) => {
                    let (earlier, later) = (&members[j].manifest, &m.manifest);
                    if requires(later, &earlier.id) {
                        report
                            .warnings
                            .push(format!("{} replaces {}'s {path}", later.id, earlier.id));
                        file_owner.insert(path.clone(), k);
                        out.insert(path.clone(), bytes);
                    } else {
                        report.errors.push(format!(
                            "{} and {} both define {path}",
                            earlier.id, later.id
                        ));
                    }
                }
            }
        }
    }
    // The manifest: the first pack's identity, the set's names.
    let first = &members[0].manifest;
    let mut manifest = first.clone();
    manifest.name = members
        .iter()
        .map(|m| m.manifest.name.as_str())
        .collect::<Vec<_>>()
        .join(" + ");
    manifest.short_name = Some(format!("{} +{}", first.short_label(), members.len() - 1))
        .filter(|s| s.chars().count() <= crate::manifest::MAX_SHORT_NAME_LEN);
    let mut authors: Vec<String> = Vec::new();
    for m in members {
        for a in &m.manifest.authors {
            if !authors.contains(a) {
                authors.push(a.clone());
            }
        }
    }
    manifest.authors = authors;
    manifest.description = members
        .iter()
        .map(|m| format!("{} {}", m.manifest.name, m.manifest.version))
        .collect::<Vec<_>>()
        .join("; ");
    manifest.requires.clear();
    manifest.conflicts.clear();
    manifest.schema = members
        .iter()
        .map(|m| m.manifest.schema)
        .max()
        .unwrap_or(manifest.schema);
    manifest.min_engine = members
        .iter()
        .filter_map(|m| m.manifest.min_engine.clone())
        .max_by(|a, b| {
            crate::version::Version::parse(a)
                .zip(crate::version::Version::parse(b))
                .map_or(std::cmp::Ordering::Equal, |(x, y)| x.cmp(&y))
        });
    out.insert(
        "pack.toml".into(),
        toml::to_string(&manifest).unwrap_or_default().into_bytes(),
    );
    let set = SetFile {
        members: members
            .iter()
            .map(|m| SetMember {
                id: m.manifest.id.clone(),
                version: m.manifest.version.clone(),
            })
            .collect(),
    };
    out.insert(
        SET_FILE.into(),
        toml::to_string(&set).unwrap_or_default().into_bytes(),
    );
    for doc in crate::DOC_FILES {
        if let Some(b) = members[0].files.get(*doc) {
            out.insert((*doc).to_string(), b.clone());
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn merge_table(
    acc: &mut Table,
    incoming: Table,
    depth: usize,
    path: &str,
    k: usize,
    members: &[Member],
    owners: &mut Owners,
    report: &mut StackReport,
) {
    for (key, value) in incoming {
        let here = if depth == 0 {
            format!("{path}: {key}")
        } else {
            format!("{path}.{key}")
        };
        let Some(existing) = acc.get_mut(&key) else {
            owners.insert(here, k);
            acc.insert(key, value);
            continue;
        };
        let owner = owners.get(&here).copied().unwrap_or(0);
        match (existing, value) {
            // A section's map of content ids (`[lines.x]`, `[sounds.x]`):
            // merge inside it. A settings table (`[xp_curve]`) is one
            // setting and falls through to the override below.
            (Value::Table(a), Value::Table(b)) if depth == 0 && is_id_map(a) && is_id_map(&b) => {
                merge_table(a, b, depth + 1, &here, k, members, owners, report);
            }
            // Arrays of tables: side by side, an `id` defined twice resolved
            // like a content id.
            (Value::Array(a), Value::Array(b)) if a.iter().chain(b.iter()).all(Value::is_table) => {
                for entry in b {
                    let id = entry.get("id").and_then(Value::as_str).map(str::to_string);
                    let clash = id.as_ref().and_then(|id| {
                        a.iter()
                            .position(|e| e.get("id").and_then(Value::as_str) == Some(id))
                    });
                    match clash {
                        None => {
                            if let Some(id) = &id {
                                owners.insert(format!("{here}#{id}"), k);
                            }
                            a.push(entry);
                        }
                        Some(at) => {
                            let id = id.expect("clash has an id");
                            let who = owners
                                .get(&format!("{here}#{id}"))
                                .copied()
                                .unwrap_or(owner);
                            if replace_or_refuse(
                                &format!("{here} entry {id:?}"),
                                who,
                                k,
                                members,
                                report,
                            ) {
                                owners.insert(format!("{here}#{id}"), k);
                                a[at] = entry;
                            }
                        }
                    }
                }
            }
            // A content id defined by two packs.
            (existing @ Value::Table(_), value) if depth > 0 => {
                if replace_or_refuse(&here, owner, k, members, report) {
                    owners.insert(here, k);
                    *existing = value;
                }
            }
            // A setting: the later pack wins.
            (existing, value) => {
                if *existing != value {
                    report.warnings.push(format!(
                        "{} overrides {}'s {here}",
                        members[k].manifest.id, members[owner].manifest.id
                    ));
                }
                owners.insert(here, k);
                *existing = value;
            }
        }
    }
}

/// A table whose every value is a table: a map of content ids.
fn is_id_map(t: &Table) -> bool {
    t.iter().all(|(_, v)| v.is_table())
}

/// Two members define the same thing at `what`: the later wins when it
/// requires the earlier (a warning), else the set is refused. Returns
/// whether the later replaces it.
fn replace_or_refuse(
    what: &str,
    earlier: usize,
    later: usize,
    members: &[Member],
    report: &mut StackReport,
) -> bool {
    let (e, l) = (&members[earlier].manifest, &members[later].manifest);
    if requires(l, &e.id) {
        report
            .warnings
            .push(format!("{} replaces {}'s {what}", l.id, e.id));
        true
    } else {
        report
            .errors
            .push(format!("{} and {} both define {what}", e.id, l.id));
        false
    }
}

/// Rewrite every string `member:thing` (a whole string, `thing` a content
/// id) to `thing`.
fn unqualify_table(t: &mut Table, ids: &BTreeSet<String>) {
    for (_, v) in t.iter_mut() {
        unqualify(v, ids);
    }
}

fn unqualify(v: &mut Value, ids: &BTreeSet<String>) {
    match v {
        Value::String(s) => {
            if let Some((pack, rest)) = s.split_once(':')
                && ids.contains(pack)
                && crate::manifest::is_valid_content_id(rest)
            {
                *s = rest.to_string();
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| unqualify(x, ids)),
        Value::Table(t) => unqualify_table(t, ids),
        _ => {}
    }
}

/// What kind of game data an [`Aim`] changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AimKind {
    /// A `[[encounters]]` entry: what one scene (or pack table) rolls.
    Encounters,
    /// An art's arrows for one character.
    ArtInput,
    /// A map entrance: tiles of a retail scene that lead into a pack map.
    Entrance,
}

/// One thing in the game a member changes, keyed by the thing rather than
/// by the member's id for it.
struct Aim {
    member: usize,
    kind: AimKind,
    /// Two aims clash when their keys are equal (and, for an entrance, the
    /// rectangles overlap).
    key: String,
    /// The thing, worded for a player.
    target: String,
    /// The member's own entry for it, and the file holding it.
    entry: String,
    file: String,
    /// An entrance's field-grid rectangle.
    rect: Option<[u8; 4]>,
    /// The member's id for it (an art id, a map path), when it has one:
    /// the same id in two members is the by-id merge's to resolve.
    id: Option<String>,
}

fn parse_table(bytes: &[u8]) -> Option<Table> {
    std::str::from_utf8(bytes).ok()?.parse::<Table>().ok()
}

/// The arrows of an art as the bank compares them: `L` / `R` / `U` / `D`,
/// spaces and commas dropped.
fn arrows(commands: &str) -> String {
    commands
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Every thing in the game member `k` changes that another pack could
/// change under an id of its own.
fn aims(k: usize, m: &Member) -> Vec<Aim> {
    let mut out = Vec::new();
    if let Some(t) = m.files.get("battle.toml").and_then(|b| parse_table(b))
        && let Some(Value::Array(list)) = t.get("encounters")
    {
        for e in list {
            if let Some(scene) = e.get("scene").and_then(Value::as_str) {
                out.push(Aim {
                    member: k,
                    kind: AimKind::Encounters,
                    key: format!("encounters:{scene}"),
                    target: format!("the encounters of scene {scene:?}"),
                    entry: "battle.toml [[encounters]]".into(),
                    file: "battle.toml".into(),
                    rect: None,
                    id: None,
                });
            }
        }
    }
    if let Some(t) = m.files.get("arts.toml").and_then(|b| parse_table(b))
        && let Some(Value::Table(arts)) = t.get("arts")
    {
        for (id, a) in arts {
            let cmds = arrows(a.get("commands").and_then(Value::as_str).unwrap_or(""));
            if cmds.is_empty() {
                continue;
            }
            let who = a.get("character").and_then(Value::as_str).unwrap_or("vahn");
            out.push(Aim {
                member: k,
                kind: AimKind::ArtInput,
                key: format!("art:{who}:{cmds}"),
                target: format!("{who}'s arts input {cmds}"),
                entry: format!("art {id:?}"),
                file: "arts.toml".into(),
                rect: None,
                id: Some(id.clone()),
            });
        }
    }
    for (path, bytes) in &m.files {
        if !path.starts_with("maps/") {
            continue;
        }
        let Some(t) = parse_table(bytes) else {
            continue;
        };
        let Some(Value::Array(list)) = t.get("entrances") else {
            continue;
        };
        for e in list {
            let scene = e
                .get("scene")
                .and_then(|s| s.get("name"))
                .and_then(Value::as_str);
            let rect: Option<Vec<u8>> = e.get("rect").and_then(Value::as_array).map(|r| {
                r.iter()
                    .filter_map(|v| v.as_integer().and_then(|i| u8::try_from(i).ok()))
                    .collect()
            });
            let (Some(scene), Some(&[x0, z0, x1, z1])) = (scene, rect.as_deref()) else {
                continue;
            };
            let eid = e.get("id").and_then(Value::as_str).unwrap_or("");
            out.push(Aim {
                member: k,
                kind: AimKind::Entrance,
                key: format!("entrance:{scene}"),
                target: format!("scene {scene:?} tiles [{x0}, {z0}, {x1}, {z1}] (an entrance)"),
                entry: if eid.is_empty() {
                    format!("{path} entrance")
                } else {
                    format!("{path} entrance {eid:?}")
                },
                file: path.clone(),
                rect: Some([x0, z0, x1, z1]),
                id: Some(path.clone()),
            });
        }
    }
    out
}

fn rects_overlap(a: [u8; 4], b: [u8; 4]) -> bool {
    let span = |p: u8, q: u8| (p.min(q), p.max(q));
    let ((ax0, ax1), (az0, az1)) = (span(a[0], a[2]), span(a[1], a[3]));
    let ((bx0, bx1), (bz0, bz1)) = (span(b[0], b[2]), span(b[1], b[3]));
    ax0 <= bx1 && bx0 <= ax1 && az0 <= bz1 && bz0 <= az1
}

/// Find members that change the same game data under different ids (two
/// encounter overrides of one scene, two arts on one input, two entrances
/// on the same tiles), which the by-id merge keeps side by side. An
/// unrelated pair refuses the set; when the later pack requires the
/// earlier, an encounter override replaces the earlier one in `merged`, two
/// entrances are both kept (with a warning), and an arts input still
/// refuses, since the arts bank matches one art per input.
fn target_clashes(members: &[Member], merged: &mut PackFiles, report: &mut StackReport) {
    let mut by_key: BTreeMap<String, Vec<Aim>> = BTreeMap::new();
    for (k, m) in members.iter().enumerate() {
        for a in aims(k, m) {
            by_key.entry(a.key.clone()).or_default().push(a);
        }
    }
    let mut replaced_scenes: BTreeSet<String> = BTreeSet::new();
    for aims in by_key.values() {
        for (j, later) in aims.iter().enumerate() {
            for earlier in &aims[..j] {
                if earlier.member == later.member
                    || (earlier.id.is_some() && earlier.id == later.id)
                {
                    continue;
                }
                if let (Some(a), Some(b)) = (earlier.rect, later.rect)
                    && !rects_overlap(a, b)
                {
                    continue;
                }
                let (e, l) = (
                    &members[earlier.member].manifest,
                    &members[later.member].manifest,
                );
                let outcome = match (requires(l, &e.id), later.kind) {
                    (false, _) | (true, AimKind::ArtInput) => ClashOutcome::Refused,
                    (true, AimKind::Encounters) => ClashOutcome::LaterWins,
                    (true, AimKind::Entrance) => ClashOutcome::BothKept,
                };
                let clash = Clash {
                    target: later.target.clone(),
                    earlier: e.id.clone(),
                    earlier_entry: earlier.entry.clone(),
                    earlier_file: earlier.file.clone(),
                    later: l.id.clone(),
                    later_entry: later.entry.clone(),
                    later_file: later.file.clone(),
                    outcome,
                };
                if outcome == ClashOutcome::LaterWins && later.kind == AimKind::Encounters {
                    replaced_scenes.insert(later.key["encounters:".len()..].to_string());
                }
                if outcome == ClashOutcome::Refused {
                    report.errors.push(clash.line());
                } else {
                    report.warnings.push(clash.line());
                }
                report.clashes.push(clash);
            }
        }
    }
    // A replaced encounter override: the merged array holds the members'
    // entries in load order, so the scene's last entry is the winner's.
    if !replaced_scenes.is_empty()
        && let Some(mut t) = merged.get("battle.toml").and_then(|b| parse_table(b))
        && let Some(Value::Array(list)) = t.get_mut("encounters")
    {
        let scene_of = |v: &Value| v.get("scene").and_then(Value::as_str).map(str::to_string);
        let mut keep = vec![true; list.len()];
        for (i, v) in list.iter().enumerate() {
            if let Some(s) = scene_of(v).filter(|s| replaced_scenes.contains(s)) {
                keep[i] = !list[i + 1..]
                    .iter()
                    .any(|w| scene_of(w).as_deref() == Some(s.as_str()));
            }
        }
        let mut n = 0;
        list.retain(|_| {
            n += 1;
            keep[n - 1]
        });
        merged.insert(
            "battle.toml".into(),
            toml::to_string(&t).unwrap_or_default().into_bytes(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(id: &str, extra: &str, files: &[(&str, &str)]) -> PackFiles {
        let mut f = PackFiles::new();
        f.insert(
            "pack.toml".into(),
            format!("id = \"{id}\"\nname = \"{id} pack\"\nversion = \"1.0.0\"\n{extra}")
                .into_bytes(),
        );
        for (p, t) in files {
            f.insert((*p).into(), t.as_bytes().to_vec());
        }
        f
    }

    fn text(f: &PackFiles, p: &str) -> String {
        String::from_utf8(f[p].clone()).unwrap()
    }

    #[test]
    fn one_pack_is_returned_unchanged() {
        let a = pack("a", "", &[("dialog.toml", "[lines.hi]\ntext = \"x\"\n")]);
        let (out, r) = compose(vec![a.clone()]).unwrap();
        assert_eq!(out, a);
        assert_eq!(r.order, ["a"]);
    }

    #[test]
    fn a_merged_pack_names_its_members_and_a_pack_cannot() {
        let forged = "[[members]]\nid = \"z\"\nversion = \"9.0.0\"\n";
        let a = pack("a", "", &[(SET_FILE, forged)]);
        let (one, _) = compose(vec![a.clone()]).unwrap();
        assert!(!one.contains_key(SET_FILE));
        let (out, _) = compose(vec![a, pack("b", "", &[])]).unwrap();
        let set = crate::ExpansionPack::from_files(&out).unwrap();
        assert_eq!(set.member_version("a"), Some("1.0.0"));
        assert_eq!(set.member_version("b"), Some("1.0.0"));
        assert_eq!(set.member_version("z"), None);
    }

    /// `requires` decides the order whatever the listed order; content sits
    /// side by side and qualified references lose their prefix.
    #[test]
    fn requires_orders_the_set_and_content_merges() {
        let base = pack(
            "base",
            "",
            &[("dialog.toml", "[lines.hi]\ntext = \"hello\"\n")],
        );
        let addon = pack(
            "addon",
            "requires = [\"base@^1\"]\n",
            &[
                (
                    "quests.toml",
                    "[[quests]]\nid = \"q\"\ntalk = \"base:hi\"\nself = \"addon:q\"\n",
                ),
                ("dialog.toml", "[lines.bye]\ntext = \"bye\"\n"),
            ],
        );
        let (out, r) = compose(vec![addon, base]).unwrap();
        assert_eq!(r.order, ["base", "addon"]);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        let dialog = text(&out, "dialog.toml");
        assert!(
            dialog.contains("hello") && dialog.contains("bye"),
            "{dialog}"
        );
        let quests = text(&out, "quests.toml");
        assert!(
            quests.contains("talk = \"hi\"") && quests.contains("self = \"q\""),
            "{quests}"
        );
        let m: PackManifest = toml::from_str(&text(&out, "pack.toml")).unwrap();
        assert_eq!(m.id, "base");
        assert_eq!(m.name, "base pack + addon pack");
        assert!(m.requires.is_empty());
    }

    /// Two packs with a cover each play together, under the first's.
    #[test]
    fn covers_do_not_clash() {
        let with_cover = |id: &str, art: &str| {
            pack(
                id,
                "cover = \"assets/cover.png\"\n",
                &[("assets/cover.png", art)],
            )
        };
        let (out, r) = compose(vec![with_cover("a", "one"), with_cover("b", "two")]).unwrap();
        assert!(r.errors.is_empty() && r.warnings.is_empty(), "{r:?}");
        assert_eq!(text(&out, "assets/cover.png"), "one");
    }

    /// The same content id from two unrelated packs refuses the set and
    /// names both; with `requires`, the later replaces it.
    #[test]
    fn a_clash_is_a_conflict_unless_the_later_requires_the_earlier() {
        let a = pack(
            "a",
            "",
            &[
                ("dialog.toml", "[lines.hi]\ntext = \"a\"\n"),
                ("maps/m.toml", "x = 1\n"),
            ],
        );
        let b = pack(
            "b",
            "",
            &[
                ("dialog.toml", "[lines.hi]\ntext = \"b\"\n"),
                ("maps/m.toml", "x = 2\n"),
            ],
        );
        let r = compose(vec![a.clone(), b]).unwrap_err();
        assert!(
            r.errors
                .iter()
                .any(|e| e.contains("a and b both define dialog.toml: lines.hi")),
            "{:?}",
            r.errors
        );
        assert!(
            r.errors
                .iter()
                .any(|e| e.contains("both define maps/m.toml")),
            "{:?}",
            r.errors
        );
        let b = pack(
            "b",
            "requires = [\"a\"]\n",
            &[("dialog.toml", "[lines.hi]\ntext = \"b\"\n")],
        );
        let (out, r) = compose(vec![a, b]).unwrap();
        assert!(text(&out, "dialog.toml").contains("\"b\""));
        assert!(
            r.warnings.iter().any(|w| w.contains("b replaces a's")),
            "{:?}",
            r.warnings
        );
    }

    /// Array entries with the same id clash; a setting is overridden by the
    /// later pack with a warning.
    #[test]
    fn array_ids_clash_and_settings_override() {
        let a = pack(
            "a",
            "",
            &[
                (
                    "cards.toml",
                    "[[cards]]\nid = \"c\"\n[[cards]]\nid = \"d\"\n",
                ),
                ("progression.toml", "exp_multiplier = 2\n"),
            ],
        );
        let b = pack(
            "b",
            "",
            &[
                ("cards.toml", "[[cards]]\nid = \"e\"\n"),
                ("progression.toml", "exp_multiplier = 3\n"),
            ],
        );
        let (out, r) = compose(vec![a.clone(), b]).unwrap();
        let cards = text(&out, "cards.toml");
        assert_eq!(cards.matches("[[cards]]").count(), 3, "{cards}");
        assert!(text(&out, "progression.toml").contains("3"));
        assert!(
            r.warnings
                .iter()
                .any(|w| w.contains("b overrides a's progression.toml: exp_multiplier")),
            "{:?}",
            r.warnings
        );
        let b = pack("b", "", &[("cards.toml", "[[cards]]\nid = \"d\"\n")]);
        let r = compose(vec![a, b]).unwrap_err();
        assert!(
            r.errors.iter().any(|e| e.contains("entry \"d\"")),
            "{:?}",
            r.errors
        );
    }

    #[test]
    fn missing_requirements_conflicts_and_cycles_refuse() {
        let a = pack("a", "requires = [\"z\"]\n", &[]);
        let b = pack("b", "", &[]);
        let r = compose(vec![a, b.clone()]).unwrap_err();
        assert!(
            r.errors[0].contains("a needs z, which is not in the set"),
            "{:?}",
            r.errors
        );
        let a = pack("a", "conflicts = [\"b\"]\n", &[]);
        let r = compose(vec![a, b.clone()]).unwrap_err();
        assert!(r.errors[0].contains("a conflicts with b"), "{:?}", r.errors);
        let a = pack("a", "requires = [\"b\"]\n", &[]);
        let b = pack("b", "requires = [\"a\"]\n", &[]);
        let r = compose(vec![a, b]).unwrap_err();
        assert!(r.errors[0].contains("cycle"), "{:?}", r.errors);
        let a = pack("a", "requires = [\"b@^2\"]\n", &[]);
        let b = pack("b", "", &[]);
        let r = compose(vec![a, b]).unwrap_err();
        assert!(
            r.errors[0].contains("b 1.0.0 is in the set"),
            "{:?}",
            r.errors
        );
    }

    /// The listed order breaks ties between packs that do not require each
    /// other.
    #[test]
    fn listed_order_breaks_ties() {
        let a = pack("a", "", &[]);
        let b = pack("b", "", &[]);
        let c = pack("c", "", &[]);
        let (_, r) = compose(vec![c, a, b]).unwrap();
        assert_eq!(r.order, ["c", "a", "b"]);
    }

    /// The sample pack under a small add-on that requires it composes into
    /// a tree that parses and validates clean, the add-on's curve winning.
    #[test]
    fn the_sample_pack_with_an_add_on_validates() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample");
        let sample = crate::read_files(&root).unwrap();
        let addon = pack(
            "harder",
            "requires = [\"sample\"]\nauthors = [\"t\"]\ndescription = \"d\"\nlicense = \"CC0-1.0\"\n",
            &[
                (
                    "progression.toml",
                    "xp_mul = 1.0\n[xp_curve]\nkind = \"retail\"\n",
                ),
                (
                    "dialog.toml",
                    "[lines.harder_hello]\ntext = \"Harder now.\"\n",
                ),
            ],
        );
        let (out, r) = compose(vec![addon, sample.clone()]).unwrap();
        assert_eq!(r.order, ["sample", "harder"]);
        assert!(
            r.warnings
                .iter()
                .any(|w| w.contains("harder overrides sample's progression.toml: xp_curve")),
            "{:?}",
            r.warnings
        );
        let p = crate::ExpansionPack::from_files(&out).expect("the merged tree parses");
        assert_eq!(p.manifest.id, "sample");
        assert!(p.dialog.lines.contains_key("harder_hello"));
        assert_eq!(
            p.maps.len(),
            crate::ExpansionPack::from_files(&sample)
                .unwrap()
                .maps
                .len()
        );
        let issues = crate::validate::validate_files(&out, None);
        let errors = crate::share::error_lines(&issues);
        assert!(errors.is_empty(), "{errors:?}");
        // The same pack twice is refused.
        assert!(compose(vec![sample.clone(), sample]).is_err());
    }

    /// Only one party applies: the last carrier in load order gives it and
    /// the report names the one dropped.
    #[test]
    fn the_last_party_override_in_load_order_applies() {
        let a = pack("a", "", &[("party.toml", "x = 1\n")]);
        let b = pack("b", "requires = [\"a\"]\n", &[("party.toml", "x = 2\n")]);
        let (out, r) = compose(vec![b, a.clone()]).unwrap();
        assert_eq!(r.order, ["a", "b"]);
        assert!(text(&out, "party.toml").contains('2'));
        assert!(
            r.warnings
                .iter()
                .any(|w| w.contains("only one party applies: b's party.toml replaces a's")),
            "{:?}",
            r.warnings
        );
        let c = pack("c", "", &[("dialog.toml", "[lines.hi]\ntext = \"x\"\n")]);
        let (out, _) = compose(vec![a, c]).unwrap();
        assert!(out.contains_key("party.toml"));
    }

    /// Two encounter overrides of one scene under no shared id: unrelated
    /// packs are refused, naming the scene and both packs; when the later
    /// requires the earlier, its override replaces the earlier one.
    #[test]
    fn two_encounter_overrides_of_one_scene_clash_by_target() {
        let enc = |f: &str| {
            format!(
                "[[encounters]]\nscene = \"town01\"\nformations = [{{ formation = \"{f}\", weight = 1 }}]\n"
            )
        };
        let a = pack("a", "", &[("battle.toml", &enc("fa"))]);
        let b = pack("b", "", &[("battle.toml", &enc("fb"))]);
        let r = compose(vec![a.clone(), b]).unwrap_err();
        assert_eq!(r.clashes.len(), 1, "{:?}", r.clashes);
        assert_eq!(r.clashes[0].outcome, ClashOutcome::Refused);
        assert!(
            r.errors
                .iter()
                .any(|e| e.contains("a (battle.toml [[encounters]]) and b")
                    && e.contains("the encounters of scene \"town01\"")),
            "{:?}",
            r.errors
        );
        let b = pack("b", "requires = [\"a\"]\n", &[("battle.toml", &enc("fb"))]);
        let (out, r) = compose(vec![a, b]).unwrap();
        assert_eq!(r.clashes[0].outcome, ClashOutcome::LaterWins);
        assert!(
            r.warnings
                .iter()
                .any(|w| w.contains("b (battle.toml [[encounters]]) replaces a (battle.toml [[encounters]]) for the encounters")),
            "{:?}",
            r.warnings
        );
        let battle = text(&out, "battle.toml");
        assert_eq!(battle.matches("town01").count(), 1, "{battle}");
        assert!(
            battle.contains("fb") && !battle.contains("\"fa\""),
            "{battle}"
        );
        // Different scenes are no clash.
        let c = pack(
            "c",
            "",
            &[(
                "battle.toml",
                "[[encounters]]\nscene = \"town02\"\nformations = []\n",
            )],
        );
        let a = pack("a", "", &[("battle.toml", &enc("fa"))]);
        let (_, r) = compose(vec![a, c]).unwrap();
        assert!(r.clashes.is_empty());
    }

    /// Two arts on one character's input clash whatever the requires
    /// graph; another character's same arrows do not.
    #[test]
    fn two_arts_on_one_input_clash() {
        let a = pack(
            "a",
            "",
            &[(
                "arts.toml",
                "[arts.spin]\ncharacter = \"vahn\"\ncommands = \"L R U\"\n",
            )],
        );
        let b = pack(
            "b",
            "requires = [\"a\"]\n",
            &[(
                "arts.toml",
                "[arts.whirl]\ncharacter = \"vahn\"\ncommands = \"LRU\"\n",
            )],
        );
        let r = compose(vec![a.clone(), b]).unwrap_err();
        assert!(
            r.errors.iter().any(|e| e.contains("vahn's arts input LRU")
                && e.contains("art \"spin\"")
                && e.contains("art \"whirl\"")),
            "{:?}",
            r.errors
        );
        let c = pack(
            "c",
            "",
            &[(
                "arts.toml",
                "[arts.whirl]\ncharacter = \"noa\"\ncommands = \"LRU\"\n",
            )],
        );
        assert!(compose(vec![a, c]).is_ok());
    }

    /// Entrances on overlapping tiles of one scene clash; apart, or in
    /// another scene, they do not; under `requires` both are kept with a
    /// warning.
    #[test]
    fn overlapping_entrances_clash() {
        let map = |rect: &str, scene: &str| {
            format!(
                "[[entrances]]\nid = \"door\"\nscene = {{ kind = \"scene\", name = \"{scene}\" }}\nrect = {rect}\n"
            )
        };
        let a = pack(
            "a",
            "",
            &[("maps/am.toml", &map("[10, 10, 12, 12]", "town01"))],
        );
        let b = pack(
            "b",
            "",
            &[("maps/bm.toml", &map("[12, 12, 14, 14]", "town01"))],
        );
        let r = compose(vec![a.clone(), b]).unwrap_err();
        assert!(
            r.errors
                .iter()
                .any(|e| e.contains("maps/am.toml entrance \"door\"")
                    && e.contains("scene \"town01\" tiles")),
            "{:?}",
            r.errors
        );
        let apart = pack(
            "b",
            "",
            &[("maps/bm.toml", &map("[13, 13, 14, 14]", "town01"))],
        );
        assert!(compose(vec![a.clone(), apart]).is_ok());
        let elsewhere = pack(
            "b",
            "",
            &[("maps/bm.toml", &map("[10, 10, 12, 12]", "town02"))],
        );
        assert!(compose(vec![a.clone(), elsewhere]).is_ok());
        let b = pack(
            "b",
            "requires = [\"a\"]\n",
            &[("maps/bm.toml", &map("[12, 12, 14, 14]", "town01"))],
        );
        let (_, r) = compose(vec![a, b]).unwrap();
        assert_eq!(r.clashes[0].outcome, ClashOutcome::BothKept);
        assert!(
            r.warnings.iter().any(|w| w.ends_with("both are kept")),
            "{:?}",
            r.warnings
        );
    }
}

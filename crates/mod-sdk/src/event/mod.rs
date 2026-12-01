//! The event script: a readable, line-per-step source for `cutscenes.toml`.
//!
//! An event file (`events/<name>.event`) holds one or more cutscenes. Each
//! step is a line - a verb from the cutscene vocabulary, its positional
//! values, then `key=value` pairs - and the compiler turns it into exactly
//! the `cutscenes.toml` step the format defines, through the format's own
//! serde types, so a script can say nothing a hand-written step could not.
//!
//! ```text
//! cutscene harbor_welcome {
//!     title "Welcome to the harbour"
//!     map harbor
//!     on talk harbor_master
//!
//!     face player toward=harbor_master
//!     say "Ahoy! The tower's bell rang last night." speaker="Harbour master"
//!     ask "Will you go and look?" "Aye." -> yes "Not now." -> no
//!     label yes
//!     set_flag harbor_quest
//!     give_item 1 2
//!     warp map tower_base
//!     label no
//!     say "Suit yourself."
//! }
//! ```
//!
//! On top of the plain `verb key=value` form there is a little sugar, each
//! piece compiling to plain steps: inline text on `say` / `banner` (a
//! `dialog.toml` line is generated), `ask` (a line with a menu and a jump
//! per option), `if ... goto` (a `branch`), `warp map` / `warp scene`,
//! `camera tile=` / `actor=`, and the flag words `nowait` and `run`. `on`
//! lines hook the cutscene to what plays it: talking to an NPC, arriving
//! on its map, a tile zone, a quest starting or completing.
//!
//! The script is source only. `legaia-mod build` compiles it into the
//! pack's TOML, and the bundle carries no script: a shared pack stays data
//! the engine's own kernels run.

pub mod lex;
pub mod verbs;

use std::collections::BTreeMap;

use legaia_expansion_format::cutscene::{CutsceneDef, Step, TrackDef};
use legaia_expansion_format::dialog::{DialogChoice, DialogLine};
use legaia_expansion_format::map::TileRect;
use legaia_expansion_format::quest::Prerequisites;

use lex::{Tok, is_bare, is_quoted, lex, value};
use verbs::{VERBS, Verb, keys, verb};

/// Where something came from: a source file and a 1-based line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub file: String,
    pub line: usize,
}

/// A compile error at a source line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptError {
    pub origin: Origin,
    pub message: String,
}

impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.origin.file, self.origin.line, self.message
        )
    }
}

/// What plays a cutscene, from an `on` line.
#[derive(Debug, Clone, PartialEq)]
pub enum HookKind {
    /// `on talk <npc>`: the NPC's `cutscene`.
    Talk { npc: String },
    /// `on arrive [repeat] [requires=...]`: the map's `enter_cutscenes`.
    Arrive {
        map: String,
        repeat: bool,
        requires: Prerequisites,
    },
    /// `on zone [c0, r0, c1, r1] [once] [press] [id=...] [requires=...]`: a
    /// trigger zone on the map.
    Zone {
        map: String,
        id: String,
        rect: TileRect,
        once: bool,
        press: bool,
        requires: Prerequisites,
    },
    /// `on quest_start <quest>`.
    QuestStart { quest: String },
    /// `on quest_complete <quest>`.
    QuestComplete { quest: String },
}

/// One `on` line.
#[derive(Debug, Clone, PartialEq)]
pub struct Hook {
    pub cutscene: String,
    pub kind: HookKind,
    pub origin: Origin,
}

/// Everything the event files of a project compile to.
#[derive(Debug, Clone, Default)]
pub struct Compiled {
    pub cutscenes: BTreeMap<String, CutsceneDef>,
    /// Lines generated from inline text, by id.
    pub lines: BTreeMap<String, DialogLine>,
    pub hooks: Vec<Hook>,
    /// Field paths of `cutscenes.toml` / `dialog.toml` and where each was
    /// written: `cutscenes.<id>.steps[3]` -> `events/a.event:12`.
    pub origins: Vec<(String, String, Origin)>,
}

impl Compiled {
    fn note(&mut self, path: &str, field: String, origin: &Origin) {
        self.origins.push((path.to_string(), field, origin.clone()));
    }
}

/// The property keys a cutscene block takes.
const PROPS: &[&str] = &["title", "map", "skippable", "lock_player", "letterbox"];

struct Block {
    id: String,
    def: CutsceneDef,
    origin: Origin,
    /// Inline lines numbered so far.
    said: usize,
    /// The track being written, if inside one.
    track: Option<(String, Vec<Step>, Origin)>,
}

/// Compile one event file's text into `out`. Returns every error; nothing
/// from a file with errors is kept.
pub fn compile(file: &str, text: &str, out: &mut Compiled) -> Vec<ScriptError> {
    let mut errors = Vec::new();
    let mut local = Compiled::default();
    let mut block: Option<Block> = None;
    for (n, line) in text.lines().enumerate() {
        let origin = Origin {
            file: file.to_string(),
            line: n + 1,
        };
        let err = |m: String| ScriptError {
            origin: origin.clone(),
            message: m,
        };
        let toks = match lex(line) {
            Ok(t) => t,
            Err(e) => {
                errors.push(err(e));
                continue;
            }
        };
        if toks.is_empty() {
            continue;
        }
        let head = toks[0].word().unwrap_or("");
        // Block structure.
        if toks.len() == 1 && head == "}" {
            match block.as_mut() {
                Some(b) if b.track.is_some() => {
                    let (name, steps, at) = b.track.take().expect("inside a track");
                    let f = format!("cutscenes.{}.tracks.{name}", b.id);
                    local.note("cutscenes.toml", f, &at);
                    b.def.tracks.insert(name, TrackDef { steps });
                }
                Some(_) => {
                    let b = block.take().expect("block");
                    finish(b, &mut local, &mut errors);
                }
                None => errors.push(err("`}` closes nothing".into())),
            }
            continue;
        }
        if head == "cutscene" {
            if let Some(b) = &block {
                errors.push(err(format!(
                    "cutscene `{}` (line {}) is not closed with `}}` before this one",
                    b.id, b.origin.line
                )));
                continue;
            }
            match (
                toks.get(1).and_then(Tok::word),
                toks.get(2).and_then(Tok::word),
            ) {
                (Some(id), Some("{")) if toks.len() == 3 => {
                    block = Some(Block {
                        id: id.to_string(),
                        def: CutsceneDef::default(),
                        origin: origin.clone(),
                        said: 0,
                        track: None,
                    });
                }
                _ => errors.push(err(
                    "a cutscene opens with `cutscene <id> {` on a line of its own".into(),
                )),
            }
            continue;
        }
        let Some(b) = block.as_mut() else {
            errors.push(err(format!(
                "`{head}` is outside a cutscene; open one with `cutscene <id> {{`"
            )));
            continue;
        };
        if head == "track" {
            if b.track.is_some() {
                errors.push(err("a track cannot open inside another track".into()));
                continue;
            }
            match (
                toks.get(1).and_then(Tok::word),
                toks.get(2).and_then(Tok::word),
            ) {
                (Some(name), Some("{")) if toks.len() == 3 => {
                    if b.def.tracks.contains_key(name) {
                        errors.push(err(format!("track `{name}` is written twice")));
                    }
                    b.track = Some((name.to_string(), Vec::new(), origin.clone()));
                }
                _ => errors.push(err(
                    "a track opens with `track <name> {` on a line of its own".into(),
                )),
            }
            continue;
        }
        if PROPS.contains(&head) {
            if b.track.is_some() {
                errors.push(err(format!(
                    "`{head}` belongs to the cutscene, not a track"
                )));
                continue;
            }
            if let Err(e) = prop(b, head, &toks[1..]) {
                errors.push(err(e));
            } else {
                let f = format!("cutscenes.{}.{head}", b.id);
                local.note("cutscenes.toml", f, &origin);
            }
            continue;
        }
        if head == "on" {
            match hook(b, &toks[1..]) {
                Ok(kind) => local.hooks.push(Hook {
                    cutscene: b.id.clone(),
                    kind,
                    origin: origin.clone(),
                }),
                Err(e) => errors.push(err(e)),
            }
            continue;
        }
        match step(b, &toks, &origin, &mut local) {
            Ok(s) => {
                let (field, steps) = match b.track.as_mut() {
                    Some((name, steps, _)) => {
                        (format!("cutscenes.{}.tracks.{name}.steps", b.id), steps)
                    }
                    None => (format!("cutscenes.{}.steps", b.id), &mut b.def.steps),
                };
                local.note(
                    "cutscenes.toml",
                    format!("{field}[{}]", steps.len()),
                    &origin,
                );
                steps.push(s);
            }
            Err(e) => errors.push(err(e)),
        }
    }
    if let Some(b) = block {
        errors.push(ScriptError {
            origin: b.origin.clone(),
            message: format!("cutscene `{}` is not closed with `}}`", b.id),
        });
    }
    if errors.is_empty() {
        for (id, c) in local.cutscenes {
            match out.cutscenes.entry(id) {
                std::collections::btree_map::Entry::Vacant(v) => {
                    v.insert(c);
                }
                std::collections::btree_map::Entry::Occupied(o) => {
                    let id = o.key();
                    let at = local
                        .origins
                        .iter()
                        .find(|(_, f, _)| *f == format!("cutscenes.{id}"))
                        .map(|(_, _, o)| o.clone())
                        .unwrap_or(Origin {
                            file: file.to_string(),
                            line: 1,
                        });
                    errors.push(ScriptError {
                        origin: at,
                        message: format!("cutscene `{id}` is defined in another event file too"),
                    });
                }
            }
        }
        for (id, l) in local.lines {
            out.lines.insert(id, l);
        }
        out.hooks.extend(local.hooks);
        out.origins.extend(local.origins);
    }
    errors
}

fn finish(b: Block, local: &mut Compiled, errors: &mut Vec<ScriptError>) {
    if b.track.is_some() {
        errors.push(ScriptError {
            origin: b.origin.clone(),
            message: "a track is not closed".into(),
        });
    }
    if local.cutscenes.contains_key(&b.id) {
        errors.push(ScriptError {
            origin: b.origin.clone(),
            message: format!("cutscene `{}` is written twice in this file", b.id),
        });
        return;
    }
    local.note("cutscenes.toml", format!("cutscenes.{}", b.id), &b.origin);
    local.cutscenes.insert(b.id, b.def);
}

fn one_word<'a>(what: &str, rest: &'a [Tok]) -> Result<&'a str, String> {
    match rest {
        [Tok::Word(w)] => Ok(w),
        _ => Err(format!("`{what}` takes one value")),
    }
}

fn read_bool(what: &str, rest: &[Tok]) -> Result<bool, String> {
    match value(one_word(what, rest)?)? {
        toml::Value::Boolean(b) => Ok(b),
        _ => Err(format!("`{what}` is `true` or `false`")),
    }
}

fn read_string(what: &str, rest: &[Tok]) -> Result<String, String> {
    match value(one_word(what, rest)?)? {
        toml::Value::String(s) => Ok(s),
        _ => Err(format!("`{what}` takes a string")),
    }
}

fn prop(b: &mut Block, key: &str, rest: &[Tok]) -> Result<(), String> {
    match key {
        "title" => b.def.title = read_string(key, rest)?,
        "map" => b.def.map = Some(read_string(key, rest)?),
        "skippable" => b.def.skippable = read_bool(key, rest)?,
        "lock_player" => b.def.lock_player = read_bool(key, rest)?,
        "letterbox" => b.def.letterbox = read_bool(key, rest)?,
        _ => unreachable!("PROPS"),
    }
    Ok(())
}

fn typed<T: serde::de::DeserializeOwned>(what: &str, v: toml::Value) -> Result<T, String> {
    v.try_into()
        .map_err(|e: toml::de::Error| format!("{what}: {}", e.message().trim()))
}

fn hook(b: &Block, rest: &[Tok]) -> Result<HookKind, String> {
    let kind = rest.first().and_then(Tok::word).unwrap_or("");
    let needs_map = |what: &str, given: Option<String>| {
        given.or_else(|| b.def.map.clone()).ok_or_else(|| {
            format!("`on {what}` needs the cutscene's `map` (write `map <id>` first) or `map=<id>`")
        })
    };
    let mut words = Vec::new();
    let mut pairs = BTreeMap::new();
    for t in &rest[1.min(rest.len())..] {
        match t {
            Tok::Word(w) => words.push(w.as_str()),
            Tok::Pair(k, v) => {
                pairs.insert(k.as_str(), value(v)?);
            }
            Tok::Arrow => return Err("`->` has no place in an `on` line".into()),
        }
    }
    let mut take = |k: &str| pairs.remove(k);
    let requires = |v: Option<toml::Value>| -> Result<Prerequisites, String> {
        v.map(|v| typed("requires", v))
            .transpose()
            .map(Option::unwrap_or_default)
    };
    let map_pair = |v: Option<toml::Value>| -> Result<Option<String>, String> {
        v.map(|v| typed("map", v)).transpose()
    };
    let out = match kind {
        "talk" => match words.as_slice() {
            [npc] => HookKind::Talk {
                npc: npc.to_string(),
            },
            _ => return Err("`on talk` names one NPC id: `on talk <npc>`".into()),
        },
        "quest_start" | "quest_complete" => match words.as_slice() {
            [q] if kind == "quest_start" => HookKind::QuestStart {
                quest: q.to_string(),
            },
            [q] => HookKind::QuestComplete {
                quest: q.to_string(),
            },
            _ => return Err(format!("`on {kind}` names one quest id")),
        },
        "arrive" => {
            let mut repeat = false;
            for w in &words {
                match *w {
                    "repeat" => repeat = true,
                    other => return Err(format!("`on arrive` does not take `{other}`")),
                }
            }
            let map = needs_map("arrive", map_pair(take("map"))?)?;
            HookKind::Arrive {
                map,
                repeat,
                requires: requires(take("requires"))?,
            }
        }
        "zone" => {
            let (mut rect, mut once, mut press) = (None, false, false);
            for w in &words {
                match *w {
                    "once" => once = true,
                    "press" => press = true,
                    other if other.starts_with('[') => rect = Some(typed("zone", value(other)?)?),
                    other => return Err(format!("`on zone` does not take `{other}`")),
                }
            }
            if let Some(r) = take("rect") {
                rect = Some(typed("rect", r)?);
            }
            let rect: TileRect =
                rect.ok_or("`on zone` needs its tile rectangle: `on zone [c0, r0, c1, r1]`")?;
            let id = take("id")
                .map(|v| typed::<String>("id", v))
                .transpose()?
                .unwrap_or_default();
            let map = needs_map("zone", map_pair(take("map"))?)?;
            HookKind::Zone {
                map,
                id,
                rect,
                once,
                press,
                requires: requires(take("requires"))?,
            }
        }
        "" => return Err(
            "`on` names what plays the cutscene: talk, arrive, zone, quest_start or quest_complete"
                .into(),
        ),
        other => {
            return Err(format!(
                "`on {other}` is not a hook; use talk, arrive, zone, quest_start or quest_complete"
            ));
        }
    };
    if let Some(k) = pairs.keys().next() {
        return Err(format!("`on {kind}` does not take `{k}=`"));
    }
    Ok(out)
}

/// A generated line's id: `<cutscene>_<n>`, or the `id=` given.
fn line_id(b: &mut Block, given: Option<toml::Value>) -> Result<String, String> {
    if let Some(v) = given {
        return typed("id", v);
    }
    b.said += 1;
    let id = format!("{}_{}", b.id, b.said);
    if id.len() > 48 {
        return Err(format!(
            "the generated line id `{id}` is over 48 characters; name the line with `id=<short_id>`"
        ));
    }
    Ok(id)
}

fn step(
    b: &mut Block,
    toks: &[Tok],
    origin: &Origin,
    local: &mut Compiled,
) -> Result<Step, String> {
    let head = toks[0]
        .word()
        .ok_or("a step starts with its verb (`say`, `move`, ...)")?;
    match head {
        "if" => return if_step(&toks[1..]),
        "ask" => return ask_step(b, &toks[1..], origin, local),
        "warp" => return warp_step(&toks[1..]),
        _ => {}
    }
    let Some(verb) = verb(head) else {
        return Err(unknown_verb(head));
    };
    let mut table = toml::Table::new();
    table.insert("do".into(), toml::Value::String(head.into()));
    let mut pos = verb.positional.iter();
    let mut speaker = None;
    let mut given_id = None;
    let mut inline_text = None;
    for t in &toks[1..] {
        match t {
            Tok::Arrow => return Err(format!("`->` belongs to `ask`, not `{head}`")),
            Tok::Pair(k, raw) => {
                let val = value(raw)?;
                match (head, k.as_str()) {
                    ("say" | "banner", "speaker") => speaker = Some(val),
                    ("say" | "banner", "id") => given_id = Some(val),
                    ("camera", "tile") => {
                        set(&mut table, "focus", toml::Value::Table(one("tile", val)))?
                    }
                    ("camera", "actor") => {
                        set(&mut table, "focus", toml::Value::Table(one("actor", val)))?
                    }
                    _ => {
                        if !keys(verb).any(|x| x == k) {
                            return Err(no_key(verb, k));
                        }
                        set(&mut table, k, val)?;
                    }
                }
            }
            Tok::Word(w) => {
                if w == "nowait" && verb.named.contains(&"wait") {
                    set(&mut table, "wait", toml::Value::Boolean(false))?;
                    continue;
                }
                if w == "run" && head == "move" {
                    set(&mut table, "run", toml::Value::Boolean(true))?;
                    continue;
                }
                let Some(k) = pos.next() else {
                    return Err(format!(
                        "too many values for `{head}`: it takes {}; name the rest `key=value` ({})",
                        if verb.positional.is_empty() {
                            "none in order".to_string()
                        } else {
                            verb.positional.join(", ")
                        },
                        verb.named.join(", ")
                    ));
                };
                if matches!(head, "say" | "banner") && *k == "line" && is_quoted(w) {
                    let toml::Value::String(text) = value(w)? else {
                        return Err("inline text is a quoted string".into());
                    };
                    inline_text = Some(text);
                    continue;
                }
                let mut val = value(w)?;
                if head == "bgm" && val.is_integer() {
                    let mut t = toml::Table::new();
                    t.insert("kind".into(), "bgm".into());
                    t.insert("id".into(), val);
                    val = toml::Value::Table(t);
                }
                set(&mut table, k, val)?;
            }
        }
    }
    if let Some(text) = inline_text {
        if table.contains_key("line") {
            return Err("inline text and `line=` both name the line".into());
        }
        let id = line_id(b, given_id)?;
        let speaker = speaker.map(|v| typed("speaker", v)).transpose()?;
        add_line(
            local,
            &id,
            DialogLine {
                speaker,
                text,
                choices: Vec::new(),
            },
            origin,
        )?;
        table.insert("line".into(), toml::Value::String(id));
    } else if speaker.is_some() || given_id.is_some() {
        return Err("`speaker=` and `id=` go with inline text in quotes".into());
    }
    let s: Step = typed(head, toml::Value::Table(table))?;
    Ok(s)
}

fn unknown_verb(head: &str) -> String {
    let near: Vec<&str> = VERBS
        .iter()
        .map(|v| v.name)
        .chain(["if", "ask"])
        .filter(|n| n.starts_with(&head[..1.min(head.len())]))
        .collect();
    format!(
        "`{head}` is not a step{}; see `legaia-mod reference`",
        if near.is_empty() {
            String::new()
        } else {
            format!(" (did you mean {})", near.join(", "))
        }
    )
}

fn no_key(verb: &Verb, k: &str) -> String {
    let all: Vec<&str> = keys(verb).collect();
    format!(
        "`{}` has no key `{k}`; it takes {}",
        verb.name,
        if all.is_empty() {
            "none".to_string()
        } else {
            all.join(", ")
        }
    )
}

fn one(k: &str, v: toml::Value) -> toml::Table {
    let mut t = toml::Table::new();
    t.insert(k.into(), v);
    t
}

fn set(t: &mut toml::Table, k: &str, v: toml::Value) -> Result<(), String> {
    if t.insert(k.to_string(), v).is_some() {
        return Err(format!("`{k}` is given twice"));
    }
    Ok(())
}

fn add_line(
    local: &mut Compiled,
    id: &str,
    line: DialogLine,
    origin: &Origin,
) -> Result<(), String> {
    if local.lines.contains_key(id) {
        return Err(format!("line `{id}` is generated twice; give one `id=`"));
    }
    local.lines.insert(id.to_string(), line);
    local.note("dialog.toml", format!("lines.{id}"), origin);
    Ok(())
}

fn ask_step(
    b: &mut Block,
    rest: &[Tok],
    origin: &Origin,
    local: &mut Compiled,
) -> Result<Step, String> {
    const USAGE: &str = "write `ask \"Question?\" \"Option\" -> label \"Option\" -> label` (2 to 4 options; `-> continue` goes on)";
    let mut it = rest.iter().peekable();
    let question = match it.next() {
        Some(Tok::Word(w)) if is_quoted(w) => typed::<String>("ask", value(w)?)?,
        _ => return Err(USAGE.into()),
    };
    let mut choices = Vec::new();
    let mut on_choice = Vec::new();
    let mut speaker = None;
    let mut given_id = None;
    while let Some(t) = it.next() {
        match t {
            Tok::Word(w) if is_quoted(w) => {
                let label = typed::<String>("option", value(w)?)?;
                if it.next() != Some(&Tok::Arrow) {
                    return Err(format!("option {label:?} needs `-> <label>`; {USAGE}"));
                }
                let target = match it.next() {
                    Some(Tok::Word(w)) if is_bare(w) => w.clone(),
                    _ => return Err(format!("option {label:?} needs a label after `->`")),
                };
                choices.push(DialogChoice {
                    label,
                    ..Default::default()
                });
                on_choice.push(if target == "continue" {
                    String::new()
                } else {
                    target
                });
            }
            Tok::Pair(k, v) if k == "speaker" => speaker = Some(typed("speaker", value(v)?)?),
            Tok::Pair(k, v) if k == "id" => given_id = Some(value(v)?),
            _ => return Err(USAGE.into()),
        }
    }
    if !(2..=4).contains(&choices.len()) {
        return Err(format!("`ask` takes 2 to 4 options, not {}", choices.len()));
    }
    let id = line_id(b, given_id)?;
    add_line(
        local,
        &id,
        DialogLine {
            speaker,
            text: question,
            choices,
        },
        origin,
    )?;
    Ok(Step::Say {
        line: id,
        on_choice,
    })
}

fn warp_step(rest: &[Tok]) -> Result<Step, String> {
    const USAGE: &str = "write `warp map <map> [spawn] [then=<cutscene>]` or `warp scene <name> [x z] [facing=N] [then=<cutscene>]`";
    let mut words = Vec::new();
    let mut facing = None;
    let mut then = None;
    let mut raw_to = None;
    for t in rest {
        match t {
            Tok::Word(w) => words.push(w.as_str()),
            Tok::Pair(k, v) if k == "facing" => facing = Some(value(v)?),
            Tok::Pair(k, v) if k == "then" => then = Some(value(v)?),
            Tok::Pair(k, v) if k == "to" => raw_to = Some(value(v)?),
            _ => return Err(USAGE.into()),
        }
    }
    if let Some(to) = raw_to {
        if !words.is_empty() || facing.is_some() {
            return Err("`warp to=` takes no other place".into());
        }
        let mut t = toml::Table::new();
        t.insert("do".into(), "warp".into());
        t.insert("to".into(), to);
        if let Some(n) = then {
            t.insert("then".into(), n);
        }
        return typed("warp", toml::Value::Table(t));
    }
    let mut to = toml::Table::new();
    match words.as_slice() {
        ["map", map, rest @ ..] if rest.len() <= 1 => {
            if facing.is_some() {
                return Err("a map warp lands on the spawn's own facing".into());
            }
            to.insert("kind".into(), "map".into());
            to.insert("map".into(), value(map)?);
            if let [spawn] = rest {
                to.insert("spawn".into(), value(spawn)?);
            }
        }
        ["scene", name, rest @ ..] => {
            to.insert("kind".into(), "retail".into());
            to.insert(
                "scene".into(),
                toml::Value::Table(toml::Table::from_iter([
                    ("kind".to_string(), toml::Value::from("scene")),
                    ("name".to_string(), value(name)?),
                ])),
            );
            match rest {
                [] => {}
                [x, z] => {
                    to.insert(
                        "tile".into(),
                        toml::Value::Array(vec![value(x)?, value(z)?]),
                    );
                }
                _ => return Err(USAGE.into()),
            }
            if let Some(f) = facing {
                to.insert("facing".into(), f);
            }
        }
        _ => return Err(USAGE.into()),
    }
    let mut t = toml::Table::new();
    t.insert("do".into(), "warp".into());
    t.insert("to".into(), toml::Value::Table(to));
    if let Some(n) = then {
        t.insert("then".into(), n);
    }
    typed("warp", toml::Value::Table(t))
}

/// `if <cond> [and <cond>]... goto <label> [else <label>]`.
fn if_step(rest: &[Tok]) -> Result<Step, String> {
    const USAGE: &str = "write `if <condition> [and <condition>] goto <label> [else <label>]`; a condition is `flag X`, `not flag X`, `quest Q`, `story_flag N`, `not story_flag N`, `boss B`, `not boss B`, `level >= N` or `counter C >= N`";
    let words: Vec<&str> = rest
        .iter()
        .map(|t| t.word().ok_or(USAGE))
        .collect::<Result<_, _>>()?;
    let goto_at = words.iter().position(|w| *w == "goto").ok_or(USAGE)?;
    let (conds, tail) = words.split_at(goto_at);
    let (goto, otherwise) = match tail {
        ["goto", l] => (l.to_string(), None),
        ["goto", l, "else", o] => (l.to_string(), Some(o.to_string())),
        _ => return Err(USAGE.into()),
    };
    if conds.is_empty() {
        return Err(format!("`if` needs a condition; {USAGE}"));
    }
    let mut req = Prerequisites::default();
    let mut counter = None;
    let mut at_least = 0;
    for cond in conds.split(|w| *w == "and") {
        let num = |s: &str| -> Result<i64, String> {
            s.parse::<i64>()
                .map_err(|_| format!("`{s}` is not a number; {USAGE}"))
        };
        match cond {
            ["flag", f] => req.flags.push(f.to_string()),
            ["not", "flag", f] => req.flags_clear.push(f.to_string()),
            ["quest", q] => req.quests.push(q.to_string()),
            ["boss", x] => req.bosses.push(x.to_string()),
            ["not", "boss", x] => req.bosses_unbeaten.push(x.to_string()),
            ["story_flag", n] => req
                .story_flags
                .push(u16::try_from(num(n)?).map_err(|_| format!("story flag {n} is past 65535"))?),
            ["not", "story_flag", n] => req
                .story_flags_clear
                .push(u16::try_from(num(n)?).map_err(|_| format!("story flag {n} is past 65535"))?),
            ["level", ">=", n] => {
                req.min_level =
                    Some(u8::try_from(num(n)?).map_err(|_| format!("level {n} is past 255"))?)
            }
            ["counter", c, ">=", n] => {
                if counter.is_some() {
                    return Err("one `counter` test per `if`".into());
                }
                counter = Some(c.to_string());
                at_least = num(n)?;
            }
            _ => return Err(format!("`{}` is not a condition; {USAGE}", cond.join(" "))),
        }
    }
    if req.is_empty() && counter.is_none() {
        return Err(format!("`if` needs a condition; {USAGE}"));
    }
    Ok(Step::Branch {
        requires: req,
        counter,
        at_least,
        goto,
        otherwise,
    })
}

// ---------------------------------------------------------------------
// Decompiling: cutscenes.toml back to script.

/// A cutscene as event script, or `None` when the script would not compile
/// back to exactly `def` (the caller keeps that cutscene as TOML).
pub fn decompile(id: &str, def: &CutsceneDef) -> Option<String> {
    let text = render(id, def);
    let mut back = Compiled::default();
    let errs = compile("decompiled.event", &text, &mut back);
    (errs.is_empty() && back.lines.is_empty() && back.cutscenes.get(id) == Some(def))
        .then_some(text)
}

fn render(id: &str, def: &CutsceneDef) -> String {
    let d = CutsceneDef::default();
    let mut out = format!("cutscene {id} {{\n");
    if !def.title.is_empty() {
        out += &format!(
            "    title {}\n",
            fmt_value(&def.title.clone().into(), false)
        );
    }
    if let Some(m) = &def.map {
        out += &format!("    map {}\n", fmt_value(&m.clone().into(), true));
    }
    for (k, a, b) in [
        ("skippable", def.skippable, d.skippable),
        ("lock_player", def.lock_player, d.lock_player),
        ("letterbox", def.letterbox, d.letterbox),
    ] {
        if a != b {
            out += &format!("    {k} {a}\n");
        }
    }
    if out.lines().count() > 1 {
        out.push('\n');
    }
    for s in &def.steps {
        out += &format!("    {}\n", step_line(s));
    }
    for (name, t) in &def.tracks {
        out += &format!("\n    track {name} {{\n");
        for s in &t.steps {
            out += &format!("        {}\n", step_line(s));
        }
        out += "    }\n";
    }
    out += "}\n";
    out
}

/// One step as a script line.
pub fn step_line(s: &Step) -> String {
    if let Some(l) = sugar_line(s) {
        return l;
    }
    let verb = verb(s.kind()).expect("every step kind is a verb");
    let mut t = match toml::Value::try_from(s) {
        Ok(toml::Value::Table(t)) => t,
        _ => return format!("{} # (unrenderable)", s.kind()),
    };
    t.remove("do");
    // Drop every key whose removal parses back to the same step: the
    // defaults.
    let present: Vec<String> = t.keys().cloned().collect();
    for k in present {
        let mut trial = t.clone();
        trial.remove(&k);
        trial.insert("do".into(), s.kind().into());
        if toml::Value::Table(trial).try_into::<Step>().ok().as_ref() == Some(s) {
            t.remove(&k);
        }
    }
    let mut words = vec![s.kind().to_string()];
    // Camera focus sugar.
    if let Some(toml::Value::Table(f)) = t.get("focus").cloned()
        && f.len() == 1
    {
        let (k, v) = f.iter().next().expect("one");
        t.remove("focus");
        t.insert(k.clone(), v.clone());
    }
    if let Some(toml::Value::Integer(_)) = t.get("bgm").and_then(|b| b.get("id")).cloned()
        && t.get("bgm")
            .and_then(|b| b.get("kind"))
            .and_then(|k| k.as_str())
            == Some("bgm")
        && t.get("bgm").and_then(|b| b.as_table()).map(|b| b.len()) == Some(2)
    {
        let id = t["bgm"]["id"].clone();
        t.insert("bgm".into(), id);
    }
    for k in verb.positional {
        match t.get(*k) {
            Some(v) if !matches!(v, toml::Value::Table(_)) => {
                words.push(fmt_value(v, true));
                t.remove(*k);
            }
            _ => break,
        }
    }
    if t.get("wait") == Some(&toml::Value::Boolean(false)) {
        t.remove("wait");
        words.push("nowait".into());
    }
    if s.kind() == "move" && t.get("run") == Some(&toml::Value::Boolean(true)) {
        t.remove("run");
        words.push("run".into());
    }
    let order: Vec<&str> = ["tile", "actor"].into_iter().chain(keys(verb)).collect();
    let mut rest: Vec<(String, toml::Value)> = t.into_iter().collect();
    rest.sort_by_key(|(k, _)| order.iter().position(|o| o == k).unwrap_or(usize::MAX));
    for (k, v) in rest {
        words.push(format!("{k}={}", fmt_value(&v, true)));
    }
    words.join(" ")
}

fn sugar_line(s: &Step) -> Option<String> {
    match s {
        Step::Warp { to, then } => {
            use legaia_expansion_format::map::ExitTarget;
            use legaia_expansion_format::refs::DiscRef;
            let then = match then {
                Some(n) if is_bare(n) => format!(" then={n}"),
                Some(_) => return None,
                None => String::new(),
            };
            Some(
                match to {
                    ExitTarget::Map { map, spawn } if is_bare(map) => {
                        if spawn.is_empty() {
                            format!("warp map {map}")
                        } else if is_bare(spawn) {
                            format!("warp map {map} {spawn}")
                        } else {
                            return None;
                        }
                    }
                    ExitTarget::Retail {
                        scene: DiscRef::Scene { name },
                        tile,
                        facing,
                    } if is_bare(name) => {
                        let mut l = format!("warp scene {name}");
                        if let Some([x, z]) = tile {
                            l += &format!(" {x} {z}");
                        }
                        if *facing != 0 {
                            l += &format!(" facing={facing}");
                        }
                        l
                    }
                    _ => return None,
                } + &then,
            )
        }
        Step::Branch {
            requires: r,
            counter,
            at_least,
            goto,
            otherwise,
        } => {
            if counter.is_none() && *at_least != 0 || !is_bare(goto) {
                return None;
            }
            let mut conds: Vec<String> = Vec::new();
            conds.extend(r.quests.iter().map(|q| format!("quest {q}")));
            conds.extend(r.story_flags.iter().map(|n| format!("story_flag {n}")));
            conds.extend(
                r.story_flags_clear
                    .iter()
                    .map(|n| format!("not story_flag {n}")),
            );
            conds.extend(r.flags.iter().map(|f| format!("flag {f}")));
            conds.extend(r.flags_clear.iter().map(|f| format!("not flag {f}")));
            conds.extend(r.bosses.iter().map(|b| format!("boss {b}")));
            conds.extend(r.bosses_unbeaten.iter().map(|b| format!("not boss {b}")));
            if let Some(l) = r.min_level {
                conds.push(format!("level >= {l}"));
            }
            if let Some(c) = counter {
                conds.push(format!("counter {c} >= {at_least}"));
            }
            if conds.is_empty() {
                return None;
            }
            let mut l = format!("if {} goto {goto}", conds.join(" and "));
            if let Some(o) = otherwise {
                if !is_bare(o) {
                    return None;
                }
                l += &format!(" else {o}");
            }
            Some(l)
        }
        _ => None,
    }
}

/// A value as script text: a bare word where one reads back as the same
/// string (`bare`), else TOML.
pub fn fmt_value(v: &toml::Value, bare: bool) -> String {
    match v {
        toml::Value::String(s) => {
            if bare && is_bare(s) && matches!(value(s), Ok(toml::Value::String(ref x)) if x == s) {
                s.clone()
            } else {
                toml::Value::String(s.clone()).to_string()
            }
        }
        toml::Value::Float(f) => {
            let short = *f as f32;
            if f64::from(short) == *f {
                let t = format!("{short:?}");
                if t.contains('.') || t.contains('e') || t.contains("inf") || t.contains("NaN") {
                    t
                } else {
                    format!("{t}.0")
                }
            } else {
                format!("{f:?}")
            }
        }
        toml::Value::Array(a) => format!(
            "[{}]",
            a.iter()
                .map(|x| fmt_value(x, false))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        toml::Value::Table(t) => {
            let parts: Vec<String> = t
                .iter()
                .map(|(k, x)| {
                    let key = if lex::is_key(k) {
                        k.clone()
                    } else {
                        toml::Value::String(k.clone()).to_string()
                    };
                    format!("{key} = {}", fmt_value(x, false))
                })
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests;

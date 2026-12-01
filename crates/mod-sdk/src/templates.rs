//! The project templates `legaia-mod new` starts from: the committed
//! example mods under `packs/examples/`, compiled in, plus a minimal one.

/// A template: its name, a summary, its text files and its binary assets
/// (the cover image).
pub struct Template {
    pub name: &'static str,
    pub summary: &'static str,
    pub files: &'static [(&'static str, &'static str)],
    pub assets: &'static [(&'static str, &'static [u8])],
}

/// Every template.
pub const TEMPLATES: &[Template] = &[
    Template {
        name: "minimal",
        summary: "A manifest, mod.toml and an empty events folder: start from nothing.",
        files: &[
            ("pack.toml", MINIMAL_PACK),
            (
                "mod.toml",
                "#:schema schema/mod.schema.json\n# SDK settings: never bundled, never read by the engine.\n[build]\nout = \"build\"\n",
            ),
            (
                "events/README.md",
                "Event scripts (`*.event`) go here; `legaia-mod reference` lists the verbs.\n",
            ),
        ],
        assets: &[],
    },
    Template {
        name: "event",
        summary: "A map, an NPC, a quest given in a scripted talk, an ambush and a warp (packs/examples/harbor-quest).",
        files: &[
            (
                "README.md",
                include_str!("../../../packs/examples/harbor-quest/README.md"),
            ),
            (
                "battle.toml",
                include_str!("../../../packs/examples/harbor-quest/battle.toml"),
            ),
            (
                "events/harbor.event",
                include_str!("../../../packs/examples/harbor-quest/events/harbor.event"),
            ),
            (
                "items.toml",
                include_str!("../../../packs/examples/harbor-quest/items.toml"),
            ),
            (
                "maps/harbor.toml",
                include_str!("../../../packs/examples/harbor-quest/maps/harbor.toml"),
            ),
            (
                "mod.toml",
                include_str!("../../../packs/examples/harbor-quest/mod.toml"),
            ),
            (
                "pack.toml",
                include_str!("../../../packs/examples/harbor-quest/pack.toml"),
            ),
            (
                "quests.toml",
                include_str!("../../../packs/examples/harbor-quest/quests.toml"),
            ),
        ],
        assets: &[(
            "assets/cover.png",
            include_bytes!("../../../packs/examples/harbor-quest/assets/cover.png"),
        )],
    },
    Template {
        name: "party",
        summary: "Play as the Delilas siblings: a party.toml (with a disc-patch fallback) plus a small quest (packs/examples/delilas-road).",
        files: &[
            (
                "README.md",
                include_str!("../../../packs/examples/delilas-road/README.md"),
            ),
            (
                "events/road.event",
                include_str!("../../../packs/examples/delilas-road/events/road.event"),
            ),
            (
                "mod.toml",
                include_str!("../../../packs/examples/delilas-road/mod.toml"),
            ),
            (
                "pack.toml",
                include_str!("../../../packs/examples/delilas-road/pack.toml"),
            ),
            (
                "party.toml",
                include_str!("../../../packs/examples/delilas-road/party.toml"),
            ),
            (
                "quests.toml",
                include_str!("../../../packs/examples/delilas-road/quests.toml"),
            ),
        ],
        assets: &[(
            "assets/cover.png",
            include_bytes!("../../../packs/examples/delilas-road/assets/cover.png"),
        )],
    },
    Template {
        name: "tuning",
        summary: "A harder game in one progression.toml (packs/examples/hard-mode).",
        files: &[
            (
                "README.md",
                include_str!("../../../packs/examples/hard-mode/README.md"),
            ),
            (
                "mod.toml",
                include_str!("../../../packs/examples/hard-mode/mod.toml"),
            ),
            (
                "pack.toml",
                include_str!("../../../packs/examples/hard-mode/pack.toml"),
            ),
            (
                "progression.toml",
                include_str!("../../../packs/examples/hard-mode/progression.toml"),
            ),
        ],
        assets: &[(
            "assets/cover.png",
            include_bytes!("../../../packs/examples/hard-mode/assets/cover.png"),
        )],
    },
];

const MINIMAL_PACK: &str = "#:schema schema/pack.schema.json\nid = \"my_mod\"\nname = \"My mod\"\nversion = \"0.1.0\"\nauthors = []\ndescription = \"\"\nlicense = \"\"\n";

/// The template named `name`.
pub fn template(name: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.name == name)
}

/// A template's file with the project's own id and name: the manifest's
/// `id`, `name` and `short_name` lines are rewritten, every other file is
/// as committed.
pub fn instantiate(path: &str, text: &str, id: &str, name: &str) -> String {
    if path != "pack.toml" {
        return text.to_string();
    }
    let quote = |s: &str| toml::Value::String(s.to_string()).to_string();
    text.lines()
        .map(|l| {
            if l.starts_with("id = ") {
                format!("id = {}", quote(id))
            } else if l.starts_with("name = ") {
                format!("name = {}", quote(name))
            } else if l.starts_with("short_name = ") {
                let short: String = name.chars().take(24).collect();
                format!("short_name = {}", quote(&short))
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// The `AGENTS.md` `legaia-mod new` writes into every project: the rules a
/// coding agent working in the project follows. The modding guide carries
/// the same text.
pub const AGENTS_MD: &str = "# Rules for agents working on this mod

- No bytes from the game disc, ever: no extracted files, no decompressed
  data, no text or tables copied out of the game. Name disc content by
  coordinate (`{ kind = \"monster\", id = 12 }`, `{ kind = \"scene\", name =
  \"town01\" }`, `{ kind = \"npc\", scene = \"town01\", index = 10 }`); the
  engine reads it from the player's own disc.
- Files under `assets/` are your own work: PNG, glTF, Ogg, WAV or text.
- Edit the source files (`pack.toml`, the section TOML files, `maps/`,
  `events/*.event`, `mod.toml`), never the built `.lxpack`.
- Loop: edit, run `legaia-mod validate`, fix every diagnostic at the
  `file:line` it names, repeat until it reports 0 errors. Use `--json` to
  read diagnostics programmatically.
- `legaia-mod schema` writes a JSON Schema for every file into `schema/`;
  `legaia-mod reference events` lists every event verb and its keys.
- With the player's disc available, `legaia-mod validate --disc <bin>`
  checks every coordinate against it and `legaia-mod run --disc <bin>`
  plays the pack headless; a check that fails names what did not resolve
  or did not finish.
- Ids are lowercase `[a-z0-9_]`; a dialogue row is at most 36 characters.
";

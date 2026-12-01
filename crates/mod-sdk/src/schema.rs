//! JSON Schema for every project source file, generated from the format's
//! own types (`legaia-expansion-format`'s `schema` feature), so the schema
//! is whatever the parser accepts.

use legaia_expansion_format::{
    arts::ArtSection, audio::AudioSection, battle::BattleSection, cards::CardSection,
    cutscene::CutsceneSection, dialog::DialogSection, items::ItemSection, manifest::PackManifest,
    map::MapDef, modes::ModeSection, party::PartySection, progression::ProgressionSection,
    quest::QuestSection, spells::SpellSection,
};
use schemars::schema_for;
use serde_json::Value;

use crate::config::ModConfig;

/// One schema: the file it is written for, its own file name, and the
/// schema.
pub struct FileSchema {
    /// The project file (`battle.toml`, `maps/<id>.toml`).
    pub file: &'static str,
    /// The schema's file name (`battle.schema.json`).
    pub name: &'static str,
    pub schema: Value,
}

macro_rules! entry {
    ($file:expr, $name:expr, $ty:ty) => {
        FileSchema {
            file: $file,
            name: $name,
            schema: serde_json::to_value(schema_for!($ty)).unwrap_or(Value::Null),
        }
    };
}

/// Every project file's schema, in layout order.
pub fn schemas() -> Vec<FileSchema> {
    vec![
        entry!("pack.toml", "pack.schema.json", PackManifest),
        entry!("battle.toml", "battle.schema.json", BattleSection),
        entry!(
            "progression.toml",
            "progression.schema.json",
            ProgressionSection
        ),
        entry!("quests.toml", "quests.schema.json", QuestSection),
        entry!("dialog.toml", "dialog.schema.json", DialogSection),
        entry!("cards.toml", "cards.schema.json", CardSection),
        entry!("cutscenes.toml", "cutscenes.schema.json", CutsceneSection),
        entry!("modes.toml", "modes.schema.json", ModeSection),
        entry!("items.toml", "items.schema.json", ItemSection),
        entry!("audio.toml", "audio.schema.json", AudioSection),
        entry!("arts.toml", "arts.schema.json", ArtSection),
        entry!("spells.toml", "spells.schema.json", SpellSection),
        entry!("party.toml", "party.schema.json", PartySection),
        entry!("maps/<id>.toml", "map.schema.json", MapDef),
        entry!("mod.toml", "mod.schema.json", ModConfig),
    ]
}

/// The schema file name for project path `path`, if it has one.
pub fn schema_name_for(path: &str) -> Option<&'static str> {
    if path.starts_with("maps/") && path.ends_with(".toml") {
        return Some("map.schema.json");
    }
    schemas()
        .into_iter()
        .find(|s| s.file == path)
        .map(|s| s.name)
}

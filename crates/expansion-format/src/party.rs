//! `party.toml`: who the party is.
//!
//! A slot names a hero and the disc model the hero wears in the field and in
//! battle, by coordinate. The engine rebuilds the hero's battle model, field
//! walking model, victory poses, signature art, save portrait and new-game
//! name from the player's own disc when it boots with the pack, writing
//! nothing to the disc
//! ([`docs/formats/expansion-pack.md`](../../../docs/formats/expansion-pack.md#partytoml)).
//!
//! ```toml
//! moves = "hybrid"
//!
//! [[slots]]
//! hero = "vahn"
//! wears = { kind = "monster", id = 162 }   # Gi Delilas
//! name = "Gi"
//! ```
//!
//! The transform behind it is the play-as-Delilas swap
//! (`legaia_party_swap`), measured on the three siblings' rigs, so a slot
//! wears one of the Delilas siblings' records and the three heroes swap
//! together.

use serde::{Deserialize, Serialize};

use crate::refs::DiscRef;
use crate::validate::{Checker, SectionRules};

/// The `party.toml` section. Empty: the retail party.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct PartySection {
    /// One slot per hero; empty keeps the retail party.
    pub slots: Vec<PartySlot>,
    /// How much of each hero's Tactical Arts become the worn model's.
    pub moves: PartyMoves,
    /// Keep Che's welded hammer on his mesh when a hero wears him.
    pub che_hammer: bool,
    /// What the heroes' Tactical Arts shout banks carry.
    pub arts_voice: PartyVoice,
}

/// One hero and what they wear.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PartySlot {
    /// The hero this slot changes.
    pub hero: Hero,
    /// The monster record whose model the hero wears: one of the Delilas
    /// siblings (`{ kind = "monster", id = 162 }` Gi, `163` Che, `164` Lu).
    pub wears: DiscRef,
    /// The hero's name on a new game (at most 9 characters); the worn
    /// sibling's name when left out. A loaded save keeps its own names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A playable hero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Hero {
    Vahn,
    Noa,
    Gala,
}

impl Hero {
    /// The roster slot (`0` Vahn, `1` Noa, `2` Gala).
    pub fn slot(self) -> usize {
        match self {
            Hero::Vahn => 0,
            Hero::Noa => 1,
            Hero::Gala => 2,
        }
    }
}

/// `moves`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PartyMoves {
    /// Every art keeps the hero's animation; one Hyper becomes the worn
    /// sibling's signature special.
    #[default]
    Hybrid,
    /// The art set is rebuilt from the worn sibling's own motions.
    Delilas,
}

/// `arts_voice`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PartyVoice {
    /// The retail shouts.
    #[default]
    Original,
    /// The shouts re-voiced toward each worn sibling.
    Adjusted,
    /// No arts shouts; the grunts remain.
    Removed,
}

/// The monster records a slot may wear: Gi, Che and Lu Delilas.
pub const WEARABLE: [u16; 3] = [162, 163, 164];

/// The longest new-game name (the template's 10-byte field, NUL-ended).
pub const MAX_NAME: usize = 9;

impl PartySection {
    /// Whether the section changes the party.
    pub fn is_active(&self) -> bool {
        !self.slots.is_empty()
    }

    /// The worn monster record per hero, Vahn / Noa / Gala, when every hero
    /// has a slot wearing a wearable record.
    pub fn worn(&self) -> Option<[u16; 3]> {
        let mut out = [0u16; 3];
        for s in &self.slots {
            match s.wears {
                DiscRef::Monster { id } if WEARABLE.contains(&id) => out[s.hero.slot()] = id,
                _ => return None,
            }
        }
        out.iter().all(|&id| id != 0).then_some(out)
    }

    /// The new-game name per hero, where a slot sets one.
    pub fn names(&self) -> [Option<&str>; 3] {
        let mut out = [None; 3];
        for s in &self.slots {
            out[s.hero.slot()] = s.name.as_deref();
        }
        out
    }
}

/// What a pack library or a launcher shows of a pack's party before boot
/// (`PartySection::summary`, carried in `share::PackSummary::party`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PartySummary {
    /// One line for a library row: `Plays as Gi (Vahn), Lu (Noa), Che (Gala)`.
    pub line: String,
    /// Each hero and what they wear, in roster order.
    pub heroes: Vec<PartyHeroSummary>,
    /// Always true: the party is applied when the game boots with the pack,
    /// so a host that has already booted must boot again (the browser page
    /// re-installs the disc, ending the game in progress).
    pub applies_at_boot: bool,
}

/// One hero of a [`PartySummary`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PartyHeroSummary {
    pub hero: Hero,
    /// The worn monster record.
    pub wears: u16,
    /// Who that record is (`Gi`, `Lu`, `Che`).
    pub wears_name: String,
    /// The hero's new-game name: the slot's, else the worn sibling's.
    pub name: String,
}

/// The display name of a wearable record.
pub fn wearable_name(id: u16) -> Option<&'static str> {
    match id {
        162 => Some("Gi"),
        163 => Some("Che"),
        164 => Some("Lu"),
        _ => None,
    }
}

impl PartySection {
    /// The summary a library shows before boot; `None` for the retail party
    /// or a section the validator would refuse.
    pub fn summary(&self) -> Option<PartySummary> {
        let worn = self.worn()?;
        let names = self.names();
        let heroes: Vec<PartyHeroSummary> = [Hero::Vahn, Hero::Noa, Hero::Gala]
            .into_iter()
            .map(|h| {
                let id = worn[h.slot()];
                let who = wearable_name(id).unwrap_or("?").to_string();
                PartyHeroSummary {
                    hero: h,
                    wears: id,
                    name: names[h.slot()].map_or_else(|| who.clone(), str::to_string),
                    wears_name: who,
                }
            })
            .collect();
        let line = format!(
            "Plays as {}",
            heroes
                .iter()
                .zip(["Vahn", "Noa", "Gala"])
                .map(|(h, hero)| format!("{} ({hero})", h.name))
                .collect::<Vec<_>>()
                .join(", ")
        );
        Some(PartySummary {
            line,
            heroes,
            applies_at_boot: true,
        })
    }
}

impl SectionRules for PartySection {
    fn check(&self, cx: &mut Checker<'_>) {
        if self.slots.is_empty() {
            return;
        }
        let mut heroes = Vec::new();
        let mut worn = Vec::new();
        for (i, s) in self.slots.iter().enumerate() {
            let at = format!("slots[{i}]");
            if heroes.contains(&s.hero) {
                cx.error(&format!("{at}.hero"), format!("{:?} has two slots", s.hero));
            }
            heroes.push(s.hero);
            match &s.wears {
                DiscRef::Monster { id } if WEARABLE.contains(id) => {
                    if worn.contains(id) {
                        cx.error(
                            &format!("{at}.wears"),
                            format!("monster {id} is worn by two heroes"),
                        );
                    }
                    worn.push(*id);
                    cx.disc_ref(&format!("{at}.wears"), &s.wears);
                }
                other => cx.error(
                    &format!("{at}.wears"),
                    format!(
                        "{other} cannot be worn: the party transform is built for the Delilas siblings' rigs (monster 162 Gi, 163 Che, 164 Lu)"
                    ),
                ),
            }
            if let Some(n) = &s.name
                && (n.is_empty()
                    || n.len() > MAX_NAME
                    || !n.bytes().all(|b| (0x20..0x7F).contains(&b)))
            {
                cx.error(
                    &format!("{at}.name"),
                    format!("a name is 1 to {MAX_NAME} printable ASCII characters"),
                );
            }
        }
        if heroes.len() != 3 {
            cx.error(
                "slots",
                "the transform swaps the three heroes together: give vahn, noa and gala a slot each",
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn errors(text: &str) -> Vec<String> {
        let mut files = crate::PackFiles::new();
        files.insert(
            "pack.toml".into(),
            b"id = \"t\"\nname = \"T\"\nversion = \"1.0.0\"\n".to_vec(),
        );
        files.insert("party.toml".into(), text.as_bytes().to_vec());
        let pack = crate::ExpansionPack::from_files(&files).expect("parses");
        crate::validate::validate(&pack)
            .into_iter()
            .filter(|i| i.severity == crate::validate::Severity::Error && i.path == "party.toml")
            .map(|i| format!("{} {}", i.field, i.message))
            .collect()
    }

    const DELILAS: &str = r#"
[[slots]]
hero = "vahn"
wears = { kind = "monster", id = 162 }
name = "Gi"
[[slots]]
hero = "noa"
wears = { kind = "monster", id = 164 }
[[slots]]
hero = "gala"
wears = { kind = "monster", id = 163 }
"#;

    #[test]
    fn the_three_siblings_validate_and_map() {
        assert_eq!(errors(DELILAS), Vec::<String>::new());
        let s: PartySection = toml::from_str(DELILAS).unwrap();
        assert_eq!(s.worn(), Some([162, 164, 163]));
        assert_eq!(s.names(), [Some("Gi"), None, None]);
    }

    #[test]
    fn the_summary_reads_for_a_library_row() {
        let s: PartySection = toml::from_str(DELILAS).unwrap();
        let sum = s.summary().expect("a party");
        assert_eq!(sum.line, "Plays as Gi (Vahn), Lu (Noa), Che (Gala)");
        assert!(sum.applies_at_boot);
        assert!(PartySection::default().summary().is_none());
    }

    #[test]
    fn the_checks_name_what_cannot_be_worn() {
        let e = errors(
            "[[slots]]\nhero = \"vahn\"\nwears = { kind = \"monster\", id = 12 }\nname = \"AVeryLongName\"\n",
        );
        assert!(e.iter().any(|x| x.starts_with("slots[0].wears")), "{e:?}");
        assert!(e.iter().any(|x| x.starts_with("slots[0].name")), "{e:?}");
        assert!(e.iter().any(|x| x.starts_with("slots ")), "{e:?}");
        let twice = DELILAS.replace("id = 164", "id = 162");
        assert!(errors(&twice).iter().any(|x| x.contains("worn by two")));
    }
}

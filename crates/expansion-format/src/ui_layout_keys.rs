//! The key check for a pack's `assets/ui_layout.toml`, the widescreen HUD
//! layout the engine reads (`legaia_engine_ui::ui_layout::LayoutFile`).
//!
//! The engine refuses a file whose preset or group name it does not know,
//! and reads a group or rule by its known keys alone, so a misspelt key
//! there (`scal = 1.25`) used to do nothing without a word. This walk names
//! every key the engine would not read, so the validator and the engine's
//! load log can report it while the file still loads. The key lists mirror
//! the engine's serde types; a test in `engine-ui` holds them equal.

/// The asset path of the layout file inside `assets/`.
pub const UI_LAYOUT_ASSET: &str = "ui_layout.toml";

/// The preset tables a layout file may hold (`wide-large` is an alias).
pub const PRESET_KEYS: &[&str] = &["wide", "wide_large", "wide-large"];
/// The groups a preset table may name.
pub const GROUP_KEYS: &[&str] = &["battle", "field_hud", "dialogue", "menu", "shop", "save"];
/// The keys of one group.
pub const GROUP_FIELDS: &[&str] = &["join", "rules", "fit_height", "fit_width"];
/// The keys of one rule.
pub const RULE_FIELDS: &[&str] = &[
    "name",
    "region",
    "min_size",
    "h",
    "v",
    "pull",
    "pull_unscaled",
    "offset",
    "snap",
    "scale",
    "keep",
    "fit",
];

/// One key the engine does not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutKeyIssue {
    /// The key's dotted path (`wide_large.battle.rules[0].scal`).
    pub field: String,
    /// `true` when the engine refuses the whole file for it (a preset or
    /// group name, or TOML that does not parse); `false` when it loads the
    /// file and ignores the key.
    pub refuses_file: bool,
    pub message: String,
}

/// Every key in a layout file's TOML that the engine does not read.
pub fn layout_key_issues(text: &str) -> Vec<LayoutKeyIssue> {
    let mut out = Vec::new();
    let root: toml::Table = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            out.push(LayoutKeyIssue {
                field: String::new(),
                refuses_file: true,
                message: format!("does not parse, so the engine leaves it out: {e}"),
            });
            return out;
        }
    };
    let refused = |field: String, what: &str, known: &[&str]| LayoutKeyIssue {
        message: format!(
            "{what} {:?} is not one the engine knows ({}), so it leaves the whole file out",
            field.rsplit('.').next().unwrap_or(&field),
            known.join(", ")
        ),
        field,
        refuses_file: true,
    };
    let ignored = |field: String, known: &[&str]| LayoutKeyIssue {
        message: format!(
            "{:?} is not a key the engine reads here ({}), so it has no effect",
            field
                .rsplit(['.', ']'])
                .find(|s| !s.is_empty())
                .unwrap_or(&field),
            known.join(", ")
        ),
        field,
        refuses_file: false,
    };
    for (preset, groups) in &root {
        if !PRESET_KEYS.contains(&preset.as_str()) {
            out.push(refused(preset.clone(), "preset", PRESET_KEYS));
            continue;
        }
        let Some(groups) = groups.as_table() else {
            continue;
        };
        for (group, body) in groups {
            let at = format!("{preset}.{group}");
            if !GROUP_KEYS.contains(&group.as_str()) {
                out.push(refused(at, "group", GROUP_KEYS));
                continue;
            }
            let Some(body) = body.as_table() else {
                continue;
            };
            for (key, value) in body {
                if !GROUP_FIELDS.contains(&key.as_str()) {
                    out.push(ignored(format!("{at}.{key}"), GROUP_FIELDS));
                    continue;
                }
                if key != "rules" {
                    continue;
                }
                let Some(rules) = value.as_array() else {
                    continue;
                };
                for (i, rule) in rules.iter().enumerate() {
                    let Some(rule) = rule.as_table() else {
                        continue;
                    };
                    for k in rule.keys() {
                        if !RULE_FIELDS.contains(&k.as_str()) {
                            out.push(ignored(format!("{at}.rules[{i}].{k}"), RULE_FIELDS));
                        }
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clean_file_has_no_issues() {
        let text = "[wide_large.battle]\njoin = \"overlap\"\nfit_height = false\n\
                    [[wide_large.battle.rules]]\nname = \"left\"\nh = \"left\"\nv = \"middle\"\n\
                    scale = 1.25\nregion = [0, 0, 160, 240]\nkeep = [0, 0, 10, 10]\n";
        assert!(layout_key_issues(text).is_empty());
    }

    #[test]
    fn unknown_keys_in_groups_and_rules_are_named_and_do_not_refuse() {
        let text = "[wide.menu]\njion = \"touch\"\n[[wide.menu.rules]]\nname = \"a\"\nscal = 2.0\n";
        let issues = layout_key_issues(text);
        let fields: Vec<_> = issues.iter().map(|i| i.field.as_str()).collect();
        assert_eq!(fields, ["wide.menu.jion", "wide.menu.rules[0].scal"]);
        assert!(issues.iter().all(|i| !i.refuses_file));
        assert!(issues[1].message.contains("\"scal\""));
    }

    #[test]
    fn a_misspelt_preset_or_group_refuses_the_file() {
        let issues = layout_key_issues("[wide.batle]\njoin = \"overlap\"\n[widee]\n");
        assert_eq!(issues.len(), 2);
        assert!(issues.iter().all(|i| i.refuses_file));
        assert!(layout_key_issues("[wide")[0].refuses_file);
    }
}

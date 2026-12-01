//! The reference tables the guide and `legaia-mod reference` print,
//! generated from the verb table and the schemas so they cannot drift.

use crate::event::verbs::VERBS;
use crate::schema::schemas;

/// The event-script verb table, as Markdown.
pub fn events_markdown() -> String {
    let mut out =
        String::from("| Verb | In order | As `key=value` | What it does |\n|---|---|---|---|\n");
    for v in VERBS {
        let cell = |k: &[&str]| {
            if k.is_empty() {
                "-".to_string()
            } else {
                k.iter()
                    .map(|x| format!("`{x}`"))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        };
        out += &format!(
            "| `{}` | {} | {} | {} |\n",
            v.name,
            cell(v.positional),
            cell(v.named),
            v.summary
        );
    }
    out
}

/// The source files and their schemas, as Markdown: each file's top-level
/// keys with the first sentence of their description.
pub fn files_markdown() -> String {
    let mut out = String::new();
    for s in schemas() {
        out += &format!("### `{}`\n\nSchema: `{}`.\n\n", s.file, s.name);
        let props = s.schema.get("properties").and_then(|p| p.as_object());
        match props {
            Some(p) if !p.is_empty() => {
                out += "| Key | What it holds |\n|---|---|\n";
                for (k, v) in p {
                    let d = v
                        .get("description")
                        .and_then(|d| d.as_str())
                        .unwrap_or("")
                        .replace('\n', " ");
                    let first = d.split(". ").next().unwrap_or("").trim_end_matches('.');
                    out += &format!("| `{k}` | {} |\n", first.replace('|', "\\|"));
                }
                out.push('\n');
            }
            _ => out += "No top-level keys.\n\n",
        }
    }
    out
}

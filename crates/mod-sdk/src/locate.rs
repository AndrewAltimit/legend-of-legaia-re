//! A validator field path (`cutscenes.intro.steps[3].line`) to the line and
//! column it was written on in a TOML file.

use toml::de::{DeTable, DeValue};

/// One segment of a field path.
#[derive(Debug, PartialEq)]
enum Seg<'a> {
    Key(&'a str),
    Index(usize),
}

fn segments(field: &str) -> Vec<Seg<'_>> {
    let mut out = Vec::new();
    for part in field.split('.') {
        let (key, mut rest) = match part.find('[') {
            Some(i) => (&part[..i], &part[i..]),
            None => (part, ""),
        };
        if !key.is_empty() {
            out.push(Seg::Key(key));
        }
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            if let Ok(i) = r[..end].parse() {
                out.push(Seg::Index(i));
            }
            rest = &r[end + 1..];
        }
    }
    out
}

/// The 1-based `(line, column)` of byte `offset` in `text`.
pub fn line_col(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let col = before.len() - before.rfind('\n').map_or(0, |i| i + 1) + 1;
    (line, col)
}

/// Where `field` is written in `text`: as deep along the path as the file
/// goes (a path into a default the file never writes lands on its nearest
/// written parent). `None` when the file does not parse or the first key is
/// absent.
pub fn locate(text: &str, field: &str) -> Option<(usize, usize)> {
    let doc = DeTable::parse(text).ok()?;
    let segs = segments(field);
    let mut best: Option<usize> = None;
    let mut table: Option<&DeTable<'_>> = Some(doc.get_ref());
    let mut value: Option<&DeValue<'_>> = None;
    for seg in segs {
        match seg {
            Seg::Key(k) => {
                let t = match (table, value) {
                    (Some(t), _) => t,
                    (None, Some(DeValue::Table(t))) => t,
                    _ => break,
                };
                let Some((key, v)) = t.iter().find(|(key, _)| key.get_ref() == k) else {
                    break;
                };
                let span = key.span();
                // An implicit table (`[a.b]` creating `a`) has no span.
                best = Some(if span.start == 0 && span.end == 0 {
                    v.span().start
                } else {
                    span.start
                });
                table = None;
                value = Some(v.get_ref());
            }
            Seg::Index(i) => {
                let arr = match value {
                    Some(DeValue::Array(a)) => a,
                    _ => break,
                };
                let Some(item) = arr.get(i) else { break };
                best = Some(item.span().start);
                table = None;
                value = Some(item.get_ref());
            }
        }
    }
    best.map(|o| line_col(text, o))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_tables_arrays_and_inline_steps() {
        let text = "id = \"t\"\n\n[cutscenes.intro]\ntitle = \"x\"\nsteps = [\n  { do = \"wait\", frames = 1 },\n  { do = \"say\", line = \"gone\" },\n]\n\n[[quests]]\nid = \"a\"\n[[quests]]\nid = \"b\"\ngiver = \"nobody\"\n";
        assert_eq!(locate(text, "cutscenes.intro.title"), Some((4, 1)));
        assert_eq!(
            locate(text, "cutscenes.intro.steps[1].line").map(|p| p.0),
            Some(7)
        );
        assert_eq!(
            locate(text, "cutscenes.intro.steps[1]").map(|p| p.0),
            Some(7)
        );
        assert_eq!(locate(text, "quests[1].giver"), Some((14, 1)));
        // A default the file never writes lands on its parent.
        assert_eq!(
            locate(text, "quests[0].rewards.gold").map(|p| p.0),
            Some(10)
        );
        assert_eq!(locate(text, "nothing.here"), None);
    }
}

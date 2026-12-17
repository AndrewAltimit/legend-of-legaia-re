//! The button words of the port's own screens, in the player's controls.
//!
//! The port's screens are written in one vocabulary, the PlayStation pad's
//! button names (`"Cross use  Circle close"`). A player at a keyboard has
//! no Cross, so each screen passes its hints through [`prompt_words`], which
//! names the key bound to the button, or the button of the controller
//! pressed last in its maker's letters. The host says what those are once
//! ([`set_prompt_source`], from its `Mapping::prompt_label`); with no source
//! the text comes back as written, which is what the tests read.
//!
//! The retail screens' own text (`"Cross Button"` on the options screen)
//! never passes through here.

use std::cell::RefCell;

/// The pad's buttons a hint may name. The directions are not among them:
/// `Left/Right` reads the same on every device.
pub const PROMPT_BUTTONS: [&str; 10] = [
    "Cross", "Circle", "Square", "Triangle", "Start", "Select", "L1", "R1", "L2", "R2",
];

/// The footers' word for the direction keys; a host's source may name it
/// (`D-pad` on a controller) as it names a button.
pub const ARROWS: &str = "Arrows";

/// What the host calls a pad button on the device pressed last; `None` when
/// nothing is bound to it there.
type PromptSource = Box<dyn Fn(&str) -> Option<String>>;

thread_local! {
    static SOURCE: RefCell<Option<PromptSource>> = const { RefCell::new(None) };
}

/// Name the buttons by `label` from here on (per thread: the hosts draw on
/// one).
pub fn set_prompt_source(label: impl Fn(&str) -> Option<String> + 'static) {
    SOURCE.with(|s| *s.borrow_mut() = Some(Box::new(label)));
}

/// `text` with each pad button it names put as the player's own control. A
/// button with nothing bound to it keeps its name.
pub fn prompt_words(text: &str) -> String {
    SOURCE.with(|s| match s.borrow().as_ref() {
        None => text.to_string(),
        Some(label) => {
            let mut table: Vec<(&str, String)> = PROMPT_BUTTONS
                .iter()
                .filter(|b| text.contains(*b))
                .filter_map(|b| Some((*b, label(b)?)))
                .collect();
            // The narrow footers' short form.
            if let Some(t) = text.contains("Tri").then(|| label("Triangle")).flatten() {
                table.push(("Tri", t));
            }
            // The direction keys as a whole, which a controller names
            // `D-pad` (the `F12` panel's footers' word); a host that names
            // nothing for them keeps `Arrows`.
            if let Some(t) = text.contains(ARROWS).then(|| label(ARROWS)).flatten() {
                table.push((ARROWS, t));
            }
            device_words(text, &table)
        }
    })
}

/// `text` with each control word in `table` put as the device's own. A word
/// is replaced whole, and not after a `+`, so `Alt+Enter` stays the key
/// chord it names.
pub fn device_words(text: &str, table: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut prev: Option<char> = None;
    'scan: while !rest.is_empty() {
        if prev.is_none_or(|c| !c.is_alphanumeric() && c != '+') {
            for (from, to) in table {
                if let Some(tail) = rest.strip_prefix(from)
                    && !tail.starts_with(|c: char| c.is_alphanumeric())
                {
                    out.push_str(to);
                    prev = from.chars().last();
                    rest = tail;
                    continue 'scan;
                }
            }
        }
        let mut chars = rest.chars();
        prev = chars.next();
        out.extend(prev);
        rest = chars.as_str();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hints_name_the_players_controls() {
        let hint = "Cross: add  Tri: best  L1/R1: page  Circle: keep";
        assert_eq!(prompt_words(hint), hint, "no host: as written");
        set_prompt_source(|b| {
            Some(
                match b {
                    "Cross" => "Z",
                    "Triangle" => "A",
                    "L1" => "Q",
                    "R1" => "W",
                    _ => return None,
                }
                .to_string(),
            )
        });
        assert_eq!(
            prompt_words(hint),
            "Z: add  A: best  Q/W: page  Circle: keep"
        );
        // A pad whose Cross and Circle are swapped is not swapped twice.
        set_prompt_source(|b| Some(if b == "Cross" { "Circle" } else { "Cross" }.to_string()));
        assert_eq!(
            prompt_words("Cross: go  Circle: back"),
            "Circle: go  Cross: back"
        );
        assert_eq!(prompt_words("Crossing"), "Crossing");
        // The direction keys keep their word unless the host names them.
        set_prompt_source(|b| (b == "Cross").then(|| "Z".to_string()));
        assert_eq!(
            prompt_words("Arrows change  Cross use"),
            "Arrows change  Z use"
        );
        set_prompt_source(|b| (b == ARROWS).then(|| "D-pad".to_string()));
        assert_eq!(
            prompt_words("Arrows change  Cross use"),
            "D-pad change  Cross use"
        );
    }
}

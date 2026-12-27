//! The save and load screens' text as the disc has it (the menu overlay,
//! PROT 0899, `0x801CEF0C..0x801CF568`).
//!
//! The port's screens name each line by the USA disc's own wording; a
//! translated disc, and each PAL release, carries another there.
//! [`SaveScreenText::get`] turns the first into the second at the point of
//! drawing, so a screen needs no string addresses of its own. A line the
//! overlay does not have (no disc text, or a message only the port shows)
//! comes back as it went in. A line a language pack moved is read where the
//! overlay's code now finds it ([`crate::menu_string_refs`]).

use std::collections::HashMap;

/// The USA wording of each line, without the blanks around it, and its VA in
/// the as-loaded menu overlay.
pub const SAVE_SCREEN_LINES: &[(&str, u32)] = &[
    ("Save", 0x801C_EF0C),
    ("Load", 0x801C_EF14),
    ("No MEMORY CARD inserted", 0x801C_EF8C),
    ("No Legend of Legaia data on this MEMORY CARD", 0x801C_EFB0),
    ("Not enough free blocks on MEMORY CARD", 0x801C_EFE0),
    ("Yes", 0x801C_F080),
    ("No", 0x801C_F084),
    ("Do not remove MEMORY CARD", 0x801C_F0C0),
    ("Unable to load data.", 0x801C_F134),
    ("Damaged data.", 0x801C_F14C),
    ("Delete at the PlayStation MEMORY CARD Screen.", 0x801C_F15C),
    ("Unable to save.", 0x801C_F1E0),
    ("Load successful.", 0x801C_F1F0),
    ("Save successful.", 0x801C_F204),
    ("Old Filename", 0x801C_F330),
    ("Time", 0x801C_F340),
    ("Not a Legend of Legaia save.", 0x801C_F34C),
    ("Able to save.", 0x801C_F36C),
    ("No data", 0x801C_F37C),
    ("Return", 0x801C_F384),
    ("Now checking.", 0x801C_F4E8),
    ("Do you wish to save?", 0x801C_F500),
    ("Do you wish to overwrite?", 0x801C_F518),
    ("Do you wish to load?", 0x801C_F534),
    ("Saving to MEMORY CARD", 0x801C_F550),
    ("Now Loading", 0x801C_F568),
];

/// [`SAVE_SCREEN_LINES`] read off one menu overlay. Empty by default: every
/// line then reads as the USA disc has it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveScreenText {
    lines: HashMap<&'static str, String>,
}

impl SaveScreenText {
    pub fn from_menu_overlay(overlay: &[u8]) -> Self {
        let lines = SAVE_SCREEN_LINES
            .iter()
            .filter_map(|&(usa, va)| {
                let s = crate::menu_pool::pool_string(overlay, va)?;
                let s = s.trim_matches([' ', '@']).to_string();
                (!s.is_empty()).then_some((usa, s))
            })
            .collect();
        Self { lines }
    }

    /// Fold the lines' `oe` pairs as the French executable draws them
    /// ([`legaia_font::fold_oe`]).
    pub fn fold_oe(&mut self) {
        for s in self.lines.values_mut() {
            *s = legaia_font::bytes_text(&legaia_font::fold_oe(&legaia_font::text_bytes(s)));
        }
    }

    /// Whether real disc text was read.
    pub fn is_installed(&self) -> bool {
        !self.lines.is_empty()
    }

    /// The disc's wording of `usa`, or `usa` itself. Blanks at the ends are
    /// the caller's own spacing and stay.
    pub fn get(&self, usa: &str) -> String {
        let bare = usa.trim_matches(' ');
        match self.lines.get(bare) {
            Some(own) if !bare.is_empty() => usa.replacen(bare, own, 1),
            _ => usa.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_windows::MENU_OVERLAY_BASE_VA;

    #[test]
    fn a_line_reads_as_the_disc_has_it() {
        let mut img = vec![0u8; 0x1000];
        for (va, b) in [
            (0x801C_F550u32, &b"Salvando\0"[..]),
            (0x801C_F084, b"N\x82o  \0"),
        ] {
            let at = (va - MENU_OVERLAY_BASE_VA) as usize;
            img[at..at + b.len()].copy_from_slice(b);
        }
        let t = SaveScreenText::from_menu_overlay(&img);
        assert!(t.is_installed());
        assert_eq!(t.get("  Saving to MEMORY CARD"), "  Salvando");
        assert_eq!(t.get("No"), "N\u{82}o");
        // Not on this disc, and the port's own line.
        assert_eq!(t.get("Load"), "Load");
        assert_eq!(
            t.get("Could not save to this MEMORY CARD."),
            "Could not save to this MEMORY CARD."
        );
        assert_eq!(t.get(""), "");
        assert_eq!(SaveScreenText::default().get("Yes"), "Yes");
    }
}

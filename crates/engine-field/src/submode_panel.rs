//! One piece of a submode panel window, as its painter places it: what the
//! coin counter, the floor picker and the code lock hand both hosts.
//!
//! The painters print strings (`FUN_80036888`, `FUN_8003CD00`), stamp
//! system-UI widgets (`FUN_8002C488`) and point with the shared hand
//! (`FUN_8002B994`). [`PanelLine`] keeps which of the three a piece is, so a
//! host draws a widget as its cell rather than as lettering.

/// What a [`PanelLine`] draws besides its text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PanelSprite {
    /// The line is its text.
    #[default]
    None,
    /// `FUN_8002C488(x, y, code)`: one system-UI widget.
    Icon(u8),
    /// One digit of the number writer `FUN_80034B78`: the line's text in the
    /// menu numeral face.
    Numeral,
    /// `FUN_8002B994(0, 1, x, y)`: the pointing hand, on its idle bob.
    Hand,
}

/// One positioned piece in retail 320x240 space.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PanelLine {
    /// Dialog-font text; empty on a sprite piece.
    pub text: Vec<u8>,
    pub sprite: PanelSprite,
    pub x: i16,
    pub y: i16,
    /// The `_DAT_8007B454` pen the text is staged in.
    pub pen: u8,
}

/// The pen the painters leave standing for a plain string.
pub const PANEL_TEXT_PEN: u8 = 7;

impl PanelLine {
    pub fn text(text: &[u8], (x, y): (i16, i16), pen: u8) -> Self {
        Self {
            text: text.to_vec(),
            x,
            y,
            pen,
            ..Self::default()
        }
    }

    pub fn icon(code: u8, (x, y): (i16, i16)) -> Self {
        Self {
            sprite: PanelSprite::Icon(code),
            x,
            y,
            ..Self::default()
        }
    }

    pub fn hand((x, y): (i16, i16)) -> Self {
        Self {
            sprite: PanelSprite::Hand,
            x,
            y,
            ..Self::default()
        }
    }

    /// The piece moved by a window's slide.
    pub fn at_offset(mut self, (dx, dy): (i32, i32)) -> Self {
        self.x = (i32::from(self.x) + dx) as i16;
        self.y = (i32::from(self.y) + dy) as i16;
        self
    }
}

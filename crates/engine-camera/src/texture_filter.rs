//! The texture-filter enhancement's setting (the *Texture filter* row,
//! `--texture-filter`; persisted `OptionsState::texture_filter`).
//!
//! Retail's GPU takes one texel per pixel, the one nearest the UV, out of a
//! CLUT-indexed VRAM page. The filters read the neighbourhood through the
//! CLUT and blend it at draw time, the way PlayStation emulators offer
//! texture filtering; they run over the player's own disc data and author or
//! store nothing. The renderer side is `Renderer::set_texture_filter`
//! (`engine-render`), the page's twin `u_tex_filter` in `webgl-shaders.js`.
//!
//! The setting lives here, beside [`crate::widescreen`]'s view knobs, because
//! this crate sits below both the options store and the renderer.

use serde::{Deserialize, Serialize};

/// How the 3D scene samples its textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TextureFilter {
    /// Retail: the nearest texel. Bit-identical to the unfiltered renderer.
    #[default]
    #[serde(rename = "nearest")]
    Nearest,
    /// Four CLUT-resolved texels blended, kept inside the primitive's UV
    /// rectangle; transparent texels are left out of the blend and a cutout
    /// edge follows the 50% coverage contour.
    #[serde(rename = "bilinear")]
    Bilinear,
    /// Edge-directed xBR (level 1): flat areas stay crisp, staircase edges
    /// (and cutout edges) become clean anti-aliased diagonals.
    #[serde(rename = "xbr")]
    Xbr,
}

impl TextureFilter {
    /// Every value, in the order a settings row steps through them.
    pub const ALL: [TextureFilter; 3] = [Self::Nearest, Self::Bilinear, Self::Xbr];

    /// The `--texture-filter` / persisted spelling.
    pub fn label(self) -> &'static str {
        match self {
            Self::Nearest => "nearest",
            Self::Bilinear => "bilinear",
            Self::Xbr => "xbr",
        }
    }

    /// The name a settings row shows.
    pub fn title(self) -> &'static str {
        match self {
            Self::Nearest => "Nearest",
            Self::Bilinear => "Bilinear",
            Self::Xbr => "xBR",
        }
    }

    /// Parse a [`Self::label`] (also `off` / `retail` / `none` for nearest,
    /// `linear` for bilinear).
    pub fn from_label(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "nearest" | "off" | "retail" | "none" | "original" => Self::Nearest,
            "bilinear" | "linear" => Self::Bilinear,
            "xbr" | "x-br" => Self::Xbr,
            _ => return None,
        })
    }

    /// The next value in [`Self::ALL`] (`dir < 0` steps back), wrapping.
    pub fn stepped(self, dir: i8) -> Self {
        let n = Self::ALL.len();
        let i = Self::ALL.iter().position(|&a| a == self).unwrap_or(0);
        Self::ALL[if dir < 0 {
            (i + n - 1) % n
        } else {
            (i + 1) % n
        }]
    }

    /// The shader's mode code (`tex_filter_mode` / `u_tex_filter`):
    /// 0 nearest, 1 bilinear, 2 xBR.
    pub fn shader_code(self) -> u32 {
        match self {
            Self::Nearest => 0,
            Self::Bilinear => 1,
            Self::Xbr => 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_round_trip_and_the_cycle_wraps() {
        for f in TextureFilter::ALL {
            assert_eq!(TextureFilter::from_label(f.label()), Some(f));
        }
        assert_eq!(
            TextureFilter::from_label("off"),
            Some(TextureFilter::Nearest)
        );
        assert_eq!(TextureFilter::from_label("jinc"), None);
        assert_eq!(TextureFilter::Xbr.stepped(1), TextureFilter::Nearest);
        assert_eq!(TextureFilter::Nearest.stepped(-1), TextureFilter::Xbr);
        assert_eq!(TextureFilter::default(), TextureFilter::Nearest);
        assert_eq!(TextureFilter::Nearest.shader_code(), 0);
    }
}

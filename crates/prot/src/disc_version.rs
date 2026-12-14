//! Which retail build of the game a disc is, from its boot executable's name.
//!
//! `SYSTEM.CNF`'s `BOOT=` line names the executable, and the name is the
//! product code. Every tool that opens a disc asks this one enum what it is
//! holding, so a PAL or Japanese image is named for what it is rather than
//! failing somewhere downstream as "not a Legaia disc" - or, worse, decoding
//! against the USA executable's addresses and producing garbage.
//!
//! The measured facts behind each variant are in `docs/reference/pal-builds.md`.

use crate::Region;

/// The USA boot executable, the coordinate space every address in the project
/// is written in.
pub const USA_EXECUTABLE: &str = "SCUS_942.54";

/// A retail build of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiscVersion {
    /// `SCUS_942.54` - North America. The anchor build.
    Usa,
    /// `SCES_017.52` - Europe, English text.
    EuropeEnglish,
    /// `SCES_019.44` - France.
    France,
    /// `SCES_019.45` - Germany.
    Germany,
    /// `SCES_019.46` - Italy.
    Italy,
    /// `SCES_019.47` - Spain.
    Spain,
    /// `SCPS_100.59` / `SCPS_912.46` - Japan.
    Japan,
}

/// How far the tools and the engine get with a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// Everything: extraction, viewing, patching, the engine.
    Full,
    /// Extraction and viewing work, and the engine starts on the disc through
    /// a measured relocation map ([`crate::build_map`]); play is not verified
    /// against the build's own behaviour.
    Experimental,
    /// Extraction and viewing work (the containers are the USA ones). The
    /// engine does not start: nothing maps the build's executable onto the
    /// addresses the engine reads.
    ExtractOnly,
    /// Another text codec and another archive revision; only the ISO layer
    /// reads it.
    Unsupported,
}

impl DiscVersion {
    /// Every build, anchor first.
    pub const ALL: [DiscVersion; 7] = [
        DiscVersion::Usa,
        DiscVersion::EuropeEnglish,
        DiscVersion::France,
        DiscVersion::Germany,
        DiscVersion::Italy,
        DiscVersion::Spain,
        DiscVersion::Japan,
    ];

    /// The build a boot executable name belongs to (`SCUS_942.54`,
    /// `SCES_019.44`, case-insensitive). `None` for a name that is not one of
    /// the game's retail builds - a demo, a prototype, another game.
    pub fn from_executable(name: &str) -> Option<Self> {
        let n = name.trim().to_ascii_uppercase();
        Some(match n.as_str() {
            "SCUS_942.54" => Self::Usa,
            "SCES_017.52" => Self::EuropeEnglish,
            "SCES_019.44" => Self::France,
            "SCES_019.45" => Self::Germany,
            "SCES_019.46" => Self::Italy,
            "SCES_019.47" => Self::Spain,
            "SCPS_100.59" | "SCPS_912.46" => Self::Japan,
            _ => return None,
        })
    }

    /// The build named by a `SYSTEM.CNF`'s `BOOT=` line.
    pub fn from_system_cnf(cnf: &[u8]) -> Option<Self> {
        Self::from_executable(&boot_executable(cnf)?)
    }

    /// The boot executable's file name on the disc. Japan answers its first
    /// pressing's.
    pub fn executable(self) -> &'static str {
        match self {
            Self::Usa => USA_EXECUTABLE,
            Self::EuropeEnglish => "SCES_017.52",
            Self::France => "SCES_019.44",
            Self::Germany => "SCES_019.45",
            Self::Italy => "SCES_019.46",
            Self::Spain => "SCES_019.47",
            Self::Japan => "SCPS_100.59",
        }
    }

    /// The product code as printed on the case (`SCUS-94254`).
    pub fn serial(self) -> String {
        let e = self.executable();
        format!("{}-{}{}", &e[..4], &e[5..8], &e[9..])
    }

    /// Short name for messages: `USA`, `France`, ...
    pub fn name(self) -> &'static str {
        match self {
            Self::Usa => "USA",
            Self::EuropeEnglish => "Europe",
            Self::France => "France",
            Self::Germany => "Germany",
            Self::Italy => "Italy",
            Self::Spain => "Spain",
            Self::Japan => "Japan",
        }
    }

    /// ISO 639-1 code of the disc's own text.
    pub fn language(self) -> &'static str {
        match self {
            Self::Usa | Self::EuropeEnglish => "en",
            Self::France => "fr",
            Self::Germany => "de",
            Self::Italy => "it",
            Self::Spain => "es",
            Self::Japan => "ja",
        }
    }

    /// The coarse region.
    pub fn region(self) -> Region {
        match self {
            Self::Usa => Region::Na,
            Self::Japan => Region::Jp,
            _ => Region::Eu,
        }
    }

    /// `true` for a 50 Hz build.
    pub fn is_pal(self) -> bool {
        self.region() == Region::Eu
    }

    /// How far the tools and the engine get with this build.
    pub fn support(self) -> Support {
        match self {
            Self::Usa => Support::Full,
            v if crate::build_map::BuildMap::for_version(v).is_some() => Support::Experimental,
            Self::Japan => Support::Unsupported,
            _ => Support::ExtractOnly,
        }
    }

    /// Whether the engine starts on this build: the USA disc, or a build
    /// with a measured relocation map.
    pub fn plays(self) -> bool {
        matches!(self.support(), Support::Full | Support::Experimental)
    }

    /// One sentence on what works with this build, for a host to show beside
    /// the disc it was handed.
    pub fn support_note(self) -> String {
        let what = format!("the {} release ({})", self.name(), self.executable());
        match self.support() {
            Support::Full => format!("This is {what}, the build the engine is written against."),
            Support::Experimental => format!(
                "This is {what}. Support for it is experimental: the engine reads it through a \
                 relocation map onto the USA layout, its text and fonts are the disc's own, and \
                 play follows the USA rules where the two programs differ."
            ),
            Support::ExtractOnly => format!(
                "This is {what}. Its files extract and view like the USA disc's, but the engine \
                 does not run it: no relocation map has been measured for its program."
            ),
            Support::Unsupported => format!(
                "This is {what}. It uses another text encoding and program layout; the engine \
                 and the patcher do not run it."
            ),
        }
    }
}

/// The sentence a host shows beside a disc that does not play: the builds
/// that do ([`DiscVersion::plays`]), named as players know them.
pub const PLAYABLE_RELEASES: &str = "The USA, French, German, Italian and Spanish discs play.";

/// The executable name on a `SYSTEM.CNF` `BOOT=` line (`SCUS_942.54`), without
/// the `cdrom:\` device prefix and the `;1` version suffix.
pub fn boot_executable(cnf: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(cnf).ok()?;
    for line in text.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case("boot") {
            continue;
        }
        let value = value.trim();
        let after = value.rsplit(['\\', '/', ':']).next().unwrap_or(value);
        let exe = after.split(';').next().unwrap_or(after).trim();
        if exe.is_empty() {
            return None;
        }
        return Some(exe.to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_playable_sentence_names_the_builds_that_play() {
        let playing: Vec<_> = DiscVersion::ALL.into_iter().filter(|v| v.plays()).collect();
        assert_eq!(
            playing,
            [
                DiscVersion::Usa,
                DiscVersion::France,
                DiscVersion::Germany,
                DiscVersion::Italy,
                DiscVersion::Spain
            ],
            "PLAYABLE_RELEASES names the builds that play: update its wording"
        );
    }

    #[test]
    fn executables_round_trip() {
        for v in DiscVersion::ALL {
            assert_eq!(DiscVersion::from_executable(v.executable()), Some(v));
        }
        assert_eq!(
            DiscVersion::from_executable("scus_942.54"),
            Some(DiscVersion::Usa)
        );
        assert_eq!(DiscVersion::from_executable("SLUS_000.01"), None);
    }

    #[test]
    fn the_boot_line_names_the_build() {
        let cnf = b"BOOT= cdrom:\\SCES_019.44;1\r\nTCB= 4\r\nEVENT= 10\r\n";
        assert_eq!(boot_executable(cnf).as_deref(), Some("SCES_019.44"));
        assert_eq!(DiscVersion::from_system_cnf(cnf), Some(DiscVersion::France));
        assert_eq!(
            boot_executable(b"boot=cdrom:SCUS_942.54;1").as_deref(),
            Some("SCUS_942.54")
        );
        assert_eq!(boot_executable(b"TCB=4\n"), None);
        assert_eq!(boot_executable(&[0xFF, 0xFE]), None);
    }

    #[test]
    fn serials_and_regions() {
        assert_eq!(DiscVersion::Usa.serial(), "SCUS-94254");
        assert_eq!(DiscVersion::Germany.serial(), "SCES-01945");
        assert!(DiscVersion::Italy.is_pal());
        assert!(!DiscVersion::Japan.is_pal());
        assert_eq!(DiscVersion::Usa.support(), Support::Full);
        assert_eq!(DiscVersion::Japan.support(), Support::Unsupported);
    }

    /// The note names the executable, so a player can check it against the
    /// case.
    #[test]
    fn every_note_names_its_executable() {
        for v in DiscVersion::ALL {
            assert!(v.support_note().contains(v.executable()), "{v:?}");
        }
    }
}

//! Naming a pack's or a disc's language for a player.

/// A language the packs and discs of the game come in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    /// Its code, as a pack's `language:` names it.
    pub code: &'static str,
    /// Its name in English.
    pub english: &'static str,
    /// Its own name.
    pub own: &'static str,
    /// Words that its item, magic and arts texts use often and those of the
    /// others here seldom, accents dropped ([`guess`]).
    words: &'static [&'static str],
}

/// Every language the port names.
pub const LANGUAGES: [Language; 7] = [
    Language {
        code: "en",
        english: "English",
        own: "English",
        words: &["the", "of", "and", "all", "with", "to", "by", "from"],
    },
    Language {
        code: "pt-BR",
        english: "Brazilian Portuguese",
        own: "Português do Brasil",
        words: &[
            "do", "da", "os", "em", "com", "mais", "fogo", "joia", "chave", "ao",
        ],
    },
    Language {
        code: "es",
        english: "Spanish",
        own: "Español",
        words: &[
            "el", "los", "del", "al", "sube", "joya", "llave", "fuego", "con", "y",
        ],
    },
    Language {
        code: "fr",
        english: "French",
        own: "Français",
        words: &[
            "les", "le", "du", "des", "eau", "cle", "feu", "et", "pour", "aux",
        ],
    },
    Language {
        code: "de",
        english: "German",
        own: "Deutsch",
        words: &[
            "mehr", "der", "das", "alle", "fuer", "fur", "und", "auf", "gegen", "den",
        ],
    },
    Language {
        code: "it",
        english: "Italian",
        own: "Italiano",
        words: &[
            "di", "il", "piu", "per", "acqua", "gli", "fuoco", "che", "tutti", "porta",
        ],
    },
    Language {
        code: "pl",
        english: "Polish",
        own: "Polski",
        words: &[
            "w", "na", "klucz", "wody", "straz", "magii", "ognia", "atak", "z", "buty",
        ],
    },
];

/// The language a pack's `language:` code names, by the whole code or by its
/// part before the region (`pt`, `fr-CA`).
pub fn by_code(code: &str) -> Option<&'static Language> {
    let base = |c: &str| c.split(['-', '_']).next().map(str::to_ascii_lowercase);
    LANGUAGES
        .iter()
        .find(|l| l.code.eq_ignore_ascii_case(code))
        .or_else(|| LANGUAGES.iter().find(|l| base(l.code) == base(code)))
}

/// How often the guessed language's words must turn up, and by how much it
/// must lead the next.
const ENOUGH: usize = 12;

/// The language most of `texts` are in, by its common words; `None` when too
/// few of them are there or two languages come close. Portuguese and
/// Brazilian Portuguese are told as one.
pub fn guess<'a>(texts: impl IntoIterator<Item = &'a str>) -> Option<&'static Language> {
    let mut hits = [0usize; LANGUAGES.len()];
    for text in texts {
        let folded: String = text.chars().map(fold).collect();
        for word in folded.split(|c: char| !c.is_ascii_lowercase()) {
            for (n, l) in hits.iter_mut().zip(&LANGUAGES) {
                *n += usize::from(l.words.contains(&word));
            }
        }
    }
    let best = (0..hits.len()).max_by_key(|&i| hits[i])?;
    let second = (0..hits.len())
        .filter(|&i| i != best)
        .map(|i| hits[i])
        .max()?;
    (hits[best] >= ENOUGH && hits[best] * 2 >= second * 3).then_some(&LANGUAGES[best])
}

/// `c` in lower case without its accent.
fn fold(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'á' | 'â' | 'ã' | 'à' | 'ä' => 'a',
        'é' | 'ê' | 'è' | 'ë' | 'ę' => 'e',
        'í' | 'î' | 'ì' | 'ï' => 'i',
        'ó' | 'ô' | 'õ' | 'ò' | 'ö' => 'o',
        'ú' | 'û' | 'ù' | 'ü' => 'u',
        'ç' | 'ć' => 'c',
        'ñ' | 'ń' => 'n',
        'ż' | 'ź' => 'z',
        'ś' => 's',
        'ł' => 'l',
        c => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_with_and_without_a_region_name_a_language() {
        assert_eq!(by_code("pt-BR").unwrap().english, "Brazilian Portuguese");
        assert_eq!(by_code("PT").unwrap().code, "pt-BR");
        assert_eq!(by_code("fr-CA").unwrap().code, "fr");
        assert!(by_code("ja").is_none());
    }

    /// Every pack the site carries is told by its item, magic and arts texts.
    #[test]
    fn the_published_packs_are_told_apart() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/lang");
        for code in ["de", "es", "fr", "it", "pl", "pt-BR"] {
            let text = std::fs::read_to_string(dir.join(format!("{code}.yaml"))).unwrap();
            let pack = crate::LanguagePack::from_yaml(&text).unwrap();
            let texts = pack
                .sections
                .iter()
                .flat_map(|(_, e)| e)
                .filter(|e| e.key.starts_with("scus:"))
                .map(|e| e.translation.as_str());
            assert_eq!(guess(texts).map(|l| l.code), Some(code));
        }
    }

    #[test]
    fn a_few_words_are_no_language() {
        assert_eq!(guess(["Fire Book of the Seru"]), None);
        assert_eq!(guess([]), None);
    }
}

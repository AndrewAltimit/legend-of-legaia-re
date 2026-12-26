//! Disc patches the play page cannot lay over the disc by itself: an
//! `.xdelta` (VCDIFF) and a language pack.
//!
//! The page builds the patched disc out of slices of the player's own image
//! and the bytes that differ (`site/js/play-disc-patch.js`), so what these
//! hand back is one part of the patched image at a time.

use legaia_disc_patch::disc::DiscPatcher;
use legaia_disc_patch::vcdiff::Decoder;
use legaia_translate::LanguagePack;
use wasm_bindgen::prelude::*;

fn js(e: String) -> JsValue {
    JsValue::from_str(&e)
}

/// An `.xdelta`, applied window by window.
#[wasm_bindgen]
pub struct XdeltaPatch(Decoder<'static>);

#[wasm_bindgen]
impl XdeltaPatch {
    /// Read the patch. Its bytes stay for the page's life: a patch is a few
    /// megabytes, and a page applies one or two.
    #[wasm_bindgen(constructor)]
    pub fn new(patch: Vec<u8>) -> Result<XdeltaPatch, JsValue> {
        Decoder::new(patch.leak())
            .map(Self)
            .map_err(|e| js(e.to_string()))
    }

    /// The disc image the patch was made from, when it says.
    pub fn made_from(&self) -> Option<String> {
        self.0.source_name().map(str::to_string)
    }

    /// `[position, length]` of the original's bytes the next window needs;
    /// `undefined` after the last.
    pub fn next_window(&self) -> Option<Vec<f64>> {
        self.0
            .next_window()
            .map(|w| vec![w.source_pos as f64, w.source_len as f64])
    }

    /// The next window's part of the patched image, from those bytes.
    pub fn decode(&mut self, source: &[u8]) -> Result<Vec<u8>, JsValue> {
        self.0.decode(source).map_err(|e| js(e.to_string()))
    }
}

/// The player's disc with a language pack on it.
#[wasm_bindgen]
pub struct TranslatedDisc {
    image: Vec<u8>,
    language: String,
    kept: usize,
}

/// `image` with the pack `yaml` applied, the launcher's own import.
pub fn translated_disc_core(image: Vec<u8>, yaml: &str) -> Result<TranslatedDisc, String> {
    let pack = LanguagePack::from_yaml(yaml)
        .map_err(|_| "it is not a Legend of Legaia language pack".to_string())?;
    if pack.sections.filled() == 0 {
        return Err("nothing in it is translated yet".into());
    }
    let mut disc = DiscPatcher::open(image).map_err(|e| format!("{e:#}"))?;
    let exe = legaia_disc_patch::disc::boot_exe_name(&disc).map_err(|e| format!("{e:#}"))?;
    if !exe.eq_ignore_ascii_case("SCUS_942.54") {
        return Err("language packs are for the USA disc, and this is another release".into());
    }
    let report = legaia_translate::import_pack(&mut disc, &pack).map_err(|e| format!("{e:#}"))?;
    Ok(TranslatedDisc {
        language: legaia_translate::language::by_code(&pack.language)
            .map_or(pack.language.clone(), |l| l.english.to_string()),
        kept: report.issues.len(),
        image: disc.into_image(),
    })
}

#[wasm_bindgen]
impl TranslatedDisc {
    #[wasm_bindgen(constructor)]
    pub fn new(image: Vec<u8>, yaml: &str) -> Result<TranslatedDisc, JsValue> {
        translated_disc_core(image, yaml).map_err(js)
    }

    /// The pack's language, by its name in English.
    pub fn language(&self) -> String {
        self.language.clone()
    }

    /// How many lines did not fit and stay in English.
    pub fn lines_kept(&self) -> usize {
        self.kept
    }

    /// The translated image's bytes at `at`, or `undefined` where they are
    /// `original`, the player's.
    pub fn changed(&self, at: f64, original: &[u8]) -> Option<Vec<u8>> {
        let own = self.image.get(at as usize..)?;
        let own = &own[..original.len().min(own.len())];
        (own != original).then(|| own.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACK: &str = "format: 'legaia-text-pack-v1'\nlanguage: 'fr'\nsections:\n  items:\n  - \
        key: 'scus:str:0x80011230'\n    translation: 'Feuille'\n    budget: 15\n";

    #[test]
    fn a_file_that_is_no_pack_is_refused_before_the_disc_is_read() {
        let refused = |yaml: &str| translated_disc_core(Vec::new(), yaml).err().unwrap();
        assert!(refused("<html>").contains("not a Legend of Legaia language pack"));
        assert!(refused(&PACK.replace("Feuille", "")).contains("nothing in it"));
    }

    /// A pack that nests or repeats itself without end is refused, soon.
    #[test]
    fn a_pack_made_to_run_away_is_refused() {
        let deep = format!("format: {}", "[".repeat(200_000));
        let mut bomb = String::from("a0: &a0 ['x','x','x','x','x','x','x','x','x']\n");
        for i in 1..12 {
            let refs = vec![format!("*a{}", i - 1); 9].join(",");
            bomb.push_str(&format!("a{i}: &a{i} [{refs}]\n"));
        }
        for yaml in [deep, bomb.clone(), format!("{PACK}{bomb}")] {
            assert!(translated_disc_core(Vec::new(), &yaml).is_err());
        }
    }

    /// Disc-gated: a pack whose keys and budgets name places the disc does
    /// not have leaves their lines out, and writes nothing.
    #[test]
    fn keys_that_name_no_place_are_left_out() {
        let Some(p) = std::env::var_os("LEGAIA_DISC_BIN").filter(|v| !v.is_empty()) else {
            eprintln!("[skip] LEGAIA_DISC_BIN not set");
            return;
        };
        let own = std::fs::read(p).unwrap();
        let mut keys = Vec::new();
        for at in [
            "0x0",
            "0x1",
            "0x80000000",
            "0x8007fffe",
            "0xffffffff",
            "0xffffffffffffffff",
            "-1",
            "",
        ] {
            for of in [
                "scus:str",
                "scus:cell",
                "scus:party",
                "ui:899",
                "ui:99999",
                "ui:18446744073709551615",
                "man:4",
                "man:0",
                "man:99999",
                "raw:4",
                "raw:99999",
                "raw:18446744073709551615",
                "mon",
            ] {
                keys.push(format!("{of}:{at}"));
            }
        }
        for budget in ["0", "1", "15", "4294967295"] {
            let mut yaml = String::from(
                "format: 'legaia-text-pack-v1'\nlanguage: 'fr'\nsections:\n  items:\n",
            );
            for k in &keys {
                yaml.push_str(&format!(
                    "  - key: '{k}'\n    translation: 'Feuille {{'\n    budget: {budget}\n"
                ));
            }
            match translated_disc_core(own.clone(), &yaml) {
                Ok(d) => {
                    let bytes = d.image.iter().zip(&own).filter(|(a, b)| a != b).count();
                    assert_eq!(
                        bytes,
                        0,
                        "budget {budget}: {} kept of {}",
                        d.kept,
                        keys.len()
                    );
                }
                Err(e) => eprintln!("budget {budget}: {e}"),
            }
        }
    }

    /// Disc-gated: only the parts a translation touches come back.
    #[test]
    fn a_translated_disc_gives_back_what_changed() {
        let Some(p) = std::env::var_os("LEGAIA_DISC_BIN").filter(|v| !v.is_empty()) else {
            eprintln!("[skip] LEGAIA_DISC_BIN not set");
            return;
        };
        let own = std::fs::read(p).unwrap();
        let site = concat!(env!("CARGO_MANIFEST_DIR"), "/../../site/lang/fr.yaml");
        let d = translated_disc_core(own.clone(), &std::fs::read_to_string(site).unwrap()).unwrap();
        assert_eq!(d.language(), "French");
        let mut built = Vec::with_capacity(own.len());
        let mut changed = 0;
        for (i, part) in own.chunks(2352 * 32).enumerate() {
            match d.changed((i * 2352 * 32) as f64, part) {
                Some(b) => {
                    changed += b.len();
                    built.extend_from_slice(&b);
                }
                None => built.extend_from_slice(part),
            }
        }
        assert!(built == d.image, "the parts make the translated image");
        assert!(changed > 0 && changed < own.len() / 2, "{changed}");
    }
}

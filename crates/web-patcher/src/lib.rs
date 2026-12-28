//! The site's client-side ROM patcher: the randomizer, the texture replacer
//! and the language-pack workbench, as `#[wasm_bindgen]` exports over
//! `legaia-patcher` and its layer crates. The visitor's disc image is edited
//! in WASM memory and downloaded back; nothing is uploaded.
//!
//! An rlib: the wasm module the site loads is `legaia-web-viewer`'s cdylib,
//! which links this crate, so these exports ship in the same bundle as the
//! viewer pages'. It names no engine crate. Module by module, see
//! `docs/subsystems/browser-host.md`.

pub mod rom_patcher;
pub mod texture_pack;
pub mod texture_registry;
pub mod translate_workbench;

/// Why the patcher and the translation workbench refuse a disc, `None` for
/// the USA release: every edit they make is placed by that release's program.
/// An image whose build is not recognised passes when it holds the program.
pub(crate) fn usa_disc_problem(image: &[u8]) -> Option<String> {
    use legaia_prot::DiscVersion;
    let usa = DiscVersion::Usa;
    if psx_iso::image::extract_scus(image).is_some() {
        return None;
    }
    let what = psx_iso::iso9660::read_file_in_image(image, "SYSTEM.CNF")
        .and_then(|cnf| DiscVersion::from_system_cnf(&cnf))
        .map_or("not the USA release".to_string(), |v| {
            format!("the {} release ({})", v.name(), v.serial())
        });
    Some(format!(
        "This disc is {what}. Only the USA release ({}) can be changed here.",
        usa.serial()
    ))
}

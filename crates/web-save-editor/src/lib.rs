//! The site's save editor: load a memory card or save file, list the Legend
//! of Legaia saves in it, edit coins, gold, points, party stats and item counts with
//! the game's own ranges, and write the result back in the same format or
//! another one. Everything runs in the visitor's tab; nothing is uploaded.
//!
//! An rlib: the wasm module the site loads is `legaia-web-viewer`'s cdylib,
//! which links this crate, so these exports ship in the tool bundle. It names
//! no engine crate. The model is [`editor`]; the exports below are its
//! JSON-in, JSON-out face. [`names`] names the inventory's items from the
//! player's own disc, which the page reads in the tab: the site carries no
//! game text.

use wasm_bindgen::prelude::*;

pub mod editor;
pub mod names;

fn js_err(e: anyhow::Error) -> JsValue {
    JsValue::from_str(&format!("{e:#}"))
}

/// List the container's saves and each Legend of Legaia save's fields,
/// ranges and warnings, as JSON. `raw_name` is the file name of a raw save
/// (see [`editor::open`]).
#[wasm_bindgen]
pub fn save_editor_open(bytes: Vec<u8>, raw_name: &str) -> Result<String, JsValue> {
    editor::open(&bytes, raw_name)
        .map(|v| v.to_string())
        .map_err(js_err)
}

/// Apply a JSON edit list (`[{"block", "field", "value"}]`) to a copy of the
/// container and return the copy, in the same format.
#[wasm_bindgen]
pub fn save_editor_apply(bytes: Vec<u8>, edits_json: &str) -> Result<Vec<u8>, JsValue> {
    let edits = editor::parse_edits(edits_json).map_err(js_err)?;
    editor::apply(&bytes, &edits).map_err(js_err)
}

/// What changed between the loaded container and the edited one, as JSON
/// (see [`editor::diff`]).
#[wasm_bindgen]
pub fn save_editor_diff(before: Vec<u8>, after: Vec<u8>) -> Result<String, JsValue> {
    editor::diff(&before, &after)
        .map(|v| v.to_string())
        .map_err(js_err)
}

/// Write the container out as format `target` (`"mcr"`, `"gme"`, `"vgs"`,
/// `"mcs"`, `"psx"`, `"raw"`); a card written as a single save keeps the
/// save at `block`, and a raw save is filed under `raw_name`.
#[wasm_bindgen]
pub fn save_editor_export(
    bytes: Vec<u8>,
    target: &str,
    block: u8,
    raw_name: &str,
) -> Result<Vec<u8>, JsValue> {
    editor::export(&bytes, target, block, raw_name).map_err(js_err)
}

/// The item names of the disc's boot executable `exe` (its bytes, read out
/// of the player's own image by the page), named `exe_name` on the disc, as
/// JSON (see [`names::item_names`]).
#[wasm_bindgen]
pub fn save_editor_item_names(exe: Vec<u8>, exe_name: &str) -> Result<String, JsValue> {
    names::item_names(&exe, exe_name)
        .map(|v| v.to_string())
        .map_err(js_err)
}

#[cfg(test)]
mod tests;

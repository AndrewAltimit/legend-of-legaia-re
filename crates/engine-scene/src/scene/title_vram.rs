//! What the title screen leaves in VRAM: the two texture pages of PROT 0890,
//! which stand behind the first scene of every game.
//!
//! The GPU's memory is not cleared by a scene load, and no console loads a
//! scene before its title. The opening's palette cyclers read the title page's
//! CLUT back out of row `491` (`docs/subsystems/engine/field-frame-cost.md`).

use super::*;
use legaia_ui_formats::title_pak;

/// Upload the title's two pages the way `FUN_800198E0` does, the CLUT blocks as
/// flat strips: the backdrop (image `(512, 0)`, CLUT row `490`, all zero) and
/// the title page (image `(512, 256)`, CLUT row `491`). A PAL disc's entry
/// holds two pairs on the same rects; its title draws the last
/// ([`title_pak::title_tim_offset`]), which covers whatever the first left.
///
/// Returns the number of pages uploaded.
// REF: FUN_800198E0
pub fn upload_title_textures(index: &ProtIndex, vram: &mut psx_tim::Vram) -> Result<usize> {
    let entry = index
        .entry_bytes(title_pak::PROT_INDEX_PRIMARY as u32)
        .context("read the title texture entry (PROT 0890)")?;
    let page = title_pak::title_tim_offset(&entry);
    let backdrop = page - title_pak::TITLE_TIM_OFFSET + title_pak::TITLE_BACKDROP_TIM_OFFSET;
    let mut tims = Vec::with_capacity(2);
    for at in [backdrop, page] {
        let bytes = entry
            .get(at..)
            .with_context(|| format!("title TIM at {at:#x} lies past the entry"))?;
        tims.push(psx_tim::parse(bytes).with_context(|| format!("title TIM at {at:#x}"))?);
    }
    for tim in &tims {
        vram.upload_tim(tim);
    }
    Ok(tims.len())
}

/// The VRAM a cold title leaves for the first scene. `None` when the entry
/// does not read (a disc image without it), which leaves the scene cold.
///
/// The title's pages only. The save menu's palette on row `475` and the
/// publisher logos' on row `506` are relocated at run time and stay out, and
/// so do the six words retail holds on row `500`: a run of its boot stack
/// (`0xBFC01910`, `0x80200000`), not disc data.
pub fn title_vram(index: &ProtIndex) -> Option<psx_tim::Vram> {
    let mut vram = psx_tim::Vram::new();
    match upload_title_textures(index, &mut vram) {
        Ok(_) => Some(vram),
        Err(err) => {
            eprintln!("[scene] title textures not uploaded: {err:#}");
            None
        }
    }
}

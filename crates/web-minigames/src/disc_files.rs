//! What the disc-reading pages take off an image, whichever release it is:
//! `PROT.DAT` and the executable at the USA addresses every table reader uses.

use legaia_prot::build_map;

/// `PROT.DAT` and the executable of a raw disc image. The French, German,
/// Italian and Spanish releases come through their build map, as the engine
/// reads them.
pub struct DiscFiles {
    pub prot: Vec<u8>,
    /// `None` when the disc has no executable a USA table reader can use.
    pub exe: Option<Vec<u8>>,
}

/// `None` when `image` has no `PROT.DAT`.
pub fn read(image: &[u8]) -> Option<DiscFiles> {
    let file = |name: &str| {
        psx_iso::iso9660::read_file_in_image(image, name)
            .ok_or_else(|| anyhow::anyhow!("{name} not found"))
    };
    Some(DiscFiles {
        prot: build_map::usa_prot_dat(&file, psx_iso::image::extract_prot_dat(image)?),
        exe: executable(image),
    })
}

/// How `exe` (a disc's executable as [`read`] gives it) writes "level" in a
/// name: `Nv` on the French disc, `Lv` elsewhere.
pub fn level_mark(exe: Option<&[u8]>) -> &'static str {
    let build = exe.and_then(build_map::BuildMap::of_view);
    legaia_font::cell_text::level_mark(build.map(|m| m.executable.as_str()))
}

/// Whether the battle loader of `exe` raises an enemy's record stats: the USA
/// one does, the French, German, Italian and Spanish ones copy them.
pub fn boosts_enemies(exe: Option<&[u8]>) -> bool {
    exe.and_then(build_map::BuildMap::of_view).is_none()
}

/// The executable alone, in USA coordinates.
pub fn executable<S: psx_iso::iso9660::ImageSource + ?Sized>(image: &S) -> Option<Vec<u8>> {
    build_map::usa_executable(&|name| {
        psx_iso::iso9660::read_file_in_source(image, name)
            .ok_or_else(|| anyhow::anyhow!("{name} not found"))
    })
    .ok()
}

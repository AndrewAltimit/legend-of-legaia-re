//! Disc-gated: the pipeline's dialog-font step on a PAL image.
//!
//! The font step reads the width table at its `SCUS_942.54` address. A PAL
//! disc has no such file, so the step asks for the executable in USA
//! coordinates (`legaia_prot::build_map::usa_executable`) and reads the
//! build's own table through it. Set `LEGAIA_PAL_DISC_BIN` to a French,
//! German or Italian image; the test skips and passes without it.

use std::cell::RefCell;
use std::path::PathBuf;

use psx_iso::iso9660;
use psx_iso::raw::{RawDisc, USER_DATA_SIZE};

#[test]
fn the_font_step_reads_a_pal_disc() {
    let Some(bin) = std::env::var_os("LEGAIA_PAL_DISC_BIN")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_file())
    else {
        eprintln!("[skip] LEGAIA_PAL_DISC_BIN unset");
        return;
    };
    let disc = RefCell::new(RawDisc::open(&bin).expect("open the PAL image"));
    let vol = iso9660::read_volume(&mut disc.borrow_mut()).expect("volume");
    let files = iso9660::walk_files(&mut disc.borrow_mut(), &vol.root).expect("walk");
    // The first `len` bytes of a file (`None` = all of it).
    let read = |name: &str, len: Option<u32>| -> anyhow::Result<Vec<u8>> {
        let (_, rec) = files
            .iter()
            .find(|(p, _)| p.eq_ignore_ascii_case(name))
            .ok_or_else(|| anyhow::anyhow!("{name} is not on the disc"))?;
        let size = len.map_or(rec.size, |l| l.min(rec.size));
        let mut out = Vec::new();
        disc.borrow_mut().read_user_data(
            rec.lba,
            size.div_ceil(USER_DATA_SIZE as u32),
            &mut out,
        )?;
        out.truncate(size as usize);
        Ok(out)
    };
    assert!(read("SCUS_942.54", None).is_err(), "not a PAL image");

    let exe = legaia_prot::build_map::usa_executable(&|n| read(n, None)).expect("USA view");
    let off = legaia_font::FONT_TIM_PROT_DAT_OFFSET as usize;
    let end = off + legaia_font::FONT_TIM_LEN;
    let head = read("PROT.DAT", Some(end as u32)).expect("PROT.DAT head");
    let font = legaia_font::Font::from_disc_tim_and_scus(&head[off..end], &exe).expect("font");
    for c in (b'A'..=b'Z').chain(b'a'..=b'z') {
        assert!((2..=12).contains(&font.advance_of(c)), "{c:#04x}");
    }
    // Accented cells PAL text writes: e-acute, a-grave, u-umlaut.
    for c in [0x82u8, 0x85, 0x81] {
        assert!(font.advance_of(c) > 1, "{c:#04x} has no width");
    }

    // The step itself, as the pipeline runs it.
    let out = std::env::temp_dir().join(format!("legaia-pal-font-{}", std::process::id()));
    legaia_font::export_extracted_font_dir(&head[off..end], &exe, &out).expect("export");
    assert!(out.join("dialog_font_widths.csv").is_file());
    std::fs::remove_dir_all(&out).ok();
}

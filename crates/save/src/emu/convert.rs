//! Re-wrap a card or one save in another container [`Format`].
//!
//! A whole card converts to any other unsigned whole-card container verbatim:
//! the 128 KiB image is the same bytes under a different header. One save
//! converts to a single-save container, or into a freshly formatted card at
//! block 1. A save in a single-save container that carries no directory frame
//! (the Action Replay family, `.psv`, raw blocks) gets one synthesised from
//! its file name, the frame a card would hold for it.
//!
//! Only single-block saves cross between a card and a single-save container,
//! which is every save Legend of Legaia writes; a multi-block save is refused
//! rather than re-linked. Nothing is written in a signed format
//! ([`Format::is_signed`]).

use anyhow::{Context, Result, bail};

use super::{
    ACTION_REPLAY_HEADER_SIZE, ACTION_REPLAY_NAME_LEN, CardView, DEXDRIVE_HEADER_SIZE,
    DEXDRIVE_MAGIC, Format, VGS_HEADER_SIZE, VGS_MAGIC, detect_any,
};
use crate::card::{
    self, BLOCK_SIZE, CARD_SIZE, DIR_FRAME_SIZE, DIR_FRAMES, formatted_card_image,
    legaia_save_filename,
};

/// One save lifted out of its container: the directory frame a card holds
/// for it and its block data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SingleSave {
    /// The save's first-block directory frame (state, size, link, name, XOR).
    pub frame: [u8; DIR_FRAME_SIZE],
    /// The save's block data, whole blocks.
    pub data: Vec<u8>,
}

impl SingleSave {
    /// The file name the frame carries (`BASCUS-94254PRO-00` for a Legaia
    /// save).
    pub fn name(&self) -> String {
        super::ascii_field(&self.frame[10..0x1E])
    }

    /// The save under file name `name`, for one whose container carried none.
    pub fn filed_as(self, name: &str) -> Self {
        Self {
            frame: synth_frame(name),
            data: self.data,
        }
    }
}

/// The frame a card holds for a one-block save named `name`.
fn synth_frame(name: &str) -> [u8; DIR_FRAME_SIZE] {
    let mut frame = [0u8; DIR_FRAME_SIZE];
    card::encode_dir_frame(
        &mut frame,
        card::state::FIRST_BLOCK,
        Some(BLOCK_SIZE as u32),
        0xFFFF,
        name,
    );
    frame
}

/// The raw 128 KiB card inside a whole-card container.
pub fn card_image<'a>(bytes: &'a [u8], view: &CardView) -> Option<&'a [u8]> {
    let base = view.card_offset()?;
    bytes.get(base..base + CARD_SIZE)
}

/// Lift the save at `block` out of its container.
///
/// # Errors
///
/// Fails when `block` opens no save, or opens a save longer than one block.
pub fn extract_save(bytes: &[u8], view: &CardView, block: u8) -> Result<SingleSave> {
    if view.format.is_card() {
        let card = card_image(bytes, view).context("card image truncated")?;
        let save = card::parse_card(card)?
            .into_iter()
            .find(|s| s.block == block)
            .with_context(|| format!("block {block} opens no save"))?;
        if save.block_chain.len() != 1 {
            bail!(
                "the save in block {block} spans {} blocks; only one-block saves convert",
                save.block_chain.len()
            );
        }
        let f = DIR_FRAME_SIZE * block as usize;
        let b = BLOCK_SIZE * block as usize;
        return Ok(SingleSave {
            frame: card[f..f + DIR_FRAME_SIZE].try_into().unwrap(),
            data: card[b..b + BLOCK_SIZE].to_vec(),
        });
    }
    if block != 1 {
        bail!("a single-save container holds block 1 only");
    }
    let base = view.format.save_base();
    let data = bytes.get(base..).context("save truncated")?.to_vec();
    if data.len() != BLOCK_SIZE {
        bail!(
            "the save spans {} blocks; only one-block saves convert",
            data.len() / BLOCK_SIZE
        );
    }
    let frame = if view.format == Format::Mcs {
        bytes[..DIR_FRAME_SIZE].try_into().unwrap()
    } else {
        let mut name = view.single_save_name(bytes);
        if name.is_empty() {
            // A raw save carries no name: file it as Legaia's first slot.
            name = legaia_save_filename(0);
        }
        synth_frame(&name)
    };
    Ok(SingleSave { frame, data })
}

/// Wrap a raw 128 KiB card in whole-card container `target`.
pub fn wrap_card(card: &[u8], target: Format) -> Result<Vec<u8>> {
    if card.len() != CARD_SIZE {
        bail!("a card image is {CARD_SIZE} bytes, not {}", card.len());
    }
    let mut out = match target {
        Format::RawCard => Vec::new(),
        Format::DexDrive => dexdrive_header(card),
        Format::Vgs => vgs_header(),
        Format::Vmp => bail!(".vmp is signed; this tool does not write it"),
        _ => bail!(".{} is a single-save format, not a card", target.label()),
    };
    out.extend_from_slice(card);
    Ok(out)
}

/// The DexDrive header for `card`: the magic, the format bytes DexDrive
/// writes, each block's directory state and link bytes, and empty comments.
fn dexdrive_header(card: &[u8]) -> Vec<u8> {
    let mut h = vec![0u8; DEXDRIVE_HEADER_SIZE];
    h[..DEXDRIVE_MAGIC.len()].copy_from_slice(DEXDRIVE_MAGIC);
    h[18] = 0x01;
    h[20] = 0x01;
    h[21] = b'M';
    for slot in 0..DIR_FRAMES {
        let f = DIR_FRAME_SIZE * (slot + 1);
        h[22 + slot] = card[f];
        h[38 + slot] = card[f + 8];
    }
    h
}

/// The VGS header: the magic and the three version words VGS writes.
fn vgs_header() -> Vec<u8> {
    let mut h = vec![0u8; VGS_HEADER_SIZE];
    h[..VGS_MAGIC.len()].copy_from_slice(VGS_MAGIC);
    h[4] = 0x01;
    h[8] = 0x01;
    h[12] = 0x01;
    h[17] = 0x02;
    h
}

/// Wrap one save in container `target`: a single-save container, or a
/// freshly formatted card holding it at block 1.
pub fn wrap_save(save: &SingleSave, target: Format) -> Result<Vec<u8>> {
    if target.is_signed() {
        bail!(".{} is signed; this tool does not write it", target.label());
    }
    if target.is_card() {
        let mut card = formatted_card_image();
        card[DIR_FRAME_SIZE..2 * DIR_FRAME_SIZE].copy_from_slice(&save.frame);
        let frame = &mut card[DIR_FRAME_SIZE..2 * DIR_FRAME_SIZE];
        frame[0x7F] = frame[..0x7F].iter().fold(0u8, |a, &b| a ^ b);
        card[BLOCK_SIZE..2 * BLOCK_SIZE].copy_from_slice(&save.data);
        return wrap_card(&card, target);
    }
    let mut out = match target {
        Format::Mcs => save.frame.to_vec(),
        Format::ActionReplay => {
            let mut h = vec![0u8; ACTION_REPLAY_HEADER_SIZE];
            let name = save.name();
            let n = name.len().min(ACTION_REPLAY_NAME_LEN - 1);
            h[..n].copy_from_slice(&name.as_bytes()[..n]);
            let title = sjis_title_ascii(&save.data);
            let room = ACTION_REPLAY_HEADER_SIZE - ACTION_REPLAY_NAME_LEN - 1;
            let t = title.len().min(room);
            h[ACTION_REPLAY_NAME_LEN..ACTION_REPLAY_NAME_LEN + t]
                .copy_from_slice(&title.as_bytes()[..t]);
            h
        }
        Format::RawSave => Vec::new(),
        _ => unreachable!("cards and signed formats handled above"),
    };
    out.extend_from_slice(&save.data);
    Ok(out)
}

/// The SC block's Shift-JIS title (`+0x04`, 64 bytes) folded to ASCII: the
/// full-width digits, letters and punctuation map to their ASCII forms and
/// anything else reads `?`. The Action Replay header carries the title as
/// text.
fn sjis_title_ascii(block: &[u8]) -> String {
    let title = block.get(4..0x44).unwrap_or(&[]);
    let mut out = String::new();
    let mut i = 0;
    while i < title.len() {
        let c = title[i];
        if c == 0 {
            break;
        }
        if c < 0x80 {
            out.push(c as char);
            i += 1;
            continue;
        }
        let Some(&lo) = title.get(i + 1) else { break };
        let ch = match (c, lo) {
            (0x81, 0x40) => ' ',
            (0x81, 0x46) => ':',
            (0x81, 0x5E) => '/',
            (0x81, 0x7C) => '-',
            (0x82, 0x4F..=0x58) => (b'0' + (lo - 0x4F)) as char,
            (0x82, 0x60..=0x79) => (b'A' + (lo - 0x60)) as char,
            (0x82, 0x81..=0x9A) => (b'a' + (lo - 0x81)) as char,
            _ => '?',
        };
        out.push(ch);
        i += 2;
    }
    out.trim_end().to_string()
}

/// Convert container `bytes` to `target`. A whole card into another card
/// format keeps every save; into a single-save format it keeps the save at
/// `block`. A single save goes into any format, a card at block 1.
pub fn convert(bytes: &[u8], block: u8, target: Format) -> Result<Vec<u8>> {
    let view = detect_any(bytes)?;
    if target.is_signed() {
        bail!(
            ".{} is signed; this tool does not write it - pick a raw card or a .mcs",
            target.label()
        );
    }
    if view.format.is_card() && target.is_card() {
        let card = card_image(bytes, &view).context("card image truncated")?;
        return wrap_card(card, target);
    }
    wrap_save(&extract_save(bytes, &view, block)?, target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::SAVE_BLOCK_MAGIC;
    use crate::emu::{
        PSV_HEADER_SIZE, PSV_MAGIC, PSV_NAME_OFFSET, VMP_HEADER_SIZE, VMP_MAGIC, detect,
    };

    const NAME: &str = "BASCUS-94254PRO-02";

    /// A formatted card with one patterned save at block 3.
    fn card() -> Vec<u8> {
        let mut c = formatted_card_image();
        let view = detect_any(&c).unwrap();
        view.claim_block(&mut c, 3, NAME).unwrap();
        let b = 3 * BLOCK_SIZE;
        for (i, x) in c[b..b + BLOCK_SIZE].iter_mut().enumerate() {
            *x = (i as u8).wrapping_mul(13) ^ 0xA5;
        }
        c[b..b + 2].copy_from_slice(&SAVE_BLOCK_MAGIC);
        c
    }

    fn block_of(bytes: &[u8], block: u8) -> Vec<u8> {
        let v = detect_any(bytes).unwrap();
        v.sc_block(bytes, block).unwrap().to_vec()
    }

    #[test]
    fn every_unsigned_format_round_trips_through_detection() {
        let src = card();
        let want = block_of(&src, 3);
        for target in Format::ALL.into_iter().filter(|f| !f.is_signed()) {
            let out = convert(&src, 3, target).unwrap();
            let view = detect(&out).unwrap();
            assert_eq!(view.format, target, "{target:?}");
            let block = if target.is_card() { 3 } else { 1 };
            assert_eq!(view.sc_block(&out, block).unwrap(), &want[..], "{target:?}");
            let saves = view.saves(&out).unwrap();
            assert_eq!(saves.len(), 1, "{target:?}");
            if target != Format::RawSave {
                assert_eq!(saves[0].product_code, NAME, "{target:?}");
            }
        }
    }

    #[test]
    fn card_to_single_and_back_keeps_the_save() {
        let src = card();
        for single in [Format::Mcs, Format::ActionReplay, Format::RawSave] {
            let one = convert(&src, 3, single).unwrap();
            let back = convert(&one, 1, Format::RawCard).unwrap();
            assert_eq!(block_of(&back, 1), block_of(&src, 3), "{single:?}");
            let saves = detect(&back).unwrap().saves(&back).unwrap();
            assert_eq!(saves.len(), 1);
            let name = if single == Format::RawSave {
                legaia_save_filename(0)
            } else {
                NAME.to_string()
            };
            assert_eq!(saves[0].product_code, name, "{single:?}");
        }
    }

    #[test]
    fn card_formats_carry_the_image_verbatim() {
        let src = card();
        for target in [Format::DexDrive, Format::Vgs] {
            let wrapped = convert(&src, 1, target).unwrap();
            assert_eq!(convert(&wrapped, 1, Format::RawCard).unwrap(), src);
            // Same format in, same bytes out.
            assert_eq!(convert(&wrapped, 1, target).unwrap(), wrapped);
        }
    }

    #[test]
    fn signed_containers_read_but_never_write() {
        let src = card();
        let mut vmp = vec![0u8; VMP_HEADER_SIZE];
        vmp[..4].copy_from_slice(VMP_MAGIC);
        vmp.extend_from_slice(&src);
        assert!(detect(&vmp).is_err());
        assert_eq!(detect_any(&vmp).unwrap().format, Format::Vmp);
        assert_eq!(convert(&vmp, 1, Format::RawCard).unwrap(), src);
        assert!(convert(&vmp, 1, Format::Vmp).is_err());

        let mut psv = vec![0u8; PSV_HEADER_SIZE];
        psv[..4].copy_from_slice(PSV_MAGIC);
        psv[PSV_NAME_OFFSET..PSV_NAME_OFFSET + NAME.len()].copy_from_slice(NAME.as_bytes());
        psv.extend_from_slice(&block_of(&src, 3));
        let view = detect_any(&psv).unwrap();
        assert_eq!(view.format, Format::Psv);
        assert_eq!(view.saves(&psv).unwrap()[0].product_code, NAME);
        let mcs = convert(&psv, 1, Format::Mcs).unwrap();
        assert_eq!(block_of(&mcs, 1), block_of(&src, 3));
        assert!(convert(&psv, 1, Format::Psv).is_err());
    }

    #[test]
    fn the_action_replay_title_folds_shift_jis() {
        let mut block = vec![0u8; BLOCK_SIZE];
        // "ＬＥＧＡＩＡ　０１"
        let t = [
            0x82, 0x6B, 0x82, 0x64, 0x82, 0x66, 0x82, 0x60, 0x82, 0x68, 0x82, 0x60, 0x81, 0x40,
            0x82, 0x4F, 0x82, 0x50,
        ];
        block[4..4 + t.len()].copy_from_slice(&t);
        assert_eq!(sjis_title_ascii(&block), "LEGAIA 01");
    }

    #[test]
    fn a_multi_block_save_is_refused() {
        let mut mcs = vec![0u8; DIR_FRAME_SIZE + 2 * BLOCK_SIZE];
        mcs[DIR_FRAME_SIZE..DIR_FRAME_SIZE + 2].copy_from_slice(&SAVE_BLOCK_MAGIC);
        assert!(convert(&mcs, 1, Format::RawCard).is_err());
    }
}

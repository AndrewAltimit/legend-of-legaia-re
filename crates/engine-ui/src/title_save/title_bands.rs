//! The title card's **band composition** - one builder, both hosts.
//!
//! The retail title screen is sub-rects of the PROT 0888 title TIM
//! ([`legaia_ui_formats::title_pak`]'s `TITLE_BAND_*`) placed at
//! [`TITLE_ART_POS`]. Both hosts used to carry their own copy of that
//! composition, which is how the save-screen backdrop came to exist on one
//! host only: the browser play page dropped its title session the moment the
//! Load row opened, so the save-select drew over black while the native
//! window kept the art behind it at retail's dim.

use crate::*;

/// Which title-TIM bands draw this frame, and how bright.
///
/// `dim` is retail's save-screen backdrop: the title strips stay on screen
/// behind the Load/Save chrome at the menu overlay's ramp, one brightness
/// byte (`0x80` neutral, `0x40` at rest behind the slot pills), laid out by
/// the menu overlay's own title drawer ([`title_strip_rows`]) rather than by
/// the title card's composition. That is a separate knob from `alpha`,
/// which is the title's own fade-in ramp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleBandState {
    /// Fade-in ramp, `0.0..=1.0`. `1.0` once the card is up.
    pub alpha: f32,
    /// Backdrop dim - the save-screen brightness byte the menu overlay's
    /// tail computes (`legaia_engine_title::title_overlay::backdrop_shade`),
    /// or `None` for the title's own level.
    pub dim: Option<u8>,
    /// Draw the "PRESS START BUTTON" band (its own phase only).
    pub press_start: bool,
    /// `(cursor row, has focus)` when the NEW GAME / CONTINUE rows draw.
    /// `has_focus == false` draws both rows dim. The backdrop (`dim`) reads
    /// only the cursor: retail keeps the title's cursor row lit behind the
    /// Load window and halves the other ([`title_strip_rows`]).
    pub menu: Option<(u8, bool)>,
}

impl TitleBandState {
    /// The live title card at full brightness with neither prompt nor rows.
    pub fn card(alpha: f32) -> Self {
        Self {
            alpha,
            dim: None,
            press_start: false,
            menu: None,
        }
    }

    /// The save-screen backdrop at brightness `shade`: no prompt, CONTINUE
    /// lit.
    ///
    /// The Load window opens from the title's CONTINUE row, so the title
    /// cursor `_DAT_8007B820` reads `1` whenever retail draws this backdrop
    /// (the `title_menu_idle` and `save_select_idle` states both hold `1`),
    /// and [`title_strip_rows`] lights that row and halves NEW GAME.
    pub fn backdrop(shade: u8) -> Self {
        Self {
            alpha: 1.0,
            dim: Some(shade),
            press_start: false,
            menu: Some((1, true)),
        }
    }
}

/// The save-screen backdrop's brightness at rest behind the slot pills:
/// the menu overlay's ramp with the pre-roll full and alpha channel B at
/// zero, `16 * 8 * (0x1000 - 0x800) / 0x1000` (read off the
/// `save_select_idle` state: pre-roll `0x1000`, B `0`, countdown `0x5DB`).
/// Retail has no alpha here: `FUN_801E02A4` re-emits the art with this one
/// byte in all three RGB modulation slots, `0x80` the neutral level.
pub const TITLE_BACKDROP_REST: u8 = 0x40;

/// Compose the title-TIM bands into stage-scaled [`SpriteDraw`]s.
///
/// `stage_origin` / `stage_scale` are the canonical 320x240 stage both hosts
/// place every boot-UI element on; each band is sampled at its own source
/// rect and drawn at [`TITLE_ART_POS`] plus that rect's own `(x, y)`, so the
/// composition is the TIM's own layout offset by retail's title-quad
/// placement. The `<DEMO>` band and the packed "NEW GAME CONTINUE" footer
/// band are deliberately not emitted - the former is a demo-build leftover
/// retail never draws, the latter is superseded by the re-positioned rows
/// below.
///
/// The wordmark goes through [`backdrop_dim_sprites`] rather than a plain
/// tinted blit, because retail's own backdrop law is a modulation byte and a
/// split at the VRAM texture-page seam. The fade alpha folds into that byte.
///
/// The NEW GAME / CONTINUE rows and the TM and copyright lines stand at
/// [`title_strip_rows`]' centres on the card as on the backdrop: retail's
/// live title menu (`title_menu_idle`, sub-mode `0x10`) and its save-select
/// backdrop (`save_select_idle`, `0x14`) hold those strips on the same rows.
/// With `state.dim` set the whole composition is the menu overlay's own
/// title drawer, so the dim path returns [`title_strip_sprites`].
pub fn title_band_sprites(
    state: TitleBandState,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    use legaia_ui_formats::title_pak;
    let scale = stage_scale.max(1);
    let si = scale as i32;
    let alpha = state.alpha.clamp(0.0, 1.0);
    if let Some(shade) = state.dim {
        let brightness = (f32::from(shade) * alpha).round().clamp(0.0, 255.0) as u8;
        let continue_selected = state.menu.is_none_or(|(cursor, _)| cursor == 1);
        return title_strip_sprites(continue_selected, brightness, alpha, stage_origin, scale);
    }
    // The live card's strips go out at the drawer's neutral brightness, which
    // its `(0xFF * b) >> 8` makes `0x7F`: one 5-bit step under the art.
    let full = f32::from(title_strip_modulation(0x80)) / 128.0;
    let color = [full, full, full, alpha];
    let (sx0, sy0) = stage_origin;
    let tpx = TITLE_ART_POS.0;
    let tpy = TITLE_ART_POS.1;
    let mut out: Vec<SpriteDraw> = Vec::new();
    let wm = title_pak::TITLE_BAND_WORDMARK;
    let brightness = title_strip_modulation((alpha * 128.0).round().clamp(0.0, 255.0) as u8);
    out.extend(backdrop_dim_sprites(
        wm,
        brightness,
        (
            sx0 + (tpx + wm.0 as i32) * si,
            sy0 + (tpy + wm.1 as i32) * si,
        ),
        scale,
    ));

    // The prompt phase is the port's own: retail's sub-mode `0x10` is one state
    // and draws the rows straight away. The prompt stands where those rows are
    // about to, since at the band's position in the TIM it would land on the
    // TM line ([`title_strip_rows`]' `0xBE`). It is retail's own record 1 of
    // the strip table, centred by the strip drawer's law like every other
    // strip: the glyphs sit centred in that 254-wide record, so a tighter
    // crop centred on its own width would stand off the screen's centre.
    if state.press_start {
        let ps = TITLE_STRIP_RECORDS[1];
        let x = TITLE_STRIP_CENTRE_X - (ps.2 >> 1) as i32;
        let y = (0xA0 + 0xAE) / 2 - (ps.3 >> 1) as i32;
        out.push(SpriteDraw {
            dst: (sx0 + x * si, sy0 + y * si, ps.2 * scale, ps.3 * scale),
            src: ps,
            color,
        });
    }

    // The rows and the two copyright lines stand where the menu overlay's
    // title drawer puts them ([`title_strip_rows`]): the live title card's
    // `title_menu_idle` frame holds them at exactly the backdrop's centres,
    // so the card and the save-screen backdrop share one layout and differ
    // only in brightness.
    let continue_selected = matches!(state.menu, Some((1, _)));
    let half = f32::from(title_strip_modulation(0x40)) / 128.0;
    let row_dim = [half, half, half, alpha];
    for row in title_strip_rows(continue_selected) {
        let tint = match row.record {
            0 => continue,
            3 | 4 => match state.menu {
                None => continue,
                Some((cursor, has_focus)) => {
                    if has_focus && u32::from(cursor) + 3 == u32::from(row.record) {
                        color
                    } else {
                        row_dim
                    }
                }
            },
            _ => color,
        };
        let src = TITLE_STRIP_RECORDS[row.record as usize];
        let (_, _, w, h) = src;
        let x0 = TITLE_STRIP_CENTRE_X - (w >> 1) as i32;
        let y0 = row.y - (h >> 1) as i32;
        out.push(SpriteDraw {
            dst: (sx0 + x0 * si, sy0 + y0 * si, w * scale, h * scale),
            src,
            color: tint,
        });
    }
    out
}

/// Texel rects `(u, v, w, h)` of the six title-strip records at the head of
/// the menu overlay's sprite-descriptor table (`0x801E50A8`, PROT 0899 file
/// offset `0x16890`, 20-byte stride), inside the title TIM's page.
///
/// Every one reads tpage `0x0098` and CLUT `0x7AC0`: the 8bpp page at VRAM
/// `(512, 256)` with its palette at `(0, 491)`, which is exactly where the
/// title TIM (PROT 0890 at `0x14228`, [`legaia_ui_formats::title_pak`]) uploads its
/// pixel and CLUT blocks. A `save_select_idle` VRAM capture holds that TIM
/// there byte for byte, so the atlas both hosts already build from PROT 0890
/// is the page these rects address.
///
/// `0` wordmark, `1` PRESS START BUTTON (in the table, not drawn by the
/// backdrop), `2` the TM line, `3` NEW GAME, `4` CONTINUE, `5` the copyright
/// line.
pub const TITLE_STRIP_RECORDS: [(u32, u32, u32, u32); 6] = [
    (0, 0, 254, 148),
    (0, 176, 254, 16),
    (0, 192, 254, 16),
    (0, 224, 64, 16),
    (64, 224, 64, 16),
    (0, 208, 254, 16),
];

/// Re-aim title strips at the records of the menu overlay at hand
/// (`legaia_ui_formats::title_pak::title_strip_records`). The builders above
/// place the USA records; a PAL overlay keeps the same six strips with other
/// rects for NEW GAME and CONTINUE (one row each, in the disc's language).
/// Each sprite sampling a USA record that differs takes the disc's rect and
/// stays centred where it was, as the strip drawer centres a record by its
/// own half extents. The wordmark (record 0) is drawn in halves and is the
/// same on every build, so it is left alone.
pub fn retarget_title_strips(
    sprites: &mut [SpriteDraw],
    records: &[(u32, u32, u32, u32); 6],
    stage_scale: u32,
) {
    let scale = stage_scale.max(1);
    for s in sprites {
        let Some(k) = (1..6).find(|&k| s.src == TITLE_STRIP_RECORDS[k]) else {
            continue;
        };
        let to = records[k];
        if to == s.src {
            continue;
        }
        let (cx, cy) = (
            s.dst.0 + (s.dst.2 / 2) as i32,
            s.dst.1 + (s.dst.3 / 2) as i32,
        );
        let (w, h) = (to.2 * scale, to.3 * scale);
        s.dst = (cx - (w / 2) as i32, cy - (h / 2) as i32, w, h);
        s.src = to;
    }
}

/// Stage x every title strip is centred on (`0xA0`).
pub const TITLE_STRIP_CENTRE_X: i32 = 0xA0;

/// One strip of the save-screen title backdrop: its centre `y` on the stage,
/// the record of [`TITLE_STRIP_RECORDS`] it draws, and whether it draws at
/// **half** the caller's brightness (the title row the cursor is not on).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleStripRow {
    pub y: i32,
    pub record: u8,
    pub half_bright: bool,
}

/// The title strips the menu overlay redraws behind the Load window when it
/// is opened from the title: the wordmark centred at `y = 0x50`, NEW GAME
/// and CONTINUE at `0xA0` / `0xAE`, and the TM and copyright lines at `0xBE`
/// / `0xCC`, every one centred on `x = 0xA0`. The row the title cursor
/// (`_DAT_8007B820`) is on keeps the caller's brightness, and the other draws
/// at half of it (`param >> 1` folded into the draw call).
///
/// This is the title screen, not a memory-card message screen. The records
/// the routine hands `FUN_801E2EE4` are the title TIM's own strips (see
/// [`TITLE_STRIP_RECORDS`]), and a `save_select_idle` framebuffer shows the
/// five rows at these centres with NEW GAME at half the brightness of
/// CONTINUE. The routine's one caller, `0x801E0260` in `FUN_801DD35C`, runs
/// it only while `_DAT_8007BB00` is set, and hands the same brightness byte
/// to the dimmed backdrop art `FUN_801E02A4` right after it.
///
/// Both play hosts draw it through [`title_band_sprites`]' dim arm
/// ([`TitleBandState::backdrop`]) for the save-select the title's Continue
/// opens: the native window's `boot_title_band_state`, the browser page's
/// `boot_title_backdrop_draws_json`. Each host has a test holding its output
/// to [`title_strip_sprites`].
///
/// Retail also computes a triangle-wave pulse off the frame counter
/// `DAT_801F3294 % 0xFFF` here and then never reads it - the value is dead
/// at every use site (the delay-slot `li a0, 2` overwrites the only register
/// it lived in), so the port omits it deliberately. The counter itself still
/// advances `0x20 * frame_skip` per call.
///
/// PORT: FUN_801E0418 (see `ghidra/scripts/funcs/overlay_menu_801e0418.txt`)
pub fn title_strip_rows(continue_selected: bool) -> [TitleStripRow; 5] {
    [
        TitleStripRow {
            y: 0x50,
            record: 0,
            half_bright: false,
        },
        TitleStripRow {
            y: 0xA0,
            record: 3,
            half_bright: continue_selected,
        },
        TitleStripRow {
            y: 0xAE,
            record: 4,
            half_bright: !continue_selected,
        },
        TitleStripRow {
            y: 0xBE,
            record: 2,
            half_bright: false,
        },
        TitleStripRow {
            y: 0xCC,
            record: 5,
            half_bright: false,
        },
    ]
}

/// The vertex modulation `FUN_801E2EE4` gives a record whose colour byte is
/// `0xFF` at caller brightness `b`: `(0xFF * b) >> 8`.
pub fn title_strip_modulation(brightness: u8) -> u8 {
    ((0xFF_u32 * u32::from(brightness)) >> 8) as u8
}

/// Emit [`title_strip_rows`] as stage-scaled sprites over the title atlas.
///
/// Each record is centred on `(TITLE_STRIP_CENTRE_X, row.y)` by its own half
/// extents (`FUN_801E2EE4`: `(w * 0x1000) >> 13`, then the `0x1000` scale),
/// and modulated by [`title_strip_modulation`] of the caller's brightness,
/// halved for the unselected title row. `alpha` is the host's fade alpha,
/// kept on the colour's fourth channel.
pub fn title_strip_sprites(
    continue_selected: bool,
    brightness: u8,
    alpha: f32,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let scale = stage_scale.max(1);
    let si = scale as i32;
    title_strip_rows(continue_selected)
        .iter()
        .map(|row| {
            let src = TITLE_STRIP_RECORDS[row.record as usize];
            let (_, _, w, h) = src;
            let b = if row.half_bright {
                brightness >> 1
            } else {
                brightness
            };
            let tint = f32::from(title_strip_modulation(b)) / 128.0;
            let x0 = TITLE_STRIP_CENTRE_X - (w >> 1) as i32;
            let y0 = row.y - (h >> 1) as i32;
            SpriteDraw {
                dst: (
                    stage_origin.0 + x0 * si,
                    stage_origin.1 + y0 * si,
                    w * scale,
                    h * scale,
                ),
                src,
                color: [tint, tint, tint, alpha],
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    /// The prompt must clear the two copyright lines and the wordmark's rows:
    /// at the band's own TIM position it printed over the TM line.
    #[test]
    fn press_start_clears_the_copyright_lines() {
        let mut st = TitleBandState::card(1.0);
        st.press_start = true;
        let out = title_band_sprites(st, (0, 0), 1);
        let band = TITLE_STRIP_RECORDS[1];
        let prompt = out
            .iter()
            .find(|d| d.src == band)
            .expect("the prompt draws");
        let bottom = prompt.dst.1 + prompt.dst.3 as i32;
        for line in out
            .iter()
            .filter(|d| d.src == TITLE_STRIP_RECORDS[2] || d.src == TITLE_STRIP_RECORDS[5])
        {
            assert!(
                bottom <= line.dst.1,
                "prompt bottom {bottom} over {:?}",
                line.dst
            );
        }
    }

    use super::*;

    #[test]
    fn the_card_draws_the_split_wordmark_and_both_copyright_lines() {
        let out = title_band_sprites(TitleBandState::card(1.0), (0, 0), 1);
        // Two backdrop halves + two copyright lines, nothing else.
        assert_eq!(out.len(), 4);
        assert_eq!(out[0].src.2 + out[1].src.2, 256);
    }

    #[test]
    fn press_start_and_menu_rows_are_their_own_bands() {
        let mut st = TitleBandState::card(1.0);
        st.press_start = true;
        st.menu = Some((0, true));
        let out = title_band_sprites(st, (0, 0), 1);
        assert_eq!(out.len(), 4 + 1 + 2);
    }

    #[test]
    fn the_backdrop_is_the_menu_overlays_title_strip_stack() {
        let card = title_band_sprites(TitleBandState::card(1.0), (0, 0), 1);
        let back = title_band_sprites(TitleBandState::backdrop(TITLE_BACKDROP_REST), (0, 0), 1);
        assert_eq!(back.len(), 5, "wordmark, two rows, two legal lines");
        // The wordmark lands where the retail GPU scan pinned the title quad.
        assert_eq!(back[0].src, (0, 0, 254, 148));
        assert_eq!((back[0].dst.0, back[0].dst.1), TITLE_ART_POS);
        // Dimmed: the rest level 0x40 through the 0xFF colour byte -> 0x3F.
        assert!(back[0].color[0] < card[0].color[0]);
        assert_eq!(back[0].color[0], 0x3F as f32 / 128.0);
        // CONTINUE (the cursor row) keeps the level, NEW GAME halves it.
        assert_eq!(back[2].src, TITLE_STRIP_RECORDS[4]);
        assert_eq!(back[2].color[0], 0x3F as f32 / 128.0);
        assert_eq!(back[1].src, TITLE_STRIP_RECORDS[3]);
        assert_eq!(back[1].color[0], 0x1F as f32 / 128.0);
    }

    #[test]
    fn the_card_rows_stand_where_the_backdrop_draws_them() {
        // Retail's live title menu and its save-select backdrop hold the
        // rows and the legal lines on the same rows (`title_menu_idle` /
        // `save_select_idle`), so the card's strips are the backdrop's.
        let mut st = TitleBandState::card(1.0);
        st.menu = Some((1, true));
        let card = title_band_sprites(st, (0, 0), 1);
        let back = title_band_sprites(TitleBandState::backdrop(TITLE_BACKDROP_REST), (0, 0), 1);
        let place = |v: &[SpriteDraw]| {
            v.iter()
                .rev()
                .take(4)
                .map(|d| (d.src, d.dst))
                .collect::<Vec<_>>()
        };
        assert_eq!(place(&card), place(&back));
        // The drawer's neutral brightness on the card (`0x7F7F7F` in
        // `title_menu_idle`'s packets), NEW GAME at `0x3F` under the cursor.
        let n = card.len();
        let [full, half] = [0x7F, 0x3F].map(|c: u8| f32::from(c) / 128.0);
        assert_eq!(card[n - 3].color, [full, full, full, 1.0]);
        assert_eq!(card[n - 4].color, [half, half, half, 1.0]);
    }

    #[test]
    fn title_strips_centre_on_the_retail_rows() {
        let out = title_strip_sprites(true, 0x80, 1.0, (0, 0), 1);
        let tops: Vec<(i32, i32)> = out.iter().map(|d| (d.dst.0, d.dst.1)).collect();
        // Centres (0xA0, 0x50 / 0xA0 / 0xAE / 0xBE / 0xCC) less half extents.
        assert_eq!(
            tops,
            vec![(33, 6), (128, 152), (128, 166), (33, 182), (33, 196)]
        );
        // The pulse the retail routine computes is dead; brightness is the
        // only per-row input besides the cursor.
        assert_eq!(title_strip_modulation(0x80), 0x7F);
        assert_eq!(title_strip_modulation(0xFF), 0xFE);
    }

    /// The prompt is retail's record 1 and stands centred on the stage at
    /// every scale and origin: the glyphs are centred in that record, so its
    /// centre is the text's. A tighter crop (`x = 60`, `w = 196`) centred on
    /// its own width put the text 30 stage pixels left of centre.
    #[test]
    fn press_start_is_record_one_centred_on_the_stage() {
        assert_eq!(
            legaia_ui_formats::title_pak::TITLE_BAND_PRESS_START,
            TITLE_STRIP_RECORDS[1]
        );
        let mut st = TitleBandState::card(1.0);
        st.press_start = true;
        for (origin, scale) in [((0, 0), 1), ((0, 0), 3), ((160, 0), 3), ((37, 11), 4)] {
            let out = title_band_sprites(st, origin, scale);
            let p = out
                .iter()
                .find(|d| d.src == TITLE_STRIP_RECORDS[1])
                .expect("the prompt draws");
            let centre_x2 = 2 * p.dst.0 + p.dst.2 as i32;
            let stage_centre_x2 = 2 * (origin.0 + TITLE_STRIP_CENTRE_X * scale as i32);
            assert_eq!(
                centre_x2, stage_centre_x2,
                "origin {origin:?} scale {scale}"
            );
            // It shares the TM and copyright lines' left edge, as one record
            // of the same table drawn by the same law.
            let tm = out
                .iter()
                .find(|d| d.src == TITLE_STRIP_RECORDS[2])
                .expect("the TM line draws");
            assert_eq!(p.dst.0, tm.dst.0);
        }
    }

    #[test]
    fn the_cursor_row_swaps_the_half_bright_row() {
        let ng = title_strip_rows(false);
        let co = title_strip_rows(true);
        assert!(!ng[1].half_bright && ng[2].half_bright);
        assert!(co[1].half_bright && !co[2].half_bright);
        assert!(ng.iter().chain(co.iter()).all(|r| r.record != 1));
    }

    #[test]
    fn a_scaled_stage_moves_every_band_by_the_same_transform() {
        let one = title_band_sprites(TitleBandState::card(1.0), (0, 0), 1);
        let two = title_band_sprites(TitleBandState::card(1.0), (10, 20), 2);
        for (a, b) in one.iter().zip(two.iter()) {
            assert_eq!(b.dst.0, 10 + a.dst.0 * 2);
            assert_eq!(b.dst.1, 20 + a.dst.1 * 2);
            assert_eq!(b.dst.2, a.dst.2 * 2);
        }
    }

    /// A PAL overlay's menu rows: the strip keeps its centre and takes the
    /// disc's rect; strips whose records agree are untouched.
    #[test]
    fn strips_take_the_discs_own_records() {
        let mut records = TITLE_STRIP_RECORDS;
        records[3] = (0, 224, 112, 14);
        records[4] = (0, 240, 112, 14);
        let state = TitleBandState {
            alpha: 1.0,
            press_start: false,
            menu: Some((0, true)),
            dim: None,
        };
        let usa = title_band_sprites(state, (0, 0), 2);
        let mut pal = usa.clone();
        retarget_title_strips(&mut pal, &records, 2);
        assert_eq!(usa.len(), pal.len());
        let mut moved = 0;
        for (a, b) in usa.iter().zip(&pal) {
            if a.src == TITLE_STRIP_RECORDS[3] || a.src == TITLE_STRIP_RECORDS[4] {
                moved += 1;
                assert_eq!((b.src.2, b.src.3), (112, 14));
                assert_eq!((b.dst.2, b.dst.3), (224, 28));
                assert_eq!(b.dst.0 + 112, a.dst.0 + (a.dst.2 / 2) as i32);
                assert_eq!(b.dst.1 + 14, a.dst.1 + (a.dst.3 / 2) as i32);
            } else {
                assert_eq!((a.src, a.dst), (b.src, b.dst));
            }
        }
        assert_eq!(moved, 2);
    }
}

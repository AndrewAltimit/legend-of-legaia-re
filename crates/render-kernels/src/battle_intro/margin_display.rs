//! Widescreen (draw-only, not retail): the particle styles' display model
//! carried past the 320-pixel display.
//!
//! A particle style draws over a display nothing clears, and the pixels its
//! patches leave behind are most of its picture
//! ([`BattleIntro::update_spinup_display`]). The model of that display is the
//! 4:3 column. Held to it, the trails stop dead on the column's edge in a
//! wider view, so each side has a display of its own beside the column,
//! stepped with the column's: the same buffer pair, the same wash, the same
//! patches. The column's own model never reads these.

use super::curtain::decay_15bpp;
use super::*;
use crate::battle_intro_tiles::{MARGIN_MAX_COLS, MarginSide, margin_page_rect};
use crate::screen_prim::{ScreenPrim, ScreenQuad};
use crate::vram_capture::{PSX_SCREEN_HEIGHT, PSX_SCREEN_WIDTH, VramRect};
use psx_tim::Vram;

/// The stage pixels a side's display shows past the column. A wider view
/// keeps the captured picture alone beyond them.
pub const MARGIN_DISPLAY_COLS: u16 = 160;

/// Where the two displays land in the transition's private VRAM clone: the
/// console's first display buffer, which no primitive samples.
pub const MARGIN_DISPLAY_RECTS: [VramRect; 2] = [
    VramRect::new(0, 0, MARGIN_DISPLAY_COLS, PSX_SCREEN_HEIGHT),
    VramRect::new(
        MARGIN_DISPLAY_COLS,
        0,
        MARGIN_DISPLAY_COLS,
        PSX_SCREEN_HEIGHT,
    ),
];

const SIDES: [MarginSide; 2] = [MarginSide::Left, MarginSide::Right];

/// The two margins' buffer pairs, each a display-sized image one display to
/// the side of the column.
#[derive(Clone, Default)]
pub(super) struct MarginDisplay {
    front: [Vec<u16>; 2],
    back: [Vec<u16>; 2],
    /// This frame's margin patches. The column's model takes the retail
    /// grid's alone.
    pub(super) pending: Vec<ScreenPrim>,
}

impl MarginDisplay {
    fn is_empty(&self) -> bool {
        self.front[0].is_empty()
    }

    /// Step both sides as the column's model steps: flip, wash, land the
    /// frame the trail quads show, then draw this frame's patches for the
    /// next one. The first step seeds both buffers from the captured margins.
    pub(super) fn step(&mut self, page: &mut Vram, flip: bool, wash: u16, prims: &[ScreenPrim]) {
        let (w, h) = (PSX_SCREEN_WIDTH as usize, PSX_SCREEN_HEIGHT as usize);
        let own = std::mem::take(&mut self.pending);
        for (i, side) in SIDES.into_iter().enumerate() {
            // The display's column next to the 4:3 column, and its offset.
            let (first, shift) = match side {
                MarginSide::Left => (w - usize::from(MARGIN_DISPLAY_COLS), w as i16),
                MarginSide::Right => (0, -(w as i16)),
            };
            if self.front[i].len() != w * h {
                self.front[i] = seed(page, side);
                self.back[i] = self.front[i].clone();
            }
            if flip {
                std::mem::swap(&mut self.front[i], &mut self.back[i]);
            }
            let front = &mut self.front[i];
            if wash != 0 {
                decay_15bpp(front, wash);
            }
            let r = MARGIN_DISPLAY_RECTS[i];
            let shown: Vec<u16> = front
                .chunks_exact(w)
                .flat_map(|row| row[first..first + usize::from(r.w)].iter().copied())
                .collect();
            page.write_block(r.x, r.y, r.w, r.h, bytemuck::cast_slice(&shown));
            let moved: Vec<ScreenPrim> = prims
                .iter()
                .chain(&own)
                .filter_map(|p| shifted_onto(p, shift))
                .collect();
            crate::screen_prim_raster::rasterize_onto_15bpp(
                &moved,
                page.as_u16(),
                front,
                w as u32,
                h as u32,
            );
        }
    }
}

/// A side's captured picture, one display wide, against the column.
fn seed(page: &Vram, side: MarginSide) -> Vec<u16> {
    let (w, h) = (PSX_SCREEN_WIDTH as usize, PSX_SCREEN_HEIGHT as usize);
    let tpage = crate::battle_intro_particles::margin_particle_tpage(side);
    let r = margin_page_rect(tpage, MARGIN_MAX_COLS);
    let land = usize::from(r.w);
    let first = match side {
        MarginSide::Left => w - land,
        MarginSide::Right => 0,
    };
    let mut out = vec![0x8000u16; w * h];
    for (y, row) in out.chunks_exact_mut(w).enumerate() {
        for (x, texel) in row[first..first + land].iter_mut().enumerate() {
            *texel = page.pixel(usize::from(r.x) + x, usize::from(r.y) + y);
        }
    }
    out
}

/// `prim` moved `dx` stage pixels, or `None` when no part of it reaches the
/// display it was moved onto.
fn shifted_onto(prim: &ScreenPrim, dx: i16) -> Option<ScreenPrim> {
    let mut p = *prim;
    let xy = match &mut p {
        ScreenPrim::Textured(q) => &mut q.xy,
        ScreenPrim::Flat(q) => &mut q.xy,
    };
    for c in xy.iter_mut() {
        c.0 = c.0.saturating_add(dx);
    }
    let reaches = xy.iter().any(|c| c.0 >= 0) && xy.iter().any(|c| c.0 < PSX_SCREEN_WIDTH as i16);
    reaches.then_some(p)
}

impl BattleIntro {
    /// What stands under a particle style's patches beside the display: the
    /// side's own display model once it is up, and past it the captured
    /// picture, dimmed by the scatter's wash.
    pub(super) fn margin_backdrop_prims(&self, prims: &mut Vec<ScreenPrim>) {
        if self.view_extra <= 0 || self.margin_particles.is_empty() || self.captured.is_none() {
            return;
        }
        let grey = 0x80 * u32::from(31 - self.margin_wash_5.min(31)) / 31;
        let width = PSX_SCREEN_WIDTH as i16;
        let shown = MARGIN_DISPLAY_COLS as i16;
        for (i, side) in SIDES.into_iter().enumerate() {
            let tpage = crate::battle_intro_particles::margin_particle_tpage(side);
            let mut still = margin_page_rect(tpage, MARGIN_MAX_COLS);
            let mut still_x = match side {
                MarginSide::Left => -(still.w as i16),
                MarginSide::Right => width,
            };
            // The two never overlap: primitives of one ordering-table bucket
            // draw last linked first, so the still would cover the display.
            if !self.margin_display.is_empty() {
                still.w -= MARGIN_DISPLAY_COLS;
                let x = match side {
                    MarginSide::Left => -shown,
                    MarginSide::Right => {
                        still.x += MARGIN_DISPLAY_COLS;
                        still_x += shown;
                        width
                    }
                };
                backdrop_strip(MARGIN_DISPLAY_RECTS[i], x, 0x80, prims);
            }
            backdrop_strip(still, still_x, grey, prims);
        }
    }
}

/// `rect` of the clone's upper half drawn at stage column `x`, one quad a
/// 64-texel page it crosses.
fn backdrop_strip(rect: VramRect, x: i16, grey: u32, prims: &mut Vec<ScreenPrim>) {
    let (v0, v1) = (rect.y as u8, (rect.y + rect.h) as u8);
    let h = rect.h as i16;
    let mut at = rect.x;
    while at < rect.x + rect.w {
        let u = at % 64;
        let w = (64 - u).min(rect.x + rect.w - at);
        let x0 = x + (at - rect.x) as i16;
        let x1 = x0 + w as i16;
        let (u0, u1) = (u as u8, (u + w) as u8);
        prims.push(ScreenPrim::Textured(ScreenQuad {
            xy: [(x0, 0), (x1, 0), (x0, h), (x1, h)],
            uv: [(u0, v0), (u1, v0), (u0, v1), (u1, v1)],
            clut: 0,
            tpage: (at / 64) | (2 << 7),
            color: grey << 16 | grey << 8 | grey,
            gouraud: None,
            semi_transparent: false,
            ot_index: CURTAIN_TRAIL_OT,
            depth: None,
        }));
        at += w;
    }
}

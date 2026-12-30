//! The minigames' screen-space PSX primitives: the dance hall's HUD quads and
//! count-in banner and the Baka Fighter HUD strips, projected off the world's
//! minigame seat onto the shared `engine-ui` emitters. Both play hosts used to
//! carry a copy of each.

use legaia_engine_minigame_scenes::minigame_state::MinigameState;
use legaia_engine_ui::dance as ud;
use legaia_engine_ui::ui_layout::banner_slide_x;
use legaia_render_kernels::screen_prim::ScreenPrim;
use legaia_render_kernels::ui_tint::{diagonal_column, gouraud_row, gouraud_row_halves};

/// The dance HUD's textured quads, off the seat's one predicate
/// (`MinigameState::dance_hud_quads`: HUD up and page resident). Empty
/// otherwise, when the hosts draw the text rows.
pub fn dance_hud_prims(mg: &MinigameState) -> Vec<ScreenPrim> {
    dance_quad_prims(&mg.dance_hud_quads())
}

/// [`dance_hud_prims`] over a run's own quads (`DanceGame::frame_quads`), for
/// a host that keeps its run off the world's minigame seat.
pub fn dance_quad_prims(quads: &[legaia_engine_minigames::dance::DanceHudQuad]) -> Vec<ScreenPrim> {
    let views: Vec<ud::DanceHudQuadView> = quads
        .iter()
        .map(|q| ud::DanceHudQuadView {
            poly_code: q.poly_code,
            rect: (q.x0, q.y0, q.x1, q.y1),
            uv: q.uv,
            rgb_top: q.rgb_top,
            rgb_bottom: q.rgb_bottom,
            clut: q.clut,
            tpage: q.tpage_attr,
        })
        .collect();
    ud::dance_hud_prims(&views, ud::COUNTIN_OT)
}

/// The count-in banner (READY, then `GO!` - `FUN_801cf470` states 4 / 5).
/// Empty outside the count-in and while the hall's HUD page is not resident,
/// in which case the hosts draw the placeholder letterforms instead. The art
/// comes off the run's own widget table, so the cell, page and palette are
/// the disc's. `side` is [`dance_countin_view`]'s.
pub fn dance_countin_prims(mg: &MinigameState, side: i32) -> Vec<ScreenPrim> {
    if !mg.dance_hud_art_staged {
        return Vec::new();
    }
    let art = |id: usize| mg.dance.as_ref().and_then(|g| countin_art(g, id));
    countin_prims(mg.dance_countin_go, dance_countin_view(mg, side), art)
}

/// [`dance_countin_prims`] for a run off the world's minigame seat: one
/// `CountIn::step`'s banner and `GO!` over `game`'s widget table.
pub fn dance_countin_run_prims(
    game: &legaia_engine_minigames::dance::DanceGame,
    step: &legaia_engine_minigames::dance::CountInStep,
    side: i32,
) -> Vec<ScreenPrim> {
    let view = step.banner.as_ref().map(|b| countin_view(b, side));
    countin_prims(step.go, view, |id| countin_art(game, id))
}

fn countin_art(
    game: &legaia_engine_minigames::dance::DanceGame,
    id: usize,
) -> Option<ud::DanceCountInArt> {
    game.widget(id)
        .map(|(w, abr)| ud::DanceCountInArt::from_widget(&w, abr))
}

fn countin_prims(
    go: Option<i32>,
    banner: Option<ud::DanceCountInView>,
    art: impl Fn(usize) -> Option<ud::DanceCountInArt>,
) -> Vec<ScreenPrim> {
    if let Some(go) = go {
        return art(ud::COUNTIN_GO_WIDGET)
            .map(|a| ud::dance_go_prims(go, a, ud::COUNTIN_OT))
            .unwrap_or_default();
    }
    banner
        .map(|v| ud::dance_countin_prims(v, art(0).unwrap_or_default(), ud::COUNTIN_OT))
        .unwrap_or_default()
}

/// This frame's READY banner for either of its builders, on a picture that
/// shows `side` stage pixels past each side of the stage
/// (`legaia_engine_ui::ui_layout::side_room`): its two copies start from the
/// picture's edges as retail's start from the stage's.
pub fn dance_countin_view(mg: &MinigameState, side: i32) -> Option<ud::DanceCountInView> {
    mg.dance_countin_banner
        .as_ref()
        .map(|env| countin_view(env, side))
}

fn countin_view(
    env: &legaia_engine_minigames::dance::CountInBanner,
    side: i32,
) -> ud::DanceCountInView {
    let centre = ud::COUNTIN_CENTRE_X;
    ud::DanceCountInView {
        x_offset: banner_slide_x(centre, centre + env.x_offset, side) - centre,
        brightness: env.brightness,
        hold: env.hold,
    }
}

/// The round chrome's draws this frame, the round banner's two halves placed
/// for a picture that shows `side` stage pixels past each side of the stage
/// (`legaia_engine_ui::ui_layout::side_room`). The halves slide as mirror
/// images about the stage's middle, word and digit as one.
pub fn baka_chrome_draws(
    fight: &legaia_engine_minigames::baka_fighter::BakaFight,
    side: i32,
) -> Vec<legaia_engine_minigames::baka_fighter_chrome::ChromeDraw> {
    let mut draws = fight.chrome_frame().draws.clone();
    place_round_banner(&mut draws, side);
    draws
}

fn place_round_banner(
    draws: &mut [legaia_engine_minigames::baka_fighter_chrome::ChromeDraw],
    side: i32,
) {
    const MIDDLE: i32 = 160;
    for d in draws {
        let slide = i32::from(d.slide);
        d.x += (banner_slide_x(MIDDLE, MIDDLE + slide, side) - MIDDLE - slide) as i16;
    }
}

/// The Baka Fighter screen layer for one frame, both play hosts' one call:
/// the duel HUD renderer's packets (`FUN_801d2afc` - VITAL bars and frames,
/// combo counters, round pips, attack icons, the STAGE / PRESS SELECT strip
/// and the high score; `BakaDuelSurface::duel_hud_packets`), then the
/// cabinet's and the round chrome's widget quads (`BakaDuelSurface::hud_quads`,
/// `FUN_801d5ed0`). Empty while the duel VRAM does not carry the HUD art
/// (`BakaDuelSurface::hud_art_resident`), when the hosts draw text labels.
///
/// `side` is [`baka_chrome_draws`]'s.
///
/// The packets are submitted in retail's link order; the ordering-table walk
/// (`screen_prim::order_primitives`) then draws the HUD renderer's own
/// bucket under the widget emitter's.
///
/// REF: FUN_801d2afc, FUN_801d5ed0
pub fn baka_screen_prims(
    surface: &legaia_engine_minigame_scenes::baka_duel_scene::BakaDuelSurface,
    fight: &legaia_engine_minigames::baka_fighter::BakaFight,
    side: i32,
) -> Vec<ScreenPrim> {
    use legaia_engine_minigames::baka_cabinet::DuelHudPacket;
    let mut out = Vec::new();
    for p in surface.duel_hud_packets(fight) {
        match p {
            DuelHudPacket::Bar { slot, bar } => {
                let (left, right) = if slot == 0 {
                    (bar.rgb_far, bar.rgb_anchor)
                } else {
                    (bar.rgb_anchor, bar.rgb_far)
                };
                out.push(legaia_engine_ui::baka_strips::baka_bar_prim(
                    &legaia_engine_ui::baka_strips::BakaBarView {
                        rect: (bar.x0, bar.y0, bar.x1, bar.y1),
                        rgb_left: left,
                        rgb_right: right,
                    },
                    legaia_engine_minigames::baka_cabinet::DUEL_HUD_OT,
                ));
            }
            DuelHudPacket::Cell { quad, ot } => {
                out.extend(legaia_engine_ui::baka_strips::baka_hud_prims_at(
                    &[quad_view(&quad)],
                    ot,
                ));
            }
        }
    }
    let views = |quads: &[legaia_engine_minigames::baka_fighter::HudWidgetQuad]| {
        quads.iter().map(quad_view).collect::<Vec<_>>()
    };
    let chrome = surface.widget_quads(&baka_chrome_draws(fight, side), &[]);
    out.extend(legaia_engine_ui::baka_strips::baka_hud_prims(&views(
        &chrome,
    )));
    // The tally's rows link a bucket in front of the wipe that blacks the
    // picture behind them.
    let wipe = fight.cabinet_frame().wipe;
    let cells_ot = match wipe {
        Some(w) if w.bucket == 2 => legaia_engine_ui::baka_strips::BAKA_TALLY_OT,
        _ => legaia_engine_ui::baka_strips::BAKA_HUD_OT,
    };
    let cells = surface.widget_quads(&[], &fight.cabinet_cells());
    out.extend(legaia_engine_ui::baka_strips::baka_hud_prims_at(
        &views(&cells),
        cells_ot,
    ));
    for &([x, y, w, h], ot) in &fight.cabinet_frame().blackouts {
        out.push(legaia_engine_ui::baka_strips::baka_blackout_prim(
            (x, y, w, h),
            ot,
        ));
    }
    for fade in fight.fades().iter().filter(|f| f.visible()) {
        out.push(legaia_render_kernels::screen_prim::screen_fade_prim(
            fade.rgb(),
            fade.abr(),
            fade.ot_layer(),
        ));
    }
    if let Some(w) = wipe {
        out.extend(
            w.quads()
                .map(|q| legaia_engine_ui::baka_strips::baka_wipe_prim(q, w.bucket)),
        );
    }
    if let Some(level) = fight.cabinet_frame().clear_fade {
        out.push(legaia_engine_ui::baka_strips::baka_clear_fade(level));
    }
    if let Some(level) = fight.cabinet_frame().exit_fade {
        out.push(legaia_engine_ui::baka_strips::baka_exit_fade(level));
    }
    // The round chrome's full-screen tint (the title card's red flash and
    // its fade-in): neither host drew it while the chrome produced it.
    if let Some(tint) = fight.chrome_frame().tint {
        out.push(legaia_engine_ui::baka_strips::baka_screen_tint(tint.rgb()));
    }
    out
}

/// The Baka Fighter frame's font-digit placements, `(stage x, stage y,
/// digit)`, both play hosts' one call: the stand-in for a frame without the
/// duel VRAM's HUD art. With the art [`baka_screen_prims`] draws every number
/// in retail's own cells (the STAGE strip, the tally sheet, the pot), so there
/// is nothing to place; nothing either across the cabinet's front end (attract
/// card, player select).
pub fn baka_digit_placements(
    fight: &legaia_engine_minigames::baka_fighter::BakaFight,
    hud_art_drawn: bool,
) -> Vec<(i32, i32, u8)> {
    if fight.cabinet().front_end() || hud_art_drawn {
        return Vec::new();
    }
    let tally_up = matches!(
        fight.cabinet().state(),
        legaia_engine_minigames::baka_cabinet::ST_PERFECT
            | legaia_engine_minigames::baka_cabinet::ST_TALLY
    );
    legaia_engine_minigames::baka_fighter_chrome::hud_digit_placements(
        fight.round() as i32,
        fight
            .tally()
            .filter(|_| tally_up)
            .map(|t| (t.total(), t.gold_remaining())),
    )
}

fn quad_view(q: &legaia_engine_minigames::baka_fighter::HudWidgetQuad) -> ud::DanceHudQuadView {
    ud::DanceHudQuadView {
        poly_code: q.poly_code,
        rect: (q.x0, q.y0, q.x1, q.y1),
        uv: q.uv,
        rgb_top: q.rgb_top,
        rgb_bottom: q.rgb_bottom,
        clut: q.clut,
        tpage: q.tpage_attr,
    }
}

/// One frame of the Muscle Dome arena hub's screen quads, selected off the
/// world's hub timers ([`muscle_hub_quads`]).
#[derive(Debug, Clone, Default)]
pub struct MuscleHubQuads {
    /// The hub-screen quads in draw order.
    pub quads: Vec<legaia_engine_ui::muscle_dome_hud::HudQuad>,
    /// The first visit's backdrop shade and the index in [`Self::quads`] it
    /// draws before: the wall tiles sit below it, the screens composed over
    /// the wall above it.
    pub shade: Option<(usize, legaia_engine_ui::ringside_backdrop::BackdropShade)>,
    /// A leg is open (`SceneMode::MuscleDome` with a dome session). Outside
    /// one the arena hub is between legs, or the contest has handed the
    /// field back, and the INTERVAL and still screens are the hub's own.
    pub in_dome: bool,
}

/// The Muscle Dome hub screens this frame owes, off the world's hub timers
/// (`world.minigames.muscle_hub`) and contest, through the shared emitters
/// over a per-frame copy of the pristine PROT 0977 sprite `table` (the
/// retail emitters write their variant back into the records).
///
/// Inside a leg: the first visit's composed frame
/// (`ringside_backdrop::first_visit_hub_draw` - wall, shade, intro strip,
/// title zoom, course card, ROUND card), else the leg-open ROUND banner.
/// Between legs: the INTERVAL heading and the six-row score tally - the
/// roll's own rows while a roll is armed, the settled values otherwise -
/// then the re-entered hub's ROUND card over the still. Both play hosts
/// draw from this one selection; each keeps only its output form (sprite
/// draws on the native window, blit rows on the browser page) and the
/// ringside still under it.
pub fn muscle_hub_quads(
    world: &legaia_engine_core::world::World,
    table: &[legaia_engine_ui::muscle_dome_hud::HudSprite],
    seats: legaia_engine_ui::muscle_dome_hud::CourseCardSeats,
) -> MuscleHubQuads {
    use legaia_engine_ui::muscle_dome_hud as hud;
    use legaia_engine_ui::ringside_backdrop as rb;
    let timers = &world.minigames.muscle_hub;
    let in_dome = world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome
        && world.minigames.muscle_dome.is_some();
    // The brightness argument is the screen's own fade counter, which clamps
    // at `HUB_FADE_FULL` (0x80) - the emitter's neutral, since it scales each
    // stored channel by `c * brightness / 256`.
    let mut table = table.to_vec();
    let mut quads: Vec<hud::HudQuad> = Vec::new();
    let mut shade = None;
    if in_dome {
        if let Some(hub) = timers.first_visit {
            let f = hub.frame();
            let levels = rb::FirstVisitLevels {
                backdrop: f.backdrop,
                intro: f.intro,
                title_scale: f.title_scale,
                course_card: f.course_card,
                round_card: f.round_card,
            };
            let (course, round) = world
                .minigames
                .muscle_contest
                .as_ref()
                .map_or((0, 1), |c| (c.course() as i32, c.round() as i32 + 1));
            let d = rb::first_visit_hub_draw(&mut table, &levels, course, round, seats);
            quads.extend(d.tiles);
            shade = d.shade.map(|sh| (quads.len(), sh));
            quads.extend(d.hud);
        } else if let Some((round, banner)) = timers.round_banner {
            quads.extend(hud::hub_screen_quads(
                &mut table,
                &hud::round_banner_draws(round),
                banner.brightness(),
            ));
        }
    } else if let Some(hub) = timers.reentry.as_ref() {
        // The hub re-entered after a leg draws what its arm emitted: the
        // INTERVAL heading, the score tally at the fade the arm handed it
        // (its rows are the roll's own: three recovery lanes counting down,
        // the HP they count into, the score lane counting down and the coin
        // tally counting up), or the ROUND card. Retail emits the tally
        // before the heading, and the shared ordering-table slot paints the
        // last emitted first.
        let f = hub.frame();
        if let Some(level) = f.heading {
            quads.extend(hud::hub_screen_quads(
                &mut table,
                hud::HUB_INTERVAL_HEADING,
                level,
            ));
        }
        if let Some(fade) = f.tally_fade {
            let ramp = hub.ramp();
            quads.extend(hud::score_tally_quads(
                &mut table,
                ramp.row_values(hub.tally()),
                ramp.row_brightness(fade),
            ));
        }
        if let Some(card) = f.round_card {
            quads.extend(hud::hub_screen_quads(
                &mut table,
                &hud::round_banner_draws(hub.round() + 1),
                card,
            ));
        }
    }
    MuscleHubQuads {
        quads,
        shade,
        in_dome,
    }
}

/// What a [`HubSprite`] samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubSpriteSource {
    /// A hub page (`sheet` `0` = VRAM `(320, 0)`, `1` = `(320, 256)`) through
    /// 16-colour sub-palette `pal`; `tpage` / `clut` are the retail packet's
    /// words, which address the same texels in [`legaia_engine_ui::ringside_backdrop::hub_vram`].
    Page {
        sheet: u8,
        pal: u8,
        tpage: u16,
        clut: u16,
    },
    /// Ringside still `variant`, in still-sheet coordinates (VRAM `(384, 0)`
    /// is the sheet's origin).
    Still { variant: u32 },
    /// The first visit's backdrop shade: an untextured row, `color` the
    /// value it subtracts.
    Shade,
}

/// One Muscle Dome hub draw in the form both play hosts rasterise: a
/// rectangle of the retail 320x240 frame and the texel rectangle it samples,
/// mapped linearly onto it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HubSprite {
    pub source: HubSpriteSource,
    /// `(x, y, w, h)` in the retail frame, clipped to it.
    pub dst: (i32, i32, u32, u32),
    /// `(x, y, w, h)` in the source's own texels: page texels for
    /// [`HubSpriteSource::Page`], still-sheet pixels for
    /// [`HubSpriteSource::Still`]; unused for the shade.
    pub src: (u32, u32, u32, u32),
    /// Modulation colour, `0x80` neutral (`texel * c / 128`); the shade's
    /// subtracted value for [`HubSpriteSource::Shade`], already at the
    /// framebuffer's 5 bits.
    pub color: [u8; 3],
    /// The ABR equation the draw blends with, `None` for an opaque draw.
    pub abr: Option<u8>,
    /// How the GPU cuts the draw's shading to 5 bits.
    pub dither: HubDither,
}

/// A hub draw's packet kind and the draw mode it is linked under, as PSX
/// mode's dither reads them. The frame opens with the dither bit up; the
/// shade's own draw-mode packet (`0xE1000046`, linked with it at `0x384`)
/// lowers it, so the wall behind the shade dithers and everything in front is
/// truncated. A hub screen without a shade dithers throughout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HubDither {
    /// Truncated: behind the shade's draw-mode packet, or an untextured row.
    #[default]
    Off,
    /// A `POLY_GT4` with the bit up.
    Gouraud,
    /// A `POLY_FT4` with the bit up (the ringside still).
    Flat,
}

/// The hub's draws this frame, back to front, through the one decomposition
/// both play hosts draw: the ringside still under a re-entered hub (retail
/// links its two packets at the ordering table's far end), then
/// [`muscle_hub_quads`] with the first visit's shade between the wall tiles
/// and the screens drawn over them.
///
/// - A hub quad covers `[x0, x1)` by `[y0, y1)`, the GPU's fill rule on the
///   packet's own corners, and its texels step from `u0` toward `u1` over that
///   span: a wall tile is 128 pixels over `0..=127`, so one texel repeats.
///   The retail display is the 320x240 frame and the GPU clips to it; the
///   first visit's wall tiles run past it (three 128-wide columns, two
///   128-high rows), so each draw is clipped here.
/// - A packet's vertical two-stop colour gradient (the course-title face's
///   record carries one) goes out as one draw per display row, each at the
///   Gouraud colour of its row and sampling the texel row the GPU steps to.
/// - A semi packet blends only through STP texels: `stp` classifies the hub
///   CLUTs as the arena uploads them (`HubPaletteStp::quad_abr`), so the
///   variant-2 knockout palettes blend subtractively (`B - F`) under the face
///   the variant-1 pass adds over them.
/// - The shade (`FUN_801D1610`, `B - F`, `0x64` at the top to `0` at the
///   bottom) goes out one row at a time at that row's Gouraud value, which
///   the GPU blends at the framebuffer's 5 bits: the packet's draw mode
///   `0x46` leaves dither off, so the value loses its low 3 bits. A row that
///   subtracts nothing is skipped.
pub fn muscle_hub_sprites(
    world: &legaia_engine_core::world::World,
    table: &[legaia_engine_ui::muscle_dome_hud::HudSprite],
    seats: legaia_engine_ui::muscle_dome_hud::CourseCardSeats,
    stp: &legaia_engine_ui::ringside_backdrop::HubPaletteStp,
) -> Vec<HubSprite> {
    use legaia_engine_ui::ringside_backdrop as rb;
    let MuscleHubQuads {
        quads,
        shade,
        in_dome,
    } = muscle_hub_quads(world, table, seats);
    let mut out = Vec::new();
    let still = world.minigames.muscle_hub.reentry.as_ref().and_then(|h| {
        let level = h.frame().backdrop;
        h.still_variant().filter(|_| level > 0).map(|v| (v, level))
    });
    if !in_dome && let Some((variant, level)) = still {
        for q in rb::ringside_still_quads(level) {
            let Some(d) = rb::StillDraw::from_quad(&q) else {
                continue;
            };
            out.push(HubSprite {
                source: HubSpriteSource::Still { variant },
                dst: d.dst,
                src: d.src,
                color: [d.level; 3],
                abr: None,
                dither: HubDither::Flat,
            });
        }
    }
    let shade_at = shade.map_or(quads.len(), |(at, _)| at);
    let shade = shade.map(|(_, sh)| sh);
    for (i, q) in quads.iter().enumerate() {
        if i == shade_at
            && let Some(sh) = shade
        {
            out.extend(shade_rows(&sh));
        }
        let dither = if shade.is_none() || i < shade_at {
            HubDither::Gouraud
        } else {
            HubDither::Off
        };
        out.extend(hub_quad_sprites(q, stp.quad_abr(q), dither));
    }
    if shade_at >= quads.len()
        && let Some(sh) = shade
    {
        out.extend(shade_rows(&sh));
    }
    out
}

/// One hub quad as [`HubSprite`]s: clipped to the frame, one draw per row
/// when its colour is a vertical gradient.
fn hub_quad_sprites(
    q: &legaia_engine_ui::muscle_dome_hud::HudQuad,
    abr: Option<u8>,
    dither: HubDither,
) -> Vec<HubSprite> {
    let source = HubSpriteSource::Page {
        sheet: u8::from(q.tpage & 0x10 != 0),
        pal: (q.clut & 0x3F) as u8,
        tpage: q.tpage,
        clut: q.clut,
    };
    let ends = |a: (i16, i16), b: (i16, i16)| {
        let (x, y) = (i32::from(a.0), i32::from(a.1));
        (x, y, i32::from(b.0) - x, i32::from(b.1) - y)
    };
    let (dx, dy, dw, dh) = ends(q.xy[0], q.xy[3]);
    let (u0, v0) = (i32::from(q.uv[0].0), i32::from(q.uv[0].1));
    let (u1, v1) = (i32::from(q.uv[3].0), i32::from(q.uv[3].1));
    if dw <= 0 || dh <= 0 || u1 < u0 || v1 < v0 {
        return Vec::new();
    }
    // The display's part of each axis, in pixels from the quad's corner.
    let (px0, px1) = ((-dx).max(0), dw.min(320 - dx));
    let (py0, py1) = ((-dy).max(0), dh.min(240 - dy));
    if px1 <= px0 || py1 <= py0 {
        return Vec::new();
    }
    // The 15-bit frame takes each pixel's texel and colour from the packet's own
    // triangles, by the interpolator of the GPU it stands for.
    let pcsx = legaia_render_kernels::ui_tint::truncated_rows();
    if pcsx || legaia_render_kernels::ui_tint::fill_rows() {
        let sprite = |dst, src, color| HubSprite {
            source,
            dst,
            src,
            color,
            abr,
            dither,
        };
        return packet_runs(q, pcsx, (px0..px1, py0..py1), sprite);
    }
    let columns = axis_runs(u0, u1, dw, px0..px1);
    // PSX texture modulation is `texel * c / 128`, with `c` the Gouraud
    // colour of the row: the per-vertex colours are a vertical two-stop
    // gradient, top corners to bottom corners.
    let tint_at = |row: i32| -> [u8; 3] {
        std::array::from_fn(|k| {
            let (a, b) = (i32::from(q.rgb[0][k]), i32::from(q.rgb[2][k]));
            gouraud_row(a, b, row, dh).clamp(0, 255) as u8
        })
    };
    let rows: Vec<AxisRun> = if q.rgb[0] != q.rgb[2] {
        (py0..py1)
            .map(|row| AxisRun {
                at: row,
                len: 1,
                texel: gouraud_row(v0, v1, row, dh),
                texels: 1,
            })
            .collect()
    } else {
        axis_runs(v0, v1, dh, py0..py1)
    };
    let mut out = Vec::with_capacity(rows.len() * columns.len());
    for r in &rows {
        for c in &columns {
            out.push(HubSprite {
                source,
                dst: (dx + c.at, dy + r.at, c.len as u32, r.len as u32),
                src: (
                    c.texel as u32,
                    r.texel as u32,
                    c.texels as u32,
                    r.texels as u32,
                ),
                color: tint_at(r.at),
                abr,
                dither,
            });
        }
    }
    out
}

/// The pixels `shown` (columns and rows from the quad's corner) of a hub quad as
/// one-row runs over which the texel steps one a pixel at one colour, each
/// pixel's values those of the packet's triangle that draws it
/// (`screen_prim_raster::upright_quad_values`).
fn packet_runs(
    q: &legaia_engine_ui::muscle_dome_hud::HudQuad,
    pcsx: bool,
    shown: (std::ops::Range<i32>, std::ops::Range<i32>),
    sprite: impl Fn((i32, i32, u32, u32), (u32, u32, u32, u32), [u8; 3]) -> HubSprite,
) -> Vec<HubSprite> {
    let xy = q.xy.map(|(x, y)| (i32::from(x), i32::from(y)));
    let values = [
        q.uv.map(|t| i32::from(t.0)),
        q.uv.map(|t| i32::from(t.1)),
        q.rgb.map(|c| i32::from(c[0])),
        q.rgb.map(|c| i32::from(c[1])),
        q.rgb.map(|c| i32::from(c[2])),
    ];
    let mut out: Vec<HubSprite> = Vec::new();
    for row in shown.1 {
        let y = xy[0].1 + row;
        let from = out.len();
        for column in shown.0.clone() {
            let x = xy[0].0 + column;
            let [u, v, r, g, b] = legaia_render_kernels::screen_prim_raster::upright_quad_values(
                xy,
                values,
                (x, y),
                pcsx,
            );
            let (u, v) = ((u & 255) as u32, (v & 255) as u32);
            let color = [r, g, b].map(|c| c.clamp(0, 255) as u8);
            match out[from..].last_mut() {
                Some(s) if s.color == color && s.src.1 == v && s.src.0 + s.src.2 == u => {
                    s.dst.2 += 1;
                    s.src.2 += 1;
                }
                _ => out.push(sprite((x, y, 1, 1), (u, v, 1, 1), color)),
            }
        }
    }
    out
}

/// Most one-texel-per-pixel runs an axis is split into by [`axis_runs`]; an
/// axis that needs more (the title's zoom) stays one scaled draw.
const UNIT_RUNS_MAX: usize = 3;

/// A run of one axis of a quad: `len` pixels at `at` from its corner over
/// `texels` texels from `texel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AxisRun {
    at: i32,
    len: i32,
    texel: i32,
    texels: i32,
}

/// The pixels `shown` of an axis `d` pixels long stepping from texel `t0`
/// toward `t1` as the GPU's interpolator does
/// ([`legaia_render_kernels::ui_tint::gouraud_row`]), split into the runs over
/// which it steps one texel per pixel. Deciding each repeated texel here
/// leaves no host's sampler a tie on a texel edge.
fn axis_runs(t0: i32, t1: i32, d: i32, shown: std::ops::Range<i32>) -> Vec<AxisRun> {
    let mut runs: Vec<AxisRun> = Vec::new();
    for at in shown.clone() {
        let texel = gouraud_row(t0, t1, at, d);
        let full = runs.len() == UNIT_RUNS_MAX;
        match runs.last_mut() {
            Some(r) if texel == r.texel + r.len => {
                r.len += 1;
                r.texels += 1;
            }
            _ if full => {
                let first = gouraud_row(t0, t1, shown.start, d);
                let last = gouraud_row(t0, t1, shown.end - 1, d);
                return vec![AxisRun {
                    at: shown.start,
                    len: shown.end - shown.start,
                    texel: first,
                    texels: last - first + 1,
                }];
            }
            _ => runs.push(AxisRun {
                at,
                len: 1,
                texel,
                texels: 1,
            }),
        }
    }
    runs
}

/// The first visit's shade as one subtractive row per display row.
fn shade_rows(sh: &legaia_engine_ui::ringside_backdrop::BackdropShade) -> Vec<HubSprite> {
    let (x0, y0) = (i32::from(sh.xy[0].0), i32::from(sh.xy[0].1));
    let w = (i32::from(sh.xy[1].0) - x0).max(0) as u32;
    let h = (i32::from(sh.xy[2].1) - y0).max(0);
    let top = i32::from(sh.rgb[0][0]);
    let bottom = i32::from(sh.rgb[2][0]);
    let strip = |x: i32, w: i32, row: i32, f: i32| {
        (f > 0 && w > 0).then(|| HubSprite {
            source: HubSpriteSource::Shade,
            dst: (x, y0 + row, w as u32, 1),
            src: (0, 0, 1, 1),
            color: [f.clamp(0, 255) as u8; 3],
            abr: Some(sh.abr),
            dither: HubDither::Off,
        })
    };
    (0..h)
        .flat_map(|row| {
            let (a, b) = gouraud_row_halves(top, bottom, row, h);
            let (a, b) = (a & !7, b & !7);
            let w = w as i32;
            // One strip a row, two where the quad's halves part.
            let at = if a == b {
                w
            } else {
                diagonal_column(w, row, h)
            };
            [strip(x0, at, row, a), strip(x0 + at, w - at, row, b)]
        })
        .flatten()
        .collect()
}

/// The 15-bit texture page holding still-sheet column `sheet_x` (the sheet's
/// origin is VRAM `(384, 0)`) and the column's `u` inside it - the page
/// retail's still packets name (`0x106` for column `0`, `0x109` for `192`).
pub fn still_page(sheet_x: u32) -> (u16, u32) {
    let x =
        u32::from(legaia_engine_battle_vm::panel_backread_loader::BACKREAD_RECT_X as u16) + sheet_x;
    let page = x / 64;
    (0x100 | page as u16, x - page * 64)
}

/// [`muscle_hub_sprites`] as screen primitives over
/// [`legaia_engine_ui::ringside_backdrop::hub_vram`]: each draw a quad over
/// its rectangle sampling its texel rectangle by the retail texture page
/// and CLUT, the still through a 15-bit page at its VRAM column, the shade a
/// flat subtractive row. The dithered draws share one ordering-table slot and
/// the rest another ([`HubDither`]), and they are
/// submitted in reverse paint order, so the slot's LIFO walk
/// (`screen_prim::order_primitives`) draws them in `sprites` order. A draw
/// whose texel window would leave its texture page is dropped (none of the
/// hub's does).
pub fn hub_sprite_prims(sprites: &[HubSprite]) -> Vec<ScreenPrim> {
    use legaia_render_kernels::screen_prim::{FlatQuad, ScreenQuad};
    let rgb = |c: [u8; 3]| (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]);
    // The dither bit is the slot's: up from `CHROME_OT_BUCKETS` on. The dithered
    // draws all paint first, so the slots keep the paint order.
    let slot = |d: HubDither| {
        if d == HubDither::Off {
            0
        } else {
            legaia_render_kernels::screen_prim::CHROME_OT_BUCKETS
        }
    };
    let corners = |(x, y, w, h): (i32, i32, u32, u32)| {
        let (x1, y1) = (x + w as i32, y + h as i32);
        let p = |a: i32, b: i32| (a as i16, b as i16);
        [p(x, y), p(x1, y), p(x, y1), p(x1, y1)]
    };
    let uvs = |u: u32, v: u32, w: u32, h: u32| -> Option<[(u8, u8); 4]> {
        let (u1, v1) = (u + w, v + h);
        (u1 <= 255 && v1 <= 255).then(|| {
            let (u, v, u1, v1) = (u as u8, v as u8, u1 as u8, v1 as u8);
            [(u, v), (u1, v), (u, v1), (u1, v1)]
        })
    };
    sprites
        .iter()
        .filter_map(|s| {
            let (u, v, w, h) = s.src;
            let textured = |tpage: u16, clut: u16, uv: [(u8, u8); 4]| {
                ScreenPrim::Textured(ScreenQuad {
                    xy: corners(s.dst),
                    uv,
                    clut,
                    tpage: match s.abr {
                        Some(abr) => (tpage & !0x60) | (u16::from(abr & 3) << 5),
                        None => tpage,
                    },
                    color: rgb(s.color),
                    gouraud: (s.dither != HubDither::Flat).then_some([rgb(s.color); 4]),
                    semi_transparent: s.abr.is_some(),
                    ot_index: slot(s.dither),
                    depth: None,
                })
            };
            match s.source {
                HubSpriteSource::Page { tpage, clut, .. } => {
                    Some(textured(tpage, clut, uvs(u, v, w, h)?))
                }
                HubSpriteSource::Still { .. } => {
                    let (tpage, u) = still_page(u);
                    Some(textured(tpage, 0, uvs(u, v, w, h)?))
                }
                HubSpriteSource::Shade => Some(ScreenPrim::Flat(FlatQuad {
                    xy: corners(s.dst),
                    color: [s.color[0], s.color[1], s.color[2], 0xFF],
                    gouraud: None,
                    semi_transparent: true,
                    abr_mode: s.abr.unwrap_or(2),
                    ot_index: 0,
                    depth: None,
                })),
            }
        })
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

/// The how-to dance's lesson over the hall: the Disco King's lines, the
/// opening prompt's two answers and its hand cursor. The strings are the
/// user's disc's (`MinigameState::dance_tutorial_text`); retail prints them
/// with no window behind (`FUN_80036888` at `0x801D07CC` and the script's
/// other calls) in the dialogue pen.
///
/// `hand_sprites`: the host draws the cursor from the system-UI atlas, as
/// [`crate::fishing::fishing_venue_screen`]'s. Texts in stage pixels; empty
/// outside the lesson.
pub fn dance_lesson_screen(
    mg: &MinigameState,
    font: &legaia_font::Font,
    hand_sprites: bool,
) -> crate::fishing::FishingVenueScreen {
    let mut out = crate::fishing::FishingVenueScreen::default();
    let Some(frame) = mg.dance_tutorial_frame.as_ref() else {
        return out;
    };
    let lines = mg.dance_tutorial_text.resolve(frame);
    out.texts = ud::dance_lesson_draws_for(font, &lines);
    if let Some((x, y)) = frame.cursor_pos {
        let at = (i32::from(x), i32::from(y));
        if hand_sprites {
            out.chrome.push(crate::fishing::VenueChrome::Hand(at));
        } else {
            out.texts
                .extend(ud::dance_lesson_draws_for(font, &[(b">".to_vec(), x, y)]));
        }
    }
    out
}

/// The slot machine's five paylines as screen primitives: the ported payline
/// pass (`FUN_801D3380`) with its projection (`SlotMachine::payline_segments`)
/// through the shared `slot_paylines` builder. Empty on a rules page, which
/// replaces the machine, paylines included.
///
/// Its own list, not part of [`slot_cabinet_prims`]: the composer appends it
/// after the cabinet (`screen_layers::compose_screen_prims`). The lines link
/// by their depth among the machine's scene buckets on every display, so the
/// medallions and lamps nearer the eye cover their ends and the cash-out
/// box, in a chrome bucket, covers them whole.
pub fn slot_payline_prims(
    m: &legaia_engine_minigames::slot_machine::SlotMachine,
    display_w: u32,
) -> Vec<ScreenPrim> {
    use legaia_engine_ui::slot_paylines as usp;
    if matches!(
        m.frame_screen(),
        legaia_minigame_formats::minigame_slot_scene::SlotScreen::Instructions { .. }
    ) {
        return Vec::new();
    }
    let segments: Vec<usp::PaylineSegment> = m
        .payline_segments()
        .iter()
        .map(|l| usp::PaylineSegment {
            a: [l.a.0, l.a.1],
            b: [l.b.0, l.b.1],
            rgb: [l.prim.color.0, l.prim.color.1, l.prim.color.2],
            semi: l.prim.code & 0x02 != 0,
            z: l.prim.b.z,
        })
        .collect();
    usp::payline_screen_prims_at(&segments, display_w)
}

/// The whole machine as screen primitives - cabinet, reels, furniture, dot
/// matrix and coin HUD through `slot_cabinet::slot_cabinet_prims`, then the
/// cash-out flow over it (the picker, the prompt, the fade; on a rules page,
/// the page alone). `dots` is the marquee's composed buffer for this frame,
/// empty for the cleared matrix; `blink` its blink counter.
pub fn slot_cabinet_prims(
    m: &legaia_engine_minigames::slot_machine::SlotMachine,
    assets: &legaia_engine_ui::slot_cabinet::SlotCabinetAssets,
    dots: &[u8],
    blink: u32,
    display_w: u32,
) -> Vec<ScreenPrim> {
    use legaia_engine_ui::slot_cabinet as usc;
    let menu = usc::slot_menu_prims_at(assets, m.frame_screen(), m.frame_fade_level(), display_w);
    if matches!(
        m.frame_screen(),
        legaia_minigame_formats::minigame_slot_scene::SlotScreen::Instructions { .. }
    ) {
        return menu;
    }
    let strips = m.strips();
    let clear;
    let dots: &[u8] = if dots.is_empty() {
        clear = legaia_minigame_formats::minigame_slot_scene::clear_dots();
        &clear
    } else {
        dots
    };
    let mut prims = usc::slot_cabinet_prims_at(
        &usc::SlotCabinetInput {
            scene: &assets.scene,
            cabinet: assets.cabinet.as_ref(),
            hud: &assets.hud,
            reel_pos: core::array::from_fn(|r| m.reel_pos(r)),
            strips: [&strips[0], &strips[1], &strips[2]],
            stop_open: core::array::from_fn(|r| m.reel_stop_open(r)),
            winning_line: m.winning_line_word(),
            dots,
            blink,
            balance: m.balance(),
        },
        display_w,
    );
    prims.extend(menu);
    prims
}

/// The width of the display retail runs this frame in (`FUN_8001DAF8`'s
/// argument, stored at `0x8007B810`): `640` while the slot machine is on in
/// its hi-res mode (`SlotMachine::display_width`), `320` everywhere else a
/// screen primitive draws. Retail's other non-320 displays are the boot
/// logos' and the game-over screen's 640x480 interlaced mode (`0x400`,
/// `FUN_801CE9C0` in PROT 0895 and `FUN_801CE844` in PROT 0902) and the
/// boot's first 256-wide environment (`FUN_8001D424`), which nothing draws
/// into.
///
/// A host drawing the faithful raster on the display's own target draws a
/// frame this wide; every primitive the frame composes is then in its pixels
/// (`screen_layers::compose_screen_prims`).
pub fn display_width(world: &legaia_engine_core::world::World) -> u32 {
    if world.mode != legaia_engine_mode::mode::SceneMode::SlotMachine {
        return 320;
    }
    world
        .minigames
        .slot_machine
        .as_ref()
        .map_or(320, |m| m.display_width())
}

#[cfg(test)]
mod hub_sprite_tests {
    use super::*;
    use legaia_render_kernels::screen_prim::ScreenPrim;

    fn page_sprite(dst: (i32, i32, u32, u32), src: (u32, u32, u32, u32)) -> HubSprite {
        HubSprite {
            source: HubSpriteSource::Page {
                sheet: 0,
                pal: 4,
                tpage: 0x05,
                clut: (502 << 6) | 4,
            },
            dst,
            src,
            color: [0x80; 3],
            abr: None,
            dither: HubDither::Gouraud,
        }
    }

    /// On the PSX picture a quad is cut into runs that cover each shown pixel
    /// once, inside one row, with the texel and colour the packet's own
    /// triangles give that pixel.
    #[test]
    fn packet_runs_carry_every_shown_pixel_once() {
        use legaia_render_kernels::screen_prim_raster::upright_quad_values;
        // 32 texels over 40 pixels, lit left to right, hanging off the left.
        let q = legaia_engine_ui::muscle_dome_hud::HudQuad {
            xy: [(-6, 10), (34, 10), (-6, 18), (34, 18)],
            uv: [(8, 16), (40, 16), (8, 24), (40, 24)],
            rgb: [[16, 128, 0], [32, 128, 0], [16, 128, 0], [32, 128, 0]],
            tpage: 5,
            clut: 0,
            semi_transparent: false,
        };
        let xy = q.xy.map(|(x, y)| (i32::from(x), i32::from(y)));
        let of = |f: fn(&(u8, u8)) -> u8| q.uv.each_ref().map(|t| i32::from(f(t)));
        let red = q.rgb.map(|c| i32::from(c[0]));
        for pcsx in [false, true] {
            let sprite = |dst, src, color| HubSprite {
                color,
                ..page_sprite(dst, src)
            };
            let runs = packet_runs(&q, pcsx, (6..40, 0..8), sprite);
            let mut seen = std::collections::BTreeSet::new();
            for r in &runs {
                assert_eq!((r.dst.2, r.dst.3), (r.src.2, 1), "one texel a pixel");
                for i in 0..r.dst.2 as i32 {
                    let at = (r.dst.0 + i, r.dst.1);
                    assert!(seen.insert(at), "{at:?} twice");
                    let want = upright_quad_values(
                        xy,
                        [of(|t| t.0), of(|t| t.1), red, red, red],
                        at,
                        pcsx,
                    );
                    let got = [r.src.0 as i32 + i, r.src.1 as i32, i32::from(r.color[0])];
                    assert_eq!(got, want[..3], "{at:?}");
                }
            }
            let shown = (10..18).flat_map(|y| (0..34).map(move |x| (x, y)));
            assert!(seen.into_iter().eq({
                let mut all: Vec<_> = shown.collect();
                all.sort_unstable();
                all
            }));
            assert!(runs.len() < 34 * 8, "pixels share runs");
        }
    }

    /// A packet's `[x0, x1)` and its inclusive texel ends: a wall tile is 128
    /// pixels over texels `0..=127`, stepped 127 / 128 a pixel.
    #[test]
    fn a_wall_tile_repeats_one_texel() {
        let run = |at, len, texel| AxisRun {
            at,
            len,
            texel,
            texels: len,
        };
        assert_eq!(
            axis_runs(0, 127, 128, 0..128),
            vec![run(0, 65, 0), run(65, 63, 64)]
        );
        // The frame's clip keeps the same steps.
        assert_eq!(axis_runs(0, 127, 128, 0..64), vec![run(0, 64, 0)]);
        // An unscaled axis is one run, the title's zoom one scaled draw.
        assert_eq!(axis_runs(8, 225, 217, 0..217), vec![run(0, 217, 8)]);
        assert_eq!(axis_runs(0, 217, 296, 0..296).len(), 1);
    }

    #[test]
    fn a_hub_quad_fills_its_packets_span_and_the_frame_clips_it() {
        let quad = legaia_engine_ui::muscle_dome_hud::HudQuad {
            xy: [(256, 128), (384, 128), (256, 256), (384, 256)],
            uv: [(0, 64), (127, 64), (0, 191), (127, 191)],
            rgb: [[0x7F; 3]; 4],
            tpage: 5,
            clut: 0x7D84,
            semi_transparent: false,
        };
        let draws = hub_quad_sprites(&quad, None, HubDither::Gouraud);
        let area: u32 = draws.iter().map(|d| d.dst.2 * d.dst.3).sum();
        assert_eq!(area, 64 * 112);
        for d in &draws {
            assert_eq!((d.dst.2, d.dst.3), (d.src.2, d.src.3), "1:1: {d:?}");
        }
        let whole = legaia_engine_ui::muscle_dome_hud::HudQuad {
            xy: [(0, 0), (128, 0), (0, 128), (128, 128)],
            ..quad
        };
        let draws = hub_quad_sprites(&whole, None, HubDither::Gouraud);
        let area: u32 = draws.iter().map(|d| d.dst.2 * d.dst.3).sum();
        assert_eq!(area, 128 * 128);
    }

    /// The dance's READY pair and the Baka round banner's halves: the same
    /// frames, the same seat, and past the stage's edge as far from the
    /// picture's as retail stands from the stage's.
    #[test]
    fn the_paired_banners_start_and_leave_at_the_pictures_edges() {
        use legaia_engine_minigames::baka_fighter_chrome::round_banner_frame;
        for side in [0, 54, 120, 267] {
            let mut mg = MinigameState::default();
            for t in 0..120 {
                let env = legaia_engine_minigames::dance::dance_countin_banner_envelope(t);
                mg.dance_countin_banner = Some(env);
                let view = dance_countin_view(&mg, side).expect("a banner");
                assert_eq!((view.hold, view.brightness), (env.hold, env.brightness));
                let want = match env.x_offset {
                    0 => 0,
                    x if x >= 160 => x + side,
                    x => x + (side as f32 * x as f32 / 160.0).round() as i32,
                };
                assert!(
                    (view.x_offset - want).abs() <= i32::from((1..160).contains(&env.x_offset)),
                    "frame {t}, side {side}: {} for {want}",
                    view.x_offset
                );

                let retail = round_banner_frame(t, 1).draws;
                let mut wide = retail.clone();
                place_round_banner(&mut wide, side);
                for (r, w) in retail.iter().zip(&wide) {
                    let d = i32::from(w.x - r.x);
                    let out = i32::from(r.slide.signum()) * side;
                    match r.slide.abs() {
                        0 => assert_eq!(d, 0),
                        160.. => assert_eq!(d, out),
                        _ => assert!(d.abs() <= side && d * out >= 0),
                    }
                }
                // A half's word and digit stay together.
                for i in (0..retail.len()).step_by(2) {
                    assert_eq!(wide[i + 1].x - wide[i].x, retail[i + 1].x - retail[i].x);
                }
            }
        }
    }

    #[test]
    fn hub_prims_paint_in_list_order_through_the_retail_pages() {
        let a = page_sprite((0, 0, 8, 8), (0, 0, 8, 8));
        let still = HubSprite {
            source: HubSpriteSource::Still { variant: 0 },
            dst: (192, -20, 128, 240),
            src: (192, 0, 128, 240),
            color: [0x80; 3],
            abr: None,
            dither: HubDither::Flat,
        };
        let shade = HubSprite {
            source: HubSpriteSource::Shade,
            dst: (0, 3, 320, 1),
            src: (0, 0, 1, 1),
            color: [0x60; 3],
            abr: Some(2),
            dither: HubDither::Off,
        };
        let prims = hub_sprite_prims(&[still, a, shade]);
        // Two ordering-table slots, LIFO: submitted reversed, drawn in order.
        let order = legaia_render_kernels::screen_prim::order_primitives(&prims);
        let drawn: Vec<_> = order.iter().map(|&i| prims[i]).collect();
        let ScreenPrim::Textured(s) = drawn[0] else {
            panic!("the still first");
        };
        assert_eq!((s.tpage, s.uv[0], s.uv[3]), (0x109, (0, 0), (128, 240)));
        let ScreenPrim::Textured(p) = drawn[1] else {
            panic!("the page sprite second");
        };
        assert_eq!(
            (p.tpage, p.clut, p.color),
            (0x05, (502 << 6) | 4, 0x80_8080)
        );
        let ScreenPrim::Flat(f) = drawn[2] else {
            panic!("the shade last");
        };
        assert!(f.semi_transparent && f.abr_mode == 2);
        assert_eq!(still_page(0), (0x106, 0));
        assert_eq!(still_page(192), (0x109, 0));
    }
}

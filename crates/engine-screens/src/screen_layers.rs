//! The frame's screen-space PSX primitive list, composed in one order for
//! both play hosts.
//!
//! Every primitive lands in one of two lists: `under` (drawn after the 3D
//! scene and before the text layer) and `over` (drawn after it). The
//! ordering-table walk inside `screen_prim::build_geometry` orders each list
//! by bucket, **last-added first within a bucket** (`AddPrim` is LIFO), so
//! the order in which this module appends decides every tie - and the two
//! hosts used to append in different orders: the PROT-0900 screen-effect
//! widgets went in with the field's ordering-table effects natively and at
//! the very end on the page, and the shop's opening fade and the pause
//! wipe sat in opposite orders.
//!
//! The order here is the native window's, which is also the one whose
//! `under` / `over` split follows retail's text bucket: retail links every
//! glyph at bucket `1` (`screen_prim::TEXT_OT_BUCKET`), so the widgets
//! (buckets `4` / `0xC` / `0x10` / `0x1C`, `screen_fx::OT_*`) and every
//! deeper push draw under the text, and only bucket `0` covers it. Both
//! hosts present scene, `under`, text, `over`; the page composites its text
//! canvas into the frame between the two lists
//! (`docs/tooling/host-drift.md`).
//!
//! What a host still builds itself is what needs its own camera or VRAM
//! residency ([`HostScreenPrims`]); everything the world decides alone -
//! the fades, the pushes, the cinematic bars, the widgets, the Arts banner,
//! the Cross Beam, the Swordie split, the Deadly Rain, the shop and pause
//! fades - is read here.

use legaia_engine_core::world::World;
use legaia_engine_menu_runtime::menu_runtime::MenuRuntime;
use legaia_render_kernels::screen_prim::{self, FlatQuad, ScreenPrim, ScreenQuad};

/// The lowest fade id that names an ordering-table entry among the battle's
/// bodies. The fades' ids are `0` and `1`, in front of everything, but for
/// Cross Beam's `0x80`.
const SCENE_FADE_ENTRY: u32 = 0x10;

/// A fade's quad. `FUN_80024EE4` links it at `ot + 4 * id`, so a battle fade
/// whose id is an entry among the bodies washes what links behind it alone:
/// Cross Beam's red (`li a1,0x80` at
/// `0x801F852C`) lies under its beams, which stay white.
fn scene_fade_prim(rgb: u32, abr: u8, ot: u32, battle: bool) -> ScreenPrim {
    let mut p = screen_prim::fade_prim(rgb, abr, ot);
    if battle
        && ot >= SCENE_FADE_ENTRY
        && let ScreenPrim::Flat(q) = &mut p
    {
        q.depth = Some(
            screen_prim::CornerDepth::new([crate::battle_fx::battle_link_depth(ot); 4])
                .with_scene_key((ot * 16) as f32),
        );
    }
    p
}

/// A Cross Beam body packet sorted into the scene at its entry
/// (`CROSS_BEAM_BODY_OT`, `ot + 0x1000`): depth-tested there and drawn among
/// the scene's blended primitives at that key, as `scene_fade_prim` places a
/// scene fade. The heads, at entry `2`, stay over the frame.
fn cross_beam_linked(mut p: ScreenPrim) -> ScreenPrim {
    let ot = p.ot_index();
    if ot == legaia_render_kernels::cast_beam::CROSS_BEAM_BODY_OT
        && let ScreenPrim::Flat(q) = &mut p
    {
        q.depth = Some(
            screen_prim::CornerDepth::new([crate::battle_fx::battle_link_depth(ot); 4])
                .with_scene_key((ot * 16) as f32),
        );
    }
    p
}

/// The primitives a host projects itself (its camera, its VRAM residency),
/// one field per layer. A layer a host does not draw stays empty.
#[derive(Clone, Debug, Default)]
pub struct HostScreenPrims {
    /// The field-to-battle transition's styles (`battle_intro`).
    pub transition: Vec<ScreenPrim>,
    /// In-battle weapon-trail bands (and, on the page, the move-FX streak).
    pub battle_fx: Vec<ScreenPrim>,
    /// The field fog sheets (`fog_particles`).
    pub field_fog: Vec<ScreenPrim>,
    /// The actor drop shadows (`FUN_8001C394`).
    pub drop_shadows: Vec<ScreenPrim>,
    /// Move-VM strip spans.
    pub move_strips: Vec<ScreenPrim>,
    /// The field VM's attached lights (op `0x34` sub-1).
    pub field_lights: Vec<ScreenPrim>,
    /// PROT 0904's (Theeder) beam packets.
    pub theeder: Vec<ScreenPrim>,
    /// The battle value readout (numerals, hit / total counters).
    pub value_readout: Vec<ScreenPrim>,
    /// The dance count-in banner sprite.
    pub dance_countin: Vec<ScreenPrim>,
    /// The dance HUD frame.
    pub dance_hud: Vec<ScreenPrim>,
    /// The Baka cabinet and round chrome widgets.
    pub baka_hud: Vec<ScreenPrim>,
    /// The slot machine (cabinet, reels, dot matrix, coin HUD).
    pub slot_cabinet: Vec<ScreenPrim>,
    /// The slot machine's paylines.
    pub slot_paylines: Vec<ScreenPrim>,
    /// The fishing line.
    pub fishing_line: Vec<ScreenPrim>,
    /// The fishing HUD's sprites.
    pub fishing_hud: Vec<ScreenPrim>,
    /// The overworld's entity and player markers.
    pub world_map_markers: Vec<ScreenPrim>,
    /// The overworld sky band.
    pub world_map_sky: Vec<ScreenPrim>,
    /// An in-world golf round's or race's pieces (balls, cup, aim arrow,
    /// bodies, trails), `HostView::pack_mode_world_prims`.
    pub pack_mode_world: Vec<ScreenPrim>,
    /// How black a skipped cast's dip is, `0.0..=1.0`
    /// (`CastPace::curtain`).
    pub cast_curtain: f32,
    /// The pause menu's Load / Save screen fading in, `0..=255`
    /// (`FieldMenuSubsession::card_fade`): a subtractive wash over the pills
    /// and their text.
    pub card_fade: u8,
    /// The width of the display the host draws this frame in
    /// (`minigame_hud::display_width`, `0` or `320` for the stage): the slot
    /// layers come in its pixels, and every other layer, authored on the
    /// 320-wide stage, is carried onto it (`screen_prim::scale_display_x`).
    pub display_w: u32,
    /// The GPU line walk PSX mode draws the composer's own line packets with
    /// (Deadly Rain's streaks; [`line_walk`]), `None` on the clean stage.
    pub line_walk: Option<legaia_render_kernels::gpu_line::LineRule>,
}

/// The line walk a host in PSX mode (`psx`) hands [`HostScreenPrims`] and the
/// fishing line: the console's, or the PCSX-Redux software GPU's while the
/// frame is drawn for that emulator's capture
/// (`ui_tint::truncated_rows`, the switch its span rules take). `None` off
/// PSX mode, where a line is the prim set's one-pixel quad.
pub fn line_walk(psx: bool) -> Option<legaia_render_kernels::gpu_line::LineRule> {
    use legaia_render_kernels::gpu_line::LineRule;
    psx.then(|| {
        if legaia_render_kernels::ui_tint::truncated_rows() {
            LineRule::PCSX_STAGE
        } else {
            LineRule::Console
        }
    })
}

/// One frame of the PROT-0900 screen-effect widget family as screen
/// primitives: a variant-for-variant re-wrap of
/// `ScreenFxFrame::draw_quads`, which decides the culling, UVs, colours and
/// the retail ordering-table slot. Both hosts used to carry a copy.
pub fn screen_fx_prims(world: &World) -> Vec<ScreenPrim> {
    use legaia_engine_effects::screen_fx::ScreenFxQuad;
    world
        .presentation
        .fx_frame
        .draw_quads()
        .into_iter()
        .map(|q| match q {
            ScreenFxQuad::Flat {
                xy,
                rgba,
                gouraud,
                semi_transparent,
                abr_mode,
                ot,
            } => ScreenPrim::Flat(FlatQuad {
                xy,
                color: rgba,
                gouraud,
                semi_transparent,
                abr_mode,
                ot_index: ot,
                depth: None,
            }),
            ScreenFxQuad::Textured {
                xy,
                uv,
                clut,
                tpage,
                color,
                semi_transparent,
                ot,
            } => ScreenPrim::Textured(ScreenQuad {
                xy,
                uv,
                clut,
                tpage,
                color,
                gouraud: None,
                semi_transparent,
                ot_index: ot,
                depth: None,
            }),
        })
        .collect()
}

/// Whether the slot machine is on its rules page: a full-screen panel its
/// text prints on, so the machine rides the `under` list (the `over` tail
/// would bury the page's text).
fn slot_rules_page(world: &World) -> bool {
    world.minigames.slot_machine.as_ref().is_some_and(|m| {
        matches!(
            m.frame_screen(),
            legaia_minigame_formats::minigame_slot_scene::SlotScreen::Instructions { .. }
        )
    })
}

/// A subtractive full-screen quad
/// (`fade_prim(level * 0x010101, 2, 0)`).
fn level_fade(level: u8) -> ScreenPrim {
    screen_prim::fade_prim(u32::from(level) * 0x01_01_01, 2, 0)
}

/// The pause wipe's two curtains at `level` (`FUN_8003479C`'s port).
fn pause_curtain(level: u8) -> Vec<ScreenPrim> {
    legaia_render_kernels::wipe_curtain::curtain_prims(i32::from(level), screen_prim::PSX_DISPLAY_H)
}

/// Compose this frame's `(under, over)` screen-primitive lists.
///
/// `pause_wipe` is the session's pause-menu wipe level
/// (`PauseWipe::curtain_level`). Under a menu-overlay screen with the field
/// faded out (`MenuRuntime::covers_field`) the field's own effects are
/// dropped: the field is not drawn at all, so none of them may survive onto
/// the black backdrop.
pub fn compose_screen_prims(
    world: &World,
    menu: &MenuRuntime,
    pause_wipe: Option<u8>,
    host: HostScreenPrims,
) -> (Vec<ScreenPrim>, Vec<ScreenPrim>) {
    let rule = host.line_walk;
    let (mut under, mut over) = compose_screen_packets(world, menu, pause_wipe, host);
    // In PSX mode the packets reach the GPU, which reads each coordinate as
    // a signed 11-bit field (`screen_prim::gpu_wrap_packets`).
    if let Some(rule) = rule {
        let redux = rule.is_pcsx();
        legaia_render_kernels::screen_prim::gpu_wrap_packets(&mut under, redux);
        legaia_render_kernels::screen_prim::gpu_wrap_packets(&mut over, redux);
    }
    (under, over)
}

/// [`compose_screen_prims`]'s packets as the emitters wrote them.
fn compose_screen_packets(
    world: &World,
    menu: &MenuRuntime,
    pause_wipe: Option<u8>,
    host: HostScreenPrims,
) -> (Vec<ScreenPrim>, Vec<ScreenPrim>) {
    let HostScreenPrims {
        transition,
        battle_fx,
        field_fog,
        drop_shadows,
        move_strips,
        field_lights,
        theeder,
        value_readout,
        dance_countin,
        dance_hud,
        baka_hud,
        slot_cabinet,
        slot_paylines,
        fishing_line,
        fishing_hud,
        world_map_markers,
        world_map_sky,
        pack_mode_world,
        cast_curtain,
        card_fade,
        display_w,
        line_walk,
    } = host;

    // A run-rules screen (the New Game rules, the Boss Rush intermission or
    // result) owns the whole frame; nothing is drawn under it.
    // `screen_may_be_up` first: the default keys are allocated labels, and
    // this runs every frame.
    if let Some(screen) = crate::run_rules::screen_may_be_up(world)
        .then(|| crate::run_rules::active_screen(world, &Default::default()))
        .flatten()
    {
        return (screen.prims(), Vec::new());
    }

    // An expansion mode screen owns the whole frame: its panels are the
    // under-text list, and only the pause wipe may cover it. A golf round or
    // race played on its pack map draws in the field instead: the stage's
    // world pieces and the actors' shadows under its HUD.
    if world.mode == legaia_engine_mode::mode::SceneMode::Expansion {
        let mut over = Vec::new();
        if let Some(level) = pause_wipe {
            over.extend(pause_curtain(level));
        }
        let mut under = Vec::new();
        if world.pack_mode_stage().is_some() {
            under.extend(drop_shadows);
            under.extend(pack_mode_world);
        }
        let hud = crate::expansion_modes::pack_mode_prims(world);
        link_past(&mut under, &hud);
        under.extend(hud);
        return (under, over);
    }

    // The overworld sky band leads the under-text list: retail links it into
    // the farthest bucket of the table (`FUN_801F73E4`, the first call of
    // the terrain sweep), so the party HUD draws over it. Over the text it
    // filled the panels' clear-depth pixels and hid the names behind the
    // horizon.
    let mut under = world_map_sky;
    // The field scene's own ordering-table effects, sorted as one list
    // under the text: fog sheets, drop shadows, move strips and the
    // screen-effect widgets.
    under.extend(field_fog);
    under.extend(drop_shadows);
    under.extend(move_strips);
    under.extend(screen_fx_prims(world));
    if menu.covers_field() {
        under.clear();
    }
    let mut over = transition;
    // The overworld map display's mini-map panel, over the place labels of
    // the text layer (one bucket, and the labels link last).
    if !menu.covers_field() {
        over.extend(crate::world_map_labels::map_display_prims(world));
    }
    // The battle screen-FX layer (weapon trails, the move-FX streak and
    // ribbons, the cast ribbon rings) links into the table at its own
    // buckets, `0x18` and deeper, behind the HUD's `1` / `0`: the status
    // panels and the caption draw over it. Over the text, a Thunder Storm
    // ribbon crossed Noa's panel and tinted its caption.
    for p in battle_fx {
        let ot = i16::try_from(p.ot_index()).unwrap_or(i16::MAX);
        if screen_prim::push_covers_text(ot) {
            over.push(p);
        } else {
            under.push(p);
        }
    }
    // PROT 0948's Cross Beam (OT `2` / `0x400`, both behind the text) and
    // PROT 0904's beam. Under PSX rasterisation (the host's line walk) the
    // bodies sort into the scene at their entry, as retail's table draws
    // them: what links nearer, a body or its drop shadow, lands over them.
    if let Some(c) = world.cross_beam_draw() {
        let by_link = line_walk.is_some();
        under.extend(
            legaia_render_kernels::cast_beam::cross_beam_prims(c)
                .into_iter()
                .map(|p| if by_link { cross_beam_linked(p) } else { p }),
        );
    }
    under.extend(theeder);
    // The cast modules' full-screen washes: PROT 0898's colour wash behind
    // the scene, in the farthest bucket. The armed subtractive wash shares
    // that bucket and so runs before the scene in retail; a host whose target
    // keeps its frames adds it (`World::cast_armed_wash_prim`).
    // Drawn by link, it covers what else that bucket holds.
    let mut wash = world.cast_wash_prims();
    if line_walk.is_some() {
        legaia_render_kernels::cast_colour_wash::linked_last(
            &mut wash,
            legaia_engine_world_views::screen_passes::ribbon_link_depth,
        );
    }
    under.extend(wash);
    // PROT 0920's Deadly Rain streaks, additive at their own links.
    under.extend(legaia_render_kernels::cast_rain::rain_line_prims(
        world.module_rain_lines(),
        legaia_engine_world_views::screen_passes::ribbon_link_depth,
        line_walk,
    ));
    // PROT 0910's Swordie packets: the opaque split panels (entry `3`) and
    // the slash streak over them (entry `2`), both under the HUD text.
    // The clean picture carries both on past the retail frame.
    if let Some(d) = world.swordie_draw() {
        use legaia_render_kernels::cast_swordie::{
            swordie_split_margins, swordie_split_prims, swordie_streak_margin, swordie_streak_prims,
        };
        let clean = line_walk.is_none();
        if let Some(c) = d.streak {
            under.extend(swordie_streak_prims(c));
            if clean {
                under.extend(swordie_streak_margin(c));
            }
        }
        if let Some(p) = d.split {
            under.extend(swordie_split_prims(&p));
            if clean {
                under.extend(swordie_split_margins(&p));
            }
        }
    }
    // PROT 0916's light bands, additive at the framing depth's entry.
    if let Some(s) = world.aluru_band_draw() {
        use legaia_render_kernels::cast_aluru::{aluru_band_entry, aluru_band_prims_linked};
        under.extend(aluru_band_prims_linked(
            s,
            aluru_band_entry(world.battle.camera_frame_height),
            crate::battle_fx::battle_link_depth,
            line_walk.is_some(),
        ));
    }
    // The world's one live full-screen fade, split at the text layer by its
    // ordering-table id: the summon band's flashes (id `1`) under the HUD,
    // a field warp's fade (id `0`) over it.
    //
    // The field's entry fade shares the text's own bucket (`FUN_80024E80(_, 1)`
    // at `0x8003AE24`) and covers a place-name plate that stands under it:
    // filmed at Mt. Rikuroa's door, every pixel of the plate, its glyphs
    // included, loses the fade's level (`164`, `148`, `123` .. `0`) as the
    // scene does. A caption the entry script's install slice put up links
    // ahead of the fade and stands over it at full brightness: `jiji`'s
    // `4C E1` plate over the black, filmed at its door.
    let plate_under_fade = world.mode != legaia_engine_mode::mode::SceneMode::Battle
        && world.text_balloon_drawing().is_some()
        && !world
            .cutscene
            .text_balloon
            .as_ref()
            .is_some_and(|b| b.over_entry_fade);
    for (rgb, abr, ot) in world.screen_fade_draws() {
        let p = scene_fade_prim(
            rgb,
            abr,
            ot,
            world.mode == legaia_engine_mode::mode::SceneMode::Battle,
        );
        let ot = i16::try_from(p.ot_index()).unwrap_or(i16::MAX);
        if screen_prim::push_covers_text(ot)
            || plate_under_fade && ot == screen_prim::TEXT_OT_BUCKET
        {
            over.push(p);
        } else {
            under.push(p);
        }
    }
    // An expansion-pack cutscene's letterbox, tint, flash and fade, all
    // under the text so its dialogue box reads over a black screen and
    // between the bars.
    under.extend(expansion_cutscene_prims(world));
    // The curtain a shop closes over the field and the one the field comes
    // back under.
    for level in [menu.shop_curtain(), world.menu_return_curtain()]
        .into_iter()
        .flatten()
    {
        over.extend(pause_curtain(level));
    }
    // A skipped cast's dip to black, over the HUD.
    if cast_curtain > 0.0 {
        over.push(level_fade((cast_curtain.min(1.0) * 255.0).round() as u8));
    }
    if card_fade > 0 {
        over.push(level_fade(card_fade));
    }
    if let Some(level) = pause_wipe {
        over.extend(pause_curtain(level));
    }
    // A field MAIN INIT hold (`World::field_init_hold`): retail is in mode
    // `0x02`, drawing nothing over the black the departure left. A New Game's
    // `LaunchFade` before it (`World::launch_fade`) washes the screen black.
    if world.field_init_hold > 0 || world.launch_fade.is_some() {
        over.push(level_fade(0xFF));
    }
    // The field overlay's screen-effect washes (op `0x34` sub-0 ->
    // `FUN_80024EE4`), split at the text layer.
    let (pushes_under, pushes_over) =
        screen_prim::screen_effect_push_prims_split(&world.screen_tint_push_args());
    under.extend(pushes_under);
    over.extend(pushes_over);
    // The attached lights share the washes' bucket and link after them: a
    // light's actor hangs on list `0x8007C354` (`lw a1,-0x3cac(v0)` at
    // `0x801E5690`), the washes' tweens on `0x8007C34C`, which ticks first. So
    // the light draws first and the scene's night grade takes its share of it.
    if !menu.covers_field() {
        under.extend(field_lights);
    }
    // The cinematic wipe (`0x43 0C` -> `FUN_801DD784`).
    over.extend(screen_prim::cinematic_bar_prims(
        world.presentation.cinematic_bar,
        screen_prim::PSX_DISPLAY_H,
    ));
    // The screen frames (`0x43 0D` / `0F` -> `FUN_801DD9D4`).
    for f in &world.presentation.screen_frames {
        over.extend(screen_prim::screen_frame_prims(
            i16::from(f.width),
            f.rgb,
            u32::from(f.ot),
            screen_prim::PSX_DISPLAY_W,
            screen_prim::PSX_DISPLAY_H,
        ));
    }
    // The value readout splits at the text bucket: the struck actors'
    // popups link at bucket 1 after the HUD's packets and so draw under its
    // plates and glyphs; the combo window links at bucket 0, over them.
    for p in value_readout {
        if screen_prim::push_covers_text(i16::try_from(p.ot_index()).unwrap_or(i16::MAX)) {
            over.push(p);
        } else {
            under.push(p);
        }
    }
    over.extend(legaia_engine_ui::battle_numerals::arts_banner_prims(
        &world.battle_arts_banner_quads(),
        legaia_engine_ui::battle_numerals::ARTS_BANNER_OT,
    ));
    over.extend(dance_countin);
    over.extend(dance_hud);
    // The dance's results state fades the hall to black in the nearest
    // bucket, over its HUD (`FUN_80024EE4(0, 2, acc * 0x010101)`).
    if let Some(acc) = world.minigames.dance_results_fade {
        over.push(screen_prim::screen_effect_push_prim(0, 2, acc * 0x01_0101));
    }
    over.extend(baka_hud);
    // A wider display (the slot machine's hi-res mode): what is composed so
    // far was authored on the 320-wide stage, the slot layers already in the
    // display's pixels.
    let to_display = |list: &mut Vec<ScreenPrim>| {
        if display_w > screen_prim::PSX_DISPLAY_W as u32 {
            for p in list.iter_mut() {
                screen_prim::scale_display_x(p, display_w);
            }
        }
    };
    to_display(&mut under);
    to_display(&mut over);
    if slot_rules_page(world) {
        under.extend(slot_cabinet);
    } else {
        over.extend(slot_cabinet);
    }
    over.extend(slot_paylines);
    let mut tail = fishing_line;
    tail.extend(fishing_hud);
    tail.extend(world_map_markers);
    to_display(&mut tail);
    over.extend(tail);
    // A frame a field-VM `43 12` copy is waiting to read back (the ending
    // vignettes' photo grab) carries nothing textured from the copy's own
    // destination. On the console the copy runs in the frame it is queued,
    // before the image panel `43 13` over that rect draws; here it waits for
    // the host's readback, so the panel would draw the stale destination and
    // be read back into its own photo.
    let grab_dests = world.framebuffer_grab_dests();
    if !grab_dests.is_empty() {
        let keep = |p: &ScreenPrim| !grab_dests.iter().any(|&r| p.samples_vram_rect(r));
        under.retain(keep);
        over.retain(keep);
    }
    (under, over)
}

/// The screen layer of the expansion-pack cutscene in play
/// (`World::expansion_cutscene_screen`): its letterbox bars and its
/// full-screen quads (tint, flash, fade). Empty with no cutscene.
///
/// Everything sits in the text's own bucket, so the dialogue box reads over
/// it. Within a bucket the later-linked primitive draws first, so the bars go
/// in ahead of the quads: they draw over the fade, and a flash or a fade to
/// white leaves them black.
pub fn expansion_cutscene_prims(world: &World) -> Vec<ScreenPrim> {
    let (quads, bars) = world.expansion_cutscene_screen();
    let ot = screen_prim::TEXT_OT_BUCKET as u32;
    let mut out: Vec<ScreenPrim> =
        screen_prim::cinematic_bar_prims(bars, screen_prim::PSX_DISPLAY_H)
            .into_iter()
            .map(|p| match p {
                ScreenPrim::Flat(mut q) => {
                    q.ot_index = ot;
                    ScreenPrim::Flat(q)
                }
                other => other,
            })
            .collect();
    out.extend(
        quads
            .into_iter()
            .map(|(rgb, abr)| screen_prim::fade_prim(rgb, abr, ot)),
    );
    out
}

/// Move `stage` past the farthest ordering-table bucket `hud` links at, in
/// its own order, so every HUD prim draws over every stage piece. The pieces
/// link by distance and the HUD by draw order, so left alone a near piece
/// drew over the rules card. A piece sorted into the scene keeps its bucket:
/// it is its place there.
fn link_past(stage: &mut [ScreenPrim], hud: &[ScreenPrim]) {
    let Some(base) = hud.iter().map(ScreenPrim::ot_index).max() else {
        return;
    };
    for p in stage.iter_mut().filter(|p| p.scene_key().is_none()) {
        let (ScreenPrim::Flat(FlatQuad { ot_index, .. })
        | ScreenPrim::Textured(ScreenQuad { ot_index, .. })) = p;
        *ot_index = ot_index.saturating_add(base + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game's pieces stand behind its HUD however near they are, and keep
    /// their order among themselves.
    #[test]
    fn a_games_pieces_link_behind_its_hud() {
        let mut stage = [tag(16), tag(0x8_0000)].concat();
        let hud = [tag(0x2000), tag(0x1fff)].concat();
        link_past(&mut stage, &hud);
        assert_eq!(tags(&stage), vec![0x2011, 0x8_2001]);
        link_past(&mut stage, &[]);
        assert_eq!(tags(&stage), vec![0x2011, 0x8_2001]);
    }

    /// Under PSX rasterisation a Cross Beam body sorts into the scene at
    /// entry `0x400`; a head keeps its place over the frame.
    #[test]
    fn a_cross_beam_body_sorts_into_the_scene_at_its_entry() {
        let prims = legaia_render_kernels::cast_beam::cross_beam_prims(0x60);
        let linked: Vec<_> = prims.iter().copied().map(cross_beam_linked).collect();
        assert!(linked.iter().any(|p| p.ot_index() == 0x400));
        for p in &linked {
            let key = p.scene_key();
            if p.ot_index() == legaia_render_kernels::cast_beam::CROSS_BEAM_BODY_OT {
                assert_eq!(key, Some((0x400 * 16) as f32));
            } else {
                assert_eq!(key, None);
            }
        }
    }

    /// A one-prim layer tagged by its ordering-table index, so the composed
    /// lists can be read back as tags.
    fn tag(ot: u32) -> Vec<ScreenPrim> {
        vec![screen_prim::fade_prim(0, 0, ot)]
    }

    fn tags(v: &[ScreenPrim]) -> Vec<u32> {
        v.iter().map(ScreenPrim::ot_index).collect()
    }

    /// The append order both hosts now share: the field's own effects under
    /// the text in one run, the transition / readout / minigame tail over it.
    #[test]
    fn layers_append_in_one_order() {
        let w = World::new();
        let menu = MenuRuntime::new(std::env::temp_dir());
        let host = HostScreenPrims {
            transition: tag(100),
            battle_fx: tag(101),
            field_fog: tag(1),
            drop_shadows: tag(2),
            move_strips: tag(3),
            field_lights: tag(4),
            theeder: tag(5),
            value_readout: tag(102),
            dance_countin: tag(103),
            dance_hud: tag(104),
            baka_hud: tag(105),
            slot_cabinet: tag(106),
            slot_paylines: tag(107),
            fishing_line: tag(108),
            fishing_hud: tag(109),
            world_map_markers: tag(110),
            world_map_sky: tag(111),
            pack_mode_world: tag(112),
            cast_curtain: 0.0,
            card_fade: 0,
            display_w: 320,
            line_walk: None,
        };
        let (under, over) = compose_screen_prims(&w, &menu, None, host);
        // A readout prim deeper than bucket 0 (the popups' bucket 1) stays
        // under the text, and so does the battle FX layer at its own bucket.
        assert_eq!(tags(&under), vec![111, 1, 2, 3, 101, 5, 4, 102]);
        assert_eq!(
            tags(&over),
            vec![100, 103, 104, 105, 106, 107, 108, 109, 110]
        );
    }

    /// An attached light links after a scene grade in the same bucket, so the
    /// ordering-table walk draws it first and the grade over it.
    #[test]
    fn a_light_links_after_the_scene_grade() {
        let mut w = World::new();
        let tween = legaia_engine_field::actor_colour_tween::ColourTween {
            to: (48, 48, 0),
            from: (48, 48, 0),
            hold: -1,
            duration: 48,
            delay: 0,
            clock: 0,
            flags: 0,
            push_kind: 2,
            push_blend: 2,
        };
        w.seat_held_scene_grade(tween);
        let menu = MenuRuntime::new(std::env::temp_dir());
        let light = screen_prim::fade_prim(0x24_2400, 1, 2);
        let host = HostScreenPrims {
            field_lights: vec![light],
            ..Default::default()
        };
        let (under, _) = compose_screen_prims(&w, &menu, None, host);
        assert!(under.len() > 1, "the grade pushes a wash");
        assert_eq!(under.last(), Some(&light));
        assert!(under.iter().all(|p| p.ot_index() == 2));
    }

    /// Cross Beam's fade (id `0x80`) sorts into the battle's bodies; the
    /// front fades, and every fade outside a battle, wash the whole frame.
    #[test]
    fn a_deep_battle_fade_sorts_among_the_bodies() {
        let key = |ot, battle| scene_fade_prim(0x0020_2000, 2, ot, battle).scene_key();
        assert_eq!(key(0x80, true), Some(2048.0));
        assert_eq!(key(0, true), None);
        assert_eq!(key(1, true), None);
        assert_eq!(key(0x80, false), None);
    }

    /// The readout splits at the text bucket: a popup digit (bucket 1)
    /// draws under the HUD text, the combo window (bucket 0) over it.
    #[test]
    fn the_readout_splits_at_the_text_bucket() {
        use legaia_engine_ui::battle_numerals::{COMBO_OT, POPUP_OT};
        let w = World::new();
        let menu = MenuRuntime::new(std::env::temp_dir());
        let mut value_readout = tag(POPUP_OT);
        value_readout.extend(tag(COMBO_OT));
        let host = HostScreenPrims {
            value_readout,
            ..Default::default()
        };
        let (under, over) = compose_screen_prims(&w, &menu, None, host);
        assert_eq!(tags(&under), vec![POPUP_OT]);
        assert_eq!(tags(&over), vec![COMBO_OT]);
    }

    /// A vignette's black borders stay black over an op-`0x34` wash linked
    /// behind them: `eddoman`'s white flash (`34 02 FF FF FF 3C 00`) pushes at
    /// bucket `8` (`FUN_80024EE4`, `OT + a0 * 4`) and the mask widget links
    /// its borders at `OT + 0x1c`, bucket `7`, so the borders draw after it.
    #[test]
    fn the_mask_borders_draw_over_a_bucket_eight_wash() {
        let mut w = World::new();
        w.presentation.fx.mask_rect([0, 0x10, 0x140, 0xCC, 0]);
        w.presentation.fx_frame = w.presentation.fx.tick(1, |_| false);
        let mut under = screen_fx_prims(&w);
        let borders = under.len();
        assert!(borders > 0);
        let (wash, over) = screen_prim::screen_effect_push_prims_split(&[(8, 1, 0xFF_FFFF)]);
        assert!(over.is_empty(), "a bucket-8 wash is under the text");
        under.extend(wash);
        let order = screen_prim::order_primitives(&under);
        assert_eq!(order[0], borders, "the wash draws first");
        assert!(order[1..].iter().all(|&i| i < borders));
    }

    /// A field MAIN INIT hold draws the frame black, over everything.
    #[test]
    fn a_field_init_hold_blacks_the_frame() {
        let mut w = World::new();
        let menu = MenuRuntime::new(std::env::temp_dir());
        w.field_init_hold = 10;
        let (_, over) = compose_screen_prims(&w, &menu, None, HostScreenPrims::default());
        assert_eq!(over, vec![level_fade(0xFF)]);
        w.field_init_hold = 0;
        let (_, over) = compose_screen_prims(&w, &menu, None, HostScreenPrims::default());
        assert!(over.is_empty());
    }

    /// The field's entry fade, on the text's own bucket, covers a place-name
    /// plate that stands under it and stays under the text without one, as
    /// it does in a battle.
    #[test]
    fn the_entry_fade_covers_the_place_name_plate() {
        use legaia_engine_dialog::text_balloon::TextBalloon;
        use legaia_engine_mode::mode::SceneMode;
        let menu = MenuRuntime::new(std::env::temp_dir());
        let fades = |mode, plate: bool, over_fade: bool| {
            let mut w = World::new();
            w.mode = mode;
            w.presentation.fade = Some(legaia_engine_system::fade::FadeState::load(
                &legaia_engine_system::fade::FadeTemplate {
                    kind: 2,
                    duration: 30,
                    start_rgb: [0xFF; 3],
                    end_rgb: [0; 3],
                    mode: [0, 0, 1],
                },
            ));
            if plate {
                let mut b = TextBalloon::spawn(b"x");
                b.x = Some(0);
                b.timer = 8;
                b.over_entry_fade = over_fade;
                w.cutscene.text_balloon = Some(b);
                assert!(w.text_balloon_drawing().is_some());
            }
            assert_eq!(w.screen_fade_draws().len(), 1);
            let (under, over) = compose_screen_prims(&w, &menu, None, HostScreenPrims::default());
            (under.len(), over.len())
        };
        assert_eq!(fades(SceneMode::Field, true, false), (0, 1));
        assert_eq!(fades(SceneMode::Field, false, false), (1, 0));
        assert_eq!(fades(SceneMode::Battle, true, false), (1, 0));
        // A caption of the entry script's install slice stands over the fade.
        assert_eq!(fades(SceneMode::Field, true, true), (1, 0));
    }

    /// The pause wipe lands in the `over` tail, after the transition: the
    /// curtain's two bands at OT `1` (no bars below level `0x81`).
    #[test]
    fn pause_wipe_is_the_curtain_over_the_text() {
        let w = World::new();
        let menu = MenuRuntime::new(std::env::temp_dir());
        let host = HostScreenPrims {
            transition: tag(100),
            ..Default::default()
        };
        let (under, over) = compose_screen_prims(&w, &menu, Some(0x40), host);
        assert!(under.is_empty());
        assert_eq!(tags(&over), vec![100, 1, 1]);
        assert_eq!(over[1..], pause_curtain(0x40)[..]);
    }
}

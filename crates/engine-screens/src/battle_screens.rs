//! The battle screens both play hosts draw, projected once: the HUD frame
//! (party strip, plaques, popups), its chrome sprites (strip lozenges, the
//! item window, the command chips, the field-side message banner frame), the
//! sparring tutorial's boxes and the arts command-input chrome.
//!
//! Each of these used to live twice - once in the native window
//! (`engine-shell/src/window/hud*.rs`) and once on the browser play page
//! (`web-play/src/play_battle*`) - near line for line, and the copies had
//! started to disagree (the arts-input chrome under a dialogue box). What a
//! host still owns is assembling [`BattleScreenInputs`] from its holders, the
//! stage transform's surface, and the upload.

use legaia_engine_battle::battle_hud_state::{BattleHud, RecordKeys};
use legaia_engine_battle_hud as bh;
use legaia_engine_battle_menus::battle_flow::ActiveTutorialBox;
use legaia_engine_core::world::World;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_ui::battle_hud_chrome::BattleBadgeRects;
use legaia_engine_ui::hud_stack::{StackRun, StackRuns};
use legaia_engine_ui::{
    BattleHudDraws, HudPopupView, HudSlotMeta, HudSlotView, SaveMenuAtlasRects, SpriteDraw,
    TextDraw,
};

/// Top-left anchor of the battle HUD's slot-row block, in surface pixels.
///
/// Numerically equal to [`crate::LEVEL_UP_PEN`] and deliberately a separate
/// constant: nothing ties the battle HUD's anchor to the post-battle banner's,
/// and collapsing them would invent a coupling neither host has.
pub const BATTLE_HUD_PEN: (i32, i32) = (8, 60);

/// One on-screen sparring-tutorial box with its stage rect `(x, y, w, h)`.
pub type TutorialStageBox<'a> = ((i32, i32, i32, i32), &'a ActiveTutorialBox);

/// Everything the battle screens read, borrowed from whichever host holds it.
#[derive(Clone, Copy)]
pub struct BattleScreenInputs<'a> {
    /// The live scene world.
    pub world: &'a World,
    /// The host's battle-HUD model (refreshed each tick by the shared
    /// `sync_battle_hud_rows` fold).
    pub hud: &'a BattleHud,
    pub font: &'a legaia_font::Font,
    /// The system-UI chrome atlas rects; `None` keeps the builders' text
    /// fallbacks and drops every atlas-sampled sprite.
    pub chrome: Option<&'a SaveMenuAtlasRects>,
    /// The status / element badge cells out of the baked atlas.
    pub badges: Option<BattleBadgeRects>,
    /// The font atlas' solid-white texel (`font_solid_src`), which a host may
    /// cache since its font never changes.
    pub solid_src: Option<(u32, u32, u32, u32)>,
}

/// Project the HUD model's slot array into the shared builder's view type.
///
/// Every slot is emitted, **including inactive ones** (as empty-name rows the
/// builder skips). That is deliberate: `battle_hud_draws_for` derives both a
/// row's Y and a popup's anchor from the slice index, so the index has to stay
/// the absolute actor-table slot. Compacting to active slots only would shift
/// every monster row up and anchor damage numbers to the wrong actor.
pub fn battle_hud_slot_views(hud: &BattleHud) -> Vec<HudSlotView<'_>> {
    hud.slots
        .iter()
        .map(|s| {
            let (hp_fill, mp_fill) = s.gauge_fill_indices();
            let meta = HudSlotMeta {
                is_party: s.is_party,
                alive: s.alive,
                hp: s.hp,
                hp_max: s.hp_max,
                mp: s.mp,
                mp_max: s.mp_max,
                ap_filled: s.ap_filled,
                ap_max: s.ap_max,
                hp_fill,
                mp_fill,
                // The single retail-selected status element
                // (`FUN_8002C2E4`'s ladder over the packed `+0x16E` word)
                // plus the level its no-ailment arm draws.
                status_sprite: s.status_sprite(),
                level: s.level,
                // Terra's `?` readout (`FUN_801D8DE8`'s type-5 records).
                hidden_readout: s.hidden_readout,
            };
            let name = if s.active { s.name.as_str() } else { "" };
            HudSlotView::from_plain(meta, name)
        })
        .collect()
}

/// Project the HUD model's popup queue into the shared builder's view type.
pub fn battle_hud_popup_views(hud: &BattleHud) -> Vec<HudPopupView> {
    hud.popup_views()
        .into_iter()
        .map(|p| HudPopupView {
            slot: p.slot,
            amount: p.amount,
            is_heal: p.is_heal,
            is_crit: p.is_crit,
            status_letter: p.status_letter,
            alpha: p.alpha,
        })
        .collect()
}

/// The enemy-row half of a target picker's on-screen text.
///
/// Retail draws **one** plaque for the target cursor - placement record
/// `0x29`, seated by `FUN_801D5854`'s target arm at `0xE8 - w/2`, row `162` -
/// and that plaque rides the shared battle-HUD builder
/// (`BattleHudFrame::target_select`, filled from
/// `battle_hud::battle_target_select_plaque`). This returns an empty draw list
/// while the cursor sits on the enemy row, so the caller does not add its text
/// fallback; `None` on the ally / sweep states, which keep their text line.
///
/// The earlier dedup-name strip (the `FUN_801D9D3C` intro-banner layout at
/// stage row 166) is retired: that routine is the battle-intro banner's
/// composer, and its strip overprinted the commit log's target column.
pub fn enemy_target_strip_draws(
    picker: &legaia_engine_battle::target_picker::TargetPickerSession,
) -> Option<Vec<TextDraw>> {
    use legaia_engine_battle::target_picker::{CursorRow, PickerState};
    matches!(
        picker.state(),
        PickerState::Cursor {
            row: CursorRow::Enemy,
            ..
        }
    )
    .then(Vec::new)
}

/// Whether a Muscle Dome leg's battle chrome is on screen: the dome is the
/// mode, the leg's selection is up and no hub screen (the first visit, the
/// leg-open ROUND card) covers it. Retail runs those hub arms before the round
/// driver raises its command cluster.
pub fn dome_battle_chrome_up(world: &World) -> bool {
    world.mode == SceneMode::MuscleDome
        && world.minigames.muscle_dome.is_some()
        && !world.minigames.muscle_hub.covers_leg()
        && !world.minigames.muscle_arena_covered()
}

/// The message holding retail's top-of-screen banner this frame, if any
/// ([`legaia_engine_battle_hud::battle_banner_message`]: the absorb /
/// magic-level element line).
///
/// `None` without the system-UI atlas: there is no frame to put a message in.
pub fn battle_banner_message(world: &World, chrome: Option<&SaveMenuAtlasRects>) -> Option<String> {
    chrome?;
    bh::battle_banner_message(world)
}

/// The live sparring-tutorial prompt's box rect in 320x240 stage pixels, or
/// `None` when no box is up.
///
/// The width is measured in the host's font (retail measures it with
/// `FUN_80035F04`) and the engine applies the emitter's placement + sizing
/// arithmetic. Shared by the text layer and the chrome layer so the frame and
/// the rows cannot disagree.
pub fn battle_tutorial_stage_rect(
    world: &World,
    font: &legaia_font::Font,
) -> Option<(i32, i32, i32, i32)> {
    let tbox = world.battle.battle_tutorial_box()?;
    let width = legaia_engine_ui::battle_tutorial_text_width(font, &tbox.text);
    let (x, y, w, h) = tbox.rect(width)?;
    Some((x as i32, y as i32, w as i32, h as i32))
}

/// Every tutorial box on screen with its stage rect - the front group of the
/// world's box queue (one retail hook dispatch registers all of its boxes
/// together, so the group draws together).
pub fn battle_tutorial_stage_boxes<'a>(
    world: &'a World,
    font: &legaia_font::Font,
) -> Vec<TutorialStageBox<'a>> {
    world
        .battle
        .battle_tutorial_boxes_on_screen()
        .filter_map(|tbox| {
            let width = legaia_engine_ui::battle_tutorial_text_width(font, &tbox.text);
            let (x, y, w, h) = tbox.rect(width)?;
            Some(((x as i32, y as i32, w as i32, h as i32), tbox))
        })
        .collect()
}

/// Sparring-tutorial prompt-box chrome: the same gradient fill + gold 9-slice
/// frame the dialog reading box wears, at the rect the retail emitter
/// registers the prompt's text actor with, plus Koru's timed-fight strip
/// (both are text actors registered with an explicit rect and style word
/// `0x44`). Each is a run of its own: the two boxes stand at the screen's top
/// and foot with the chips between them.
fn battle_tutorial_chrome_draws(
    world: &World,
    font: &legaia_font::Font,
    rects: &SaveMenuAtlasRects,
    out: &mut Vec<SpriteDraw>,
    runs: &mut StackRuns,
    origin: (i32, i32),
    scale: u32,
) {
    for (rect, tbox) in battle_tutorial_stage_boxes(world, font) {
        let from = out.len();
        out.extend(legaia_engine_ui::battle_tutorial_chrome_draws_for(
            rects,
            rect,
            tbox.waits_for_input,
            origin,
            scale,
        ));
        let key = TUTORIAL_KEY + u8::from(tbox.waits_for_input);
        runs.push(StackRun::new(key, true, from..out.len()));
    }
    if legaia_engine_world_views::timed_fight::timed_fight_strip(world).is_some() {
        let from = out.len();
        out.extend(legaia_engine_ui::timed_fight_strip_chrome_draws(
            rects, origin, scale,
        ));
        runs.push(StackRun::new(TUTORIAL_KEY, true, from..out.len()));
    }
}

/// Each text actor with an explicit rect as one piece for the widescreen UI
/// layout: the sparring tutorial's boxes and Koru's timed-fight strip, frame
/// and rows together (`Glide::spanning`).
fn text_actor_glides(
    world: &World,
    font: &legaia_font::Font,
    rects: Option<&SaveMenuAtlasRects>,
    origin: (i32, i32),
    scale: u32,
) -> Vec<legaia_engine_ui::ui_layout::Glide> {
    use legaia_engine_ui::ui_layout::{Glide, glide_members};
    // The frame stands 8 rows past the text's rect on every side.
    let whole =
        |(_, y, _, h): (i32, i32, i32, i32), mut texts: Vec<TextDraw>, chrome: Vec<SpriteDraw>| {
            legaia_engine_ui::scale_stage_text_draws(&mut texts, origin, scale);
            Glide::spanning(y - 8, h + 16, glide_members(texts.iter().chain(&chrome)))
        };
    let mut out = Vec::new();
    for (rect, tbox) in battle_tutorial_stage_boxes(world, font) {
        let texts = tutorial_box_text(font, rect, tbox, rects.is_some());
        let chrome = rects.map_or_else(Vec::new, |r| {
            legaia_engine_ui::battle_tutorial_chrome_draws_for(
                r,
                rect,
                tbox.waits_for_input,
                origin,
                scale,
            )
        });
        out.push(whole(rect, texts, chrome));
    }
    if let Some(texts) = timed_fight_strip_text(world, font) {
        let chrome = rects.map_or_else(Vec::new, |r| {
            legaia_engine_ui::timed_fight_strip_chrome_draws(r, origin, scale)
        });
        out.push(whole(
            legaia_engine_ui::TIMED_FIGHT_STRIP_RECT,
            texts,
            chrome,
        ));
    }
    out
}

/// One battle-HUD frame from the shared builder: the party strip, the
/// top-left plaque and the popups, in surface pixels.
///
/// Both halves come from one call so a host's two draw slots cannot drift:
/// the text half goes into its glyph layer, the sprite half into the
/// system-UI atlas layer through [`battle_sprite_layer`].
pub fn battle_hud_frame_draws(
    inputs: &BattleScreenInputs<'_>,
    surface_w: u32,
    surface_h: u32,
) -> BattleHudDraws {
    let w = inputs.world;
    // The result screen draws neither the party card nor the pill (retail
    // `noa_levelup_banner`: the two framed windows over the bare battle
    // scene) - the readout comes down with the last action.
    // A wipe a cast raised itself leaves the caster's plaque up.
    let cut = bh::battle_end_cut_the_cast(w);
    if w.battle.battle_result_screen_active() && !cut {
        return BattleHudDraws::default();
    }
    let mut slots = battle_hud_slot_views(inputs.hud);
    if cut {
        slots.clear();
    }
    let popups = battle_hud_popup_views(inputs.hud);
    // Every per-phase decision is the engine's (`battle_hud`'s predicates
    // carry retail's sub-draw script + action-SM rule).
    let plaque = bh::battle_active_actor(w);
    let third_tab = bh::battle_breadcrumb_third_tab(w);
    let third_tab_glide = bh::battle_third_tab_glide(w, inputs.font);
    let target_plaque = bh::battle_target_plaque(w);
    let multi_plates = bh::battle_multi_readout_plates(w, inputs.hud, inputs.font);
    let target_select = bh::battle_target_select_plate(w);
    // The plaque's slide is the HUD model's, ticked with the world
    // (`BattleHud::sync_target_select`); a model that has not seen this
    // target yet draws it at rest.
    let target_select_slide = inputs.hud.target_select.as_ref().filter(|s| {
        target_select
            .as_ref()
            .is_some_and(|p| p.key == s.incoming.key)
    });
    // A step that sends the plaque off (`29/1`) leaves no cursor to name:
    // the plaque the cursor last stood on walks back out on the step's
    // glide (`BattleHud::sync_target_select_leaving`).
    let target_select_leaving = match (&target_select, w.battle.surface_glide()) {
        (None, Some((_, e, t))) if bh::surface_record_leaving(w, 0x29) => inputs
            .hud
            .target_select
            .as_ref()
            .map(|s| (s.incoming.clone(), (e, t))),
        _ => None,
    };
    let move_name = bh::battle_move_name(w).filter(|_| !cut);
    let message_bar = bh::battle_message_bar(w);
    let commit_log = bh::battle_commit_log(w);
    // The battle-intro enemy-name banner (retail flow `0x0A`) and a
    // battle-stage module's boss-name banner (the Cort arrival), laid out
    // with the host's font.
    let intro_names = bh::battle_intro_names(w, inputs.font);
    let stage_banner = bh::battle_stage_banner(w, inputs.font);
    let banner = battle_banner_message(w, inputs.chrome);
    let tutorial_rect = battle_tutorial_stage_rect(w, inputs.font);
    let mut draws = legaia_engine_ui::battle_hud_draws_for(
        inputs.font,
        &legaia_engine_ui::BattleHudFrame {
            slots: &slots,
            popups: &popups,
            log: &[],
            solid_src: inputs.solid_src,
            surface: (surface_w, surface_h),
            chrome: inputs.chrome,
            // The commit-confirm screen parks the plaque under the lone
            // `Begin` tab (`bh::battle_begin_tab_alone`). The item window
            // keeps it: its `Begin | <name> | Item` trail is records 1,
            // `0x1A` and `0x0C`, the HUD's own trail.
            plaque: plaque
                .as_ref()
                .filter(|_| !bh::battle_begin_tab_alone(w) && !bh::battle_run_tab_alone(w))
                .map(|(_, n)| n.as_str()),
            plaque_badge: bh::battle_plaque_element_badge(w),
            banner: banner.as_deref(),
            banner_dy: bh::battle_message_banner_dy(w),
            banner_run_line: bh::battle_banner_is_run_outcome(w),
            banner_box_w: if bh::battle_banner_is_run_outcome(w) {
                legaia_engine_ui::battle_hud_chrome::RUN_BANNER_BOX_W
            } else {
                legaia_engine_ui::battle_hud_chrome::BANNER_BOX_W
            },
            // The sparring-tutorial prompt is a box the host draws itself,
            // and its rect starts on the plaque's own content pen - so while
            // it is up the plaque must not draw, or the two text runs land on
            // the same pixels.
            plaque_seat_taken: tutorial_rect.is_some()
                || w.dialog.current.is_some()
                || w.dialog.inline.is_some()
                // Koru's timed-fight strip: retail draws it OVER the plaque
                // (text actor key 1 walks before the plaque's 0x23 on the
                // same ordering-table slot), so the plaque sits under the
                // strip's fill. Neither host can put the plaque's name under
                // the strip's frame in its layer order - it parks it.
                || legaia_engine_world_views::timed_fight::timed_fight_strip(w).is_some(),
            badges: inputs.badges.as_ref(),
            // The same box, tested against the party surfaces' own rows: a
            // bottom-anchored prompt lands on the active-actor bar (188..208)
            // and inside the roster panels (164..212), so the builder parks
            // whichever one it covers.
            host_box: tutorial_rect,
            active_slot: bh::battle_readout_bar_slot(w),
            panels_parked: !bh::battle_panels_visible(w),
            begin_tab: bh::battle_begin_tab_visible(w) || bh::battle_run_tab_alone(w),
            run_tab: bh::battle_run_tab_alone(w),
            tab_words: {
                use legaia_ui_formats::battle_ui_strings::BattleUiLabel;
                let word = |l| w.battle.ui_strings.get(l).filter(|s| !s.is_empty());
                word(BattleUiLabel::Begin).zip(word(BattleUiLabel::Run))
            },
            begin_tab_offset: bh::battle_begin_tab_offset(w),
            begin_tab_from: bh::battle_begin_tab_from(w),
            third_tab: third_tab.as_deref(),
            third_tab_glide: third_tab_glide
                .as_ref()
                .map(|g| (g.from, g.elapsed, g.total)),
            third_tab_measured: matches!(
                bh::battle_command_surface(w),
                Some(
                    bh::CommandSurface::ItemTarget(_)
                        | bh::CommandSurface::ItemAllAllies
                        | bh::CommandSurface::ItemAllEnemies
                        | bh::CommandSurface::SpellTarget(_)
                )
            ),
            third_tab_outgoing: third_tab_glide
                .as_ref()
                .and_then(|g| g.outgoing.as_ref())
                .map(|(l, dy)| (l.as_str(), *dy)),
            move_name: move_name.as_deref(),
            move_name_module_line: bh::battle_move_name_is_module_line(w),
            move_name_module_dy: bh::battle_move_name_module_dy(w),
            move_name_pen: match bh::battle_move_name_module_pen(w) {
                Some(bh::ModuleCaptionPen::Centred(c)) => {
                    legaia_engine_ui::battle_name_banner::LabelPen::Centred(i32::from(c))
                }
                Some(bh::ModuleCaptionPen::At(x)) => {
                    legaia_engine_ui::battle_name_banner::LabelPen::At(i32::from(x))
                }
                None => bh::battle_move_name_measured_as(w).map_or_else(
                    Default::default,
                    legaia_engine_ui::battle_name_banner::LabelPen::MeasuredAs,
                ),
            },
            target_plaque: target_plaque.as_ref().map(|(n, b)| (n.as_str(), *b)),
            plaque_dy: bh::battle_action_plaque_dy(w),
            target_plaque_dy: bh::battle_target_plaque_dy(w),
            multi_plates: &multi_plates,
            bar_dy: bh::battle_readout_bar_dy(w),
            panels_dy: bh::battle_round_prompt_panels_dy(w),
            whole_side: [true, false].map(|e| w.battle.ui_strings.whole_side(e)),
            target_select: target_select
                .as_ref()
                .or(target_select_leaving.as_ref().map(|(p, _)| p))
                .map(|p| (p.name.as_str(), p.badge)),
            target_select_glide: target_select_slide
                .map(|s| (s.elapsed, s.total))
                .or(target_select_leaving.as_ref().map(|(_, g)| *g)),
            target_select_leaving: target_select_leaving.is_some(),
            target_select_outgoing: target_select_slide
                .and_then(|s| s.outgoing.as_ref())
                .map(|p| (p.name.as_str(), p.badge)),
            message_bar: message_bar.as_deref(),
            message_bar_badge: bh::battle_message_bar_badge(w),
            message_bar_dy: bh::battle_message_bar_dy(w),
            ap_plate_value: bh::battle_ring_ap_plate_value(w),
            ap_plate_dx: bh::battle_ring_ap_plate_dx(w),
            commit_log: &commit_log,
            intro_names: &intro_names,
            stage_banner: stage_banner.as_ref().map(|(l, x, y)| (l.as_str(), *x, *y)),
            diag: legaia_engine_ui::diag_hud_enabled(),
        },
        BATTLE_HUD_PEN,
    );
    // PROT 0957's Death Game labels under its cards (arm 3), in the battle
    // captions' ink: retail's `FUN_80036888` lines read `(200, 200, 200)` on
    // the cast's own frames, the tier-7 CLUT's readout white.
    let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(surface_w, surface_h);
    for (label, x, y) in bh::battle_death_game_labels(w, inputs.font) {
        let layout = inputs.font.layout(&label);
        let mut rows =
            legaia_engine_ui::text_draws_for(&layout, (x, y), legaia_engine_ui::READOUT_NORMAL);
        legaia_engine_ui::scale_stage_text_draws(&mut rows, origin, scale);
        draws.text.extend(rows);
    }
    draws
}

/// The idle bob of the item / magic window's hand this frame: the list
/// kernel calls the cursor primitive in mode `1` while the list has the pad
/// (`FUN_8002B994(0, 1, WX - 6, row_y)` at `0x80032FB4`), so the hand bobs
/// off kind `0`'s timer, the one the pause screens' hands share
/// (`World::pause_hand_bob`; the timer is global in retail). A call at a new
/// spot - a new row, a window still sliding - starts the bob over.
fn battle_list_hand_bob(w: &World, call: Option<(i32, i32)>) -> (i32, i32) {
    let Some((x, y)) = call else {
        return (0, 0);
    };
    w.pause_hand_bob(&[legaia_engine_dialog::cursor_sprite::HandCall {
        x: x as i16,
        y: y as i16,
        mode: 1,
    }])
    .unwrap_or((0, 0))
}

/// The battle HUD's chrome sprites (strip + plaque lozenges, gold `HP` / green
/// `MP` label cells), the battle item window's frames, and the command menu's
/// chip plates + D-pad glyph when a menu is up - surface pixels, for the
/// system-UI atlas layer.
///
/// Empty outside battle.
pub fn battle_sprite_layer(
    inputs: &BattleScreenInputs<'_>,
    surface_w: u32,
    surface_h: u32,
) -> BattleSpriteLayer {
    let w = inputs.world;
    if !matches!(w.mode, SceneMode::Battle | SceneMode::MuscleDome)
        || w.mode == SceneMode::MuscleDome && !dome_battle_chrome_up(w)
    {
        return BattleSpriteLayer::default();
    }
    let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(surface_w, surface_h);
    let keys = bh::battle_record_keys(w);
    let hud = battle_hud_frame_draws(inputs, surface_w, surface_h);
    let (arts, arts_runs, arts_glides) = arts_input_layer(w, inputs.chrome, origin, scale);
    let mut glides = with_battle_glides(inputs, (surface_w, surface_h), hud.glides);
    glides.extend(arts_glides);
    glides.extend(text_actor_glides(
        w,
        inputs.font,
        inputs.chrome,
        origin,
        scale,
    ));
    let mut runs: StackRuns = hud
        .pieces
        .iter()
        .map(|p| StackRun {
            key: keys.key(p.record),
            covers: p.covers,
            start: p.sprites.0,
            end: p.sprites.1,
        })
        .collect();
    let mut out = hud.sprites;
    if let Some(rects) = inputs.chrome {
        // The battle item window's chrome (both packet-pinned 9-slice windows
        // and the hand cursor) rides the same atlas layer as the rest of the
        // menu chrome; its breadcrumb trail is the HUD's. The magic window
        // (`0x46`) is the item window's two windows, the `Lv` / `MP` tabs and
        // the hand.
        for (sprites, slide, records) in [
            (
                item_window_sprites(w, rects, origin, scale),
                crate::battle_item_window_slide(w),
                ITEM_WINDOW_RECORDS,
            ),
            (
                spell_window_sprites(w, rects, origin, scale),
                crate::battle_spell_window_slide(w),
                SPELL_WINDOW_RECORDS,
            ),
        ] {
            window_runs(
                &mut runs,
                &sprites,
                out.len(),
                (&slide, records, &keys),
                origin,
                scale,
            );
            out.extend(sprites);
        }
    }
    command_chip_sprites(inputs, &keys, &mut out, &mut runs, origin, scale);
    leaving_chip_sprites(inputs, &keys, &mut out, &mut runs, origin, scale);
    // The sparring tutorial's boxes and Koru's strip, text actors at the head
    // of the list (keys `1` and `2`).
    if let Some(rects) = inputs.chrome {
        battle_tutorial_chrome_draws(w, inputs.font, rects, &mut out, &mut runs, origin, scale);
    }
    let from = out.len() as u32;
    out.extend(arts);
    runs.extend(arts_runs.iter().map(|r| StackRun {
        start: r.start + from,
        end: r.end + from,
        ..*r
    }));
    BattleSpriteLayer {
        sprites: out,
        glides,
        runs,
    }
}

/// The battle screens' text for one frame ([`battle_text_layer`]), surface
/// pixels, with its pieces' runs.
#[derive(Debug, Clone, Default)]
pub struct BattleTextLayer {
    pub texts: Vec<TextDraw>,
    pub runs: StackRuns,
}

/// The HUD builder's text half and its pieces' runs.
fn hud_text(hud: BattleHudDraws, keys: &RecordKeys) -> (Vec<TextDraw>, StackRuns) {
    let runs = hud
        .pieces
        .iter()
        .map(|p| StackRun {
            key: keys.key(p.record),
            covers: false,
            start: p.text.0,
            end: p.text.1,
        })
        .collect();
    (hud.text, runs)
}

/// The battle screens' sprites for one frame ([`battle_sprite_layer`]).
#[derive(Debug, Clone, Default)]
pub struct BattleSpriteLayer {
    /// The HUD's plates, the item and magic windows, the command chips, the
    /// tutorial's boxes and the arts entry, in surface pixels.
    pub sprites: Vec<SpriteDraw>,
    /// The pieces on a glide, for the UI layout
    /// (`legaia_engine_ui::ui_layout::apply_glides`).
    pub glides: Vec<legaia_engine_ui::ui_layout::Glide>,
    /// Which draws are which piece's, for `legaia_engine_ui::hud_stack::stack`
    /// once the layout has placed them.
    pub runs: StackRuns,
}

/// The list key of the sparring tutorial's box (`FUN_801F75F0` registers it at
/// `1 + waits`).
const TUTORIAL_KEY: u8 = 1;
/// The item window's placement records: list, description, and the tabs it
/// has none of.
const ITEM_WINDOW_RECORDS: [u8; 4] = [0x16, 0x17, 0x64, 0x1F];
/// The magic window's: list, description, the `Lv` and the `MP` tab.
const SPELL_WINDOW_RECORDS: [u8; 4] = [0x18, 0x19, 0x64, 0x1F];

/// An item or magic window's text onto `out`, its parts' runs onto `runs`.
fn push_window_text(
    out: &mut Vec<TextDraw>,
    runs: &mut StackRuns,
    drawn: Vec<TextDraw>,
    parts: (
        &legaia_engine_ui::battle_item_ui::WindowSlide,
        [u8; 4],
        &RecordKeys,
    ),
    origin: (i32, i32),
    scale: u32,
) {
    window_runs(runs, &drawn, out.len(), parts, origin, scale);
    out.extend(drawn);
}

/// The runs of an item or magic window's draws, each part on its record's key.
fn window_runs(
    runs: &mut StackRuns,
    draws: &[TextDraw],
    at: usize,
    (slide, records, keys): (
        &legaia_engine_ui::battle_item_ui::WindowSlide,
        [u8; 4],
        &RecordKeys,
    ),
    origin: (i32, i32),
    scale: u32,
) {
    use legaia_engine_ui::battle_item_ui::{WindowPart, window_part};
    let [list, desc, lv, mp] = records.map(|r| keys.key(r));
    legaia_engine_ui::hud_stack::push_runs(runs, draws, at, |d| {
        match window_part(slide, d, origin, scale) {
            WindowPart::List => (list, true),
            WindowPart::Desc => (desc, true),
            WindowPart::LvTab => (lv, true),
            WindowPart::MpTab => (mp, true),
        }
    });
}

/// Each chip of the cluster up this frame on its record's key; the arm on its
/// way back from the breadcrumb trail is the trail's record still.
fn cluster_keys(
    w: &World,
    font: &legaia_font::Font,
    phase: legaia_engine_ui::battle_command_ui::ChipPhase,
    keys: &RecordKeys,
) -> [u8; 4] {
    use legaia_engine_ui::battle_command_ui::ChipPhase;
    let records = match phase {
        ChipPhase::RoundPrompt => [0x00, 0x03, 0xFF, 0xFF],
        ChipPhase::CommandRing => [0x08, 0x09, 0x0A, 0x0B],
        ChipPhase::AttackMode => [0x55, 0x54, 0xFF, 0xFF],
        ChipPhase::CommitConfirm => [0x10, 0x13, 0xFF, 0xFF],
    };
    let mut out = records.map(|r| keys.key(r));
    if let Some((chip, _, _)) = bh::battle_trail_return_offset(w, font)
        && let Some(k) = out.get_mut(chip)
    {
        *k = keys.key(0x0C);
    }
    out
}

/// The keys of the cluster a step is sending off.
fn leaving_keys(
    phase: legaia_engine_ui::battle_command_ui::ChipPhase,
    keys: &RecordKeys,
) -> [u8; 4] {
    use legaia_engine_ui::battle_command_ui::ChipPhase;
    match phase {
        ChipPhase::RoundPrompt => [0x02, 0x05, 0xFF, 0xFF],
        ChipPhase::CommandRing => [0x08, 0x09, 0x0A, 0x0B],
        ChipPhase::AttackMode => [0x55, 0x54, 0xFF, 0xFF],
        ChipPhase::CommitConfirm => [0x11, 0x15, 0xFF, 0xFF],
    }
    .map(|r| keys.key(r))
}

/// The command cluster's plates, marks and D-pad glyph this frame.
fn command_chip_sprites(
    inputs: &BattleScreenInputs<'_>,
    keys: &RecordKeys,
    out: &mut Vec<SpriteDraw>,
    runs: &mut StackRuns,
    origin: (i32, i32),
    scale: u32,
) {
    let w = inputs.world;
    // The command chips sample the same blue plate 3-slice the party bar
    // does, so they ride this list rather than a second one.
    if let (Some(rects), Some(battle), Some((chips, cursor, phase))) = (
        inputs.chrome,
        inputs.chrome.and_then(|r| r.battle),
        crate::battle_command::battle_command_menu_chips(w),
    ) {
        use legaia_engine_ui::battle_command_ui as bcu;
        let views = bcu::command_chip_views(&chips);
        // The plates, and on top of them every mark the ring wears - the red
        // cross-outs the special word raises (the Rim Elm ambush / monster
        // `0xAF`) and the Rot / Curse marks over the arms the acting member's
        // status refuses.
        let frame = bcu::BattleCommandMenuFrame {
            chips: &views,
            cursor,
            phase,
            offsets: ring_chip_offsets(w, inputs.font),
            hidden: [false; 4],
            dpad: bh::battle_chip_dpad_visible(w),
        };
        let cluster = cluster_keys(w, inputs.font, phase, keys);
        bcu::chip_plate_runs(runs, &frame, cluster, out.len());
        out.extend(bcu::battle_command_menu_sprites(
            &battle,
            // Widget record 2's gold run, the highlighted arm's plate.
            Some([rects.tab_cap_l, rects.tab_body, rects.tab_cap_r]),
            &frame,
            bh::battle_ring_marks(w),
            origin,
            scale,
        ));
    }
}

/// The plates of the cluster a sub-draw step is sending off.
fn leaving_chip_sprites(
    inputs: &BattleScreenInputs<'_>,
    keys: &RecordKeys,
    out: &mut Vec<SpriteDraw>,
    runs: &mut StackRuns,
    origin: (i32, i32),
    scale: u32,
) {
    let w = inputs.world;
    // The cluster the sub-draw step is sending off beside it.
    if let (Some(battle), Some((chips, gold, phase, offsets, hidden))) = (
        inputs.chrome.and_then(|r| r.battle),
        crate::battle_command::battle_leaving_menu_chips(w),
    ) {
        use legaia_engine_ui::battle_command_ui as bcu;
        let views = bcu::command_chip_views(&chips);
        let frame = bcu::BattleCommandMenuFrame {
            chips: &views,
            cursor: gold,
            phase,
            offsets,
            hidden,
            dpad: false,
        };
        bcu::chip_plate_runs(runs, &frame, leaving_keys(phase, keys), out.len());
        out.extend(bcu::battle_command_menu_sprites(
            &battle,
            inputs
                .chrome
                .map(|r| [r.tab_cap_l, r.tab_body, r.tab_cap_r]),
            &frame,
            Default::default(),
            origin,
            scale,
        ));
    }
}

/// Project the simulation's arts-input phase onto the presentation crate's.
/// Two enums because `engine-ui` is a leaf that does not link `engine-core`.
fn arts_input_screen(
    p: legaia_engine_battle::arts_command_input::ArtsInputScreen,
) -> legaia_engine_ui::arts_input::ArtsInputScreen {
    use legaia_engine_battle::arts_command_input::ArtsInputScreen as Sim;
    use legaia_engine_ui::arts_input::ArtsInputScreen as Ui;
    match p {
        Sim::Entering => Ui::Entering,
        Sim::Review => Ui::Review,
        Sim::Targeting => Ui::Targeting,
    }
}

/// The **arts command-input** chrome sprites - the four direction chips +
/// D-pad glyph, the input bar with its committed pennants, the Rot stamps and
/// the AP plate - while a party member owns the pad in the retail-model entry
/// session (or a Spirit turn raises the bar + plate pair). Empty otherwise.
/// Stage `origin` / `scale` place them on the surface.
///
/// An in-battle dialogue box owns the screen while it is up, and the entry
/// chrome comes down under it: both hosts' plain-text arts list carried that
/// gate, while the native window's chrome sprites did not and drew the command
/// buffer, the AP gauge and the chip row straight through the narration box.
pub fn arts_input_chrome_draws(
    world: &World,
    chrome: Option<&SaveMenuAtlasRects>,
    origin: (i32, i32),
    scale: u32,
) -> Vec<SpriteDraw> {
    arts_input_layer(world, chrome, origin, scale).0
}

/// [`arts_input_chrome_draws`] with its pieces' runs and the chips' and the AP
/// plate's slides past the stage's right edge, for the UI layout.
fn arts_input_layer(
    world: &World,
    chrome: Option<&SaveMenuAtlasRects>,
    origin: (i32, i32),
    scale: u32,
) -> (
    Vec<SpriteDraw>,
    StackRuns,
    Vec<legaia_engine_ui::ui_layout::Glide>,
) {
    use legaia_engine_ui::arts_input as ai;
    if bh::battle_box_up(world) {
        return Default::default();
    }
    if world.mode == SceneMode::MuscleDome && !dome_battle_chrome_up(world) {
        return Default::default();
    }
    // The Triangle arts list's window frame, over the rest of the screen
    // (its node is the walker's first, key `0`): the rows are text
    // (`arts_list_draws`). Only where the rows can be drawn too (a dome leg
    // whose host named no learned list, or no arts-name table: an empty
    // frame is not retail's). The window outlives its entry: an ended
    // entry's list slides out.
    let list_frame = arts_list_frame(world, chrome, origin, scale);
    // An aborted entry's chips and bar still leave under the next surface.
    let entry = world
        .arts_input_view()
        .or_else(|| world.arts_input_closing_view());
    // A Spirit turn's bar and plate glide in on their raise; the entry's AP
    // bar (record `0x0F`) rises with the step that opens the entry (`0F/0`
    // in steps 9 and `0x2C`) and sinks with the abort's (`0F/1` in `0xA` /
    // `0x2F`).
    let (bar_dy, plate_dx) = if entry.is_none() {
        world.battle.spirit_gauge_glide_offsets()
    } else {
        (
            bh::surface_record_offset(
                world,
                legaia_engine_battle::battle_hud_state::placement_record::AP_BAR,
            )
            .map_or(0, |o| o.1),
            0,
        )
    };
    let Some(view) = entry.or_else(|| world.spirit_gauge_view()) else {
        let runs = [StackRun::new(ARTS_LIST_KEY, true, 0..list_frame.len())]
            .into_iter()
            .collect();
        return (list_frame, runs, Vec::new());
    };
    let s = scale.max(1) as i32;
    let plate_dx = plate_dx + view.plate_dx;
    let plate_origin = (origin.0 + plate_dx * s, origin.1);
    let glides: Vec<(usize, u8, u8)> = view
        .pennant_glides
        .iter()
        .map(|&(slot, elapsed)| {
            (
                slot,
                elapsed,
                legaia_engine_battle::arts_command_input::PENNANT_GLIDE_FRAMES,
            )
        })
        .collect();
    let frame = ai::ArtsInputFrame {
        bar_dy,
        glides: &glides,
        retreat: view.pennant_retreat.map(|r| ai::PennantRetreatFrame {
            commands: &r.commands,
            spent: &r.spent,
            elapsed: r.elapsed,
            total: legaia_engine_battle::arts_command_input::CHIP_SLIDE_FRAMES,
        }),
        chip_slide: view.chip_slide.map(|e| {
            (
                e,
                legaia_engine_battle::arts_command_input::CHIP_SLIDE_FRAMES,
            )
        }),
        chip_exit: view.chip_exit.map(|e| {
            (
                e,
                legaia_engine_battle::arts_command_input::CHIP_SLIDE_FRAMES,
            )
        }),
        buffer: view.pennants,
        spent: view.pennant_spent,
        chip_costs: view.costs,
        chip_icons: view.chip_icons,
        pool: view.pool,
        pool_max: view.pool_max,
        plate_value: view.plate_value,
        list_page: view.list_page,
        list_pages: view.list_pages,
        phase: arts_input_screen(view.phase),
        // The glyph is the `0x50` arm's first draw, and no arm runs while a
        // step's records glide - the chips' own slide-in, or in a battle the
        // whole edge's hold - so it lands with them, at the clusters' seat.
        dpad: view.chip_slide.is_none()
            && (world.mode != SceneMode::Battle || bh::battle_chip_dpad_visible(world)),
    };
    let mut out =
        ai::arts_input_chrome_draws(&ai::ArtsInputAtlasRects::BAKED, &frame, origin, scale);
    let keys = bh::battle_record_keys(world);
    let mut runs = StackRuns::default();
    frame.push_runs(
        &mut runs,
        &ai::ArtsInputAtlasRects::BAKED,
        &out,
        0,
        (
            [0x1B, 0x1C, 0x1D, 0x1E].map(|r| keys.key(r)),
            keys.key(0x0F),
        ),
        origin,
        scale,
    );
    let mut glides = frame.chip_glides(&ai::ArtsInputAtlasRects::BAKED, origin, scale);
    // The Rot stamp over each direction the caster's rotted limbs refuse, on
    // top of the chips (retail draws it right after the D-pad glyph).
    if let Some(rot) = chrome.and_then(|r| r.battle).and_then(|b| b.rot_stamp) {
        out.extend(ai::arts_input_rot_stamp_draws(
            rot,
            &frame,
            view.status,
            origin,
            scale,
        ));
    }
    // The AP plate is the status screen's own AP-gauge widget, so it reuses
    // the pieces the atlas already carries.
    // The plate the entry's end sent off the right edge draws nothing.
    let plate_gone = view.plate_dx
        >= legaia_engine_battle::arts_command_input::AP_PLATE_SEAT_A_X
            - legaia_engine_battle::arts_command_input::AP_PLATE_SEAT_B_X;
    if let Some(r) = chrome.filter(|_| !plate_gone) {
        let from = out.len();
        out.extend(ai::arts_input_ap_plate_draws(
            &ai::ApPlateRects {
                cap: r.gauge_cap,
                trough: r.gauge_trough,
                fill: r.gauge_fill,
                box_: r.gauge_box,
                digits: r.gauge_digits,
                tip: r.gauge_tip,
                full_mark: r.gauge_100,
                short: r.gauge_short,
            },
            &frame,
            plate_origin,
            scale,
        ));
        glides.extend(ai::ap_plate_glide(&out[from..], plate_dx));
        runs.push(StackRun::new(keys.key(0x52), true, from..out.len()));
    }
    let from = out.len();
    out.extend(list_frame);
    runs.push(StackRun::new(ARTS_LIST_KEY, true, from..out.len()));
    (out, runs, glides)
}

/// The Triangle arts list's node leads the actor list (`FUN_801D3444` raises
/// it on key `0`): it stands over everything.
const ARTS_LIST_KEY: u8 = 0;

/// The arts entry's Triangle help caption - the Triangle button sprite and
/// the battle overlay's `View Hyper Arts list` / `View Next page` line
/// (`FUN_801D3444`, [`legaia_engine_ui::arts_input::arts_list_caption`]) -
/// while a party member owns the entry, and the latched `View Hyper Arts
/// list` while a closed list's window slides out after it. Empty when no caption is up or the
/// disc's line was not read.
fn arts_list_caption_draws(
    world: &World,
    font: &legaia_font::Font,
    origin: (i32, i32),
    scale: u32,
) -> Vec<TextDraw> {
    use legaia_engine_ui::arts_input as ai;
    use legaia_ui_formats::battle_ui_strings::BattleUiLabel;
    if bh::battle_box_up(world) {
        return Vec::new();
    }
    let mut out = arts_list_draws(world, font, origin, scale);
    let Some(view) = world.arts_input_view() else {
        // A closed list's caption stays latched while the window the entry
        // left slides out.
        if world.arts_list_lingering_caption().is_some()
            && let Some(text) = world.battle.ui_strings.get(BattleUiLabel::ArtsListHelp)
        {
            out.extend(ai::arts_list_caption_text_draws(
                font,
                ai::ArtsListCaption::HyperArtsList,
                text,
                legaia_engine_ui::battle_command_ui::LABEL_INK,
                origin,
                scale,
            ));
        }
        return out;
    };
    let frame = ai::ArtsInputFrame {
        bar_dy: 0,
        glides: &[],
        retreat: None,
        chip_slide: None,
        chip_exit: None,
        dpad: false,
        buffer: view.pennants,
        spent: view.pennant_spent,
        chip_costs: view.costs,
        chip_icons: view.chip_icons,
        pool: view.pool,
        pool_max: view.pool_max,
        plate_value: view.plate_value,
        list_page: view.list_page,
        list_pages: view.list_pages,
        phase: arts_input_screen(view.phase),
    };
    let Some(caption) = ai::arts_list_caption(&frame) else {
        return out;
    };
    let label = match caption {
        ai::ArtsListCaption::HyperArtsList => BattleUiLabel::ArtsListHelp,
        ai::ArtsListCaption::NextPage => BattleUiLabel::ArtsListNextPage,
    };
    let Some(text) = world.battle.ui_strings.get(label) else {
        return out;
    };
    out.extend(ai::arts_list_caption_text_draws(
        font,
        caption,
        text,
        legaia_engine_ui::battle_command_ui::LABEL_INK,
        origin,
        scale,
    ));
    out
}

/// The Triangle arts list's rows (`FUN_80034358`) on the window's page, at
/// its slide - names, AP and command arrows
/// ([`legaia_engine_ui::arts_input::arts_list_text_draws`] over
/// `World::arts_list_rows`) - including while the window slides out after
/// the list closed or its entry ended. Empty while the window is off-screen
/// or the arts-name table is not installed.
fn arts_list_draws(
    world: &World,
    font: &legaia_font::Font,
    origin: (i32, i32),
    scale: u32,
) -> Vec<TextDraw> {
    use legaia_engine_ui::arts_input as ai;
    let (Some((_, _, slide)), Some(rows)) = (world.arts_list_window(), world.arts_list_rows())
    else {
        return Vec::new();
    };
    let views: Vec<Option<ai::ArtsListRowView<'_>>> = rows
        .iter()
        .map(|r| {
            r.as_ref().map(|r| ai::ArtsListRowView {
                name: &r.name,
                ap: r.ap,
                glyphs: &r.glyphs,
            })
        })
        .collect();
    ai::arts_list_text_draws(font, &views, slide, origin, scale)
}

/// Left margin of the battle submenus' text stand-ins (surface pixels).
pub const BATTLE_MENU_X: i32 = 8;
/// First row Y of the battle submenus' text stand-ins (surface pixels).
pub const BATTLE_MENU_Y: i32 = 210;

const MENU_WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const MENU_DIM: [f32; 4] = [0.7, 0.85, 1.0, 1.0];
/// Greyed-out row tint (K.O.'d targets, unaffordable spells).
const MENU_DOWN: [f32; 4] = [0.6, 0.6, 0.6, 1.0];

/// The command cluster's chip labels, in stage pixels scaled to the surface.
fn command_chip_text(
    world: &World,
    font: &legaia_font::Font,
    keys: &RecordKeys,
    out: &mut Vec<TextDraw>,
    runs: &mut StackRuns,
    origin: (i32, i32),
    scale: u32,
) {
    use legaia_engine_ui::battle_command_ui as bcu;
    let Some((chips, cursor, phase)) = crate::battle_command::battle_command_menu_chips(world)
    else {
        return;
    };
    let views = bcu::command_chip_views(&chips);
    let at = out.len();
    let drawn = bcu::battle_command_chip_text(
        font,
        &bcu::BattleCommandMenuFrame {
            chips: &views,
            cursor,
            phase,
            offsets: ring_chip_offsets(world, font),
            hidden: [false; 4],
            dpad: bh::battle_chip_dpad_visible(world),
        },
        cluster_keys(world, font, phase, keys),
        runs,
        at,
        origin,
        scale,
    );
    out.extend(drawn);
}

/// Each chip of the cluster up this frame offset from its seat
/// ([`bh::battle_chip_offsets`]), the chosen arm's chip flying back from the
/// trail onto the ring among them ([`bh::battle_trail_return_offset`]).
fn ring_chip_offsets(w: &World, font: &legaia_font::Font) -> [(i32, i32); 4] {
    let mut out = bh::battle_chip_offsets(w);
    if let Some((chip, o, _)) = bh::battle_trail_return_offset(w, font)
        && let Some(slot) = out.get_mut(chip)
    {
        *slot = o;
    }
    out
}

/// The rows of an item or magic window a sub-draw step is sending off while
/// the surface after it reads the pad: the magic window under its target
/// steps (`0x19` / `0x1B` / `0x1F`), either window under the cancel back to
/// the ring (steps 6 / 8). The surfaces' own arms draw the browsing windows
/// and the item window under its target steps.
fn leaving_window_text(
    w: &World,
    font: &legaia_font::Font,
    keys: &RecordKeys,
    out: &mut Vec<TextDraw>,
    runs: &mut StackRuns,
    origin: (i32, i32),
    scale: u32,
) {
    use legaia_engine_battle::battle_magic::SpellPhase;
    let blink = crate::pause_screens::list_arrows_blink(Some(w));
    let spell_browsing = w
        .battle
        .spell_menu
        .as_ref()
        .is_some_and(|m| matches!(m.phase, SpellPhase::Select { .. }));
    if !spell_browsing
        && bh::surface_record_leaving(w, 0x18)
        && let Some(model) = legaia_engine_battle_hud::battle_spell_menu_model(w)
    {
        let drawn = crate::with_battle_spell_frame_at(
            &model,
            crate::battle_spell_window_slide(w),
            |frame| {
                legaia_engine_ui::battle_item_ui::battle_spell_window_text(
                    font, frame, blink, origin, scale,
                )
            },
        );
        push_window_text(
            out,
            runs,
            drawn,
            (
                &crate::battle_spell_window_slide(w),
                SPELL_WINDOW_RECORDS,
                keys,
            ),
            origin,
            scale,
        );
    }
    if w.battle.item_menu.is_none()
        && bh::surface_record_leaving(w, 0x16)
        && let Some(model) = legaia_engine_battle_hud::battle_item_menu_model(w)
    {
        let drawn =
            crate::with_battle_item_frame_at(&model, crate::battle_item_window_slide(w), |frame| {
                legaia_engine_ui::battle_item_ui::battle_item_window_text(
                    font, frame, blink, origin, scale,
                )
            });
        push_window_text(
            out,
            runs,
            drawn,
            (
                &crate::battle_item_window_slide(w),
                ITEM_WINDOW_RECORDS,
                keys,
            ),
            origin,
            scale,
        );
    }
}

/// The leaving cluster's labels ([`crate::battle_command::battle_leaving_menu_chips`]).
fn leaving_chip_text(
    world: &World,
    font: &legaia_font::Font,
    keys: &RecordKeys,
    out: &mut Vec<TextDraw>,
    runs: &mut StackRuns,
    origin: (i32, i32),
    scale: u32,
) {
    use legaia_engine_ui::battle_command_ui as bcu;
    let Some((chips, gold, phase, offsets, hidden)) =
        crate::battle_command::battle_leaving_menu_chips(world)
    else {
        return;
    };
    let views = bcu::command_chip_views(&chips);
    let at = out.len();
    let drawn = bcu::battle_command_chip_text(
        font,
        &bcu::BattleCommandMenuFrame {
            chips: &views,
            cursor: gold,
            phase,
            offsets,
            hidden,
            dpad: false,
        },
        leaving_keys(phase, keys),
        runs,
        at,
        origin,
        scale,
    );
    out.extend(drawn);
}

/// A picker's target line. Retail's target cursor is one plaque (placement
/// record `0x29`, `FUN_801D5854`'s target arm) riding the HUD builder
/// ([`bh::battle_target_select_plate`]), with no text and no key hint beside
/// it, so a state the plaque covers draws nothing here. Only a state the
/// plaque does not model keeps a text stand-in line.
fn target_lines(
    world: &World,
    font: &legaia_font::Font,
    picker: &legaia_engine_battle::target_picker::TargetPickerSession,
    verb: &str,
    my: i32,
) -> Vec<TextDraw> {
    use legaia_engine_battle::target_picker::{CursorRow, PickerState};
    use legaia_engine_ui::text_draws_for;
    if bh::battle_target_select_plate(world).is_some() {
        return Vec::new();
    }
    match enemy_target_strip_draws(picker) {
        Some(strip) => strip,
        None => {
            let line = match picker.state() {
                PickerState::Cursor {
                    row: CursorRow::Ally,
                    slot,
                } => format!("{verb} -> target P{}", slot + 1),
                _ => format!("{verb} -> select target"),
            };
            text_draws_for(&font.layout_ascii(&line), (BATTLE_MENU_X, my), MENU_WHITE)
        }
    }
}

/// The frame's glides: in a battle the HUD builder's own and every window's
/// and chip's ([`with_list_window_glides`], [`chip_glides`]); in a Muscle
/// Dome leg, whose breadcrumb trail stands still, the arts entry's slides.
fn with_battle_glides(
    inputs: &BattleScreenInputs<'_>,
    (surface_w, surface_h): (u32, u32),
    hud: Vec<legaia_engine_ui::ui_layout::Glide>,
) -> Vec<legaia_engine_ui::ui_layout::Glide> {
    let w = inputs.world;
    let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(surface_w, surface_h);
    if w.mode == SceneMode::Battle {
        let mut g = with_list_window_glides(inputs, (surface_w, surface_h), hud);
        g.extend(chip_glides(inputs, origin, scale));
        g
    } else {
        Vec::new()
    }
}

/// The command chips, a piece each: the cluster that is up and the one a
/// sub-draw step is sending off.
fn chip_glides(
    inputs: &BattleScreenInputs<'_>,
    origin: (i32, i32),
    scale: u32,
) -> Vec<legaia_engine_ui::ui_layout::Glide> {
    use legaia_engine_ui::battle_command_ui as bcu;
    let w = inputs.world;
    if bh::battle_box_up(w) {
        return Vec::new();
    }
    let mut glides = Vec::new();
    let slides = bh::battle_chip_slides(w);
    if let Some((chips, cursor, phase)) = crate::battle_command::battle_command_menu_chips(w) {
        let views = bcu::command_chip_views(&chips);
        let (mut draws, mut runs) = (Vec::new(), StackRuns::default());
        let keys = RecordKeys::default();
        command_chip_sprites(inputs, &keys, &mut draws, &mut runs, origin, scale);
        command_chip_text(w, inputs.font, &keys, &mut draws, &mut runs, origin, scale);
        let offsets = ring_chip_offsets(w, inputs.font);
        // The chosen arm's chip comes back from the trail, on the stage the
        // whole way.
        let off = std::array::from_fn(|i| {
            if offsets[i] == slides[i].at {
                slides[i].off
            } else {
                0
            }
        });
        glides.extend(bcu::chip_glides(
            &bcu::BattleCommandMenuFrame {
                chips: &views,
                cursor,
                phase,
                offsets,
                hidden: [false; 4],
                dpad: false,
            },
            off,
            bh::battle_trail_return_offset(w, inputs.font).map(|(chip, _, from)| (chip, from)),
            &draws,
            &runs,
            origin,
            scale,
        ));
    }
    if let Some(leaving) = bh::battle_leaving_command_chips(w)
        && let Some((chips, cursor, phase, offsets, hidden)) =
            crate::battle_command::battle_leaving_menu_chips(w)
    {
        let views = bcu::command_chip_views(&chips);
        let (mut draws, mut runs) = (Vec::new(), StackRuns::default());
        let keys = RecordKeys::default();
        leaving_chip_sprites(inputs, &keys, &mut draws, &mut runs, origin, scale);
        leaving_chip_text(w, inputs.font, &keys, &mut draws, &mut runs, origin, scale);
        glides.extend(bcu::chip_glides(
            &bcu::BattleCommandMenuFrame {
                chips: &views,
                cursor,
                phase,
                offsets,
                hidden,
                dpad: false,
            },
            leaving.off,
            None,
            &draws,
            &runs,
            origin,
            scale,
        ));
    }
    glides
}

/// The HUD builder's glides and the item, magic and arts lists' own draws, for
/// the UI layout. The command chips leave across those windows and the third
/// tab flies over them: joined by where they lie, a chip's halves and a
/// list's rows traded places for the slide.
fn with_list_window_glides(
    inputs: &BattleScreenInputs<'_>,
    (surface_w, surface_h): (u32, u32),
    mut glides: Vec<legaia_engine_ui::ui_layout::Glide>,
) -> Vec<legaia_engine_ui::ui_layout::Glide> {
    use legaia_engine_ui::battle_item_ui as biu;
    use legaia_engine_ui::ui_layout::{Glide, SideSlide, glide_members};
    let w = inputs.world;
    let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(surface_w, surface_h);
    let text = list_window_text(w, inputs.font, origin, scale);
    let Some(rects) = inputs.chrome else {
        return glides;
    };
    if !bh::battle_box_up(w) {
        let mut list = arts_list_frame(w, inputs.chrome, origin, scale);
        if !list.is_empty() {
            list.extend(arts_list_draws(w, inputs.font, origin, scale));
            use legaia_engine_ui::arts_input::{
                LIST_FRAME, LIST_OFFSCREEN_X, LIST_RECT, arts_list_window_x,
            };
            let dx = w
                .arts_list_window()
                .map_or(0, |(_, _, slide)| arts_list_window_x(slide) - LIST_RECT.0);
            glides.push(Glide::sliding(
                LIST_FRAME,
                glide_members(&list),
                SideSlide::new(
                    [LIST_FRAME[0], LIST_FRAME[0] + LIST_FRAME[2]],
                    dx,
                    LIST_OFFSCREEN_X - LIST_RECT.0,
                ),
            ));
        }
    }
    let mut sprites = item_window_sprites(w, rects, origin, scale);
    if !sprites.is_empty() {
        sprites.extend(text.item);
        // Under a sparring prompt the window's page count stands two rows
        // from its foot: the two are placed as neighbours.
        let screen = if battle_tutorial_stage_boxes(w, inputs.font).is_empty() {
            biu::ITEM_SCREEN
        } else {
            biu::PROMPTED_ITEM_SCREEN
        };
        glides.extend(biu::window_glides(
            screen,
            &crate::battle_item_window_slide(w),
            &sprites,
            origin,
            scale,
        ));
    }
    let mut sprites = spell_window_sprites(w, rects, origin, scale);
    if !sprites.is_empty() {
        sprites.extend(text.spell);
        glides.extend(biu::window_glides(
            biu::SPELL_SCREEN,
            &crate::battle_spell_window_slide(w),
            &sprites,
            origin,
            scale,
        ));
    }
    glides
}

/// The Triangle arts list's window frame where it stands this frame, empty
/// while it is down or its rows cannot be drawn.
fn arts_list_frame(
    world: &World,
    chrome: Option<&SaveMenuAtlasRects>,
    origin: (i32, i32),
    scale: u32,
) -> Vec<SpriteDraw> {
    match (chrome, world.arts_list_window()) {
        (Some(r), Some((_, _, slide))) if world.arts_list_rows().is_some() => {
            legaia_engine_ui::arts_input::arts_list_frame_draws(r, slide, origin, scale)
        }
        _ => Vec::new(),
    }
}

/// The item window's chrome and hand, empty while it is down.
fn item_window_sprites(
    w: &World,
    rects: &SaveMenuAtlasRects,
    origin: (i32, i32),
    scale: u32,
) -> Vec<SpriteDraw> {
    use legaia_engine_ui::battle_item_ui as biu;
    let Some(model) = legaia_engine_battle_hud::battle_item_menu_model(w) else {
        return Vec::new();
    };
    crate::with_battle_item_frame_at(&model, crate::battle_item_window_slide(w), |frame| {
        let bob = battle_list_hand_bob(w, biu::battle_item_hand_call(frame));
        biu::battle_item_window_sprites(rects, frame, origin, scale, bob)
    })
}

/// The magic window's chrome, tabs and hand, empty while it is down.
fn spell_window_sprites(
    w: &World,
    rects: &SaveMenuAtlasRects,
    origin: (i32, i32),
    scale: u32,
) -> Vec<SpriteDraw> {
    use legaia_engine_ui::battle_item_ui as biu;
    let Some(model) = legaia_engine_battle_hud::battle_spell_menu_model(w) else {
        return Vec::new();
    };
    crate::with_battle_spell_frame_at(&model, crate::battle_spell_window_slide(w), |frame| {
        let bob = battle_list_hand_bob(w, biu::battle_spell_hand_call(frame));
        biu::battle_spell_window_sprites(rects, frame, origin, scale, bob)
    })
}

/// The item and magic windows' text.
struct ListWindowText {
    item: Vec<TextDraw>,
    spell: Vec<TextDraw>,
}

fn list_window_text(
    w: &World,
    font: &legaia_font::Font,
    origin: (i32, i32),
    scale: u32,
) -> ListWindowText {
    use legaia_engine_ui::battle_item_ui as biu;
    let blink = crate::pause_screens::list_arrows_blink(Some(w));
    ListWindowText {
        item: legaia_engine_battle_hud::battle_item_menu_model(w).map_or_else(Vec::new, |m| {
            crate::with_battle_item_frame_at(&m, crate::battle_item_window_slide(w), |frame| {
                biu::battle_item_window_text(font, frame, blink, origin, scale)
            })
        }),
        spell: legaia_engine_battle_hud::battle_spell_menu_model(w).map_or_else(Vec::new, |m| {
            crate::with_battle_spell_frame_at(&m, crate::battle_spell_window_slide(w), |frame| {
                biu::battle_spell_window_text(font, frame, blink, origin, scale)
            })
        }),
    }
}

/// The battle overlay's text list, in surface pixels: in a battle the HUD
/// frame's text half, the encounter banner (`encounter_label`, a port
/// diagnostic shown only under `LEGAIA_DIAG_HUD`) and whichever player-driven
/// submenu owns the frame; in a Muscle Dome leg the HUD text and the command
/// chips' labels. Empty in every other mode.
///
/// The sparring tutorial's boxes are not here - their rects are in the
/// 320x240 stage, not surface pixels: [`battle_tutorial_stage_draws`].
pub fn battle_text_layer(
    inputs: &BattleScreenInputs<'_>,
    encounter_label: Option<&str>,
    surface_w: u32,
    surface_h: u32,
) -> BattleTextLayer {
    use legaia_engine_ui::text_draws_for;
    let w = inputs.world;
    let font = inputs.font;
    let keys = bh::battle_record_keys(w);
    let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(surface_w, surface_h);
    // Muscle Dome leg: the battle HUD's text half - the status plate and the
    // command cluster's labels - fed by the dome session's command flow.
    if w.mode == SceneMode::MuscleDome {
        if !dome_battle_chrome_up(w) {
            return BattleTextLayer::default();
        }
        let hud = battle_hud_frame_draws(inputs, surface_w, surface_h);
        let (mut out, mut runs) = hud_text(hud, &keys);
        command_chip_text(w, font, &keys, &mut out, &mut runs, origin, scale);
        out.extend(arts_list_caption_draws(w, font, origin, scale));
        return BattleTextLayer { texts: out, runs };
    }
    if w.mode != SceneMode::Battle {
        return BattleTextLayer::default();
    }
    // The retail party strip, the top-left plaque and the floating popups:
    // the HUD builder's text half (its sprites ride
    // `battle_sprite_layer`).
    let hud = battle_hud_frame_draws(inputs, surface_w, surface_h);
    let (mut out, mut runs) = hud_text(hud, &keys);

    // Encounter-transition banner: centred "ENCOUNTER!" over the formation
    // label. A port invention with no retail counterpart - retail's
    // Field -> Battle edge draws no banner - so it only appears under
    // `LEGAIA_DIAG_HUD` (`encounter_banner_enabled`).
    if let Some(label) = encounter_label.filter(|_| bh::encounter_banner_enabled()) {
        let head_w = font.layout_ascii("ENCOUNTER!").advance_x as i32;
        let pen = ((surface_w as i32 - head_w) / 2, surface_h as i32 / 4);
        out.extend(legaia_engine_ui::encounter_banner_draws_for(
            font, label, pen,
        ));
    }

    // Player-driven submenus (opened from the Arts / Magic / Item commands).
    // Each parks both the SM and the command session while open, so it takes
    // priority over the command menu. While an in-battle dialogue box owns
    // the frame (the tutorial text) the menus are hidden - retail shows no
    // command chrome under it.
    if bh::battle_box_up(w) {
        return BattleTextLayer { texts: out, runs };
    }
    // The Triangle list's rows, and with an entry open its help caption.
    // The rows outlive the entry while its window slides out.
    out.extend(arts_list_caption_draws(w, font, origin, scale));
    // The cluster a sub-draw step is sending off, under every surface.
    leaving_chip_text(w, font, &keys, &mut out, &mut runs, origin, scale);
    // So is a window: the magic window under its target steps, either
    // window under the cancel back to the ring.
    leaving_window_text(w, font, &keys, &mut out, &mut runs, origin, scale);
    if w.arts_input_view().is_some() {
        // Retail-model arts entry: the chips, bar and pennants are baked
        // art, drawn in the sprite layer by `arts_input_chrome_draws`; the
        // one line of text is the Triangle list's help caption. The
        // Begin | Reselect pick is the party's commit confirm (the
        // command-chip cluster), not a line of this screen.
        return BattleTextLayer { texts: out, runs };
    }
    if let Some(arts) = &w.battle.arts_menu {
        use legaia_engine_battle::battle_arts::ArtsPhase;
        let mut my = BATTLE_MENU_Y;
        match &arts.phase {
            ArtsPhase::Select { cursor } => {
                let header = format!("P{} - arts:", arts.actor + 1);
                out.extend(text_draws_for(
                    &font.layout_ascii(&header),
                    (BATTLE_MENU_X, my),
                    MENU_WHITE,
                ));
                my += 16;
                if arts.arts.is_empty() {
                    out.extend(text_draws_for(
                        &font.layout_ascii("  (no saved arts)"),
                        (BATTLE_MENU_X + 8, my),
                        MENU_DOWN,
                    ));
                }
                for (i, row) in arts.arts.iter().enumerate() {
                    let sel = i as u8 == *cursor;
                    let marker = if sel { ">" } else { " " };
                    let line = match (row.miracle, row.super_art) {
                        (Some(name), _) => {
                            format!("{} {} x{} *{}*", marker, row.name, row.hits(), name)
                        }
                        (None, Some(name)) => {
                            format!("{} {} x{} <{}>", marker, row.name, row.hits(), name)
                        }
                        (None, None) => format!("{} {} x{}", marker, row.name, row.hits()),
                    };
                    let color = if sel { MENU_WHITE } else { MENU_DIM };
                    out.extend(text_draws_for(
                        &font.layout_ascii(&line),
                        (BATTLE_MENU_X + 8, my),
                        color,
                    ));
                    my += 14;
                }
            }
            ArtsPhase::Targeting { picker, .. } => {
                out.extend(target_lines(w, font, picker, "art", my));
            }
            _ => {}
        }
    } else if let Some(spell) = &w.battle.spell_menu {
        use legaia_engine_battle::battle_magic::SpellPhase;
        match &spell.phase {
            SpellPhase::Select { .. } => {
                // Retail's magic window (state `0x46`): the windowed list,
                // description and `Lv` / `MP` tabs, not a text column. The
                // window chrome rides `battle_sprite_layer`.
                if let Some(model) = legaia_engine_battle_hud::battle_spell_menu_model(w) {
                    let drawn = crate::with_battle_spell_frame_at(
                        &model,
                        crate::battle_spell_window_slide(w),
                        |frame| {
                            legaia_engine_ui::battle_item_ui::battle_spell_window_text(
                                font,
                                frame,
                                crate::pause_screens::list_arrows_blink(Some(w)),
                                origin,
                                scale,
                            )
                        },
                    );
                    push_window_text(
                        &mut out,
                        &mut runs,
                        drawn,
                        (
                            &crate::battle_spell_window_slide(w),
                            SPELL_WINDOW_RECORDS,
                            &keys,
                        ),
                        origin,
                        scale,
                    );
                }
            }
            SpellPhase::Targeting { picker, .. } => {
                out.extend(target_lines(w, font, picker, "cast", BATTLE_MENU_Y));
            }
            SpellPhase::SweepConfirm { row, .. } => {
                use legaia_engine_battle::target_picker::CursorRow;
                use legaia_engine_ui::text_draws_for;
                // The `All` plaque covers the sweep when it is up.
                if bh::battle_target_select_plate(w).is_none() {
                    let line = match row {
                        CursorRow::Enemy => "cast -> all enemies",
                        CursorRow::Ally => "cast -> all allies",
                    };
                    out.extend(text_draws_for(
                        &font.layout_ascii(line),
                        (BATTLE_MENU_X, BATTLE_MENU_Y),
                        MENU_WHITE,
                    ));
                }
            }
            _ => {}
        }
    } else if w.battle.item_menu.is_some() {
        // Retail's item window (state 0x3C): the packet-pinned list +
        // description windows and the hand cursor. Text half
        // here; the window chrome + hand ride `battle_sprite_layer`.
        if let Some(model) = legaia_engine_battle_hud::battle_item_menu_model(w) {
            let drawn = crate::with_battle_item_frame_at(
                &model,
                crate::battle_item_window_slide(w),
                |frame| {
                    legaia_engine_ui::battle_item_ui::battle_item_window_text(
                        font,
                        frame,
                        crate::pause_screens::list_arrows_blink(Some(w)),
                        origin,
                        scale,
                    )
                },
            );
            push_window_text(
                &mut out,
                &mut runs,
                drawn,
                (
                    &crate::battle_item_window_slide(w),
                    ITEM_WINDOW_RECORDS,
                    &keys,
                ),
                origin,
                scale,
            );
        }
    } else if let Some(cmd) = &w.battle.command {
        use legaia_engine_battle_menus::battle_input::CommandPhase;
        match &cmd.phase {
            CommandPhase::RoundPrompt { .. }
            | CommandPhase::Menu { .. }
            | CommandPhase::AttackMode { .. }
            | CommandPhase::RunConfirm { .. }
            | CommandPhase::CommitConfirm { .. } => {
                // Retail's command surfaces are clusters of framed chips
                // around a D-pad glyph, not lists: the round-open
                // `Begin | Run` pair, the packet-pinned four-arm diamond and
                // the `Auto | Command` pair on the diamond's own arms. The
                // plates go out in `battle_sprite_layer`.
                command_chip_text(w, font, &keys, &mut out, &mut runs, origin, scale);
            }
            CommandPhase::Targeting { command, picker } => {
                out.extend(target_lines(
                    w,
                    font,
                    picker,
                    command.label(),
                    BATTLE_MENU_Y,
                ));
            }
            _ => {}
        }
    } else if bh::battle_commit_exit(w).is_some() {
        // The confirm's chips leaving the screen as the round starts.
        command_chip_text(w, font, &keys, &mut out, &mut runs, origin, scale);
    }
    BattleTextLayer { texts: out, runs }
}

/// The sparring tutorial's prompt rows and Koru's timed-fight strip, in
/// **stage** pixels (the caller scales them with the rest of its stage
/// text). `FUN_801F747C` measures the prompt and registers a text actor with
/// a full rect, so each is a sized window whose frame
/// [`battle_tutorial_chrome_draws`] draws. Every box of the on-screen group
/// draws: one retail hook dispatch registers all of its boxes at once.
///
/// Without the system-UI atlas (`has_chrome == false`) there is no frame and
/// no advance hand, so a waiting box keeps a plain confirm hint - a port
/// affordance with no retail counterpart.
pub fn battle_tutorial_stage_draws(
    world: &World,
    font: &legaia_font::Font,
    has_chrome: bool,
) -> Vec<TextDraw> {
    let mut out = Vec::new();
    for (rect, tbox) in battle_tutorial_stage_boxes(world, font) {
        out.extend(tutorial_box_text(font, rect, tbox, has_chrome));
    }
    out.extend(timed_fight_strip_text(world, font).unwrap_or_default());
    out
}

/// One tutorial box's rows, in stage pixels.
fn tutorial_box_text(
    font: &legaia_font::Font,
    rect: (i32, i32, i32, i32),
    tbox: &legaia_engine_battle_menus::battle_flow::ActiveTutorialBox,
    has_chrome: bool,
) -> Vec<TextDraw> {
    let mut out = legaia_engine_ui::battle_tutorial_text_draws_for(font, &tbox.text, rect);
    if tbox.waits_for_input && !has_chrome {
        let lines = tbox.text.lines().count() as i32;
        out.extend(legaia_engine_ui::text_draws_for(
            &font.layout_ascii(&legaia_engine_ui::prompt_words::prompt_words(
                "Cross=continue",
            )),
            (rect.0, rect.1 + lines * 14),
            MENU_DIM,
        ));
    }
    out
}

/// Koru's timed-fight strip's text, in stage pixels, while it is up.
fn timed_fight_strip_text(world: &World, font: &legaia_font::Font) -> Option<Vec<TextDraw>> {
    let strip = legaia_engine_world_views::timed_fight::timed_fight_strip(world)?;
    Some(legaia_engine_ui::timed_fight_strip_text_draws(
        font,
        &legaia_engine_ui::TimedFightStripView {
            label: &strip.label,
            pens: strip.pens,
            turns_left: strip.turns_left,
            hp_left: strip.hp_left,
        },
    ))
}

/// The post-battle report's windows this frame, with the stage transform:
/// the loss window when `legaia_engine_battle_hud::battle_defeat_banner` is
/// up, else the spoils report (`battle_spoils_banner`), else nothing.
fn with_battle_result_windows<T: Default>(
    world: &World,
    surface_w: u32,
    surface_h: u32,
    f: impl FnOnce(
        &[legaia_engine_ui::SpoilsWindow],
        Option<&legaia_engine_ui::BattleSpoilsView<'_>>,
        (i32, i32),
        u32,
    ) -> T,
) -> T {
    let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(surface_w, surface_h);
    if let Some(defeat) = legaia_engine_battle_hud::battle_defeat_banner(world) {
        let windows =
            legaia_engine_ui::battle_defeat_windows(defeat.line.as_deref(), defeat.slide_y);
        return f(&windows, None, origin, scale);
    }
    let Some(banner) = legaia_engine_battle_hud::battle_spoils_banner(world) else {
        return T::default();
    };
    let leader = legaia_engine_battle_hud::battle_spoils_leader(world);
    let view = legaia_engine_ui::BattleSpoilsView {
        xp: banner.xp,
        gold: banner.gold,
        level_ups: &banner.level_ups,
        drops: &banner.drops,
        leader: &leader,
        subject: banner.subject,
        slide: banner.slide,
        victory: world.tables.victory_text.as_ref(),
        figures: banner.figures,
    };
    let windows = legaia_engine_ui::battle_spoils_windows(&view);
    f(&windows, Some(&view), origin, scale)
}

/// The post-battle report's text, in surface pixels: the loss window's line
/// (screen element `0x42`) or the spoils report (level-ups, XP / gold, drops).
/// Empty when neither is up. A host gates it on its own frame owner (the
/// party-wipe hand-off draws nothing).
pub fn battle_result_text_draws(
    world: &World,
    font: &legaia_font::Font,
    surface_w: u32,
    surface_h: u32,
) -> Vec<TextDraw> {
    with_battle_result_windows(
        world,
        surface_w,
        surface_h,
        |windows, view, origin, scale| {
            let mut draws = match view {
                Some(view) => legaia_engine_ui::battle_spoils_draws_for(font, view, windows),
                None => legaia_engine_ui::battle_result_line_draws_for(font, windows),
            };
            legaia_engine_ui::scale_stage_text_draws(&mut draws, origin, scale);
            draws
        },
    )
}

/// The post-battle report's window chrome - the gold nine-slice over the blue
/// fill, one frame per window - in surface pixels. The loss window shares the
/// report frame.
pub fn battle_result_chrome_draws(
    world: &World,
    rects: &SaveMenuAtlasRects,
    surface_w: u32,
    surface_h: u32,
) -> Vec<SpriteDraw> {
    with_battle_result_windows(world, surface_w, surface_h, |windows, _, origin, scale| {
        windows
            .iter()
            .flat_map(|w| {
                legaia_engine_ui::menu_window_chrome_draws_for(rects, w.rect, origin, scale)
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Slot views keep the absolute actor-table index: every slot is
    /// projected, active or not, because the builder anchors rows and popups
    /// on the slice index.
    #[test]
    fn slot_views_keep_every_slot() {
        let hud = BattleHud::new();
        assert_eq!(battle_hud_slot_views(&hud).len(), hud.slots.len());
    }

    /// Outside battle, with no system-UI atlas, there is no banner frame to
    /// draw and no battle chrome either.
    #[test]
    fn no_chrome_outside_battle_without_an_atlas() {
        let world = World::new();
        let hud = BattleHud::new();
        let font = legaia_font::Font::placeholder();
        let inputs = BattleScreenInputs {
            world: &world,
            hud: &hud,
            font: &font,
            chrome: None,
            badges: None,
            solid_src: None,
        };
        assert!(battle_banner_message(&world, None).is_none());
        assert!(battle_sprite_layer(&inputs, 640, 480).sprites.is_empty());
    }

    /// No arts-input session and no Spirit turn: the entry chrome is down.
    #[test]
    fn arts_input_chrome_is_down_without_a_session() {
        let world = World::new();
        assert!(arts_input_chrome_draws(&world, None, (0, 0), 2).is_empty());
    }
}

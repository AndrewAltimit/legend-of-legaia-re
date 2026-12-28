//! Smaller field-side projections both play hosts used to carry a copy of:
//! the save-menu atlas' band table, the name-entry view, the field party HUD
//! readout, the field overlay's stage windows and the opening narration.

use legaia_engine_core::world::World;
use legaia_engine_menus::name_entry::NameEntry;
use legaia_engine_menus::save_menu_atlas::SaveMenuAtlas;
use legaia_engine_ui::battle_hud_chrome::BattleBadgeRects;
use legaia_engine_ui::{BattleHudDraws, NameEntryView, SaveMenuAtlasRects};
use legaia_engine_world_views::passive_hud::WorldPassiveHud;

/// The save-menu atlas' sprite rects, as the menus and the battle HUD name
/// them - one field per band of the built atlas.
pub fn save_menu_rects(a: &SaveMenuAtlas) -> SaveMenuAtlasRects {
    SaveMenuAtlasRects {
        class0_dark: Some(legaia_engine_ui::Class0SkinRects::from_cells(
            a.band_class0_dark(),
        )),
        panel_tl: a.band_panel_tl(),
        panel_tr: a.band_panel_tr(),
        panel_bl: a.band_panel_bl(),
        panel_br: a.band_panel_br(),
        panel_top: a.band_panel_top(),
        panel_bot: a.band_panel_bot(),
        panel_left: a.band_panel_left(),
        panel_right: a.band_panel_right(),
        slot1: a.band_slot1(),
        slot2: a.band_slot2(),
        cursor: a.band_cursor(),
        panel_interior: a.band_panel_interior(),
        panel_filigree: a.band_panel_filigree(),
        label_lv: a.band_label_lv(),
        label_hp: a.band_label_hp(),
        label_mp: a.band_label_mp(),
        icon_money: a.band_icon_money(),
        label_time: a.band_label_time(),
        label_coin: a.band_label_coin(),
        label_max_hp: a.band_label_max_hp(),
        label_max_mp: a.band_label_max_mp(),
        gauge_cap: a.band_gauge_cap(),
        gauge_trough: a.band_gauge_trough(),
        gauge_short: a.gauge_short(),
        gauge_box: a.band_gauge_box(),
        gauge_tip: a.band_gauge_tip(),
        gauge_digits: a.band_gauge_digits(),
        gauge_100: a.band_gauge_100(),
        gauge_fill: a.band_gauge_fill(),
        dialog_fill: a.band_dialog_fill(),
        icon_weapon: a.band_icon_weapon(),
        icon_helmet: a.band_icon_helmet(),
        icon_armor: a.band_icon_armor(),
        icon_boot: a.band_icon_boot(),
        icon_goods: a.band_icon_goods(),
        icon_worn: a.band_icon_worn(),
        pager_left: a.band_pager_left(),
        pager_right: a.band_pager_right(),
        tab_cap_l: a.band_tab_cap_l(),
        tab_body: a.band_tab_body(),
        tab_cap_r: a.band_tab_cap_r(),
        atr_icons: a.band_atr_icons(),
        load_empty_frame: Some(a.band_load_empty_frame()),
        load_used_frame: Some(a.band_load_used_frame()),
        save_icons: a.band_save_icons(),
        battle: Some(legaia_engine_ui::BattleChromeRects {
            panel_bg: a.band_battle_panel_bg(),
            plate_cap_l: a.band_battle_plate_cap_l(),
            plate_body: a.band_battle_plate_body(),
            plate_cap_r: a.band_battle_plate_cap_r(),
            separator: a.band_battle_separator(),
            digits: a.band_hud_digits(),
            ink_digits: a.band_hud_digits_by_ink(),
            cross_out: a.band_cross_out(),
            rot_stamp: a.band_rot_stamp(),
            curse_plate: a.band_curse_plate(),
        }),
    }
}

/// The battle HUD's badge cells in a built atlas. Which cells carry art is a
/// property of the bake (three status badges need the row-511 extension
/// palettes), so it travels with the atlas.
pub fn battle_badge_rects(a: &SaveMenuAtlas) -> BattleBadgeRects {
    BattleBadgeRects {
        status: a.band_status_badges(),
        element: a.band_element_badges(),
    }
}

/// Project the live name-entry session onto the renderer-agnostic view the
/// `engine-ui` builders consume: the grid / control cursor split
/// (`NameEntry::cursor_cells`) and the caret blink on `frame`, the play
/// counter (`World::play_vsync_counter`, `name_entry::caret_on`).
pub fn name_entry_view<'a>(
    entry: &'a NameEntry,
    frame: u64,
    prompts: Option<&'a legaia_ui_formats::name_entry_prompts::NameEntryPrompts>,
) -> NameEntryView<'a> {
    use legaia_engine_menus::name_entry::caret_on;
    let (grid_cursor, control_cursor) = entry.cursor_cells();
    NameEntryView {
        grid: &entry.grid,
        name: &entry.name,
        default_name: &entry.default_name,
        grid_cursor,
        control_cursor,
        confirming: entry.confirm_shape,
        confirm_yes: entry.confirm_yes,
        caret_on: caret_on(frame),
        prompts,
        char_index: entry.char_index,
        line: entry.line as u8,
        hand_bob: (0, 0),
        slide_y: entry.slide.offset_y(),
    }
}

/// The name entry hand's idle bob this frame: its mode-`1` call
/// ([`legaia_engine_ui::name_entry_hand_call`]) steps kind `0`'s shared
/// timer (`World::pause_hand_bob`), so a moved hand starts its bob over and
/// a standing one runs on. `(0, 0)` with no hand.
pub fn name_entry_hand_bob(world: &World, view: &NameEntryView<'_>) -> (i32, i32) {
    let Some((x, y)) = legaia_engine_ui::name_entry_hand_call(view) else {
        return (0, 0);
    };
    world
        .pause_hand_bob(&[legaia_engine_dialog::cursor_sprite::HandCall {
            x: x as i16,
            y: y as i16,
            mode: 1,
        }])
        .unwrap_or((0, 0))
}

/// Atlas sources the field party HUD samples, held by the host.
#[derive(Clone, Copy, Default)]
pub struct FieldHudSources<'a> {
    /// The system-UI chrome rects (`LV` / `HP` / `MP` cells, numerals).
    pub chrome: Option<&'a SaveMenuAtlasRects>,
    /// A fully-opaque texel inside the chrome atlas, for the translucent
    /// plate (`atlas_opaque_texel`).
    pub scrim_src: Option<(u32, u32, u32, u32)>,
    /// The font atlas' solid-white texel (`font_solid_src`).
    pub solid_src: Option<(u32, u32, u32, u32)>,
}

/// The field party HUD's two draw halves for this frame, in surface pixels,
/// at the kernel's row `y` (`HudDecision::Draw { y }` - the host asks its
/// suppress gate and its HUD kernel first).
pub fn field_party_hud_draws(
    world: &World,
    font: &legaia_font::Font,
    sources: FieldHudSources<'_>,
    y: i16,
    surface_w: u32,
    surface_h: u32,
) -> BattleHudDraws {
    use legaia_engine_ui::field_party_hud as fp;
    let rows = legaia_engine_world_views::world_map_panel_host::field_party_hud_members(world);
    let members: Vec<fp::FieldHudMember<'_>> = rows
        .iter()
        .map(|m| fp::FieldHudMember {
            name: &m.name,
            level: m.level,
            hp: m.hp,
            hp_max: m.hp_max,
            mp: m.mp,
            mp_max: m.mp_max,
            status: m.status,
        })
        .collect();
    let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(surface_w, surface_h);
    fp::field_party_hud_draws_for(
        font,
        &fp::FieldPartyHudFrame {
            members: &members,
            y: i32::from(y),
            chrome: sources.chrome,
            scrim_src: sources.scrim_src,
            solid_src: sources.solid_src,
            origin,
            scale: scale as i32,
        },
    )
}

/// The field overlay's **passive-ability badge column** (`FUN_801d095c`):
/// the icons floated over the player's head while an accessory passive is
/// active, seated through the host's view-projection `vp` (column-major,
/// mapping onto the 320x240 stage). Empty while no passive is active or the
/// anchor does not project.
///
/// `World` answers the three head-relative world points
/// (`WorldPassiveHud::passive_hud_points`, lifted by fractions of the player's `+0x72`)
/// and the icon list for a resolved anchor (`WorldPassiveHud::passive_hud_icons`); the
/// projection between them is this function, so both play hosts seat the
/// column the same way. Retail takes the anchor's **X from the first**
/// projected point and its **Y from the third** - a mixed pair, not one
/// point's.
///
/// The caller still owns the suppress gate: the column answers the party
/// readout's `_DAT_8007B868` suppression, which each host asks with its own
/// screen terms.
pub fn passive_hud_icons(
    world: &World,
    vp: &[f32; 16],
) -> Vec<legaia_engine_field::field_passive_hud::HudIcon> {
    if !world.passive_hud_active() {
        return Vec::new();
    }
    let Some(points) = world.passive_hud_points() else {
        return Vec::new();
    };
    let project = |p: [f32; 3]| -> Option<(i32, i32)> {
        let v = [p[0], p[1], p[2], 1.0];
        let mut clip = [0.0f32; 4];
        for (i, c) in clip.iter_mut().enumerate() {
            *c = (0..4).map(|j| vp[j * 4 + i] * v[j]).sum();
        }
        if clip[3] <= 0.01 {
            return None;
        }
        Some((
            ((clip[0] / clip[3] * 0.5 + 0.5) * 320.0) as i32,
            ((0.5 - clip[1] / clip[3] * 0.5) * 240.0) as i32,
        ))
    };
    let (Some(first), Some(third)) = (project(points[0]), project(points[2])) else {
        return Vec::new();
    };
    world.passive_hud_icons((first.0, third.1))
}

/// The badge column's icons as surface-pixel text draws, through the stage
/// transform `(stage_origin, stage_scale)`.
///
/// Each icon is its record's cell off the system-UI sheet (`FUN_8002C488`,
/// codes `0x47..=0x4D`), which the menu font carries as a sprite cell; a font
/// with no cells attached draws a gold `*` in its place. No two icons of
/// one column overlap.
pub fn passive_hud_text_draws(
    font: &legaia_font::Font,
    icons: &[legaia_engine_field::field_passive_hud::HudIcon],
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<legaia_engine_ui::TextDraw> {
    use legaia_engine_field::field_passive_hud::icon::STACK_A;
    use legaia_font::sprite_cell_ids::FIELD_BADGE;
    let mut out = Vec::new();
    for i in icons {
        let cell =
            i.id.checked_sub(STACK_A)
                .and_then(|n| font.sprite_cell(FIELD_BADGE + u16::from(n)));
        let mut draws = match cell {
            Some(c) => vec![legaia_engine_ui::TextDraw {
                dst: (i.x, i.y, c.w, c.h),
                src: (c.atlas_x, c.atlas_y, c.w, c.h),
                color: [1.0; 4],
            }],
            None => legaia_engine_ui::text_draws_for(
                &font.layout_ascii("*"),
                (i.x, i.y),
                legaia_engine_ui::MENU_TEXT_GOLD,
            ),
        };
        legaia_engine_ui::scale_stage_text_draws(&mut draws, stage_origin, stage_scale);
        out.extend(draws);
    }
    out
}

/// Whether this tick runs the player's tick `FUN_801D1344`, which calls the
/// readout's routine (`jal 0x801D0D38` at `0x801D1660`): once a game frame,
/// not once a vsync.
fn hud_pass(world: &World) -> bool {
    world.clock.game_tick_fired || !world.clock.game_tick_live
}

/// The field party HUD's rearm terms for this frame, the first half of its
/// per-frame step on both play hosts.
///
/// A scene change is retail's rearm condition (its own arm includes "the
/// staged scene load is still pending"): without it the stationary compare
/// would run against the previous scene's coordinates and pop the readout up
/// mid-transition. `scene_latch` is the host's record of the scene the HUD
/// last ran in. Then retail's player-engaged term: a script or conversation
/// that holds the player restarts the idle countdown every game frame, read a
/// frame late, the order retail's actor lists run in
/// (`FieldPartyHud::rearm_term`). Last the warp words: the post-load hold a
/// scene entry or a battle return leaves, and a running kind-0 warp, hold the
/// countdown at its start on the frame they read
/// (`world_map_panel_host::field_hud_warp_rearm`).
pub fn field_party_hud_rearm(
    hud: &mut legaia_engine_field::world_map_panel_host::FieldPartyHud,
    scene_latch: &mut Option<String>,
    host: &legaia_engine_scene_host::scene_host::SceneHost,
) {
    let scene = host.scene.as_ref().map(|s| s.name.clone());
    if scene != *scene_latch {
        *scene_latch = scene;
        hud.rearm();
    }
    if !hud_pass(&host.world) {
        return;
    }
    let held = legaia_engine_world_views::world_map_panel_host::field_hud_rearm_held(&host.world);
    if hud.rearm_term(held) {
        hud.rearm();
    }
    if legaia_engine_world_views::world_map_panel_host::field_hud_warp_rearm(&host.world) {
        hud.rearm();
    }
    // The system lock `_DAT_1F800394 & 0x400`, the arm's second term
    // (`andi v0,a0,0x400` / `bne` at `0x801D0DE0..0x801D0DE4`).
    if host.world.flags.story_flags
        & legaia_engine_field::world_map_panel_host::HUD_SCRATCH_REARM_BIT
        != 0
    {
        hud.rearm();
    }
}

/// One frame of the field party HUD's decision kernel, the second half of
/// its per-frame step on both play hosts: the Field HP Display option
/// (`_DAT_800845C4`, not a camera mode), the suppress mask over the **packed**
/// d-pad of the word the world was handed this tick (`World::input` - not a
/// host's held keys, which would keep the HUD hidden while the world itself
/// was fed a neutral pad), the player's position for the stationary compare,
/// and the host's `suppressed` answer and projected stage `y`. A live
/// countdown clock takes the projection's place: its actor on the list forces
/// the low row (`0x801D0F28..0x801D0F58`), clear of the clock.
///
/// The countdown loses the frame step on the vsync a game frame runs
/// (`lbu 0x1F800393`) and stands on the others, so it runs out on a pass and
/// the readout is in that pass's picture. A `suppressed` answer is the host's
/// own and takes effect on any vsync.
pub fn field_party_hud_tick(
    hud: &mut legaia_engine_field::world_map_panel_host::FieldPartyHud,
    world: &World,
    suppressed: bool,
    projected_y: Option<i16>,
) {
    if !suppressed && !hud_pass(world) && hud.decision().is_some() {
        return;
    }
    let delta = if world.clock.game_tick_live {
        i16::from(world.clock.frame_step.clamp(1, 4))
    } else {
        1
    };
    let projected_y = projected_y.filter(|_| world.battle.escape_timer_actor.is_none());
    let view_mode = legaia_engine_world_views::world_map_panel_host::field_hud_view_mode(world);
    let pad = legaia_engine_field::world_map_panel_host::packed_pad(world.input.pad());
    // Retail's routine runs ahead of the pad controller and the records, so
    // it compares where the frame found the player.
    let player_pos = world.locomotion.player_pos_at_readout.or_else(|| {
        world
            .player_actor_slot
            .map(usize::from)
            .and_then(|s| world.actors.get(s))
            .map(|a| (a.move_state.world_x, a.move_state.world_z))
    });
    hud.tick_marked(
        suppressed,
        view_mode,
        pad,
        player_pos,
        delta,
        projected_y,
        world.encounters.hud_short_idle_raises,
        legaia_engine_world_views::world_map_panel_host::field_hud_resident(world),
        world.flags.story_flags,
    );
}

/// Hand the world what the field party HUD decided this frame, for the
/// frame-cost model ([`World::note_field_hud_drawn`]): the panel is built
/// when the kernel's decision is `Draw` and the host's suppress answer is
/// down. Both play hosts call it after [`field_party_hud_tick`].
pub fn field_party_hud_note_cost(
    hud: &legaia_engine_field::world_map_panel_host::FieldPartyHud,
    world: &mut World,
    suppressed: bool,
) {
    world.note_field_hud_drawn(
        !suppressed
            && matches!(
                hud.decision(),
                Some(legaia_engine_field::world_map_panel_actors::HudDecision::Draw { .. })
            ),
    );
}

/// The field overlay's own stage windows that ride the shop-family overlay
/// group, in the retail 320x240 stage: the end-of-game records screen at the
/// engine's pen (op-`0x49` sub-op `0xC`, handler slot `0x33`,
/// `FUN_801EDF00`). The floor picker and the code lock are submode panels
/// ([`crate::submode_panel_draws`]). A host scales the result with its stage
/// transform.
pub fn field_window_stage_draws(
    host: &legaia_engine_scene_host::scene_host::SceneHost,
    font: &legaia_font::Font,
) -> Vec<legaia_engine_ui::TextDraw> {
    let mut stage = Vec::new();
    if let Some(pen) = host.world.soft_reset_records_pen() {
        stage.extend(crate::dev_menu::records_draws_for_world(
            &host.world,
            font,
            pen,
        ));
    }
    stage
}

/// The atlas icons of [`field_window_stage_draws`]' records screen, in surface
/// pixels.
pub fn field_window_sprites(
    world: &World,
    chrome: Option<&SaveMenuAtlasRects>,
    surface_w: u32,
    surface_h: u32,
) -> Vec<legaia_engine_ui::SpriteDraw> {
    let (Some(pen), Some(rects)) = (world.soft_reset_records_pen(), chrome) else {
        return Vec::new();
    };
    let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(surface_w, surface_h);
    crate::dev_menu::records_sprites_for_world(world, rects, pen, origin, scale)
}

/// The clock of a scripted countdown (field-VM op `4C D3`: `chitei2`'s
/// 40-second escape, the Floating Castle's `taiku` runs), in surface pixels.
/// Empty with no countdown armed, on the passes its tick sits out (a
/// conversation, a warp, the pad hold after a landing), while the field
/// overlay that draws it is not resident (a battle, the battle intro, the
/// map display) and under a host's own full-frame panel (`panel_owns_frame`:
/// the pause menu, a movie), when the field's actor walk does not run.
///
/// Both hosts append it to the party readout, so the widescreen UI layout
/// places the two with one rule set.
pub fn countdown_clock_draws(
    world: &World,
    font: &legaia_font::Font,
    chrome: Option<&SaveMenuAtlasRects>,
    panel_owns_frame: bool,
    surface_w: u32,
    surface_h: u32,
) -> BattleHudDraws {
    use legaia_engine_field::escape_timer::COUNTDOWN_HUD_POS;
    let Some((minutes, seconds, hundredths, ink)) = world.battle.escape_timer_hud else {
        return BattleHudDraws::default();
    };
    if panel_owns_frame
        || !legaia_engine_world_views::world_map_panel_host::field_hud_resident(world)
    {
        return BattleHudDraws::default();
    }
    let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(surface_w, surface_h);
    let (x, y) = COUNTDOWN_HUD_POS;
    legaia_engine_ui::countdown_clock::countdown_clock_draws_for(
        font,
        chrome,
        (minutes, seconds, hundredths),
        (i32::from(x), i32::from(y)),
        ink as u8,
        origin,
        scale,
    )
}

/// The opening cutscene's narration in the retail 320x240 stage: the
/// bottom-up subtitle crawl (`FUN_80037174` - every slot's line centred at
/// its current window Y), through `engine-ui::cutscene_text_stage_draws`.
/// Empty when no crawl is up. A host scales the result with its stage
/// transform. A title card is the dialog pager's box and draws with the
/// reading box ([`crate::dialog_screens::dialog_snapshot`]).
///
/// The crawl is cropped to the roller's clip window row by row, as the
/// `DR_AREA` pair the roller links after its lines does: a line entering at
/// the window's foot or leaving at its head shows the part inside. The
/// window is the one the screen shows (`stage_clip_window`): the area skips
/// the draw offset the glyphs take. It draws
/// in the dialogue white (ink 7, `(206, 206, 206)`), the colour a retail
/// film of `opdeene`'s first crawl reads off every glyph.
// REF: FUN_80037174
pub fn cutscene_narration_stage_draws(
    world: &World,
    font: &legaia_font::Font,
) -> Vec<legaia_engine_ui::TextDraw> {
    let mut out = Vec::new();
    if let Some(n) = world.cutscene.narration.as_ref() {
        let lines = n.all_lines();
        let crawl: Vec<(&str, i32)> = lines.iter().map(|l| (l.text, l.y)).collect();
        let (top, bottom) = n.stage_clip_window();
        out.extend(
            legaia_engine_ui::cutscene_text_stage_draws(
                font,
                &crawl,
                legaia_engine_ui::MENU_TEXT_WHITE,
            )
            .into_iter()
            .filter_map(|d| legaia_engine_ui::crop_rows(d, top, bottom + 1)),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_field::cutscene_narration::CutsceneNarration;

    /// The first page enters at the window's foot a row at a time: the
    /// glyph quads are cut at the clip window's bottom (`187` on screen under
    /// the scene reset's seed), not dropped until the whole row fits.
    #[test]
    fn the_crawl_is_cut_at_the_clip_window() {
        let font = legaia_font::Font::placeholder();
        let mut world = World::new();
        let mut n = CutsceneNarration::new(vec!["abc".to_string(), "def".to_string()]);
        // The first pass admits page 0 at y = 192, below the window; climb
        // it until its row reaches the window's foot.
        let (top, bottom) = n.stage_clip_window();
        assert_eq!((top, bottom), (64, 187));
        for _ in 0..200 {
            n.tick(1);
            if n.all_lines().first().is_some_and(|l| l.y <= bottom - 2) {
                break;
            }
        }
        let y = n.all_lines()[0].y;
        assert!(y <= bottom && y + 16 > bottom, "the row straddles the foot");
        assert!(n.visible_lines().is_empty());
        world.cutscene.narration = Some(n);
        let draws = cutscene_narration_stage_draws(&world, &font);
        assert!(!draws.is_empty(), "the part inside the window draws");
        for d in &draws {
            assert!(d.dst.1 >= top && d.dst.1 + d.dst.3 as i32 <= bottom + 1);
            assert_eq!(d.color, legaia_engine_ui::MENU_TEXT_WHITE);
        }
    }

    /// The readout compares where the frame found the player, so a move a
    /// record makes later in the frame restarts the countdown a frame on.
    #[test]
    fn the_readout_sees_a_records_move_one_frame_late() {
        use legaia_engine_field::world_map_panel_actors::HudDecision;
        use legaia_engine_field::world_map_panel_host::FieldPartyHud;
        let ticks_to_show = |late: bool| {
            let mut world = World::new();
            world.install_field_player(0);
            let slot = usize::from(world.player_actor_slot.unwrap());
            let mut hud = FieldPartyHud::default();
            let mut at = 0i16;
            for i in 0..400 {
                if i < 10 {
                    if late {
                        world.locomotion.player_pos_at_readout = Some((at, 0));
                    }
                    at += 8;
                    world.actors[slot].move_state.world_x = at;
                } else if late {
                    world.locomotion.player_pos_at_readout = Some((at, 0));
                }
                field_party_hud_tick(&mut hud, &world, false, None);
                if i >= 10 && matches!(hud.decision(), Some(HudDecision::Draw { .. })) {
                    return i;
                }
            }
            panic!("the readout never came up");
        };
        assert_eq!(ticks_to_show(true), ticks_to_show(false) + 1);
    }
}

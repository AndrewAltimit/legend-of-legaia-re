//! The battle value readout's layout (damage / heal numerals and the combo
//! cluster) for one frame, shared by both play hosts.
//!
//! Each host keeps only its own camera and its answer to "is the battle
//! effect atlas resident"; the layout and both emits (retail-art prims, or
//! the font fallback before the atlas exists) are the functions here, so
//! the two cannot seat or draw the same number differently.

use legaia_engine_battle::battle_hud_state::BattleHud;
use legaia_engine_battle_vm::battle_value_readout as vr;
use legaia_engine_core::world::World;
use legaia_engine_mode::mode::SceneMode;

/// One frame's readout: the combo cluster, and one run of digit cells per live
/// struck actor.
pub type ValueReadoutLayout = (Option<vr::ComboCluster>, Vec<ValueRun>);

/// One numeral's digit cells, and whether it is the heal-numeral
/// enhancement's restore figure.
///
/// Retail throws no numeral for a restore (its applier and healing modules
/// push nothing onto the ring), so a heal run exists only under
/// `WorldToggles::heal_numerals`. Drawn in the damage sheet's own gold it
/// read as a hit, so the enhancement draws it under
/// [`legaia_engine_ui::battle_numerals::HEAL_READOUT_COLOUR`]. With the
/// enhancement off no run is a heal, so the faithful mode draws every
/// numeral, the fatal-decision heal's included, in the sheet's colours.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueRun {
    pub cells: Vec<vr::ValueCell>,
    pub heal: bool,
}

/// The readout's layout this frame, seated through `vp` (the host's battle
/// camera, without the actor stage's world scale) at `world_scale`. `None`
/// outside battle and with nothing to say.
///
/// The combo counter cluster is the `HIT` / `TOTAL` / `DAMAGE` word cells and
/// the value digits, off the same sheet, on the seats the steal-banner and
/// tail-fire display lists pin, sliding in with placement record 80's glide
/// (`vr::combo_slide`).
///
/// Every live ring entry contributes a run, several on one actor among them.
/// Retail's renderer `FUN_801DF6B8` walks all eight ring slots from the
/// write cursor (`0x801DF700..0x801DF714`, closing at `0x801DFDB8`) and draws
/// each non-zero value on its own timer, so a combo's numerals stand stacked
/// up the struck actor, each risen by its own age: a `--popup-trace`
/// recording of Mush Mush's four-hit Running Kick on Gala draws four
/// numerals at once (timers `576`, `448`, `320`, `64`). The runs go out in
/// the ring's order, oldest first: each `AddPrim` prepends to bucket `1`, so
/// retail draws the newest first and the oldest over it, which the screen
/// list's descending tie order reproduces
/// ([`BattleHud::popups_in_ring_order`]). Status applications have no
/// numeral on the sheet.
///
/// Each run is seated the way retail's renderer `FUN_801DF6B8` seats it: a
/// view-space square over the struck actor's display trio, rising and growing
/// with the ring timer (`legaia_engine_ui::battle_numerals::popup_value_cells`
/// scales the anchor and keeps the square's half-extent in view units, as
/// retail's projection does). An actor with no display trio, or a popup past
/// its live window, contributes no run.
///
/// `gte` is the frame's battle matrix where the host projects as the console
/// does (PSX mode; [`legaia_engine_ui::battle_numerals::popup_square_gte`]),
/// `None` for the float projection.
///
/// `side` is how many stage pixels the picture shows past each side of the
/// stage under a widened layout (`ui_layout::LayoutFrame::side_room`; `0` at
/// 4:3): the cluster slides in from that far out ([`widened_slide`]).
pub fn battle_value_readout_layout(
    world: &World,
    hud: &BattleHud,
    vp: &[f32; 16],
    world_scale: f32,
    gte: Option<&legaia_render_kernels::gte::FieldGteView>,
    side: i32,
) -> Option<ValueReadoutLayout> {
    // The anchor rides its body on the drawn phase
    // (`World::battle_draw_readout_trio`, the smooth battle camera's frame;
    // the live trio off), so a numeral keeps the place over the drawn body
    // it holds over the live one.
    battle_value_readout_layout_with(world, hud, vp, world_scale, gte, side, |slot| {
        world.battle_draw_readout_trio(usize::from(slot))
    })
}

/// [`battle_value_readout_layout`] with the anchor trio of each struck slot
/// taken from `trio_of` - the capture harness's seam for a popup it rewinds.
pub fn battle_value_readout_layout_with(
    world: &World,
    hud: &BattleHud,
    vp: &[f32; 16],
    world_scale: f32,
    gte: Option<&legaia_render_kernels::gte::FieldGteView>,
    side: i32,
    trio_of: impl Fn(u8) -> Option<[f32; 3]>,
) -> Option<ValueReadoutLayout> {
    if world.mode != SceneMode::Battle {
        return None;
    }
    let multi = hud.multi_readout.as_ref().filter(|m| m.open);
    if hud.popups.is_empty() && hud.combo.is_none() && multi.is_none() {
        return None;
    }
    let words = &world.toggles.region_rules.combo_labels;
    let cluster = match multi {
        Some(m) => Some(vr::multi_row_cluster_in(
            words,
            &m.values(),
            widened_slide(m.slide(), side),
        )),
        None => hud.combo.as_ref().filter(|c| !c.hidden).map(|c| {
            vr::combo_cluster_in(
                words,
                c.style,
                c.hits,
                c.total,
                widened_slide(c.slide(), side),
            )
        }),
    };
    let heal_tint = world.toggles.heal_numerals;
    let mut runs = Vec::new();
    // The numeral renderer `FUN_801DF6B8` is a pass of the draw tick's
    // preamble, which runs only while the battle is live
    // (`DAT_8007BD71 == 0xFF`, `0x80048114..0x80048138`): once the end
    // signal is up no numeral draws, whatever its timer.
    let numerals_drawn = world.battle.end.is_none();
    for p in hud
        .popups_in_ring_order()
        .into_iter()
        .filter(|p| numerals_drawn && p.status.is_none())
    {
        // The timer the renderer's last draw stepped, once a battle frame
        // (`DamagePopup::step_timer`); a numeral no draw has reached yet
        // stands nowhere.
        let Some((age, step)) = p.drawn_age() else {
            continue;
        };
        let Some(trio) = trio_of(p.slot) else {
            continue;
        };
        // A numeral climbs and grows its timer's step once a battle frame
        // (`FUN_801DF6B8`). Under the smooth battle camera the climb into
        // this draw is carried back on the drawn phase
        // (`World::battle_draw_lag`, zero off), so the numeral rises and
        // grows with the bodies and the camera rather than in stairs; a
        // numeral on its first draw has no climb and stands where it spawned.
        // On the frame that brings it onto the resting row it moves on a
        // straight line there (`popup_value_cells_drawn`).
        let lag = world.battle_draw_lag();
        let live = world
            .battle_readout_trio(usize::from(p.slot))
            .unwrap_or(trio);
        let ends = if lag > 0.0 {
            [
                std::array::from_fn(|k| live[k] + (trio[k] - live[k]) / lag),
                live,
            ]
        } else {
            [trio; 2]
        };
        let cells = legaia_engine_ui::battle_numerals::popup_value_cells_drawn(
            vp,
            world_scale,
            trio,
            ends,
            p.amount,
            age,
            step,
            p.rise_step,
            lag,
            gte,
        );
        if !cells.is_empty() {
            runs.push(ValueRun {
                cells,
                heal: heal_tint && p.is_heal,
            });
        }
    }
    Some((cluster, runs))
}

/// The hit counter's slide on a picture showing `side` stage pixels past each
/// side of the stage: its seat (`x = 328`, or the left rows' mirror) stands
/// past the picture's edge, as every battle HUD piece's does
/// (`legaia_engine_ui::ui_layout::SideSlide`).
fn widened_slide(slide: i32, side: i32) -> i32 {
    let rest = [vr::COMBO_ANCHOR_REST_X, vr::COMBO_VALUE_RIGHT_X];
    legaia_engine_ui::ui_layout::SideSlide::new(rest, slide, vr::COMBO_SLIDE_IN_X)
        .map_or(slide, |s| s.widened_dx(side))
}

/// The layout as retail's own 24x24 numeral cells off the resident battle
/// effect atlas: the combo cluster, then every digit run, through
/// `legaia_engine_ui::battle_numerals` at the readout's ordering-table
/// index. A host calls this only while the battle VRAM holding the sheet is
/// resident, and [`value_readout_fallback_draws`] otherwise - never both, or
/// every number draws twice.
pub fn value_readout_prims(
    layout: &ValueReadoutLayout,
) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
    use legaia_engine_ui::battle_numerals as bn;
    let (cluster, runs) = layout;
    let mut out = Vec::new();
    if let Some(c) = cluster.as_ref() {
        out.extend(bn::combo_cluster_prims(c, bn::COMBO_OT));
    }
    for run in runs {
        let colour = if run.heal {
            bn::HEAL_READOUT_COLOUR
        } else {
            bn::READOUT_COLOUR
        };
        out.extend(bn::digit_run_prims_coloured(
            &run.cells,
            bn::POPUP_OT,
            colour,
        ));
    }
    out
}

/// The layout as **font text** for the frames before the battle VRAM
/// exists, on the stage transform `origin` / `scale` the rest of the battle
/// chrome uses: the combo cluster's words and digits, then each run's digits
/// in `VALUE_READOUT_FALLBACK_COLOR` (a heal run in
/// `HEAL_READOUT_FALLBACK_COLOR`).
pub fn value_readout_fallback_draws(
    font: &legaia_font::Font,
    layout: &ValueReadoutLayout,
    origin: (i32, i32),
    scale: u32,
) -> Vec<legaia_engine_ui::TextDraw> {
    use legaia_engine_ui as ui;
    let view = |k: &vr::ValueCell| ui::ValueCellView {
        digit: k.digit,
        x: k.x,
        y: k.y,
        w: k.w,
        h: k.h,
    };
    let (cluster, runs) = layout;
    let mut out = Vec::new();
    if let Some(c) = cluster.as_ref() {
        let labels: Vec<ui::ComboLabelView<'_>> = c
            .labels
            .iter()
            .map(|l| ui::ComboLabelView {
                word: l.word,
                x: l.x,
                y: l.y,
            })
            .collect();
        let cells: Vec<ui::ValueCellView> = c.cells.iter().map(view).collect();
        out.extend(ui::battle_combo_cluster_draws_for(
            font, &labels, &cells, origin, scale,
        ));
    }
    for run in runs {
        let cells: Vec<ui::ValueCellView> = run.cells.iter().map(view).collect();
        let colour = if run.heal {
            ui::HEAL_READOUT_FALLBACK_COLOR
        } else {
            ui::VALUE_READOUT_FALLBACK_COLOR
        };
        out.extend(ui::battle_value_readout_draws_for(
            font, &cells, colour, origin, scale,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_ui::battle_numerals as bn;
    use legaia_render_kernels::screen_prim::ScreenPrim;

    /// The far-depth camera `battle_numerals`' own popup test lays out on.
    fn far_vp() -> [f32; 16] {
        let mut vp = [0.0f32; 16];
        vp[0] = 4.096;
        vp[5] = 4.096;
        vp[10] = 4.096;
        vp[15] = 4096.0;
        vp
    }

    /// A restore's numeral and a hit's, both drawn once.
    fn heal_and_hit(heal_numerals: bool) -> ValueReadoutLayout {
        let mut world = World::new();
        world.mode = SceneMode::Battle;
        world.toggles.heal_numerals = heal_numerals;
        let mut hud = BattleHud::new();
        hud.push_heal(0, 200);
        hud.push_damage(3, 326);
        hud.tick_frame(Some(2));
        battle_value_readout_layout_with(&world, &hud, &far_vp(), 1.0, None, 0, |_| Some([0.0; 3]))
            .expect("two live numerals")
    }

    fn colours(layout: &ValueReadoutLayout) -> Vec<u32> {
        value_readout_prims(layout)
            .iter()
            .map(|p| match p {
                ScreenPrim::Textured(q) => q.color,
                _ => panic!("the readout is textured quads"),
            })
            .collect()
    }

    #[test]
    fn the_heal_numeral_enhancement_draws_its_restore_green() {
        let layout = heal_and_hit(true);
        let heal: Vec<bool> = layout.1.iter().map(|r| r.heal).collect();
        assert_eq!(heal.iter().filter(|h| **h).count(), 1, "{heal:?}");
        let cols = colours(&layout);
        assert_eq!(
            cols.iter()
                .filter(|c| **c == bn::HEAL_READOUT_COLOUR)
                .count(),
            3,
            "the restore's three digits"
        );
        assert_eq!(
            cols.iter().filter(|c| **c == bn::READOUT_COLOUR).count(),
            3,
            "the hit's three digits stay gold"
        );
    }

    #[test]
    fn the_faithful_mode_draws_every_numeral_in_the_sheets_colours() {
        // Off, the only heal numerals left are retail's own pushes (the
        // fatal-decision heal), which retail draws off the same sheet.
        let layout = heal_and_hit(false);
        assert!(layout.1.iter().all(|r| !r.heal));
        assert!(colours(&layout).iter().all(|c| *c == bn::READOUT_COLOUR));
    }
}

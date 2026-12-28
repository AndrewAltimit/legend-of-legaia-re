//! Every decided default in `docs/subsystems/engine/decided-defaults.md`
//! holds on `WorldToggles::new()`.
//!
//! The page lists the toggles whose default was chosen by measurement (the
//! film sets, the stills, the cutscene films), each with its reason. A commit
//! that flips one of them fails here with the row's reason in the message, so
//! the flip is caught at commit time rather than at the wave's end gate. A
//! deliberate flip changes the row in the same commit.

use legaia_engine_core::world::WorldToggles;

const PAGE: &str = include_str!("../../../docs/subsystems/engine/decided-defaults.md");
const PAGE_PATH: &str = "docs/subsystems/engine/decided-defaults.md";

/// The value of each decided toggle on `t`, by the name the page's first
/// column gives it.
fn decided(t: &WorldToggles) -> Vec<(&'static str, bool)> {
    vec![
        // Battle frame cost.
        ("battle_grounded_frame_cost", t.battle_grounded_frame_cost),
        ("battle_derived_frame_cost", t.battle_derived_frame_cost),
        ("battle_leaf_regrounded", t.battle_leaf_regrounded),
        ("battle_leaf_hud", t.battle_leaf_hud),
        ("battle_leaf_part_walk", t.battle_leaf_part_walk),
        ("battle_leaf_bank2", t.battle_leaf_bank2),
        ("battle_leaf_paths", t.battle_leaf_paths),
        ("battle_polled_leaf_cost", t.battle_polled_leaf_cost),
        ("battle_far_arm_parts", t.battle_far_arm_parts),
        ("battle_console_twin_cost", t.battle_console_twin_cost),
        ("battle_leaf_builds", t.battle_leaf_builds),
        ("battle_leaf_walker", t.battle_leaf_walker),
        ("battle_summon_own_cost", t.battle_summon_own_cost),
        ("battle_funnel_clip_seek", t.battle_funnel_clip_seek),
        ("battle_clip_frame_cost", t.battle_clip_frame_cost),
        ("battle_capture_band_cost", t.battle_capture_band_cost),
        ("battle_summon_band_cost", t.battle_summon_band_cost),
        ("battle_summon_band_console", t.battle_summon_band_console),
        ("battle_arm_step_floor", t.battle_arm_step_floor),
        ("battle_frame_span_law", t.battle_frame_span_law),
        ("battle_me_decode_cost", t.battle_me_decode_cost),
        ("battle_gpu_census_bodies", t.battle_gpu_census_bodies),
        ("battle_opening_frame_cost", t.battle_opening_frame_cost),
        ("battle_escape_exit_table", t.battle_escape_exit_table),
        ("battle_opening_rand_order", t.battle_opening_rand_order),
        ("battle_sideband_turn_passes", t.battle_sideband_turn_passes),
        (
            "battle_idle_commit_first_keyframe",
            t.battle_idle_commit_first_keyframe,
        ),
        ("field_battle_prestage", t.field_battle_prestage),
        // Field frame cost.
        ("field_cost_other_measured", t.field_cost_other_measured),
        ("field_cost_counted_paths", t.field_cost_counted_paths),
        ("field_cost_recompiler_core", t.field_cost_recompiler_core),
        ("field_console_frame_cost", t.field_console_frame_cost),
        ("field_cost_plain_part_vm", t.field_cost_plain_part_vm),
        ("field_cost_default_arm_vm", t.field_cost_default_arm_vm),
        ("field_cost_overworld_paths", t.field_cost_overworld_paths),
        ("field_cost_box", t.field_cost_box),
        ("field_cost_picker", t.field_cost_picker),
        ("field_cost_actor_outcomes", t.field_cost_actor_outcomes),
        ("field_cost_placed_outcomes", t.field_cost_placed_outcomes),
        ("field_cost_object_paths", t.field_cost_object_paths),
        ("field_cost_clones", t.field_cost_clones),
        ("field_cost_shatter", t.field_cost_shatter),
        ("field_cost_tint_bank", t.field_cost_tint_bank),
        ("field_cost_ripple", t.field_cost_ripple),
        ("field_cost_scroll_fire", t.field_cost_scroll_fire),
        ("field_cost_clut_fades", t.field_cost_clut_fades),
        ("field_cost_clut_fade_arm", t.field_cost_clut_fade_arm),
        ("field_cost_clut_walk", t.field_cost_clut_walk),
        ("field_cost_bgm_reattach", t.field_cost_bgm_reattach),
        ("field_cost_vsync_return", t.field_cost_vsync_return),
        ("field_cost_wall_from_return", t.field_cost_wall_from_return),
        ("field_cost_clip_quads", t.field_cost_clip_quads),
        ("field_cost_crawl", t.field_cost_crawl),
        ("field_cost_score_opening", t.field_cost_score_opening),
        ("field_cost_score_events", t.field_cost_score_events),
        ("field_cost_score_fade", t.field_cost_score_fade),
        (
            "field_cost_score_flush_voices",
            t.field_cost_score_flush_voices,
        ),
        ("field_cost_static_arm_paths", t.field_cost_static_arm_paths),
        ("field_cost_placed_live", t.field_cost_placed_live),
        ("field_cost_cd_sectors", t.field_cost_cd_sectors),
        ("field_cost_frame_view", t.field_cost_frame_view),
        ("field_vram_carry", t.field_vram_carry),
        ("pager_frame_phase", t.pager_frame_phase),
        // Presentation.
        ("centre_finisher_label", t.centre_finisher_label),
        ("pal_50hz", t.pal_50hz),
    ]
}

/// One table row of the page: the toggle, its default, its reason.
struct Row {
    name: String,
    on: bool,
    why: String,
    line: usize,
}

/// The page's `| Toggle | Env | Default | Why | Evidence |` rows.
fn rows() -> Vec<Row> {
    let mut out = Vec::new();
    for (i, line) in PAGE.lines().enumerate() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        // `| a | b | c | d | e |` splits into seven pieces, empty at both ends.
        if cells.len() != 7 || !cells[1].starts_with('`') {
            continue;
        }
        let name = cells[1].trim_matches('`').to_string();
        let on = match cells[3] {
            "on" => true,
            "off" => false,
            other => panic!(
                "{PAGE_PATH}:{}: row `{name}` has default {other:?}; write `on` or `off`",
                i + 1
            ),
        };
        out.push(Row {
            name,
            on,
            why: cells[4].to_string(),
            line: i + 1,
        });
    }
    out
}

fn word(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

#[test]
fn every_decided_default_holds() {
    let toggles = WorldToggles::new();
    let fields = decided(&toggles);
    let rows = rows();
    assert!(
        rows.len() >= 40,
        "{PAGE_PATH}: read only {} rows; has the table's shape changed?",
        rows.len()
    );
    let mut failures = Vec::new();
    for row in &rows {
        match fields.iter().find(|(n, _)| *n == row.name) {
            None => failures.push(format!(
                "{PAGE_PATH}:{}: row `{}` names a toggle this test does not read; \
                 add it to `decided()` in crates/engine-core/tests/decided_defaults.rs",
                row.line, row.name
            )),
            Some((_, value)) if *value != row.on => failures.push(format!(
                "WorldToggles::new().{} is {}, but {PAGE_PATH}:{} (row `{}`) decides {}. \
                 Reason on record: {} Change the default only with new evidence, \
                 and change the row in the same commit.",
                row.name,
                word(*value),
                row.line,
                row.name,
                word(row.on),
                row.why
            )),
            Some(_) => {}
        }
    }
    for (name, _) in &fields {
        if !rows.iter().any(|r| r.name == *name) {
            failures.push(format!(
                "`{name}` is read by decided_defaults.rs but has no row in {PAGE_PATH}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn page_rows_name_each_toggle_once() {
    let rows = rows();
    for (i, row) in rows.iter().enumerate() {
        assert!(
            !rows[..i].iter().any(|r| r.name == row.name),
            "{PAGE_PATH}:{}: `{}` has two rows",
            row.line,
            row.name
        );
    }
}

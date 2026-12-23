//! The killing-blow Seru absorb (`FUN_801EC3E4` `0x801EE1C0..0x801EE2E8`)
//! staging its Seru, and the Done band's grant teaching it.

use super::*;
use legaia_engine_mode::mode::SceneMode;

const GIMARD: u16 = 0x40;

/// One party member (Vahn, roster slot 0) facing one Seru monster in slot 1
/// whose record carries Seru `1` (spell `0x81`) at `chance` percent.
fn absorb_world(chance: u8, ra_seru: bool) -> World {
    let mut world = World::new();
    world.load_party(legaia_save::Party::zeroed(1));
    world.party.party_count = 1;
    let rec = &mut world.party.roster.members[0];
    let mut eq = rec.equipment();
    // Vahn's Ra-Seru marker reads equipment slot 3 (`FUN_80053CB8`).
    eq.slots[3] = if ra_seru { 0x30 } else { 0 };
    rec.set_equipment(eq);
    let mut def = legaia_engine_battle::monster_catalog::MonsterDef::new(GIMARD, "Seru", 50, 10);
    def.absorb_seru = 1;
    def.absorb_chance_pct = chance;
    world.tables.monster_catalog.insert(def);
    world.actors[0].battle.hp = 100;
    world.actors[1].battle_monster_id = Some(GIMARD);
    world.actors[1].battle.hp = 50;
    world.battle_ctx.active_actor = 0;
    world
}

fn learned(world: &World) -> Vec<u8> {
    let list = world.party.roster.members[0].spell_list();
    list.ids[..usize::from(list.count)].to_vec()
}

/// A certain roll stages Seru `1` into `ctx[+0x269]`, and the Done band's
/// grant prepends spell `0x81` to the character record.
#[test]
fn a_killing_blow_on_a_seru_monster_stages_and_grants_its_spell() {
    let mut world = absorb_world(100, true);
    world.roll_seru_absorb(0, 1);
    assert_eq!(world.battle_ctx.absorbed_seru, 1, "Seru 1 staged");
    world.learn_absorbed_seru(0, world.battle_ctx.absorbed_seru);
    assert_eq!(learned(&world), vec![0x81]);
}

/// The lookup's "not applicable" answer is "already known": no Ra-Seru, no
/// absorb - but the roll still consumed its draw.
#[test]
fn no_ra_seru_means_no_absorb() {
    let mut world = absorb_world(100, false);
    world.roll_seru_absorb(0, 1);
    assert_eq!(world.battle_ctx.absorbed_seru, 0);
}

/// A Seru the character already knows is not staged again.
#[test]
fn a_known_seru_is_not_absorbed_twice() {
    let mut world = absorb_world(100, true);
    world.learn_absorbed_seru(0, 1);
    world.roll_seru_absorb(0, 1);
    assert_eq!(world.battle_ctx.absorbed_seru, 0);
    assert_eq!(learned(&world), vec![0x81]);
}

/// A monster attacker, a non-Seru target, and a zero chance all stage
/// nothing.
#[test]
fn only_a_party_blow_on_a_seru_can_absorb() {
    let mut world = absorb_world(100, true);
    world.roll_seru_absorb(1, 0);
    assert_eq!(world.battle_ctx.absorbed_seru, 0, "monster attacker");
    let mut world = absorb_world(0, true);
    world.roll_seru_absorb(0, 1);
    assert_eq!(world.battle_ctx.absorbed_seru, 0, "0% chance");
    let mut world = absorb_world(100, true);
    world.actors[1].battle_monster_id = None;
    world.roll_seru_absorb(0, 1);
    assert_eq!(
        world.battle_ctx.absorbed_seru, 0,
        "no record behind the target"
    );
}

/// The Ivory Book's Magic Boost adds a flat 30: a 0% Seru becomes 30%, so
/// across many seeds some rolls land that never could without it.
#[test]
fn magic_boost_adds_thirty_points() {
    let mut landed = 0;
    for seed in 0..200u32 {
        let mut world = absorb_world(0, true);
        world.rng_state = seed.wrapping_mul(0x9E37_79B9);
        let rec = &mut world.party.roster.members[0];
        let mut bits = rec.ability_bits();
        bits[5] |= 0x40; // word +0xF8, bit 0x4000
        rec.set_ability_bits(bits);
        world.roll_seru_absorb(0, 1);
        landed += usize::from(world.battle_ctx.absorbed_seru != 0);
    }
    assert!((20..=110).contains(&landed), "~30% of 200, got {landed}");
}

/// The Done band's grant raises screen element `0x59`, and the line it
/// carries - the caption table's prefix for the acting character, the Seru's
/// spell name, the suffix - is the battle message banner, which both hosts'
/// banner read (`legaia_engine_battle_hud::battle_banner_message`) returns
/// until the matching unload retires it.
#[test]
fn the_absorb_raise_carries_the_caption_line_until_its_unload() {
    use legaia_engine_battle_vm::battle_action::BattleActionHost;
    let mut world = absorb_world(100, true);
    world.tables.absorb_caption = Some(legaia_game_tables::absorb_caption::AbsorbCaption {
        prefixes: vec!["A0 ".into(), "A1 ".into(), "A2 ".into()],
        suffix: "!".into(),
    });
    world.mode = SceneMode::Battle;
    world.battle_ctx.absorbed_seru = 1;
    world.battle_ctx.active_actor = 0;
    // No spell row installed: the name degrades to the id label.
    let name = "Spell 0x81";
    {
        let mut host = BattleHostImpl { world: &mut world };
        host.learn_absorbed_seru(0, 1);
        host.ui_element(
            legaia_engine_battle_loop::message_banner::ABSORB_BANNER_ELEMENT,
            0,
        );
    }
    assert_eq!(
        world
            .battle
            .message_banner
            .as_ref()
            .map(|b| b.text.as_str()),
        Some(format!("A0 {name}!").as_str())
    );
    // An unload of a different element leaves it standing.
    BattleHostImpl { world: &mut world }.ui_element(0x51, 1);
    assert!(world.battle.message_banner.is_some());
    world.battle.target_plaque_glide = Some(
        legaia_engine_battle_vm::battle_commit_log::LogLaunch::new(true),
    );
    BattleHostImpl { world: &mut world }.ui_element(
        legaia_engine_battle_loop::message_banner::ABSORB_BANNER_ELEMENT,
        1,
    );
    // The hold's end wipes the element list ahead of the unload, so the
    // teardown's closing records are gone.
    assert!(world.battle.target_plaque_glide.is_none());
    // The unload glides it back up to seat A (`-38` rows), then retires it.
    let leaving = world.battle.message_banner.clone().expect("still gliding");
    assert!(leaving.leaving());
    assert_eq!(leaving.dy(), 0);
    for _ in 0..32 {
        world.battle.step_action_plate_glides();
    }
    assert!(world.battle.message_banner.is_none());
    // Off the screen, the line is still linked, until a teardown's wipe.
    assert_eq!(
        world.battle.landed_banner.as_deref(),
        Some(format!("A0 {name}!").as_str())
    );
    world.note_action_plate_raise(
        legaia_engine_battle_vm::battle_cue_group::HUD_CASTER_BANNER,
        1,
    );
    assert!(world.battle.landed_banner.is_none());
}

/// A raise spawns the line at seat A above the top edge and glides it down
/// onto seat B over the record's sixteen frames.
#[test]
fn the_message_banner_glides_down_from_seat_a() {
    let mut world = World::new();
    world.mode = SceneMode::Battle;
    world.battle.raise_magic_level_banner("line".into());
    let dy = |w: &World| w.battle.message_banner.as_ref().map(|b| b.dy());
    assert_eq!(dy(&world), Some(-38));
    world.battle.step_action_plate_glides();
    assert!(dy(&world).is_some_and(|d| -38 < d && d < 0));
    for _ in 0..32 {
        world.battle.step_action_plate_glides();
    }
    assert_eq!(dy(&world), Some(0));
    assert!(
        world
            .battle
            .message_banner
            .as_ref()
            .is_some_and(|b| b.glide.is_none())
    );
}

/// `FUN_801D8DE8` is the HUD screen-element spawner; it calls no effect
/// spawner, so a raise must not seat an `efect.dat` script in the pool.
#[test]
fn a_hud_element_raise_spawns_no_effect_script() {
    use legaia_engine_battle_vm::battle_action::BattleActionHost;
    let mut world = World {
        mode: SceneMode::Battle,
        ..World::default()
    };
    let script = vm::effect_vm::EffectScript {
        child_count: 1,
        flags: 0,
        spread: 0,
        body: vec![],
    };
    world.effect_catalog = vm::effect_vm::EffectCatalog::new(vec![(script, vec![])]);
    for id in [0x00u8, 0x0F, 0x43, 0x4C, 0x52, 0x59] {
        BattleHostImpl { world: &mut world }.ui_element(id, 0);
    }
    assert_eq!(world.effect_pool.active_count(), 0);
}

/// The Seru catch rate (`WorldToggles::seru_catch_pct`, the
/// `--seru-catch-rate` twin) replaces the record's chance: a 0% record
/// catches at 100%, a 100% record misses at 0%; `None` (retail) keeps each.
#[test]
fn the_catch_rate_setting_replaces_the_records_chance() {
    let staged = |record: u8, setting: Option<u8>| {
        let mut world = absorb_world(record, true);
        world.toggles.seru_catch_pct = setting;
        world.roll_seru_absorb(0, 1);
        world.battle_ctx.absorbed_seru
    };
    assert_eq!(staged(0, None), 0, "retail: a 0% record never catches");
    assert_eq!(staged(0, Some(100)), 1);
    assert_eq!(staged(100, None), 1);
    assert_eq!(staged(100, Some(0)), 0);
}

/// The natural-end puff reads `+0x1D9`, which is the reaction channel's
/// entry while one plays: a dead monster on its death entry does not puff
/// when the knockdown before it ends, only once the death entry's own end
/// leaves it on idle (`captures/w53-E/films/rikuroa_absorb_b3`: retail
/// puffs and sounds `0x1B` on the death entry's end, sixty vsyncs after the
/// knockdown's).
#[test]
fn the_absorb_puff_waits_for_the_death_entry_to_end() {
    let mut world = absorb_world(100, true);
    world.battle_ctx.absorbed_seru = 1;
    world.actors[1].battle.hp = 0;
    world.actors[1].battle.current_anim = 0;
    world.actors[1].battle_reaction_entry = Some(4);
    assert_eq!(world.absorb_puff_plan(1), None, "on the death entry");
    world.actors[1].battle_reaction_entry = None;
    assert!(
        world.absorb_puff_plan(1).is_some_and(|(_, cue)| cue),
        "idle at zero HP with the Seru staged puffs and sounds"
    );
}

/// The defeat fade's lanes hold while `+0x1D9` reads a reaction entry that
/// is neither idle nor the knockdown: the get-up a staged Seru restages on
/// the fallen monster keeps it lit while it rises for the absorb, and the
/// fade runs once the get-up ends on idle
/// (`captures/w53-E/films/rikuroa_absorb_long`).
#[test]
fn the_defeat_fade_holds_under_the_absorb_get_up() {
    use legaia_engine_battle_vm::battle_formulas::{STATE_DEFEAT_FADE, TINT_NEUTRAL};
    let mut world = absorb_world(100, true);
    world.mode = SceneMode::Battle;
    world.battle_ctx.absorbed_seru = 1;
    let a = &mut world.actors[1];
    a.active = true;
    a.battle.hp = 0;
    a.battle.current_anim = 0;
    a.battle.render_flag = STATE_DEFEAT_FADE;
    a.battle.render_color = TINT_NEUTRAL;
    a.battle_reaction_entry = Some(4);
    world.tick_battle_impact_fx();
    assert_eq!(
        world.actors[1].battle.render_color, TINT_NEUTRAL,
        "lit under the get-up"
    );
    world.actors[1].battle_reaction_entry = None;
    world.tick_battle_impact_fx();
    assert!(
        world.actors[1].battle.render_color < TINT_NEUTRAL,
        "the fade runs on idle"
    );
}

/// The run's catch rule reads over the monster's own chance and the session
/// tweak's flat one, and every arm still consumes the roll's one draw.
#[test]
fn the_runs_catch_rule_reads_over_the_monsters_chance() {
    use legaia_engine_run_rules::rules::PartyRules;
    let absorbs = |own: u8, tweak: Option<u8>, party: PartyRules| {
        let mut w = absorb_world(own, true);
        w.toggles.seru_catch_pct = tweak;
        w.run_rules.rules.party = party;
        let mut control = absorb_world(own, true);
        let _ = control.next_rand();
        w.roll_seru_absorb(0, 1);
        assert_eq!(w.rng_state, control.rng_state, "one draw");
        w.battle_ctx.absorbed_seru != 0
    };
    let rule = |pct, permille| PartyRules {
        seru_catch_pct: pct,
        seru_catch_permille: permille,
        ..Default::default()
    };
    assert!(absorbs(100, None, PartyRules::default()));
    assert!(!absorbs(100, None, rule(Some(0), 1000)), "flat 0%");
    assert!(absorbs(1, Some(0), rule(Some(100), 1000)), "over the tweak");
    assert!(absorbs(20, None, rule(None, 5000)), "20% times five");
    assert!(!absorbs(100, None, rule(None, 0)), "a x0 scale");
}

/// The growth scale moves the thresholds a cast's experience is tested
/// against; the stored experience keeps retail's units.
#[test]
fn the_growth_scale_levels_magic_faster_or_slower() {
    let level_after = |permille: u16| {
        let mut w = absorb_world(100, true);
        w.tables.magic_xp_thresholds = Some([17, 50, 92, 150, 220, 310, 410, 536]);
        w.run_rules.rules.party.magic_growth_permille = permille;
        w.learn_absorbed_seru(0, 1);
        for _ in 0..4 {
            w.accrue_summon_spell_xp(0, 0x81, 12);
        }
        let rec = &w.party.roster.members[0];
        assert_eq!(legaia_engine_battle::magic_xp::spell_xp(rec, 0), 48);
        rec.spell_list().levels[0]
    };
    assert_eq!(level_after(1000), 2, "48 points: past 17, short of 50");
    assert_eq!(level_after(500), 2, "34 reached only at the third cast");
    assert_eq!(level_after(250), 1, "68 not reached");
    assert_eq!(level_after(2000), 4, "past 8, 25 and 46");
}

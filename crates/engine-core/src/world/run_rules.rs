//! The `World` side of the run rules (`legaia_engine_run_rules`): the rules
//! a run plays under, folded in at each reader they change.
//!
//! Every hook here is the identity under [`RunRules::default`] - the retail
//! game: a permille knob at `1000` hands the reader the value it read
//! before, a gate that is off changes nothing, the randomizer and New Game+
//! do nothing without their rule. So a world with no rules plays exactly as
//! retail does, and its saves carry no run block.
//!
//! The randomizer's picks come from `legaia_randomizer` - the disc patcher's
//! planners and safety lists - keyed by the run seed and the site (monster
//! id, scene and shop, scene and item), never by the order the player meets
//! the sites, and never through the game's own `rand()` stream.

use std::collections::BTreeMap;
use std::sync::Arc;

use legaia_engine_battle::encounter::EncounterRoll;
use legaia_engine_battle::monster_catalog::{FormationDef, MonsterDef};
use legaia_engine_run_rules::boss_rush::{BossRushRecord, BossRushRun, Intermission};
use legaia_engine_run_rules::rules::{CarrySet, Knobs, RunRules, mul_permille};
use legaia_engine_run_rules::save::{RunSave, WornExtra};
use legaia_engine_run_rules::values::RunValues;
use legaia_randomizer::items::ItemPools;

use super::World;

/// The first formation id a randomized encounter is registered under: its
/// source row's id with these bits set: clear of every scene row and below
/// the pack formations (`0xE000` up).
pub const RANDOM_FORMATION_BASE: u16 = 0xD000;

/// What a New Game+ keeps from the save it starts from, lifted off a world
/// that has loaded that save ([`World::ng_plus_snapshot`]).
#[derive(Debug, Clone, Default)]
pub struct NgPlusSnapshot {
    pub records: Vec<legaia_save::CharacterRecord>,
    pub per_char_ext: Vec<(u8, legaia_save::CharSaveExt)>,
    pub saved_chains: Vec<legaia_save::SavedChainRecord>,
    pub tactical_arts: Option<legaia_engine_battle::tactical_arts::TacticalArtsTracker>,
    pub seru_log: Option<legaia_engine_battle::seru_learning::SeruCaptureLog>,
    pub inventory: Vec<(u8, u8)>,
    pub money: i32,
    /// The pack store: trading cards, pack items and worn pack gear.
    pub pack_cards: Option<legaia_engine_modes::cards::economy::CardProgress>,
    pub pack_items: Option<legaia_engine_expansion::items::ItemProgress>,
    /// The pack's learned arts and spells (`World::expansion_learned`).
    pub pack_learned: Option<(
        legaia_engine_expansion::arts::ArtsProgress,
        legaia_engine_expansion::spells::SpellProgress,
    )>,
    /// The source's own New Game+ cycle.
    pub cycle: u8,
}

/// A run the host has set up for the next New Game.
#[derive(Debug, Clone, Default)]
pub struct StagedRun {
    pub rules: RunRules,
    pub carry: Option<NgPlusSnapshot>,
}

/// The New Game rules screen while it is up: the rows and the saves its New
/// Game+ row offers, index-aligned with the setup's sources.
#[derive(Debug, Clone)]
pub struct RulesSetupSeat {
    pub setup: legaia_engine_run_rules::setup::RulesSetup,
    pub sources: Vec<legaia_save::SaveFile>,
    /// What stands in the key hint's place while the host keeps confirms off
    /// the screen (`legaia_engine_session::screen_gate`); `None` once it
    /// takes them.
    pub hint_held: Option<&'static str>,
}

/// The run-rule state a world carries.
#[derive(Debug, Clone, Default)]
pub struct RunRulesState {
    /// The rules in force.
    pub rules: RunRules,
    /// A New Game or a loaded save is in play ([`World::run_in_play`]).
    pub in_play: bool,
    /// The rules hold everything the run plays under
    /// ([`RunSave::settled`]): a new run, a save already folded, a run whose
    /// values the player has changed.
    settled: bool,
    /// The loaded save carried the mark, so the next one does.
    marked: bool,
    /// Set up by the host before New Game; taken by the New Game.
    pub staged: Option<StagedRun>,
    /// The New Game rules screen, while it is up (the hosts open it between
    /// the title's NEW GAME and the opening).
    pub setup: Option<Box<RulesSetupSeat>>,
    /// The ironman run's id (`0` outside ironman).
    pub run_id: u64,
    /// The host's clock word as the rules screen opened, for the next run's
    /// id. The random stream cannot make the id alone: every cold start's
    /// New Game begins on the same word of it.
    pub run_entropy: u64,
    /// The Boss Rush in progress.
    pub boss_rush: Option<BossRushRun>,
    /// The Boss Rush intermission screen, while it is open.
    pub intermission: Option<Intermission>,
    /// The Boss Rush leaderboard.
    pub record: BossRushRecord,
    /// Ironman: the party fell; the host erases the run's save.
    pub ironman_fell: bool,
    /// Ironman: a scene was entered; the host autosaves the run.
    pub autosave_due: bool,
    /// The New Game+ carry between the two halves of a New Game.
    pending_carry: Option<NgPlusSnapshot>,
    /// The randomizer's item populations, built from the disc once.
    pools: Option<Arc<ItemPools>>,
    /// The disc's battle tables while a fight plays under redealt ones.
    disc_affinity: Option<legaia_game_tables::element_affinity::ElementAffinity>,
    disc_move_power: Option<legaia_engine_battle::move_power::MovePowerCatalog>,
    /// Catalog entries a fight's randomized swap replaced.
    shadowed: Vec<(u16, Option<MonsterDef>)>,
    /// The fight's randomized steals.
    steals: BTreeMap<u16, legaia_game_tables::steal_table::StealEntry>,
    /// Randomized formations registered this scene.
    random_formations: Vec<u16>,
    /// The run-wide tables the randomizer redealt, and what they replaced
    /// (`world::run_rules_tables`).
    pub(in crate::world) tables: super::run_rules_tables::RunTablesShadow,
}

/// The parts of a character record each carried part spans: levels (EXP,
/// grown stats, HP / MP), Seru magic (`+0x13C..+0x185`), arts
/// (`+0x185..+0x196`), equipment (`+0x196..+0x19E`). The ability bits
/// (`+0xF4..+0x104`) are rebuilt from the gear and are not copied.
const LEVEL_SPANS: [std::ops::Range<usize>; 2] = [0x000..0x0F4, 0x104..0x13C];
const SERU_SPAN: std::ops::Range<usize> = 0x13C..0x185;
const ARTS_SPAN: std::ops::Range<usize> = 0x185..0x196;
const EQUIP_SPAN: std::ops::Range<usize> = 0x196..0x19E;

/// `fresh` with the parts `carry` keeps copied from `src`.
pub fn carry_record(fresh: &[u8], src: &[u8], carry: &CarrySet) -> Vec<u8> {
    let mut out = fresh.to_vec();
    let mut copy = |r: std::ops::Range<usize>| {
        if r.end <= out.len() && r.end <= src.len() {
            out[r.clone()].copy_from_slice(&src[r]);
        }
    };
    if carry.levels {
        for r in LEVEL_SPANS {
            copy(r);
        }
    }
    if carry.seru {
        copy(SERU_SPAN);
    }
    if carry.arts {
        copy(ARTS_SPAN);
    }
    if carry.equipment {
        copy(EQUIP_SPAN);
    }
    out
}

/// Take one of `w`'s item out of a save's bag, from the slot the save put it
/// in when that still holds it: the physical array a load restores from, and
/// the id-sorted list beside it. `false` when the bag holds none.
fn take_saved_item(ext: &mut legaia_save::SaveExt, w: &WornExtra) -> bool {
    let held = |&(id, n): &(u8, u8)| id == w.item && n != 0;
    let mut took = false;
    for (bag, first) in [
        (&mut ext.item_slots, w.bag.map(usize::from)),
        (&mut ext.inventory, None),
    ] {
        let at = first
            .filter(|&i| bag.get(i).is_some_and(held))
            .or_else(|| bag.iter().position(held));
        if let Some(i) = at {
            took = true;
            bag[i].1 -= 1;
            if bag[i].1 == 0 {
                bag[i].0 = 0;
            }
        }
    }
    ext.inventory.retain(|&(id, _)| id != 0);
    took
}

impl World {
    /// The knob bundle in force.
    pub fn run_knobs(&self) -> Knobs {
        self.run_rules.rules.knobs()
    }

    /// Set up the rules (and the New Game+ carry) the next New Game starts
    /// under. `None` clears a staged run, so the next New Game is retail.
    pub fn stage_run(&mut self, run: Option<StagedRun>) {
        self.run_rules.staged = run;
    }

    /// The strongest present member's level.
    fn run_party_level(&self) -> u8 {
        (0..usize::from(self.party.party_count.clamp(1, 3)))
            .filter_map(|m| {
                self.party
                    .level_up_tracker
                    .level
                    .get(self.party_roster_slot(m))
                    .copied()
            })
            .max()
            .unwrap_or(1)
    }

    /// Whether a run is in play: a New Game or a loaded save, or rules set
    /// on the world. Without one (the title, a scene opened directly) the
    /// host's starting values are what the world plays with.
    pub fn run_in_play(&self) -> bool {
        self.run_rules.in_play || !self.run_rules.rules.is_retail()
    }

    /// The host's starting values: what its options rows and launch flags
    /// give the next New Game.
    pub fn start_values(&self) -> RunValues {
        let t = &self.toggles;
        RunValues {
            enemy_stat_permille: t.enemy_stat_permille,
            enemy_attack_permille: t.enemy_attack_permille,
            exp_permille: t.exp_rate_permille,
            gold_permille: t.gold_rate_permille,
            smart_monsters: t.smarter_monster_targeting,
            spirit_ap: t.spirit_ap,
            damage_ap: t.damage_ap,
            seru_catch_pct: t.seru_catch_pct,
        }
    }

    /// The value in force of each setting a run shares with the options: the
    /// run's own while one is in play, else the starting values.
    pub fn run_values(&self) -> RunValues {
        if self.run_in_play() {
            self.run_rules.rules.values()
        } else {
            self.start_values()
        }
    }

    /// Change the run's own values (the options rows during a run). The run
    /// keeps them in its saves. Nothing outside a run.
    pub fn set_run_values(&mut self, v: RunValues) {
        if !self.run_in_play() {
            return;
        }
        self.run_rules.rules.set_values(v);
        self.run_rules.settled = true;
        if self.expansion.pack.is_some() && !self.run_rules.rules.is_hard() {
            self.expansion.quests.progress.flags.clear("run.hard");
        }
        self.sync_run_pack_flags();
    }

    /// Back at the title: no run is in play until the next New Game or load.
    /// The Boss Rush leaderboard stays, and the run's id, which a fallen
    /// ironman's erase still names.
    pub fn leave_run(&mut self) {
        self.run_tables_restore();
        self.run_rules.rules = RunRules::default();
        self.run_rules.in_play = false;
        self.run_rules.settled = false;
        self.run_rules.marked = false;
    }

    /// The enemy stat scale a fight seats `monster_id` at: the setting times
    /// the New Game+ curve.
    pub(in crate::world) fn run_enemy_stat_permille(&self, monster_id: u16) -> u16 {
        if !self.run_in_play() {
            return self.toggles.enemy_stat_permille;
        }
        let rules = &self.run_rules.rules;
        if rules.is_retail() {
            return 1000;
        }
        rules.enemy_stat_permille(monster_id, self.run_party_level())
    }

    /// The enemy attack-count scale.
    pub(in crate::world) fn run_enemy_attack_permille(&self) -> u16 {
        self.run_values().enemy_attack_permille
    }

    /// The EXP rate, applied to each monster's reward.
    pub(in crate::world) fn run_exp_permille(&self) -> u16 {
        self.run_values().exp_permille
    }

    /// The gold rate, applied to each monster's reward.
    pub(in crate::world) fn run_gold_permille(&self) -> u16 {
        self.run_values().gold_permille
    }

    /// The field encounter-rate scale the region step drains by.
    pub fn run_encounter_rate_permille(&self) -> u16 {
        self.run_knobs().encounter_rate_permille
    }

    /// A shop buy price under the difficulty's price scale (at least `1`
    /// for a priced item).
    pub fn run_scale_price(&self, price: u32) -> u32 {
        let p = self.run_knobs().price_permille;
        if p == 1000 || price == 0 {
            return price;
        }
        mul_permille(price, p).max(1)
    }

    /// A healing item's restore amount under the difficulty's potency.
    pub fn run_scale_heal(&self, amount: u32) -> u32 {
        let p = self.run_knobs().heal_permille;
        if p == 1000 || amount == 0 {
            return amount;
        }
        mul_permille(amount, p).max(1)
    }

    /// A healing item's outcome under the difficulty's potency: the HP / MP
    /// it restores scaled, held to what the target is missing.
    pub(in crate::world) fn run_scale_item_outcome(
        &self,
        outcome: legaia_engine_menus::items::ItemOutcome,
        target: &legaia_engine_menus::items::TargetSnapshot,
    ) -> legaia_engine_menus::items::ItemOutcome {
        use legaia_engine_menus::items::ItemOutcome as O;
        if self.run_knobs().heal_permille == 1000 {
            return outcome;
        }
        let scale = |amount: u16, missing: u16| {
            (self
                .run_scale_heal(u32::from(amount))
                .min(u32::from(missing))) as u16
        };
        match outcome {
            O::HealedHp { amount } => O::HealedHp {
                amount: scale(amount, target.hp_max.saturating_sub(target.hp)),
            },
            O::HealedMp { amount } => O::HealedMp {
                amount: scale(amount, target.mp_max.saturating_sub(target.mp)),
            },
            other => other,
        }
    }

    /// An AP grant (Spirit turn or hit taken) under the difficulty's AP
    /// scale; negative (draining) settings pass through.
    pub fn run_scale_ap(&self, ap: i16) -> i16 {
        let p = self.run_knobs().ap_gain_permille;
        if p == 1000 || ap <= 0 {
            return ap;
        }
        mul_permille(ap as u32, p).min(i16::MAX as u32) as i16
    }

    /// A capturable monster's catch chance: the flat one if set, else `own`,
    /// the record's, under the run's catch scale.
    pub(in crate::world) fn run_catch_pct(&self, own: u8) -> u8 {
        match self.run_values().seru_catch_pct {
            Some(p) => p.min(100),
            None => self.run_rules.rules.party.catch_pct(own),
        }
    }

    /// The spell level thresholds (the disc's table at `0x8007656C`) under
    /// the run's magic-growth scale, which every accrue-then-level walk
    /// reads. The stored spell experience stays in retail's units.
    pub fn run_magic_thresholds(
        &self,
    ) -> Option<[u16; legaia_engine_battle::magic_xp::THRESHOLD_STEPS]> {
        let party = &self.run_rules.rules.party;
        self.tables
            .magic_xp_thresholds
            .map(|t| t.map(|v| party.magic_threshold(v)))
    }

    /// The AP a Spirit turn charges, under the difficulty's AP scale.
    pub fn run_spirit_ap(&self) -> i16 {
        self.run_scale_ap(self.run_values().spirit_ap)
    }

    /// The AP a full bar of damage charges: the same, for the hit-taken gauge.
    pub fn run_damage_ap(&self) -> i16 {
        self.run_scale_ap(self.run_values().damage_ap)
    }

    /// A party hit's damage under the run's arts power: `clip` is the
    /// committed battle clip, and the roll's own art test decides.
    pub(in crate::world) fn run_scale_art_hit(&self, clip: u8, dmg: u16) -> u16 {
        let p = self.run_rules.rules.party.arts_power_permille;
        use legaia_engine_battle_vm::battle_formulas::{ART_ANIM_THRESHOLD, PHYSICAL_DAMAGE_CAP};
        if p == 1000 || dmg == 0 || clip <= ART_ANIM_THRESHOLD {
            return dmg;
        }
        mul_permille(u32::from(dmg), p).clamp(1, PHYSICAL_DAMAGE_CAP) as u16
    }

    /// How many accessory slots each character has: the run's rule, the
    /// original game's three without one.
    pub fn accessory_slots(&self) -> usize {
        usize::from(self.run_rules.rules.party.accessory_slots)
            .min(legaia_save::MAX_ACCESSORY_SLOTS)
    }

    /// Put whatever sits in an accessory slot the run has closed back in the
    /// bag (a pack item in the pack's), so starting gear, a script's equip
    /// op, a New Game+ carry or a loaded save loses nothing to the rule. An
    /// item the bag cannot take (a full stack) stays worn until it can.
    /// Nothing to do at the original game's three, whose extra slots nothing
    /// fills. Runs at the head of [`Self::refresh_party_ability_bits`], which
    /// every equipment writer ends in.
    pub fn close_accessory_slots(&mut self) {
        use legaia_save::{ACCESSORY_SLOT_0, WORN_SLOTS};
        let first = ACCESSORY_SLOT_0 + self.accessory_slots();
        for member in &mut self.party.roster.members {
            let worn = member.worn_gear();
            for (slot, &id) in worn.iter().enumerate().skip(first) {
                if id != 0 && self.party.inventory.add_kept(id).is_some() {
                    member.set_worn_slot(slot, 0);
                }
            }
        }
        let items = &mut self.expansion.quests.progress.items;
        let closed: Vec<(u8, u8)> = items
            .worn
            .keys()
            .copied()
            .filter(|&(_, i)| (first..WORN_SLOTS).contains(&usize::from(i)))
            .collect();
        for (roster, index) in closed {
            let _ = items.unequip(roster, index);
        }
    }

    /// The extra accessories as a save carries them ([`WornExtra`]): each put
    /// in `bag`, the save's own copy, and noted with its wearer.
    pub fn bank_extra_accessories(
        &self,
        bag: &mut legaia_engine_menus::item_bag::ItemBag,
    ) -> Vec<WornExtra> {
        let mut out = Vec::new();
        for (who, member) in self.party.roster.members.iter().enumerate() {
            for (slot, &item) in member.extra_goods.iter().enumerate() {
                if item == 0 {
                    continue;
                }
                out.push(WornExtra {
                    who: who as u8,
                    slot: slot as u8,
                    item,
                    bag: bag.add_kept(item).map(|i| i as u8),
                });
            }
        }
        out
    }

    /// Whether a monster's single-target attack picks the weakest member.
    pub fn run_smart_monsters(&self) -> bool {
        self.run_values().smart_monsters
    }

    /// Whether the difficulty refuses the party's Run.
    pub fn run_no_escape(&self) -> bool {
        self.run_knobs().no_escape
    }

    /// Whether the run allows items in battle (hardcore ironman does not).
    pub fn run_battle_items_allowed(&self) -> bool {
        !self.run_rules.rules.ironman.is_some_and(|i| i.hardcore)
    }

    // ---- New Game ---------------------------------------------------------

    /// The New Game's half of the rules: the staged run's rules become the
    /// world's (a New Game with nothing staged takes the host's starting
    /// values, the retail rules at their defaults), a fresh ironman
    /// run id is drawn, and the Boss Rush leaderboard survives. Called from
    /// [`World::begin_new_game`]; the New Game+ carry waits for
    /// [`Self::finish_run_new_game`].
    pub(crate) fn begin_run_new_game(&mut self) {
        // A New Game out of a fight leaves the disc's tables behind, and so
        // does one out of a redealt run.
        self.run_rules_end_battle();
        self.run_tables_restore();
        let staged = self.run_rules.staged.take().unwrap_or_else(|| StagedRun {
            rules: self.start_values().start_rules(),
            carry: None,
        });
        let record = std::mem::take(&mut self.run_rules.record);
        let pools = self.run_rules.pools.take();
        let entropy = self.run_rules.run_entropy;
        self.run_rules = RunRulesState {
            rules: staged.rules,
            in_play: true,
            settled: true,
            record,
            pools,
            ..Default::default()
        };
        if self.run_rules.rules.ironman.is_some() {
            // Any non-zero id unique to this New Game will do. The odd
            // multiplier keeps two clock words apart and spreads them over
            // the word; the shift keeps them apart under the forced low bit.
            let r = (self.next_rand() as u64) << 32 | self.next_rand() as u64;
            let e = (entropy << 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            self.run_rules.run_id = (r ^ e) | 1;
        }
        self.run_rules.pending_carry = staged.carry;
        self.run_tables_apply();
    }

    /// The New Game's second half, after the starting party and bag are
    /// seeded: the New Game+ carry and the randomizer's starting equipment.
    pub(crate) fn finish_run_new_game(&mut self) {
        let carry = self.run_rules.pending_carry.take();
        if let (Some(snap), Some(ng)) = (carry, self.run_rules.rules.ng_plus) {
            self.apply_ng_plus(snap, &ng.carry);
        }
        if self
            .run_rules
            .rules
            .randomizer
            .as_ref()
            .is_some_and(|r| r.starting_equipment)
        {
            self.randomize_starting_equipment();
        }
        self.seed_run_start();
        self.close_accessory_slots();
        self.sync_run_pack_flags();
    }

    /// The record template row `tpl` seeds for roster slot `slot`, at the
    /// run's starting level: the patcher's plan (`starting_level::plan`) over
    /// the same executable, so a member who joins later joins at it too. The
    /// original game's level-1 record without the rule, in a Boss Rush (which
    /// levels its own party) and for Terra, who has no growth curve.
    pub(crate) fn run_starting_record(
        &self,
        tpl: &legaia_game_tables::new_game::StartingChar,
        slot: usize,
    ) -> legaia_save::CharacterRecord {
        use legaia_engine_menus::new_game::starting_record;
        use legaia_game_tables::starting_level::{is_active, plan};
        let rules = &self.run_rules.rules;
        let level = rules.start.level;
        if rules.mode != legaia_engine_run_rules::rules::RunMode::Story || !is_active(level) {
            return starting_record(tpl);
        }
        let Some((p, stats)) = self
            .tables
            .scus
            .as_deref()
            .and_then(|scus| plan(scus, level).ok())
            .and_then(|p| p.party_stats.get(slot).copied().map(|s| (p, s)))
        else {
            return starting_record(tpl);
        };
        let [hp_max, mp_max, agl, atk, udf, ldf, spd, intel] = stats;
        let mut rec = starting_record(&legaia_game_tables::new_game::StartingChar {
            name: tpl.name.clone(),
            hp_max,
            mp_max,
            agl,
            atk,
            udf,
            ldf,
            spd,
            intel,
        });
        rec.set_level(p.level);
        rec.set_cumulative_xp(u32::from(p.current_xp));
        rec.set_next_level_xp(u32::from(p.next_threshold));
        rec
    }

    /// The New Game's bag and warps under the run's start rules: the
    /// convenience items on top of the disc's own starting bag, the
    /// randomizer's consumables in place of it, and the visited-towns word
    /// Door of Wind reads (`0x8008575C`) with every town marked. Ids, order
    /// and draw are the patcher's (`legaia_randomizer::starting`).
    fn seed_run_start(&mut self) {
        use legaia_randomizer::starting::{
            STARTING_ITEM_POOL, forced_items, plan_random_items_capped,
        };
        let rules = self.run_rules.rules.clone();
        if rules.mode != legaia_engine_run_rules::rules::RunMode::Story {
            return;
        }
        let forced = forced_items(&rules.start.seed_options(0));
        if let Some(r) = rules.randomizer.as_ref().filter(|r| r.starting_items) {
            let taken: Vec<u8> = forced.iter().map(|&(id, _)| id).collect();
            let n = legaia_engine_run_rules::rules::Randomizer::STARTING_ITEMS;
            let drawn =
                plan_random_items_capped(r.seed_value(), n, &taken, STARTING_ITEM_POOL.len());
            // A New Game+ keeps the bag it carried.
            if !rules.ng_plus.is_some_and(|n| n.carry.items) {
                self.party.inventory.clear();
            }
            for (id, count) in drawn {
                let _ = self.party.inventory.add(id, count);
            }
        }
        for (id, count) in forced {
            let _ = self.party.inventory.add(id, count);
        }
        if rules.start.all_warps {
            use legaia_game_tables::new_game::{
                STORY_FLAGS_SC_OFFSET, WARP_ALL_FLAGS_HI, WARP_ALL_FLAGS_LO, WARP_FLAGS_SC_OFFSET,
            };
            let at = (WARP_FLAGS_SC_OFFSET - STORY_FLAGS_SC_OFFSET) as usize;
            let bank = &mut self.flags.system_flags;
            if bank.len() < at + 4 {
                bank.resize(at + 4, 0);
            }
            bank[at..at + 2].copy_from_slice(&WARP_ALL_FLAGS_LO.to_le_bytes());
            bank[at + 2..at + 4].copy_from_slice(&WARP_ALL_FLAGS_HI.to_le_bytes());
        }
    }

    /// What a New Game+ would keep from this world's progress: call on a
    /// world that has just loaded the source save.
    pub fn ng_plus_snapshot(&self) -> NgPlusSnapshot {
        let p = &self.expansion.quests.progress;
        let has_pack = self.expansion.pack.is_some();
        NgPlusSnapshot {
            records: self.party.roster.members.clone(),
            per_char_ext: self.party.per_char_ext.clone(),
            saved_chains: self.party.saved_chains.clone(),
            tactical_arts: Some(self.party.tactical_arts.clone()),
            seru_log: Some(self.seru.log.clone()),
            inventory: self
                .party
                .inventory
                .iter()
                .map(|(&id, &n)| (id, n))
                .collect(),
            money: self.party.money,
            pack_cards: has_pack.then(|| p.cards.clone()),
            pack_items: has_pack.then(|| p.items.clone()),
            pack_learned: has_pack.then(|| self.expansion_learned()),
            cycle: self.run_rules.rules.ng_plus_cycle(),
        }
    }

    /// Fold a New Game+ carry into the freshly seeded party.
    fn apply_ng_plus(&mut self, snap: NgPlusSnapshot, carry: &CarrySet) {
        let keep: Vec<u8> = self.run_item_pools().keep.clone();
        for (slot, src) in snap.records.iter().enumerate() {
            if src.hp_mp_sp().hp_max == 0 {
                continue;
            }
            while self.party.roster.members.len() <= slot {
                self.party
                    .roster
                    .members
                    .push(legaia_save::CharacterRecord::zeroed());
            }
            let fresh = &self.party.roster.members[slot];
            // A slot the New Game has not seeded (everyone but Vahn) takes the
            // template row the story would seed it from, so the join keeps
            // the carried record.
            let base = if fresh.hp_mp_sp().hp_max == 0 {
                self.tables
                    .starting_party
                    .as_ref()
                    .and_then(|t| t.member(slot))
                    .map(|t| self.run_starting_record(t, slot))
                    .unwrap_or_else(|| src.clone())
            } else {
                fresh.clone()
            };
            let raw = carry_record(&base.raw, &src.raw, carry);
            self.party.roster.members[slot].raw = raw;
            self.party.roster.members[slot].extra_goods = if carry.equipment {
                src.extra_goods
            } else {
                Default::default()
            };
            let rec = &self.party.roster.members[slot];
            if slot < self.party.level_up_tracker.level.len() {
                self.party.level_up_tracker.xp[slot] = rec.cumulative_xp();
                self.party.level_up_tracker.level[slot] = rec.level().max(1);
            }
            self.rebuild_record_live_hp_mp(slot);
        }
        if carry.seru || carry.arts {
            let mut ext = snap.per_char_ext.clone();
            for (_, ce) in ext.iter_mut() {
                if !carry.arts {
                    ce.learned_arts_mask = 0;
                    ce.active_chains = Default::default();
                }
                if !carry.seru {
                    ce.spells.clear();
                    ce.seru_captures.clear();
                    ce.shiny_spells.clear();
                }
            }
            self.party.per_char_ext = ext;
        }
        if carry.arts {
            self.party.saved_chains = snap.saved_chains.clone();
            if let Some(t) = snap.tactical_arts.clone() {
                self.party.tactical_arts = t;
            }
        }
        if carry.seru
            && let Some(log) = snap.seru_log.clone()
        {
            self.seru.log = log;
        }
        if carry.items {
            // Quest and key items stay where the story hands them over.
            for &(id, count) in &snap.inventory {
                if id != 0 && count != 0 && !keep.contains(&id) {
                    let _ = self.party.inventory.add(id, count);
                }
            }
        }
        if carry.gold {
            self.party.money = snap.money.max(self.party.money);
        }
        let progress = &mut self.expansion.quests.progress;
        if carry.cards
            && let Some(c) = snap.pack_cards
        {
            progress.cards = c;
        }
        if let Some(items) = snap.pack_items {
            if carry.items {
                progress.items.bag = items.bag;
            }
            if carry.equipment {
                progress.items.worn = items.worn;
            }
        }
        // The pack's learned arts (with the arts part) and spells (with the
        // Seru part), through the pack's own carry, which drops what the
        // pack no longer defines.
        if let Some((arts, spells)) = snap.pack_learned {
            self.expansion_carry_learned(
                if carry.arts { arts } else { Default::default() },
                if carry.seru {
                    spells
                } else {
                    Default::default()
                },
            );
        }
        // Vahn's live mirror off the merged record.
        if let Some(rec) = self.party.roster.members.first() {
            let hms = rec.hp_mp_sp();
            let a = &mut self.actors[0];
            a.battle.hp = hms.hp_cur;
            a.battle.max_hp = hms.hp_max;
            a.battle.mp = hms.mp_cur;
            a.battle.mp_max = hms.mp_max;
        }
        self.seed_party_battle_stats();
    }

    /// The run's flags in the active pack's flag bank, so a pack can gate
    /// New Game+ content (`requires = { flags = ["run.ng_plus"] }`): the flag
    /// `run.ng_plus` and the counter `run.ng_plus_cycle`, plus `run.hard`
    /// (`RunRules::is_hard`: Hard, Nightmare, or a custom preset at Hard's
    /// enemy stats or more), `run.ironman` and `run.randomizer`. Nothing is
    /// written without a pack, and nothing is raised under retail rules.
    pub fn sync_run_pack_flags(&mut self) {
        if self.expansion.pack.is_none() {
            return;
        }
        let r = self.run_rules.rules.clone();
        let flags = &mut self.expansion.quests.progress.flags;
        let mut raise = |name: &str, on: bool| {
            if on {
                flags.set(name);
            }
        };
        raise("run.ng_plus", r.ng_plus.is_some());
        raise("run.hard", r.is_hard());
        raise("run.ironman", r.ironman.is_some());
        raise("run.randomizer", r.randomizer.is_some());
        if r.ng_plus.is_some() {
            flags
                .counters
                .insert("run.ng_plus_cycle".into(), i64::from(r.ng_plus_cycle()));
        }
    }

    // ---- Randomizer -------------------------------------------------------

    /// The randomizer's item pools, from the disc's item table (empty
    /// without one: nothing is reassigned).
    fn run_item_pools(&mut self) -> Arc<ItemPools> {
        if let Some(p) = self.run_rules.pools.clone() {
            return p;
        }
        let pools = Arc::new(match self.tables.scus.as_deref() {
            Some(scus) => {
                let names = legaia_game_tables::item_names::ItemNameTable::from_scus(scus);
                ItemPools::from_items(|id| {
                    // A Ra-Seru stage is no item to deal out, whatever a
                    // patched disc prices it at.
                    if legaia_game_tables::ra_seru::is_stage(id) {
                        return Some((true, 0));
                    }
                    let named = names.as_ref().is_some_and(|t| t.name(id).is_some());
                    let price = legaia_game_tables::item_names::item_price(scus, id)?;
                    (named || price > 0).then_some((named, u32::from(price)))
                })
            }
            None => ItemPools::default(),
        });
        self.run_rules.pools = Some(pools.clone());
        pools
    }

    /// Build the randomizer's item pools now, if a randomizer is on, so a
    /// reader holding a borrow of the world can use them.
    pub(crate) fn prime_run_item_pools(&mut self) {
        if self.run_rules.rules.randomizer.is_some() {
            let _ = self.run_item_pools();
        }
    }

    fn run_randomizer(&self) -> Option<&legaia_engine_run_rules::rules::Randomizer> {
        self.run_rules.rules.randomizer.as_ref()
    }

    /// Seat the randomizer's numbers for a fight on `formation`: each
    /// formation monster's stats moved inside the band, its drop and steal
    /// reassigned from the sellable pool. Runs after the expansion pack's
    /// swap and before any stat is read; a monster the pack swapped keeps
    /// the pack's numbers.
    pub(in crate::world) fn run_rules_prepare_battle(&mut self, formation: &FormationDef) {
        self.run_rules_end_battle();
        let Some(r) = self.run_randomizer().cloned() else {
            return;
        };
        let seed = r.seed_value();
        // The redealt battle tables stand in for the disc's until the fight
        // ends ([`Self::run_rules_end_battle`]).
        if let Some(a) = self.run_redealt_affinity() {
            self.run_rules.disc_affinity = self.tables.element_affinity.replace(a);
        }
        if let Some(t) = self.run_redealt_move_power() {
            self.run_rules.disc_move_power = self.tables.move_power.replace(t);
        }
        if !(r.monster_stats || r.drops || r.steals) {
            return;
        }
        let pools = self.run_item_pools();
        let pack_swapped: Vec<u16> = self.expansion.battle.shadowed.iter().map(|s| s.0).collect();
        let mut ids: Vec<u16> = formation.slots.iter().map(|s| s.monster_id).collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            if pack_swapped.contains(&id) {
                continue;
            }
            let Some(def) = self.tables.monster_catalog.get(id).cloned() else {
                continue;
            };
            let mut d = def.clone();
            if r.monster_stats {
                use legaia_randomizer::bands::{Band, band_stats};
                let [hp, mp] = band_stats(seed, id, [d.hp, d.mp], Band::DEFAULT);
                d.hp = hp;
                d.mp = mp;
                if d.raw_stats == [0u16; 6] {
                    let s = band_stats(
                        seed,
                        id,
                        [d.attack, d.udf, d.ldf, d.intel, d.speed],
                        Band::DEFAULT,
                    );
                    [d.attack, d.udf, d.ldf, d.intel, d.speed] = s;
                } else {
                    let mut five = [0u16; 5];
                    five.copy_from_slice(&d.raw_stats[1..]);
                    let s = band_stats(seed, id, five, Band::DEFAULT);
                    d.raw_stats[1..].copy_from_slice(&s);
                }
            }
            if r.drops
                && let Some(item) = d.drop_item
            {
                d.drop_item = Some(legaia_randomizer::sites::reassign_item(
                    seed,
                    "drop",
                    &id.to_le_bytes(),
                    item,
                    &pools.keep,
                    &pools.sellable,
                ));
            }
            if r.steals
                && let Some(e) = self.tables.steal_table.as_ref().and_then(|t| t.entry(id))
                && e.item_id != 0
            {
                let item_id = legaia_randomizer::sites::reassign_item(
                    seed,
                    "steal",
                    &id.to_le_bytes(),
                    e.item_id,
                    &pools.keep,
                    &pools.sellable,
                );
                self.run_rules.steals.insert(
                    id,
                    legaia_game_tables::steal_table::StealEntry {
                        chance_pct: e.chance_pct,
                        item_id,
                    },
                );
            }
            if d != def {
                let old = self.tables.monster_catalog.by_id.insert(id, d);
                self.run_rules.shadowed.push((id, old));
            }
        }
    }

    /// The element matrix a fight plays under with the randomizer's elements
    /// part on: the patcher's shuffle of the disc's cells, so one seed gives
    /// both the same game. `None` without the part or the disc's table.
    pub fn run_redealt_affinity(
        &self,
    ) -> Option<legaia_game_tables::element_affinity::ElementAffinity> {
        let r = self.run_randomizer().filter(|r| r.element_affinity)?;
        let mut aff = self.tables.element_affinity.clone()?;
        let cells = aff.matrix.as_flattened_mut();
        let plan = legaia_randomizer::tables::plan_column(
            cells,
            r.seed_value(),
            legaia_randomizer::drops::DropMode::Shuffle,
        );
        cells.copy_from_slice(&plan);
        Some(aff)
    }

    /// The special-attack table with its powers traded, the same way.
    pub fn run_redealt_move_power(
        &self,
    ) -> Option<legaia_engine_battle::move_power::MovePowerCatalog> {
        let r = self.run_randomizer().filter(|r| r.move_power)?;
        let t = self.tables.move_power.clone()?;
        let plan = legaia_randomizer::tables::plan_column(
            &t.powers(),
            r.seed_value(),
            legaia_randomizer::drops::DropMode::Shuffle,
        );
        Some(t.with_powers(&plan))
    }

    /// Casino counter `block`'s prizes: the disc's, or under the randomizer
    /// the patcher's shuffle of every counter's, each prize keeping its price
    /// and its unlock and each counter its count.
    pub fn run_rules_prize_block(
        &self,
        block: usize,
    ) -> Option<Vec<legaia_engine_minigames::prize_exchange::PrizeRecord>> {
        let blocks = &self.shops.prize_blocks;
        let mut out = blocks.get(block)?.clone();
        let Some(r) = self.run_randomizer().filter(|r| r.casino) else {
            return Some(out);
        };
        // A counter's list is its leading run of records with an item.
        let active = |b: &[legaia_engine_minigames::prize_exchange::PrizeRecord]| {
            b.iter().take_while(|p| p.item_id != 0).count()
        };
        let pool: Vec<_> = blocks
            .iter()
            .flat_map(|b| b[..active(b)].iter().copied())
            .collect();
        let plan = legaia_randomizer::tables::plan_column(
            &pool,
            r.seed_value(),
            legaia_randomizer::drops::DropMode::Shuffle,
        );
        let first: usize = blocks[..block].iter().map(|b| active(b)).sum();
        let n = active(&out);
        out[..n].copy_from_slice(&plan[first..first + n]);
        Some(out)
    }

    /// Put back the catalog entries and battle tables the randomizer swapped
    /// for a fight.
    pub(in crate::world) fn run_rules_end_battle(&mut self) {
        if let Some(a) = self.run_rules.disc_affinity.take() {
            self.tables.element_affinity = Some(a);
        }
        if let Some(t) = self.run_rules.disc_move_power.take() {
            self.tables.move_power = Some(t);
        }
        for (id, old) in std::mem::take(&mut self.run_rules.shadowed)
            .into_iter()
            .rev()
        {
            match old {
                Some(def) => {
                    self.tables.monster_catalog.by_id.insert(id, def);
                }
                None => {
                    self.tables.monster_catalog.by_id.remove(&id);
                }
            }
        }
        self.run_rules.steals.clear();
    }

    /// The steal entry the randomizer gives `monster_id` this fight.
    pub(in crate::world) fn run_rules_steal_override(
        &self,
        monster_id: u16,
    ) -> Option<legaia_game_tables::steal_table::StealEntry> {
        self.run_rules.steals.get(&monster_id).copied()
    }

    /// The item a field give (chest, gift) hands over under the randomizer:
    /// `item_id` reassigned from the sellable pool per scene and item, quest
    /// and key items kept.
    pub(crate) fn run_rules_give_item(&mut self, item_id: u8) -> u8 {
        let Some(r) = self.run_randomizer().filter(|r| r.chests).cloned() else {
            return item_id;
        };
        let pools = self.run_item_pools();
        let mut key = self.active_scene_label.as_bytes().to_vec();
        key.push(item_id);
        legaia_randomizer::sites::reassign_item(
            r.seed_value(),
            "chest",
            &key,
            item_id,
            &pools.keep,
            &pools.sellable,
        )
    }

    /// The stock a town shop sells under the randomizer: each slot of
    /// `record_ids` reassigned from the sellable pool per scene, shop and
    /// slot. `None` keeps the shop's own stock.
    ///
    /// Reads the pools [`Self::prime_run_item_pools`] built.
    pub(crate) fn run_rules_shop_stock(
        &self,
        shop_name: &str,
        record_ids: &[u8],
    ) -> Option<Vec<u8>> {
        let r = self.run_randomizer().filter(|r| r.shops)?;
        let pools = self.run_rules.pools.clone()?;
        if pools.sellable.is_empty() {
            return None;
        }
        let seed = r.seed_value();
        let mut used: Vec<u8> = Vec::new();
        Some(
            record_ids
                .iter()
                .enumerate()
                .map(|(i, &id)| {
                    let mut key = self.active_scene_label.as_bytes().to_vec();
                    key.extend_from_slice(shop_name.as_bytes());
                    key.push(i as u8);
                    // A shop lists each item once: walk the site's stream past
                    // an item an earlier slot took.
                    let mut rng = legaia_randomizer::sites::site_rng(seed, "shop", &key);
                    let mut pick = id;
                    if id != 0 && !pools.keep.contains(&id) {
                        for _ in 0..8 {
                            pick = pools.sellable[rng.below(pools.sellable.len())];
                            if !used.contains(&pick) {
                                break;
                            }
                        }
                    }
                    used.push(pick);
                    pick
                })
                .collect(),
        )
    }

    /// The fight a random encounter roll starts under the randomizer: the
    /// rolled formation's seats redrawn from the scene's own random-encounter
    /// monsters ([`legaia_randomizer::encounters::reroll_formation`]),
    /// registered as a fresh formation. Scripted fights never pass here,
    /// story bosses and the tutorial enemies never enter the draw, and a pack
    /// formation keeps the pack's monsters.
    pub(in crate::world) fn run_rules_substitute_roll(
        &mut self,
        roll: EncounterRoll,
    ) -> EncounterRoll {
        let Some(r) = self.run_randomizer().filter(|r| r.encounters).cloned() else {
            return roll;
        };
        let Some(def) = self
            .tables
            .formation_table
            .formation(roll.formation_id)
            .cloned()
        else {
            return roll;
        };
        if roll.formation_id >= 0x100 || def.slots.is_empty() {
            return roll;
        }
        use legaia_randomizer::monsters::PROTECTED_MONSTER_IDS;
        let mut pool: Vec<u16> = self
            .tables
            .formation_table
            .by_id
            .iter()
            .filter(|(id, _)| **id < 0x100)
            .flat_map(|(_, f)| f.slots.iter().map(|s| s.monster_id))
            .filter(|id| !PROTECTED_MONSTER_IDS.contains(id))
            .filter(|id| self.tables.monster_catalog.get(*id).is_some())
            .collect();
        pool.sort_unstable();
        pool.dedup();
        let slots: Vec<u16> = def.slots.iter().map(|s| s.monster_id).collect();
        let ids = legaia_randomizer::encounters::reroll_formation(
            r.seed_value(),
            &self.active_scene_label,
            roll.formation_id,
            &slots,
            &pool,
        );
        if ids == slots {
            return roll;
        }
        let id = RANDOM_FORMATION_BASE | roll.formation_id;
        let mut f = def.clone();
        f.formation_id = id;
        for (s, m) in f.slots.iter_mut().zip(ids) {
            s.monster_id = m;
        }
        self.tables.formation_table.insert(f);
        self.run_rules.random_formations.push(id);
        log::info!(
            "run rules: randomized encounter in '{}' -> {:?}",
            self.active_scene_label,
            self.tables.formation_table.formation(id).map(|f| &f.slots)
        );
        EncounterRoll {
            formation_id: id,
            ..roll
        }
    }

    /// Whether the randomizer redraws random encounters.
    pub(in crate::world) fn run_rules_rerolls_encounters(&self) -> bool {
        self.run_randomizer().is_some_and(|r| r.encounters)
    }

    /// Give Vahn a random weapon and body armour he can wear, from the
    /// disc's equipment table, keyed by the seed. A piece a New Game+ kept
    /// stays on him: the draw replaces what a New Game starts with, and
    /// would otherwise lose it.
    fn randomize_starting_equipment(&mut self) {
        use legaia_game_tables::equip_stats::EquipSlot;
        let Some(r) = self.run_randomizer().cloned() else {
            return;
        };
        let Some(table) = self.tables.equip_stats.clone() else {
            return;
        };
        let pools = self.run_item_pools();
        let seed = r.seed_value();
        let keeps_gear = self
            .run_rules
            .rules
            .ng_plus
            .is_some_and(|n| n.carry.equipment);
        let Some(rec) = self.party.roster.members.first_mut() else {
            return;
        };
        let mut eq = rec.equipment();
        let weapon = legaia_game_tables::ra_seru::weapon_byte(0);
        for (cat, byte) in [(EquipSlot::Weapon, weapon), (EquipSlot::Body, 0)] {
            if keeps_gear && eq.slots[byte] != 0 {
                continue;
            }
            let pool: Vec<u8> = (1u8..=255)
                .filter(|&id| pools.sellable.contains(&id))
                .filter(|&id| {
                    table.bonus(id).is_some_and(|b| {
                        b.slot() == cat
                            && b.equips_party_slot(0)
                            && !b.is_ra_seru()
                            && !table.is_ra_seru_stage(id)
                    })
                })
                .collect();
            if let Some(id) =
                legaia_randomizer::sites::pick(seed, "start-equip", &[byte as u8], &pool)
            {
                eq.slots[byte] = id;
            }
        }
        rec.set_equipment(eq);
        self.rebuild_record_live_hp_mp(0);
        self.seed_party_battle_stats();
    }

    // ---- Ironman ----------------------------------------------------------

    /// Ironman: the party fell. Marks the run for its save's erasure (the
    /// host's, on its card) and returns whether it did.
    pub fn run_rules_party_fell(&mut self) -> bool {
        if self.run_rules.rules.ironman.is_none() {
            return false;
        }
        self.run_rules.ironman_fell = true;
        true
    }

    /// Take the ironman erase request: `Some(run_id)` once after the party
    /// fell.
    pub fn take_ironman_erase(&mut self) -> Option<u64> {
        std::mem::take(&mut self.run_rules.ironman_fell).then_some(self.run_rules.run_id)
    }

    /// A scene was entered: an ironman run owes an autosave.
    pub fn run_rules_scene_entered(&mut self) {
        self.run_rules.random_formations.clear();
        if self.run_rules.rules.ironman.is_some() && self.run_rules.boss_rush.is_none() {
            self.run_rules.autosave_due = true;
        }
    }

    /// Take the autosave request.
    pub fn take_run_autosave(&mut self) -> bool {
        std::mem::take(&mut self.run_rules.autosave_due)
    }

    /// The ironman run id a save of this world carries (`0` outside one).
    pub fn ironman_run_id(&self) -> u64 {
        self.run_rules.run_id
    }

    // ---- Save -------------------------------------------------------------

    /// The run block a save of this world carries, `None` for a retail run
    /// with no Boss Rush record - so such saves are byte-identical.
    /// `worn_extra` is what [`Self::bank_extra_accessories`] put in the save's
    /// bag.
    pub fn run_rules_save_block(&self, worn_extra: Vec<WornExtra>) -> Option<Vec<u8>> {
        let r = &self.run_rules;
        let in_play = self.run_in_play();
        let rules = if in_play {
            r.rules.clone()
        } else {
            self.start_values().start_rules()
        };
        // The mark says only what a reader could get wrong: retail rules on
        // a machine with no options to take in need none, so a retail run's
        // save stays without a block.
        let settled = (r.settled || !in_play)
            && (!rules.is_retail() || r.marked || self.toggles.carried_values.is_some());
        RunSave {
            v: 0,
            rules,
            settled,
            boss_rush: self.run_rules.boss_rush.clone(),
            record: self.run_rules.record.clone(),
            run_id: self.run_rules.run_id,
            worn_extra,
        }
        .encode()
    }

    /// Restore a loaded save's run block (`None`: it carries none, so the
    /// run is retail). A save without the settled mark takes in the options
    /// that used to multiply it ([`super::WorldToggles::carried_values`]),
    /// unless the retail mode holds them off.
    pub fn run_rules_load_block(&mut self, block: Option<&[u8]>) {
        self.run_rules_end_battle();
        self.run_tables_restore();
        let mut s = block.and_then(RunSave::decode).unwrap_or_default();
        let marked = s.settled;
        if !s.settled
            && !self.toggles.carried_held
            && let Some(options) = self.toggles.carried_values
        {
            s.rules.fold(options);
            s.settled = true;
        }
        let pools = self.run_rules.pools.take();
        self.run_rules = RunRulesState {
            rules: s.rules,
            in_play: true,
            settled: s.settled,
            marked,
            run_id: s.run_id,
            boss_rush: s.boss_rush,
            record: s.record,
            pools,
            ..Default::default()
        };
        self.run_tables_apply();
    }

    /// Put a loaded save's extra accessories back on ([`WornExtra`]): each
    /// taken out of `sf`'s bag and onto its wearer in `sf`'s party. Runs on
    /// the save before any of it is loaded, so the first stat pass already
    /// counts them. An item no longer in the bag (sold or moved in the
    /// original game or an editor) stays where it went.
    pub fn wear_saved_accessories(sf: &mut legaia_save::SaveFile) {
        let Some(run) = sf.ext_v2.run_rules.as_deref().and_then(RunSave::decode) else {
            return;
        };
        for w in &run.worn_extra {
            let Some(slot) = sf
                .party
                .members
                .get_mut(usize::from(w.who))
                .and_then(|m| m.extra_goods.get_mut(usize::from(w.slot)))
            else {
                continue;
            };
            if w.item == 0 || (w.bag.is_some() && !take_saved_item(&mut sf.ext, w)) {
                continue;
            }
            *slot = w.item;
        }
    }

    /// The one line the pause menu shows for the run, `None` under retail
    /// rules.
    pub fn run_rules_summary(&self) -> Option<String> {
        self.run_rules.rules.summary()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carry_copies_only_the_chosen_spans() {
        let fresh = vec![0u8; 0x414];
        let src = vec![7u8; 0x414];
        let none = CarrySet {
            levels: false,
            equipment: false,
            items: false,
            seru: false,
            arts: false,
            gold: false,
            cards: false,
        };
        assert_eq!(carry_record(&fresh, &src, &none), fresh);
        let all = carry_record(&fresh, &src, &CarrySet::default());
        assert_eq!(all[0x00], 7);
        assert_eq!(all[0xF4], 0, "ability bits are rebuilt, not copied");
        assert_eq!(all[0x130], 7);
        assert_eq!(all[0x196], 7);
        assert_eq!(
            all[0x2A7], 0,
            "the name and the rest stay the fresh record's"
        );
        let eq_only = carry_record(
            &fresh,
            &src,
            &CarrySet {
                equipment: true,
                ..none
            },
        );
        assert_eq!((eq_only[0x130], eq_only[0x196]), (0, 7));
    }
}

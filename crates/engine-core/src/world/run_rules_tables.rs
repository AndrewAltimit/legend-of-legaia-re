//! The randomizer's run-wide tables: the spell costs and the equipment bonus
//! rows a run redeals for its whole length, field and battle alike, and the
//! arm costs its weapon specialty sets.
//!
//! Each is the disc patcher's plan over the same disc tables
//! (`legaia_randomizer`'s planners, the patcher's population), so a seed
//! string gives the same game on a patched disc and in a New Game run. The
//! redeal is put in when a run starts or a save's run loads
//! ([`World::run_tables_apply`]) and taken out before the next one
//! ([`World::run_tables_restore`]). A host that installs a table afresh
//! (a scene entry re-installs the catalogs) gets the run's redeal on it
//! again through the install itself.

use super::World;

/// What a run's redeal replaced, so it can be put back.
#[derive(Debug, Clone, Default)]
pub struct RunTablesShadow {
    /// `(spell id, disc cost)` of each spell-catalog entry the redeal moved.
    catalog_costs: Vec<(u8, u8)>,
    /// The same for the menu text's spell table (the capture specials and
    /// the pause lists read their cost there when the catalog has none).
    name_costs: Vec<(u8, u8)>,
    /// The disc's equipment tables while the run plays under redealt rows:
    /// the raw bonus rows and the modifier table derived from them.
    disc_equip: Option<(
        legaia_game_tables::equip_stats::EquipStatTable,
        legaia_engine_battle::battle_stats::EquipmentTable,
    )>,
}

impl World {
    fn run_tables_randomizer(&self) -> Option<&legaia_engine_run_rules::rules::Randomizer> {
        self.run_rules.rules.randomizer.as_ref()
    }

    /// The spell costs the run deals, `(id, cost)` for every spell the
    /// patcher's spell-cost pass moves: its population
    /// (`SpellNameTable::costed_named`) and its plan over the same seed.
    /// `None` without the part or a spell table.
    pub fn run_redealt_spell_costs(&self) -> Option<Vec<(u8, u8)>> {
        let r = self.run_tables_randomizer().filter(|r| r.spell_costs)?;
        let table = self
            .tables
            .scus
            .as_deref()
            .and_then(legaia_game_tables::spell_names::SpellNameTable::from_scus)?;
        let costed = table.costed_named();
        let current: Vec<u8> = costed.iter().map(|&(_, mp)| mp).collect();
        let plan = legaia_randomizer::tables::plan_column(
            &current,
            r.seed_value(),
            legaia_randomizer::drops::DropMode::Shuffle,
        );
        Some(costed.iter().map(|&(id, _)| id).zip(plan).collect())
    }

    /// The equipment bonus table the run deals: the disc's rows with the
    /// stat and owner parts redealt as the patcher redeals them. `None`
    /// without either part or the disc's table.
    pub fn run_redealt_equip_stats(
        &self,
    ) -> Option<legaia_game_tables::equip_stats::EquipStatTable> {
        let r = self.run_tables_randomizer()?;
        let what = legaia_randomizer::equipment::EquipRedeal {
            bonuses: r.equip_bonuses,
            owners: r.equip_owners,
        };
        if !what.any() {
            return None;
        }
        let disc = match &self.run_rules.tables.disc_equip {
            Some((t, _)) => t,
            None => self.tables.equip_stats.as_ref()?,
        };
        let rows: Vec<[u8; 8]> = disc.rows().iter().map(|b| b.raw).collect();
        let used: Vec<bool> = disc
            .items_for_rows()
            .iter()
            .map(|i| !i.is_empty())
            .collect();
        let dealt = legaia_randomizer::equipment::redeal_rows(
            &rows,
            &used,
            r.seed_value(),
            legaia_randomizer::drops::DropMode::Shuffle,
            what,
        );
        Some(disc.with_rows(&dealt))
    }

    /// The arm's AP cost a run's weapon specialty gives roster slot `slot`
    /// (Vahn, Noa, Gala) wielding `weapon`: the patcher's favoured-family
    /// plan over the same seed, and its rule (favoured `0x1E`, any other
    /// family `0x2A`). `None` without the part, past the three, or for a
    /// weapon of no family (the Astral Sword, a bare hand), which keeps the
    /// disc's cost.
    pub fn run_arm_cost(&self, slot: usize, weapon: u8) -> Option<u8> {
        use legaia_randomizer::weapon_specialty::{cost_for, plan_favored, weapon_family};
        let r = self
            .run_tables_randomizer()
            .filter(|r| r.weapon_specialty)?;
        let fam = weapon_family(weapon)?;
        let favored = *plan_favored(r.seed_value()).get(slot)?;
        Some(cost_for(fam, favored))
    }

    /// Put the run's redealt tables in, over the disc's as installed now.
    pub(in crate::world) fn run_tables_apply(&mut self) {
        self.run_tables_apply_spells();
        self.run_tables_apply_equipment();
    }

    /// Take the run's redealt tables out, the disc's back in.
    pub(in crate::world) fn run_tables_restore(&mut self) {
        let shadow = std::mem::take(&mut self.run_rules.tables);
        for (id, mp) in shadow.catalog_costs {
            if let Some(mut def) = self.tables.spell_catalog.get(id).cloned() {
                def.mp_cost = mp;
                self.tables.spell_catalog.insert(def);
            }
        }
        if let Some(names) = self.menu.text.as_mut().and_then(|t| t.spell_names.as_mut()) {
            for (id, mp) in shadow.name_costs {
                names.set_mp(id, mp);
            }
        }
        if let Some((stats, modifiers)) = shadow.disc_equip {
            self.tables.equip_stats = Some(stats);
            self.tables.equipment_table = modifiers;
            self.tables.equip_stats_gen = self.tables.equip_stats_gen.wrapping_add(1);
        }
    }

    /// The spell-cost half of [`Self::run_tables_apply`], over the catalog
    /// and the menu text as installed now (so on a fresh install, the
    /// disc's costs). What it moves is shadowed for the restore.
    pub(in crate::world) fn run_tables_apply_spells(&mut self) {
        let Some(costs) = self.run_redealt_spell_costs() else {
            return;
        };
        for &(id, mp) in &costs {
            if let Some(mut def) = self.tables.spell_catalog.get(id).cloned()
                && def.mp_cost != mp
            {
                self.run_rules.tables.catalog_costs.push((id, def.mp_cost));
                def.mp_cost = mp;
                self.tables.spell_catalog.insert(def);
            }
        }
        if let Some(names) = self.menu.text.as_mut().and_then(|t| t.spell_names.as_mut()) {
            for &(id, mp) in &costs {
                if let Some(old) = names.mp(id)
                    && old != mp
                {
                    self.run_rules.tables.name_costs.push((id, old));
                    names.set_mp(id, mp);
                }
            }
        }
    }

    /// The equipment half of [`Self::run_tables_apply`]: the redealt rows in
    /// place of the disc's, and the modifier table the battle stats fold
    /// rebuilt from them.
    pub(in crate::world) fn run_tables_apply_equipment(&mut self) {
        let Some(dealt) = self.run_redealt_equip_stats() else {
            return;
        };
        let modifiers = legaia_engine_menus::equipment::equip_modifier_table_from_disc(&dealt);
        let old_stats = self.tables.equip_stats.replace(dealt);
        let old_mods = std::mem::replace(&mut self.tables.equipment_table, modifiers);
        if self.run_rules.tables.disc_equip.is_none()
            && let Some(stats) = old_stats
        {
            self.run_rules.tables.disc_equip = Some((stats, old_mods));
        }
        self.tables.equip_stats_gen = self.tables.equip_stats_gen.wrapping_add(1);
    }

    /// A spell table installed afresh holds the disc's costs: what the
    /// shadow recorded against the old one is moot.
    pub(in crate::world) fn run_tables_reinstalled_spells(&mut self, catalog: bool) {
        if catalog {
            self.run_rules.tables.catalog_costs.clear();
        } else {
            self.run_rules.tables.name_costs.clear();
        }
    }

    /// Whether the run's gear redeal is in: `tables.equip_stats` holds the
    /// redealt rows, not the disc's.
    pub fn run_tables_equip_redealt(&self) -> bool {
        self.run_rules.tables.disc_equip.is_some()
    }

    /// A host's install of the disc's equipment tables while a run's redeal is
    /// in: the install becomes the disc copy the restore puts back, and the
    /// redeal, dealt again from it, stays in force. Nothing while no redeal
    /// is in.
    pub(in crate::world) fn run_tables_take_equip_install(
        &mut self,
        stats: Option<legaia_game_tables::equip_stats::EquipStatTable>,
        modifiers: Option<legaia_engine_battle::battle_stats::EquipmentTable>,
    ) {
        let Some((s, m)) = self.run_rules.tables.disc_equip.as_mut() else {
            return;
        };
        if let Some(t) = stats {
            *s = t;
        }
        if let Some(t) = modifiers {
            *m = t;
        }
        if let Some(d) = self.run_redealt_equip_stats() {
            self.tables.equipment_table =
                legaia_engine_menus::equipment::equip_modifier_table_from_disc(&d);
            self.tables.equip_stats = Some(d);
        }
        self.tables.equip_stats_gen = self.tables.equip_stats_gen.wrapping_add(1);
    }
}
